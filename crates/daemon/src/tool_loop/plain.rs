//! A plain request: a model asked once, with no tools, for work no person reads as it streams.
//! The check of a goal report and the review behind a playbook suggestion both ask this way,
//! routed and recorded in the model log like every other model call.

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::ChatMessage;
use tokio_util::sync::CancellationToken;

use super::Halt;
use super::route::{Route, route};
use crate::context::{Shared, cancelled, failed};
use crate::model_log::Caller;
use crate::providers::{self, Turn};

/// Asks `model`, or the only model when `None`, once with `messages` and no tools, and returns
/// what it wrote. `caller` is who asked, for the model log.
///
/// # Errors
///
/// Fails when routing or the provider fails, and with `CANCELLED` when `cancel` fires first.
pub async fn ask_plain(
    shared: &Shared,
    model: Option<&str>,
    caller: Caller,
    messages: &[ChatMessage],
    cancel: &CancellationToken,
) -> Result<String, RpcError> {
    let route = route(shared, model, None).await?;
    match asked(shared, &route, caller, messages, cancel).await {
        Ok(text) => Ok(text),
        Err(Halt::Failed(error)) => Err(error),
        Err(Halt::Store(error)) => Err(error.into()),
        Err(Halt::Interrupted | Halt::WhileWaiting) => Err(cancelled()),
    }
}

/// Asks the model at `route` once with `messages` and no tools, and returns what it wrote.
pub(super) async fn asked(
    shared: &Shared,
    route: &Route,
    caller: Caller,
    messages: &[ChatMessage],
    cancel: &CancellationToken,
) -> Result<String, Halt> {
    let (provider, model) = (route.provider.as_str(), route.model.as_str());
    let turns: Vec<Turn> = messages
        .iter()
        .filter_map(|said| providers::turn_of(said.clone(), provider, model))
        .collect();
    let request = providers::Request { model, turns: &turns, tools: &[] };
    let mut recording = shared.model_log.begin(provider, model, caller, messages);
    let outcome = {
        let mut forward = |piece: &str| recording.push(piece);
        let asked = providers::complete(&shared.http, &route.endpoint, &request, &mut forward);
        tokio::select! {
            () = cancel.cancelled() => return Err(Halt::Interrupted),
            outcome = asked => outcome,
        }
    };
    let outcome = outcome.map_err(|error| failed(route.label, &error.without_key(&route.endpoint)));
    recording.finish(&outcome);
    Ok(outcome?.text)
}
