//! Anthropic's Messages API.

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role};

use super::{Endpoint, Step, error_message, join, key_of, sse};

/// The API version Synevyr is written against, sent on every request as Anthropic requires.
const API_VERSION: &str = "2023-06-01";
/// Anthropic requires a reply length. Anthropic's model list (November 2026) gives every
/// current model an output cap well above this, so no current model refuses it.
const MAX_TOKENS: u32 = 8_192;
/// How many models one listing returns, the API's maximum.
const MODEL_PAGE: &str = "1000";

fn authorized(request: RequestBuilder, endpoint: &Endpoint) -> RequestBuilder {
    request.header("x-api-key", key_of(endpoint)).header("anthropic-version", API_VERSION)
}

/// `GET /v1/models`.
pub fn models_request(http: &Client, endpoint: &Endpoint) -> RequestBuilder {
    let request = http.get(join(&endpoint.base_url, "v1/models")).query(&[("limit", MODEL_PAGE)]);
    authorized(request, endpoint)
}

/// `POST /v1/messages`, streaming. System messages become the `system` field, since the API
/// takes instructions there rather than in the conversation.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    model: &str,
    messages: &[ChatMessage],
) -> RequestBuilder {
    let system: Vec<&str> =
        messages.iter().filter(|m| m.role == Role::System).map(|m| m.content.as_str()).collect();
    let conversation: Vec<&ChatMessage> =
        messages.iter().filter(|m| m.role != Role::System).collect();
    let mut body = json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "messages": conversation,
        "stream": true,
    });
    if !system.is_empty()
        && let Some(fields) = body.as_object_mut()
    {
        fields.insert("system".to_owned(), Value::String(system.join("\n\n")));
    }
    authorized(http.post(join(&endpoint.base_url, "v1/messages")).json(&body), endpoint)
}

/// One streamed event: text from `content_block_delta`, the end at `message_stop`.
///
/// # Errors
///
/// Fails when the event is not JSON or is an `error` event.
pub fn parse_event(event: &sse::Event) -> Result<Step, String> {
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    let kind = event.name.as_deref().or_else(|| body.get("type").and_then(Value::as_str));
    Ok(match kind {
        Some("content_block_delta") => body
            .pointer("/delta/text")
            .and_then(Value::as_str)
            .map_or(Step::Skip, |text| Step::Text(text.to_owned())),
        Some("message_stop") => Step::Done,
        _ => Step::Skip,
    })
}
