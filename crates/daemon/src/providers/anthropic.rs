//! Anthropic's Messages API.

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::conversation::{arguments_from, arguments_object};
use super::{
    CallTurn, Endpoint, Open, Progress, ReportFields, Request, Step, ToolCall, ToolOutcome, Turn,
    error_message, join, key_of, set_field, sse,
};

/// The API version Synevyr is written against, sent on every request as Anthropic requires.
const API_VERSION: &str = "2023-06-01";
/// The reply length asked of a model this file doesn't know. Every Claude model writes at
/// least this much.
const DEFAULT_MAX_TOKENS: u32 = 8_192;
/// The longest reply Claude Haiku 4.5 writes, from Anthropic's model list (December 2026).
const HAIKU_4_5_MAX_TOKENS: u32 = 64_000;
/// The longest reply the newer models write, from Anthropic's model list (December 2026):
/// Opus and Sonnet from 4.6 on, Haiku from 5 on, and every Fable and Mythos model.
const NEWER_MAX_TOKENS: u32 = 128_000;
/// The first Opus and Sonnet version that writes [`NEWER_MAX_TOKENS`] and takes adaptive
/// thinking.
const NEWER_FROM: (u32, u32) = (4, 6);
/// The first Haiku version that does.
const NEWER_HAIKU_FROM: (u32, u32) = (5, 0);
/// Claude Haiku 4.5, the one older model with a longer reply than [`DEFAULT_MAX_TOKENS`].
const HAIKU_4_5: (u32, u32) = (4, 5);
/// A version number past this is a release date in a model id, not a minor version.
const LAST_MINOR: u32 = 99;
/// How many models one listing returns, the API's maximum.
const MODEL_PAGE: &str = "1000";
/// `message_start` counts the prompt; `message_delta` gives the stop reason and the reply's
/// count.
const REPORT: ReportFields = ReportFields {
    finish_reason: "/delta/stop_reason",
    input_tokens: "/message/usage/input_tokens",
    output_tokens: "/usage/output_tokens",
};
/// The content block a tool call streams in.
const TOOL_USE: &str = "tool_use";

fn authorized(request: RequestBuilder, endpoint: &Endpoint) -> RequestBuilder {
    request.header("x-api-key", key_of(endpoint)).header("anthropic-version", API_VERSION)
}

/// `GET /v1/models`.
pub fn models_request(http: &Client, endpoint: &Endpoint) -> RequestBuilder {
    let request = http.get(join(&endpoint.base_url, "v1/models")).query(&[("limit", MODEL_PAGE)]);
    authorized(request, endpoint)
}

/// How long a reply a Claude model may write, and whether it takes adaptive thinking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reach {
    max_tokens: u32,
    adaptive: bool,
}

/// What `model` may write, read from its id. Ids from other platforms work too, since only
/// the family and version after `claude-` count, such as `opus-4-6` in
/// `anthropic.claude-opus-4-6-v1:0`. A model the id doesn't place gets
/// [`DEFAULT_MAX_TOKENS`] and no thinking setting, as every model got before.
fn reach_of(model: &str) -> Reach {
    let name = model.rsplit_once("claude-").map_or("", |(_, name)| name);
    let mut parts = name.split(['-', '.', '@', ':', '[']);
    let family = parts.next().unwrap_or_default();
    let mut number = || parts.next().and_then(|part| part.parse::<u32>().ok());
    let major = number();
    let minor = number().filter(|minor| *minor <= LAST_MINOR).unwrap_or(0);
    let version = major.map(|major| (major, minor));
    let newer = match family {
        "fable" | "mythos" => true,
        "opus" | "sonnet" => version >= Some(NEWER_FROM),
        "haiku" => version >= Some(NEWER_HAIKU_FROM),
        _ => false,
    };
    if newer {
        return Reach { max_tokens: NEWER_MAX_TOKENS, adaptive: true };
    }
    let max_tokens = if family == "haiku" && version == Some(HAIKU_4_5) {
        HAIKU_4_5_MAX_TOKENS
    } else {
        DEFAULT_MAX_TOKENS
    };
    Reach { max_tokens, adaptive: false }
}

/// `POST /v1/messages`, streaming. System messages become the `system` field, since the API
/// takes instructions there rather than in the conversation. Tools go in `tools` only when the
/// request offers some. The reply may run as long as the model writes, and a model that takes
/// adaptive thinking is asked for it.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    request: &Request<'_>,
) -> RequestBuilder {
    let system: Vec<&str> = request
        .turns
        .iter()
        .filter_map(|turn| match turn {
            Turn::Message(message) if message.role == Role::System => {
                Some(message.content.as_str())
            }
            Turn::Message(_) | Turn::Calls(_) | Turn::Results(_) => None,
        })
        .collect();
    let messages: Vec<Value> = request.turns.iter().filter_map(message_of).collect();
    let reach = reach_of(request.model);
    let mut body = json!({
        "model": request.model,
        "max_tokens": reach.max_tokens,
        "messages": messages,
        "stream": true,
    });
    if reach.adaptive {
        set_field(&mut body, "thinking", json!({ "type": "adaptive" }));
    }
    if !system.is_empty() {
        set_field(&mut body, "system", Value::String(system.join("\n\n")));
    }
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "input_schema": tool.input_schema,
            })
        });
        set_field(&mut body, "tools", tools.collect());
    }
    authorized(http.post(join(&endpoint.base_url, "v1/messages")).json(&body), endpoint)
}

