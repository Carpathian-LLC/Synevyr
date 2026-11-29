//! Connecting, listing and disconnecting providers, and asking them for their models.

use std::sync::Arc;

use futures_util::future::join_all;
use serde_json::Value;
use synevyr_protocol::methods::{
    self, AddProviderParams, ModelInfo, ModelsResult, ProviderFailure, ProviderInfo,
    ProvidersResult, RemoveProviderParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::catalog::{self, Preset};
use crate::context::{Call, Shared, cancelled, failed, internal, result};
use crate::names;
use crate::providers::{self, Endpoint};
use crate::secrets::{Secret, provider_account};
use crate::state::ProviderRow;

/// Connects a provider: checks the request, probes the provider for its models, then stores
/// the provider and its key. Nothing is stored unless the probe succeeds.
///
/// # Errors
///
/// Fails on an unknown catalog entry, an invalid name or address, a missing key, a name
/// already in use, a provider that can't be reached, or a cancelled request.
pub async fn add(call: &Call, request: AddProviderParams) -> Result<Value, RpcError> {
    let preset = catalog::find(&request.catalog).ok_or_else(|| {
        RpcError::new(
            ErrorCode::UNKNOWN_CATALOG_ENTRY,
            format!("No platform is called {}. Run `synevyr provider catalog`.", request.catalog),
        )
    })?;
    let name = request.name.clone().unwrap_or_else(|| preset.id.to_owned());
    if !names::is_valid(&name) {
        return Err(invalid(format!(
            "{name} can't name a provider: use up to 32 lowercase letters, digits and dashes, \
             starting with a letter."
        )));
    }
    let endpoint = endpoint_for(preset, &request)?;
    let shared = &call.shared;
    if shared.store.providers().await?.iter().any(|p| p.name == name) {
        return Err(RpcError::new(
            ErrorCode::PROVIDER_EXISTS,
            format!("A provider called {name} is already connected. Pass --name to add another."),
        ));
    }
    let probe = providers::list_models(&shared.http, &endpoint);
    let models = tokio::select! {
        () = call.cancel.cancelled() => return Err(cancelled()),
        models = probe => models.map_err(|e| failed(preset.label, &e))?,
    };
    let row = ProviderRow {
        name: name.clone(),
        catalog: preset.id.to_owned(),
        base_url: endpoint.base_url.clone(),
        models,
    };
    if !shared.store.insert_provider(row.clone()).await? {
        return Err(RpcError::new(ErrorCode::PROVIDER_EXISTS, format!("{name} was just added.")));
    }
    // A key left under this name by a wiped state file or a failed remove must never reach the
    // new provider, so the keychain always ends up holding exactly what this request gave.
    if let Err(error) = store_key(shared, &name, endpoint.key).await {
        shared.store.remove_provider(&name).await?;
        return Err(error);
    }
    result(methods::PROVIDER_ADD, &info(&row, preset))
}

/// Every configured provider.
///
/// # Errors
///
/// Fails when the state store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let providers = call.shared.store.providers().await?;
    let providers = providers
        .iter()
        .filter_map(|row| catalog::find(&row.catalog).map(|preset| info(row, preset)))
        .collect();
    result(methods::PROVIDER_LIST, &ProvidersResult { providers })
}

/// Disconnects a provider and deletes its key from the keychain.
///
/// # Errors
///
/// Fails when no provider has that name, or the store or keychain refuses.
pub async fn remove(call: &Call, request: RemoveProviderParams) -> Result<Value, RpcError> {
    if !call.shared.store.remove_provider(&request.name).await? {
        return Err(RpcError::new(
            ErrorCode::PROVIDER_NOT_FOUND,
            format!("No provider called {} is connected.", request.name),
        ));
    }
    store_key(&call.shared, &request.name, None).await?;
    result(methods::PROVIDER_REMOVE, &serde_json::json!({}))
}

/// Asks every provider for its models at once and records what each reports. A provider that
/// doesn't answer keeps its last known models and is listed as unreachable.
///
/// # Errors
///
/// Fails when the state store can't be read or written, or the request is cancelled.
pub async fn models(call: &Call) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let rows = shared.store.providers().await?;
    let asking = join_all(rows.iter().map(|row| ask_models(shared, row)));
    let answers = tokio::select! {
        () = call.cancel.cancelled() => return Err(cancelled()),
        answers = asking => answers,
    };
    let mut unreachable = Vec::new();
    for (row, answer) in rows.iter().zip(answers) {
        match answer {
            Ok(models) => shared.store.replace_models(&row.name, models).await?,
            Err(reason) => unreachable.push(ProviderFailure { provider: row.name.clone(), reason }),
        }
    }
    let models = shared
        .store
        .providers()
        .await?
        .into_iter()
        .flat_map(|row| {
            let provider = row.name;
            row.models.into_iter().map(move |id| ModelInfo { id, provider: provider.clone() })
        })
        .collect();
    result(methods::MODEL_LIST, &ModelsResult { models, unreachable })
}

async fn ask_models(shared: &Shared, row: &ProviderRow) -> Result<Vec<String>, String> {
    let endpoint = shared.endpoint(row).await.map_err(|e| e.message)?;
    providers::list_models(&shared.http, &endpoint).await.map_err(|e| e.to_string())
}

fn endpoint_for(preset: &Preset, request: &AddProviderParams) -> Result<Endpoint, RpcError> {
    let given = request.base_url.as_deref().map(str::trim).filter(|url| !url.is_empty());
    let base_url = given.unwrap_or(preset.base_url).trim_end_matches('/').to_owned();
    if base_url.is_empty() {
        return Err(invalid(format!("{} has no fixed address. Pass it with --url.", preset.label)));
    }
    let parsed = reqwest::Url::parse(&base_url)
        .map_err(|e| invalid(format!("{base_url} is not a valid address: {e}")))?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(invalid(format!("{base_url} must start with https:// or http://.")));
    }
    let key = request.api_key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    if key.is_some() && parsed.scheme() == "http" && !is_this_machine(&parsed) {
        return Err(invalid(format!(
            "{base_url} would carry your API key unencrypted across the network. Use https://, \
             or leave the key out for a server that doesn't need one."
        )));
    }
    if preset.needs_key && key.is_none() {
        return Err(RpcError::new(
            ErrorCode::KEY_REQUIRED,
            format!("{} needs an API key. Pass it with --key-stdin.", preset.label),
        ));
    }
    Ok(Endpoint { wire: preset.wire, base_url, key: key.map(|k| Secret::new(k.to_owned())) })
}

/// Whether `url` names this machine, where plain HTTP never leaves the computer.
fn is_this_machine(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Stores `key` as `name`'s key, or deletes whatever `name` held when there is none.
async fn store_key(shared: &Shared, name: &str, key: Option<Secret>) -> Result<(), RpcError> {
    let secrets = Arc::clone(&shared.secrets);
    let account = provider_account(name);
    tokio::task::spawn_blocking(move || match key {
        Some(key) => secrets.set(&account, &key),
        None => secrets.delete(&account),
    })
    .await
    .map_err(|e| internal(e.to_string()))?
    .map_err(|e| internal(e.to_string()))
}

fn info(row: &ProviderRow, preset: &Preset) -> ProviderInfo {
    ProviderInfo {
        name: row.name.clone(),
        catalog: row.catalog.clone(),
        wire: preset.wire,
        base_url: row.base_url.clone(),
        models: row.models.clone(),
    }
}

fn invalid(message: String) -> RpcError {
    RpcError::new(ErrorCode::INVALID_PARAMS, message)
}
