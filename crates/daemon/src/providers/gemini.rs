//! Google's Gemini API.

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder, Url};
use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role};

use super::{Endpoint, ProviderError, Step, error_message, join, key_of, sse};

/// How many models one listing returns, the API's maximum.
const MODEL_PAGE: &str = "1000";
/// Models that can hold a conversation list this method.
const CHAT_METHOD: &str = "generateContent";
/// The prefix Gemini puts on every model name.
const MODEL_PREFIX: &str = "models/";

fn authorized(request: RequestBuilder, endpoint: &Endpoint) -> RequestBuilder {
    request.header("x-goog-api-key", key_of(endpoint))
}

/// `GET /v1beta/models`.
pub fn models_request(http: &Client, endpoint: &Endpoint) -> RequestBuilder {
    let request =
        http.get(join(&endpoint.base_url, "v1beta/models")).query(&[("pageSize", MODEL_PAGE)]);
    authorized(request, endpoint)
}

/// The ids of the models that can chat, without the `models/` prefix.
pub fn parse_models(body: &Value) -> Option<Vec<String>> {
    let models = body.get("models")?.as_array()?;
    Some(
        models
            .iter()
            .filter(|model| {
                model
                    .get("supportedGenerationMethods")
                    .and_then(Value::as_array)
                    .is_some_and(|methods| methods.iter().any(|m| m == CHAT_METHOD))
            })
            .filter_map(|model| model.get("name").and_then(Value::as_str))
            .map(|name| name.strip_prefix(MODEL_PREFIX).unwrap_or(name).to_owned())
            .collect(),
    )
}

/// `POST /v1beta/models/{model}:streamGenerateContent?alt=sse`. Gemini calls the assistant
/// `model` and takes system messages as `systemInstruction`.
///
/// # Errors
///
/// Fails when the model id can't form a valid URL with the provider's address.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    model: &str,
    messages: &[ChatMessage],
) -> Result<RequestBuilder, ProviderError> {
    let mut url = Url::parse(&join(&endpoint.base_url, "v1beta/models"))
        .map_err(|e| ProviderError::Unexpected(e.to_string()))?;
    url.path_segments_mut()
        .map_err(|()| ProviderError::Unexpected("the provider address has no path".to_owned()))?
        .push(&format!("{model}:streamGenerateContent"));
    url.query_pairs_mut().append_pair("alt", "sse");
    let contents: Vec<Value> = messages
        .iter()
        .filter(|m| m.role != Role::System)
        .map(|m| {
            let role = if m.role == Role::Assistant { "model" } else { "user" };
            json!({ "role": role, "parts": [{ "text": m.content }] })
        })
        .collect();
    let system: Vec<Value> = messages
        .iter()
        .filter(|m| m.role == Role::System)
        .map(|m| json!({ "text": m.content }))
        .collect();
    let mut body = json!({ "contents": contents });
    if !system.is_empty()
        && let Some(fields) = body.as_object_mut()
    {
        fields.insert("systemInstruction".to_owned(), json!({ "parts": system }));
    }
    Ok(authorized(http.post(url).json(&body), endpoint))
}

/// One streamed chunk: the text of every part of the first candidate.
///
/// # Errors
///
/// Fails when the chunk is not JSON or is an error object.
pub fn parse_event(event: &sse::Event) -> Result<Step, String> {
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    let text: String = body
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    let finished =
        body.pointer("/candidates/0/finishReason").is_some_and(|reason| !reason.is_null());
    Ok(match (finished, text.is_empty()) {
        (true, _) => Step::Finished(text),
        (false, true) => Step::Skip,
        (false, false) => Step::Text(text),
    })
}
