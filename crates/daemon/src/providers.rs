//! Reaching AI providers. Each wire format has a module that builds its requests and reads
//! its replies; sending, error handling and streaming are shared here, once.

mod anthropic;
mod carried;
mod conversation;
mod error;
mod gemini;
mod openai;
pub mod sse;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response};
use serde::Serialize;
use serde_json::Value;
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

pub use self::carried::{carried, turn_of};
pub use self::conversation::{CallTurn, Echo, Request, ToolCall, ToolOutcome, ToolSpec, Turn};
pub use self::error::ProviderError;
use crate::error::http_cause;
use crate::secrets::Secret;

/// How long to wait for a provider to accept a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a stream may go quiet. Large hosted models can take most of a minute before their
/// first token.
const READ_TIMEOUT: Duration = Duration::from_secs(180);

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

/// What one streamed event contributes to the reply. An event can contribute several, or
/// none, as a keep-alive does.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// More text.
    Text(String),
    /// A tool call, whole: its arguments put together from every piece the provider streamed.
    Call(ToolCall),
    /// The last text, with the provider's finish reason. Events may follow, such as usage.
    Finished(String),
    /// The reply is complete and the stream is over.
    Done,
}

/// A whole reply: its text, the tools it called, and what the provider reported about it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Completion {
    /// Every streamed piece, in order.
    pub text: String,
    /// The tools the model called, in the order it called them. Empty when it only answered.
    pub calls: Vec<ToolCall>,
    /// Why it ended and the tokens it took, as far as the provider said.
    pub report: Report,
    /// The content as the provider sent it, for the wire formats that need it back.
    echo: Option<Echo>,
}

impl Completion {
    /// The turn this reply adds to the conversation: a message when it only answered, or a
    /// turn of calls for their results to follow. A reply with neither text nor calls, such as
    /// one that only thought, adds none, since Anthropic refuses an assistant message with
    /// nothing in it.
    #[must_use]
    pub fn into_turn(self) -> Option<Turn> {
        if !self.calls.is_empty() {
            return Some(Turn::Calls(CallTurn::with_echo(self.text, self.calls, self.echo)));
        }
        if self.text.is_empty() {
            return None;
        }
        let said = ChatMessage { role: Role::Assistant, content: self.text, echo: None };
        Some(Turn::Message(said))
    }

    /// The reply's content as the provider sent it, when its wire format needs it back.
    #[must_use]
    pub fn echo(&self) -> Option<&Echo> {
        self.echo.as_ref()
    }
}

/// What one reply has streamed so far, kept from event to event.
#[derive(Debug, Default)]
struct Progress {
    /// What the provider reported.
    report: Report,
    /// Calls, and for Anthropic any content block, whose pieces are still arriving, by the
    /// index the provider gave them.
    open: BTreeMap<u64, Open>,
    /// The reply's content as the provider sent it, for [`Completion::into_turn`] to send back.
    echo: Vec<Value>,
    /// How many calls the reply has made, which numbers the calls Gemini sends without an id.
    calls: usize,
}

/// A call, or an Anthropic content block, still arriving.
#[derive(Debug, Default)]
struct Open {
    /// The call's id so far.
    id: String,
    /// The tool's name so far.
    name: String,
    /// The argument text so far.
    arguments: String,
    /// Anthropic's content block as it started, with every text piece since added to it.
    block: Value,
}

/// What a provider reports about a reply besides its text. A field is `None` when the wire
/// format, or the server speaking it, leaves it out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Why the reply ended, in the provider's own words, such as `stop` or `end_turn`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// The tokens the provider counted in the prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    /// The tokens the provider counted in the reply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
}

/// Where a wire format's streamed events carry a [`Report`]'s fields, as JSON pointers.
struct ReportFields {
    finish_reason: &'static str,
    input_tokens: &'static str,
    output_tokens: &'static str,
}

impl Report {
    /// Takes what `body` holds at `fields`. A field the event leaves out, or sends as `null`,
    /// keeps what an earlier event said.
    fn note(&mut self, body: &Value, fields: &ReportFields) {
        if let Some(reason) = body.pointer(fields.finish_reason).and_then(Value::as_str) {
            self.finish_reason = Some(reason.to_owned());
        }
        if let Some(count) = body.pointer(fields.input_tokens).and_then(Value::as_u64) {
            self.input_tokens = Some(count);
        }
        if let Some(count) = body.pointer(fields.output_tokens).and_then(Value::as_u64) {
            self.output_tokens = Some(count);
        }
    }
}

/// The HTTP client every provider call shares, so connections are reused. It never follows a
/// redirect, since a followed redirect carries the key headers to wherever it points, plain
/// `http://` included.
///
/// # Errors
///
/// Fails only when the TLS backend can't initialize, as on Linux with no CA certificates.
pub fn http_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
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
    let body: Value = send(request, endpoint).await?.json().await.map_err(unexpected)?;
    let parsed = match endpoint.wire {
        Wire::OpenAi | Wire::AzureOpenAi | Wire::Anthropic => openai::parse_models(&body),
        Wire::Gemini => gemini::parse_models(&body),
    };
    let mut models = parsed.ok_or_else(|| {
        ProviderError::Unexpected(Secret::excerpt(&body.to_string(), endpoint.key.as_ref()))
    })?;
    models.sort();
    models.dedup();
    Ok(models)
}

