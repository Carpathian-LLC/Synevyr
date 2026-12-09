//! Where an answer goes: the provider and model, with the endpoint that reaches them.

use synevyr_protocol::RpcError;

use crate::context::{Shared, internal};
use crate::providers::Endpoint;
use crate::state::StoredRound;
use crate::{catalog, router};

/// The provider and model an answer goes to.
pub(super) struct Route {
    pub(super) provider: String,
    pub(super) model: String,
    /// The platform's name, which a provider's errors start with.
    pub(super) label: &'static str,
    pub(super) endpoint: Endpoint,
}

/// The provider and model `model` names, or the only model when `None`, with its endpoint.
/// The provider and model of `began`, a round a resumed step recorded, when there is one.
pub(super) async fn route(
    shared: &Shared,
    model: Option<&str>,
    began: Option<&StoredRound>,
) -> Result<Route, RpcError> {
    let providers = shared.store.providers().await?;
    let route = match began {
        Some(round) => router::pinned(&round.provider, &round.model, &providers)?,
        None => router::resolve(model, &providers)?,
    };
    let preset = catalog::find(&route.provider.catalog)
        .ok_or_else(|| internal(format!("{} has an unknown catalog entry", route.provider.name)))?;
    let endpoint = shared.endpoint(&route.provider).await?;
    Ok(Route { provider: route.provider.name, model: route.model, label: preset.label, endpoint })
}
