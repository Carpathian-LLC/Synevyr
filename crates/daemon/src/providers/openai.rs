//! The OpenAI wire format, spoken by OpenAI and every compatible server: Azure OpenAI,
//! Mistral, Groq, DeepSeek, xAI, OpenRouter, Together, Fireworks, Cohere, Carpathian, Ollama,
//! LM Studio, llama.cpp and vLLM.
//!
//! Anthropic lists models in the same `{"data": [{"id": ...}]}` shape, so it reuses
//! [`parse_models`].

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Wire};

use super::{Endpoint, Step, error_message, join, sse};

/// Azure takes its key in this header rather than as a bearer token.
const AZURE_KEY_HEADER: &str = "api-key";
/// The stream's last event.
const DONE: &str = "[DONE]";

fn authorized(request: RequestBuilder, endpoint: &Endpoint) -> RequestBuilder {
    let Some(key) = &endpoint.key else {
        return request;
    };
    if endpoint.wire == Wire::AzureOpenAi {
        request.header(AZURE_KEY_HEADER, key.expose())
    } else {
        request.bearer_auth(key.expose())
    }
}

/// `GET /models`.
pub fn models_request(http: &Client, endpoint: &Endpoint) -> RequestBuilder {
    authorized(http.get(join(&endpoint.base_url, "models")), endpoint)
}

/// The model ids in a `{"data": [{"id": ...}]}` list.
pub fn parse_models(body: &Value) -> Option<Vec<String>> {
    body.get("data")?
        .as_array()?
        .iter()
        .map(|model| model.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

/// `POST /chat/completions`, streaming.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    model: &str,
    messages: &[ChatMessage],
) -> RequestBuilder {
    let body = json!({ "model": model, "messages": messages, "stream": true });
    authorized(http.post(join(&endpoint.base_url, "chat/completions")).json(&body), endpoint)
}

/// One streamed chunk: `choices[0].delta.content`, or `[DONE]`.
///
/// # Errors
///
/// Fails when the chunk is not JSON or is an error object.
pub fn parse_event(event: &sse::Event) -> Result<Step, String> {
    if event.data.trim() == DONE {
        return Ok(Step::Done);
    }
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    let text = body.pointer("/choices/0/delta/content").and_then(Value::as_str).unwrap_or("");
    let finished = body.pointer("/choices/0/finish_reason").is_some_and(|reason| !reason.is_null());
    Ok(match (finished, text.is_empty()) {
        (true, _) => Step::Finished(text.to_owned()),
        (false, true) => Step::Skip,
        (false, false) => Step::Text(text.to_owned()),
    })
}
