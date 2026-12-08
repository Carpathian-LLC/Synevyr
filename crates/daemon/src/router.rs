//! Choosing which provider and model answer a request.
//!
//! A request names a model as `id` or `provider/id`, or names none when only one model is
//! available. The rules are deterministic: the same request and the same providers always
//! route the same way.

#[cfg(test)]
mod tests;

use serde_json::json;
use synevyr_protocol::{ErrorCode, RpcError};

use crate::state::ProviderRow;

/// Where a request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The provider that answers.
    pub provider: ProviderRow,
    /// The model id at that provider.
    pub model: String,
}

/// Picks the route for a request naming `requested`, among `providers`, sorted by name.
///
/// # Errors
///
/// Fails when no provider is connected, the model is offered by none of them, or the request
/// named no model or a bare id while several could answer.
pub fn resolve(requested: Option<&str>, providers: &[ProviderRow]) -> Result<Route, RpcError> {
    if providers.is_empty() {
        return Err(RpcError::new(
            ErrorCode::NO_PROVIDER,
            "No AI provider is connected. Connect one, then try again.",
        ));
    }
    match requested {
        Some(model) => named(model, providers),
        None => only_model(providers),
    }
}

/// The route to `model` at `provider` and nowhere else, for a step picked back up on the model
/// that began it. Like a model named with its provider, it routes even when the provider's
/// last listing missed the model.
///
/// # Errors
///
/// Fails with `PROVIDER_NOT_FOUND` when `provider` is no longer connected.
pub fn pinned(provider: &str, model: &str, providers: &[ProviderRow]) -> Result<Route, RpcError> {
    let Some(row) = providers.iter().find(|p| p.name == provider) else {
        return Err(RpcError::new(
            ErrorCode::PROVIDER_NOT_FOUND,
            format!(
                "The step began on {model} at {provider}, and {provider} is no longer \
                 connected, so it can't go on. Run the workflow again to start it on a \
                 connected model."
            ),
        ));
    };
    Ok(Route { provider: row.clone(), model: model.to_owned() })
}

fn named(model: &str, providers: &[ProviderRow]) -> Result<Route, RpcError> {
    // An explicit provider prefix is the caller's choice, so it routes even when the provider's
    // last listing missed the model.
    if let Some((prefix, rest)) = model.split_once('/')
        && let Some(provider) = providers.iter().find(|p| p.name == prefix)
    {
        return Ok(Route { provider: provider.clone(), model: rest.to_owned() });
    }
    let offering: Vec<&ProviderRow> =
        providers.iter().filter(|p| p.models.iter().any(|m| m == model)).collect();
    match offering.as_slice() {
        [provider] => Ok(Route { provider: (*provider).clone(), model: model.to_owned() }),
        [] => Err(RpcError::new(
            ErrorCode::MODEL_NOT_FOUND,
            format!("No connected provider offers {model}. Choose one of the models they offer."),
        )
        .with_data(json!({ "available": qualified(providers) }))),
        // Two platforms offering one id never pick for the caller, so a prompt never reaches
        // a platform the caller didn't choose.
        several => {
            let choices: Vec<String> =
                several.iter().map(|p| format!("{}/{model}", p.name)).collect();
            Err(RpcError::new(
                ErrorCode::MODEL_REQUIRED,
                format!("More than one provider offers {model}. Name one: {}.", choices.join(", ")),
            )
            .with_data(json!({ "available": choices })))
        }
    }
}

fn only_model(providers: &[ProviderRow]) -> Result<Route, RpcError> {
    let all = qualified(providers);
    let mut routes = providers
        .iter()
        .flat_map(|p| p.models.iter().map(|m| Route { provider: p.clone(), model: m.clone() }));
    match (routes.next(), routes.next()) {
        (Some(route), None) => Ok(route),
        (None, _) => Err(RpcError::new(
            ErrorCode::MODEL_NOT_FOUND,
            "The connected providers report no models. Refresh their model lists, then try again.",
        )),
        (Some(_), Some(_)) => Err(RpcError::new(
            ErrorCode::MODEL_REQUIRED,
            "Several models can answer, so choose the one to use.",
        )
        .with_data(json!({ "available": all }))),
    }
}

/// Every model as `provider/id`.
fn qualified(providers: &[ProviderRow]) -> Vec<String> {
    providers.iter().flat_map(|p| p.models.iter().map(|m| format!("{}/{m}", p.name))).collect()
}
