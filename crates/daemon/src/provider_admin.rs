//! Connecting, listing and disconnecting providers, and asking them for their models.

use std::sync::Arc;

use futures_util::future::join_all;
use reqwest::StatusCode;
use serde_json::Value;
use synevyr_protocol::methods::{
    self, AddProviderParams, ModelInfo, ModelsResult, ProviderFailure, ProviderInfo,
    ProvidersResult, RemoveProviderParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::addresses::is_this_machine;
use crate::catalog::{self, Preset};
use crate::context::{Call, Shared, cancelled, failed, internal, result};
use crate::names;
use crate::providers::{self, Endpoint, ProviderError};
use crate::secrets::{Secret, provider_account};
use crate::state::ProviderRow;

/// Where `provider.add`'s platform param sits, for an error that points at it.
const CATALOG: &str = "/catalog";
/// Where `provider.add`'s name param sits.
const NAME: &str = "/name";
/// Where `provider.add`'s address param sits.
const BASE_URL: &str = "/base_url";
/// Where `provider.add`'s key param sits.
const API_KEY: &str = "/api_key";
/// The statuses a platform answers with when it refuses the key itself.
const KEY_REFUSED: [StatusCode; 2] = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
/// The reason Google's APIs, Gemini among them, give for a key they don't accept. They answer
/// `400 INVALID_ARGUMENT` with this reason in the body, not 401 or 403.
const KEY_INVALID_REASON: &str = "API_KEY_INVALID";
/// What to do when the name a provider would take is already connected.
const NAME_TAKEN_FIX: &str = "Give this one another name.";

/// Connects a provider: checks the request, probes the provider for its models, then stores
/// the provider and its key. Nothing is stored unless the probe succeeds.
///
/// # Errors
///
/// Fails on an unknown catalog entry, an invalid name or address, a missing key, a name
/// already in use, a provider that can't be reached, or a cancelled request. A failure about
/// one param points at it in the error's data: `/catalog`, `/name`, `/base_url` or `/api_key`.
/// A platform that refuses the key points at `/api_key`, and one that can't be reached at
/// `/base_url`.
pub async fn add(call: &Call, request: AddProviderParams) -> Result<Value, RpcError> {
    let preset = catalog::find(&request.catalog).ok_or_else(|| {
        let why =
            format!("No platform is called {}. Choose one from the catalog.", request.catalog);
        RpcError::with_field(ErrorCode::UNKNOWN_CATALOG_ENTRY, CATALOG, why)
    })?;
    let name = request.name.clone().unwrap_or_else(|| preset.id.to_owned());
    if !names::is_valid(&name) {
        let why = "A provider's name is up to 32 lowercase letters, digits and dashes, starting \
                   with a letter.";
        return Err(RpcError::invalid_field(NAME, why));
    }
    let endpoint = endpoint_for(preset, &request)?;
    let shared = &call.shared;
    if shared.store.providers().await?.iter().any(|p| p.name == name) {
        let why = format!("A provider called {name} is already connected. {NAME_TAKEN_FIX}");
        return Err(RpcError::with_field(ErrorCode::PROVIDER_EXISTS, NAME, why));
    }
    let probe = providers::list_models(&shared.http, &endpoint);
    let models = tokio::select! {
        () = call.cancel.cancelled() => return Err(cancelled()),
        models = probe => models.map_err(|e| probe_failed(preset.label, &e))?,
    };
    let row = ProviderRow {
        name: name.clone(),
        catalog: preset.id.to_owned(),
        base_url: endpoint.base_url.clone(),
        models,
    };
    if !shared.store.insert_provider(row.clone()).await? {
        let why = format!("A provider called {name} was just connected. {NAME_TAKEN_FIX}");
        return Err(RpcError::with_field(ErrorCode::PROVIDER_EXISTS, NAME, why));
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
    if !disconnect(&call.shared, &request.name).await? {
        return Err(RpcError::new(
            ErrorCode::PROVIDER_NOT_FOUND,
            format!("No provider called {} is connected.", request.name),
        ));
    }
    result(methods::PROVIDER_REMOVE, &serde_json::json!({}))
}

/// Disconnects the provider `name` and deletes its key, answering whether it was connected.
///
/// # Errors
///
/// Fails when the store or keychain refuses.
pub(crate) async fn disconnect(shared: &Shared, name: &str) -> Result<bool, RpcError> {
    if !shared.store.remove_provider(name).await? {
        return Ok(false);
    }
    store_key(shared, name, None).await?;
    Ok(true)
}

/// Asks the provider `name` for its models again and records them. A provider that isn't
/// connected, or doesn't answer, keeps what it had.
///
/// # Errors
///
/// Fails when the provider can't be reached, or the store refuses.
pub(crate) async fn reread(shared: &Shared, name: &str) -> Result<(), RpcError> {
    let rows = shared.store.providers().await?;
    let Some(row) = rows.iter().find(|row| row.name == name) else {
        return Ok(());
    };
    let models = ask_models(shared, row).await.map_err(internal)?;
    Ok(shared.store.replace_models(name, models).await?)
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
    let refused = &shared.store.models_without_tools().await?;
    let models = shared
        .store
        .providers()
        .await?
        .into_iter()
        .flat_map(|row| {
            let provider = row.name;
            row.models.into_iter().map(move |id| ModelInfo {
                no_tools: refused.contains(&(provider.clone(), id.clone())),
                id,
                provider: provider.clone(),
            })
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
    let at_address = |why: String| RpcError::invalid_field(BASE_URL, why);
    if base_url.is_empty() {
        let why = format!("{} has no fixed address. Give the address of yours.", preset.label);
        return Err(at_address(why));
    }
    let parsed = reqwest::Url::parse(&base_url)
        .map_err(|e| at_address(format!("{base_url} is not a valid address: {e}")))?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(at_address(format!("{base_url} must start with https:// or http://.")));
    }
    let key = request.api_key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    if key.is_some() && parsed.scheme() == "http" && !is_this_machine(&parsed) {
        return Err(at_address(format!(
            "{base_url} would carry your API key unencrypted across the network. Use https://, \
             or leave the key out for a server that doesn't need one."
        )));
    }
    if preset.needs_key && key.is_none() {
        let why = format!("{} needs an API key.", preset.label);
        return Err(RpcError::with_field(ErrorCode::KEY_REQUIRED, API_KEY, why));
    }
    Ok(Endpoint { wire: preset.wire, base_url, key: key.map(|k| Secret::new(k.to_owned())) })
}

/// Why the probe failed, pointing at the param it's about when the daemon can tell: the key
/// for a platform that refused it, the address for one nothing answered at. Any other failure
/// points at nothing.
fn probe_failed(label: &str, error: &ProviderError) -> RpcError {
    let failure = failed(label, error);
    let field = match error {
        ProviderError::Unreachable(_) => BASE_URL,
        ProviderError::Refused { status, body } if key_refused(*status, body) => API_KEY,
        ProviderError::Refused { .. }
        | ProviderError::Unexpected(_)
        | ProviderError::NoTools(_) => return failure,
    };
    RpcError::with_field(failure.code, field, failure.message)
}

/// Whether a platform that answered `status` with `body` refused the key itself.
fn key_refused(status: u16, body: &str) -> bool {
    KEY_REFUSED.iter().any(|refused| refused.as_u16() == status)
        || body.contains(KEY_INVALID_REASON)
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