/// Streams the model's reply to `request`, passing each piece of text to `on_text` as it
/// arrives, and returns the whole reply: its text, the tools it called and what the provider
/// reported about it. Dropping the future closes the connection, which is how a cancelled
/// request stops the provider's work too.
///
/// # Errors
///
/// Fails when the provider can't be reached, refuses, or streams something unreadable, and
/// with [`ProviderError::NoTools`] when the request offered tools to a model that takes none.
pub async fn complete(
    http: &Client,
    endpoint: &Endpoint,
    request: &Request<'_>,
    on_text: &mut (dyn FnMut(&str) + Send),
) -> Result<Completion, ProviderError> {
    let built = match endpoint.wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::complete_request(http, endpoint, request),
        Wire::Anthropic => anthropic::complete_request(http, endpoint, request),
        Wire::Gemini => gemini::complete_request(http, endpoint, request)?,
    };
    let offered = !request.tools.is_empty();
    let response =
        send(built, endpoint).await.map_err(|e| tools_refused(endpoint.wire, offered, e))?;
    let mut stream = response.bytes_stream();
    let mut parser = sse::Parser::default();
    let mut progress = Progress::default();
    let mut reply = Completion::default();
    let mut finished = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ProviderError::Unreachable(http_cause(e)))?;
        for event in parser.feed(&chunk)? {
            for step in read_event(endpoint.wire, &event, &mut progress)? {
                let text = match step {
                    Step::Text(text) => text,
                    Step::Call(call) => {
                        reply.calls.push(call);
                        continue;
                    }
                    Step::Finished(text) => {
                        finished = true;
                        text
                    }
                    Step::Done => return Ok(reply.ended(endpoint.wire, progress)),
                };
                if !text.is_empty() {
                    on_text(&text);
                    reply.text.push_str(&text);
                }
            }
        }
    }
    // A stream that closes before the provider says it's finished is a dropped connection,
    // and passing it on as complete would present half an answer as the whole one.
    if finished {
        Ok(reply.ended(endpoint.wire, progress))
    } else {
        Err(ProviderError::Unreachable(CUT_OFF.to_owned()))
    }
}

/// Why a reply that stopped early failed.
const CUT_OFF: &str = "the reply was cut off before the provider finished it";

impl Completion {
    /// This reply with what `progress` gathered beside its text and calls.
    fn ended(mut self, wire: Wire, progress: Progress) -> Self {
        self.report = progress.report;
        if !progress.echo.is_empty() {
            self.echo = Some(Echo { wire, content: progress.echo });
        }
        self
    }
}

fn read_event(
    wire: Wire,
    event: &sse::Event,
    progress: &mut Progress,
) -> Result<Vec<Step>, ProviderError> {
    let steps = match wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::parse_event(event, progress),
        Wire::Anthropic => anthropic::parse_event(event, progress),
        Wire::Gemini => gemini::parse_event(event, progress),
    };
    steps.map_err(ProviderError::Unexpected)
}

/// `error` as [`ProviderError::NoTools`] when it's a refusal of the tools a request offered,
/// read the way each wire format's servers document one.
fn tools_refused(wire: Wire, offered: bool, error: ProviderError) -> ProviderError {
    let ProviderError::Refused { status, body } = &error else {
        return error;
    };
    let refused = match wire {
        Wire::OpenAi | Wire::AzureOpenAi => openai::refuses_tools(*status, body),
        // Anthropic documents custom tools on every model, and Gemini documents no refusal
        // of them, so neither has one to read.
        Wire::Anthropic | Wire::Gemini => false,
    };
    if offered && refused { ProviderError::NoTools(body.clone()) } else { error }
}

/// Sends `request` to `endpoint`. A refusal keeps the start of the provider's error body, its
/// key blanked out.
async fn send(request: RequestBuilder, endpoint: &Endpoint) -> Result<Response, ProviderError> {
    let response = request.send().await.map_err(|e| ProviderError::Unreachable(http_cause(e)))?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    let body = Secret::excerpt(body.trim(), endpoint.key.as_ref());
    Err(ProviderError::Refused { status: status.as_u16(), body })
}

/// `base` and `path` joined with exactly one slash.
fn join(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn unexpected(error: reqwest::Error) -> ProviderError {
    ProviderError::Unexpected(http_cause(error))
}

/// The key's value, or an empty string for providers that take none.
fn key_of(endpoint: &Endpoint) -> &str {
    endpoint.key.as_ref().map_or("", Secret::expose)
}

/// Sets `key` to `value` in `body`, a JSON object. A request field that only some requests
/// carry is added this way, so a request without it keeps its bytes.
fn set_field(body: &mut Value, key: &str, value: Value) {
    if let Some(fields) = body.as_object_mut() {
        fields.insert(key.to_owned(), value);
    }
}

/// The text of a JSON error object a provider streams instead of a delta, if `body` is one.
fn error_message(body: &Value) -> Option<String> {
    let error = body.get("error")?;
    let message = error.get("message").and_then(Value::as_str).map(str::to_owned);
    Some(message.unwrap_or_else(|| error.to_string()))
}
