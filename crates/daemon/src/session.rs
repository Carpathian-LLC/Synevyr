//! `session.complete`: route a conversation, stream the reply, honor cancellation. Workflow
//! steps ask models through [`answer`] too, so every model call routes the same way.

use serde_json::Value;
use synevyr_protocol::methods::{self, ChatMessage, CompleteParams, CompleteResult, DeltaParams};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, Shared, cancelled, failed, internal, result, send_notification};
use crate::{catalog, providers, router};

/// Routes `request` to a model and streams the reply as `session.delta` notifications, then
/// answers with the whole reply. Cancelling the request drops the provider connection, so the
/// provider stops generating too.
///
/// # Errors
///
/// Fails when the conversation is empty, routing fails, the provider fails, or the request
/// is cancelled.
pub async fn complete(call: &Call, request: CompleteParams) -> Result<Value, RpcError> {
    if request.messages.is_empty() {
        return Err(RpcError::new(ErrorCode::INVALID_PARAMS, "The conversation has no messages."));
    }
    let (id, out) = (call.id.clone(), call.out.clone());
    let mut on_text = move |text: &str| {
        let delta = DeltaParams { request: id.clone(), text: text.to_owned() };
        send_notification(&out, methods::SESSION_DELTA, &delta);
    };
    let reply = answer(&call.shared, request.model.as_deref(), &request.messages, &mut on_text);
    let answer = tokio::select! {
        () = call.cancel.cancelled() => return Err(cancelled()),
        answer = reply => answer?,
    };
    result(methods::SESSION_COMPLETE, &answer)
}

/// Routes `messages` to `model`, or the only model when `None`, passing each piece of the
/// reply to `on_text` as it arrives. Dropping the future drops the provider connection.
///
/// # Errors
///
/// Fails when routing fails or the provider fails.
pub async fn answer(
    shared: &Shared,
    model: Option<&str>,
    messages: &[ChatMessage],
    on_text: &mut (dyn FnMut(&str) + Send),
) -> Result<CompleteResult, RpcError> {
    let providers = shared.store.providers().await?;
    let route = router::resolve(model, &providers)?;
    let preset = catalog::find(&route.provider.catalog)
        .ok_or_else(|| internal(format!("{} has an unknown catalog entry", route.provider.name)))?;
    let endpoint = shared.endpoint(&route.provider).await?;
    let text = providers::complete(&shared.http, &endpoint, &route.model, messages, on_text)
        .await
        .map_err(|e| failed(preset.label, &e))?;
    Ok(CompleteResult { provider: route.provider.name, model: route.model, text })
}