/// The message one turn sends, or `None` for a system message. A turn of calls sends the
/// blocks Anthropic streamed for it when it has them, since thinking blocks must go back
/// unchanged, and otherwise a text block and a `tool_use` block per call. Results go back as
/// `tool_result` blocks in one user message.
fn message_of(turn: &Turn) -> Option<Value> {
    match turn {
        Turn::Message(message) if message.role == Role::System => None,
        Turn::Message(message) => Some(json!({ "role": message.role, "content": message.content })),
        Turn::Calls(turn) => {
            let blocks =
                turn.echo(Wire::Anthropic).map_or_else(|| blocks_of(turn), <[Value]>::to_vec);
            Some(json!({ "role": "assistant", "content": blocks }))
        }
        Turn::Results(outcomes) => {
            let blocks: Vec<Value> = outcomes.iter().map(result_block).collect();
            Some(json!({ "role": "user", "content": blocks }))
        }
    }
}

/// A turn of calls as content blocks, rebuilt from its text and calls.
fn blocks_of(turn: &CallTurn) -> Vec<Value> {
    let text = Some(&turn.text).filter(|text| !text.is_empty());
    let text = text.map(|text| json!({ "type": "text", "text": text }));
    let calls = turn.calls.iter().map(|call| {
        let input = arguments_object(&call.arguments);
        json!({ "type": TOOL_USE, "id": call.id, "name": call.name, "input": input })
    });
    text.into_iter().chain(calls).collect()
}

fn result_block(outcome: &ToolOutcome) -> Value {
    let mut block = json!({
        "type": "tool_result",
        "tool_use_id": outcome.call_id,
        "content": outcome.content,
    });
    if outcome.is_error {
        set_field(&mut block, "is_error", Value::Bool(true));
    }
    block
}

/// One streamed event: text from `content_block_delta`, a whole call at the
/// `content_block_stop` of a `tool_use` block, the end at `message_stop`. Every block is kept
/// as it streamed, to send back. Any stop reason or token counts the event carries go into the
/// report.
///
/// # Errors
///
/// Fails when the event is not JSON, is an `error` event, or streams a call's input for a
/// block that never started.
pub fn parse_event(event: &sse::Event, progress: &mut Progress) -> Result<Vec<Step>, String> {
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    progress.report.note(&body, &REPORT);
    let kind = event.name.as_deref().or_else(|| body.get("type").and_then(Value::as_str));
    match kind {
        Some("content_block_start") => {
            start_block(&body, progress);
            Ok(vec![])
        }
        Some("content_block_delta") => add_delta(&body, progress),
        Some("content_block_stop") => Ok(stop_block(&body, progress)),
        Some("message_stop") => Ok(vec![Step::Done]),
        _ => Ok(vec![]),
    }
}

fn index_of(body: &Value) -> Option<u64> {
    body.get("index").and_then(Value::as_u64)
}

fn start_block(body: &Value, progress: &mut Progress) {
    let (Some(index), Some(block)) = (index_of(body), body.get("content_block")) else {
        return;
    };
    let text = |name: &str| block.get(name).and_then(Value::as_str).unwrap_or_default().to_owned();
    let open =
        Open { id: text("id"), name: text("name"), arguments: String::new(), block: block.clone() };
    progress.open.insert(index, open);
}

/// Adds one delta to its block. Text streams on as it comes; thinking and its signature are
/// only kept, and a call's input is gathered until its block stops.
fn add_delta(body: &Value, progress: &mut Progress) -> Result<Vec<Step>, String> {
    let open = index_of(body).and_then(|index| progress.open.get_mut(&index));
    let delta = body.get("delta").unwrap_or(&Value::Null);
    let piece = |field: &str| delta.get(field).and_then(Value::as_str).unwrap_or_default();
    let (field, text) = match delta.get("type").and_then(Value::as_str) {
        Some("input_json_delta") => {
            let open =
                open.ok_or_else(|| format!("input for a block that never started: {body}"))?;
            open.arguments.push_str(piece("partial_json"));
            return Ok(vec![]);
        }
        Some("text_delta") => ("text", piece("text")),
        Some("thinking_delta") => ("thinking", piece("thinking")),
        Some("signature_delta") => ("signature", piece("signature")),
        _ => return Ok(vec![]),
    };
    if let Some(open) = open {
        extend_text(&mut open.block, field, text);
    }
    let streams = field == "text" && !text.is_empty();
    Ok(if streams { vec![Step::Text(text.to_owned())] } else { vec![] })
}

/// Appends `piece` to the text `block` holds at `field`.
fn extend_text(block: &mut Value, field: &str, piece: &str) {
    let so_far = block.get(field).and_then(Value::as_str).unwrap_or_default();
    let joined = format!("{so_far}{piece}");
    set_field(block, field, Value::String(joined));
}

/// Closes a block and keeps it to send back. A `tool_use` block becomes a whole call, its
/// input put together from every piece; the block kept holds that input as an object, the
/// only kind Anthropic takes back.
fn stop_block(body: &Value, progress: &mut Progress) -> Vec<Step> {
    let Some(mut open) = index_of(body).and_then(|index| progress.open.remove(&index)) else {
        return vec![];
    };
    if open.block.get("type").and_then(Value::as_str) != Some(TOOL_USE) {
        progress.echo.push(open.block);
        return vec![];
    }
    let arguments = arguments_from(&open.arguments);
    set_field(&mut open.block, "input", arguments_object(&arguments));
    progress.echo.push(open.block);
    vec![Step::Call(ToolCall { id: open.id, name: open.name, arguments })]
}
