//! Reaching AI providers. Each wire format has a module that builds its requests and reads
//! its replies; sending, error handling and streaming are shared here, once.

mod anthropic;
mod gemini;
mod openai;
pub mod sse;

#[cfg(test)]
mod tests;

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response};
use serde_json::Value;
use synevyr_protocol::methods::{ChatMessage, Wire};

use crate::secrets::Secret;

/// How long to wait for a provider to accept a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a stream may go quiet. Large hosted models can take most of a minute before their
/// first token.
const READ_TIMEOUT: Duration = Duration::from_secs(180);
/// How much of a provider's error body to keep, so a huge HTML error page stays readable.
const ERROR_BODY_LIMIT: usize = 300;

/// A provider as one request needs it.
#[derive(Debug, Clone)]
pub struct Endpoint {
    /// The format its API speaks.
    pub wire: Wire,
    /// Where it's reached, with no trailing slash.
    pub base_url: String,
    /// Its key, when it needs one.
    pub key: Option<Secret>,
}

/// A provider call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    /// The connection failed or dropped.
    #[error("could not reach the provider: {0}")]
    Unreachable(String),
    /// The provider answered with an error status.
    #[error("the provider answered {status}: {body}")]
    Refused {
        /// The HTTP status.
        status: u16,
        /// The start of its error body.
        body: String,
    },
    /// The provider answered in a shape this wire format doesn't expect.
    #[error("the provider's reply was not what its API documents: {0}")]
    Unexpected(String),
}

/// What one streamed event contributes to the reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// More text.
    Text(String),
    /// The last text, with the provider's finish reason. Events may follow, such as usage.
    Finished(String),
    /// The reply is complete and the stream is over.
    Done,
    /// An event that carries no text, such as a keep-alive.
    Skip,
}

/// The HTTP client every provider call shares, so connections are reused. It never follows a
/// redirect, since a followed redirect carries the key headers to wherever it points, plain
/// `http://` included.
///
/// # Errors
///
/// Fails only when the TLS backend can't initialize.
pub fn http_client() -> Result<Client, ProviderError> {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ProviderError::Unreachable(e.to_string()))
}

/// Asks `endpoint` which models it serves, sorted and without duplicates.
///
/// # Errors
///
/// Fails when the provider can't be reached, refuses, or answers in an unexpected shape.
pub async fn list_models(http: &Client, endpoint: &Endpoint) -> Result<Vec<String>, ProviderError> {
    let request = match endpoint.wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::models_request(http, endpoint),
        Wire::Anthropic => anthropic::models_request(http, endpoint),
        Wire::Gemini => gemini::models_request(http, endpoint),
    };
    let body: Value = send(request).await?.json().await.map_err(unexpected)?;
    let parsed = match endpoint.wire {
        Wire::OpenAi | Wire::AzureOpenAi | Wire::Anthropic => openai::parse_models(&body),
        Wire::Gemini => gemini::parse_models(&body),
    };
    let mut models =
        parsed.ok_or_else(|| ProviderError::Unexpected(truncate(&body.to_string())))?;
    models.sort();
    models.dedup();
    Ok(models)
}

/// Streams `model`'s reply to `messages`, passing each piece to `on_text` as it arrives, and
/// returns the whole reply. Dropping the future closes the connection, which is how a
/// cancelled request stops the provider's work too.
///
/// # Errors
///
/// Fails when the provider can't be reached, refuses, or streams something unreadable.
pub async fn complete(
    http: &Client,
    endpoint: &Endpoint,
    model: &str,
    messages: &[ChatMessage],
    on_text: &mut (dyn FnMut(&str) + Send),
) -> Result<String, ProviderError> {
    let request = match endpoint.wire {
        Wire::OpenAi | Wire::AzureOpenAi => {
            openai::complete_request(http, endpoint, model, messages)
        }
        Wire::Anthropic => anthropic::complete_request(http, endpoint, model, messages),
        Wire::Gemini => gemini::complete_request(http, endpoint, model, messages)?,
    };
    let mut stream = send(request).await?.bytes_stream();
    let mut parser = sse::Parser::default();
    let mut reply = String::new();
    let mut finished = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ProviderError::Unreachable(e.to_string()))?;
        for event in parser.feed(&chunk)? {
            let text = match read_event(endpoint.wire, &event)? {
                Step::Text(text) => text,
                Step::Finished(text) => {
                    finished = true;
                    text
                }
                Step::Done => return Ok(reply),
                Step::Skip => continue,
            };
            if !text.is_empty() {
                on_text(&text);
                reply.push_str(&text);
            }
        }
    }
    // A stream that closes before the provider says it's finished is a dropped connection,
    // and passing it on as complete would present half an answer as the whole one.
    if finished { Ok(reply) } else { Err(ProviderError::Unreachable(CUT_OFF.to_owned())) }
}

/// Why a reply that stopped early failed.
const CUT_OFF: &str = "the reply was cut off before the provider finished it";

fn read_event(wire: Wire, event: &sse::Event) -> Result<Step, ProviderError> {
    let step = match wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::parse_event(event),
        Wire::Anthropic => anthropic::parse_event(event),
        Wire::Gemini => gemini::parse_event(event),
    };
    step.map_err(ProviderError::Unexpected)
}

async fn send(request: RequestBuilder) -> Result<Response, ProviderError> {
    let response = request
        .send()
        .await
        .map_err(|e| ProviderError::Unreachable(e.without_url().to_string()))?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    Err(ProviderError::Refused { status: status.as_u16(), body: truncate(body.trim()) })
}

/// `base` and `path` joined with exactly one slash.
fn join(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn truncate(text: &str) -> String {
    text.chars().take(ERROR_BODY_LIMIT).collect()
}

fn unexpected(error: reqwest::Error) -> ProviderError {
    ProviderError::Unexpected(error.without_url().to_string())
}

/// The key's value, or an empty string for providers that take none.
fn key_of(endpoint: &Endpoint) -> &str {
    endpoint.key.as_ref().map_or("", Secret::expose)
}

/// The text of a JSON error object a provider streams instead of a delta, if `body` is one.
fn error_message(body: &Value) -> Option<String> {
    let error = body.get("error")?;
    let message = error.get("message").and_then(Value::as_str).map(str::to_owned);
    Some(message.unwrap_or_else(|| error.to_string()))
}
