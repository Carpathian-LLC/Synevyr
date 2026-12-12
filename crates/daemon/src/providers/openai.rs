//! The OpenAI wire format, spoken by OpenAI and every compatible server: Azure OpenAI,
//! Mistral, Groq, DeepSeek, xAI, OpenRouter, Together, Fireworks, Cohere, Carpathian, Ollama,
//! LM Studio, llama.cpp and vLLM.
//!
//! Anthropic lists models in the same `{"data": [{"id": ...}]}` shape, so it reuses
//! [`parse_models`].

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::carried::reasoning_of;
use super::conversation::{arguments_from, arguments_text, system_texts};
use super::{
    Endpoint, Progress, ReportFields, Request, Step, ToolCall, Turn, error_message, join,
    set_field, sse,
};

/// Azure takes its key in this header rather than as a bearer token.
const AZURE_KEY_HEADER: &str = "api-key";
/// The stream's last event.
const DONE: &str = "[DONE]";
/// The finish reason comes with the last text. Token counts come in a last `usage` chunk, with
/// no choices, that OpenAI sends only when the request sets `stream_options.include_usage`.
const REPORT: ReportFields = ReportFields {
    finish_reason: "/choices/0/finish_reason",
    input_tokens: "/usage/prompt_tokens",
    output_tokens: "/usage/completion_tokens",
};
/// Mistral's API takes no field its reference doesn't list, `stream_options` among them, and
/// answers `422` to one, so requests to this domain and its subdomains leave it out.
const NO_STREAM_OPTIONS_DOMAIN: &str = "mistral.ai";
/// What Ollama answers, with `400`, when tools are offered to a model that takes none, as in
/// `registry.ollama.ai/library/gemma:2b does not support tools`.
const NO_TOOLS: &str = "does not support tools";
/// The delta field DeepSeek, xAI and llama.cpp stream reasoning in, which DeepSeek needs back
/// on the assistant message of a turn that called tools.
const REASONING: &str = "reasoning_content";
/// The delta fields servers stream reasoning text in, which goes back whole: DeepSeek's, xAI's
/// and llama.cpp's, then the one vLLM, Groq and OpenRouter use.
const REASONING_TEXT: [&str; 2] = [REASONING, "reasoning"];
/// The delta field OpenRouter streams its reasoning in, a piece at a time, which it needs back
/// in order and unchanged on the assistant message of a turn that called tools.
const REASONING_DETAILS: &str = "reasoning_details";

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

/// `POST /chat/completions`, streaming, asking for the token counts where the server takes
/// that. Tools go in `tools` only when the request offers some.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    request: &Request<'_>,
) -> RequestBuilder {
    let system = system_texts(request.turns);
    let joined = (!system.is_empty())
        .then(|| json!({ "role": Role::System, "content": system.join("\n\n") }));
    let said = request.turns.iter().flat_map(|turn| messages_of(turn, endpoint.wire));
    let messages: Vec<Value> = joined.into_iter().chain(said).collect();
    let mut body = json!({ "model": request.model, "messages": messages, "stream": true });
    if takes_stream_options(&endpoint.base_url) {
        set_field(&mut body, "stream_options", json!({ "include_usage": true }));
    }
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|tool| {
            let function = json!({
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.input_schema,
            });
            json!({ "type": "function", "function": function })
        });
        set_field(&mut body, "tools", tools.collect());
    }
    authorized(http.post(join(&endpoint.base_url, "chat/completions")).json(&body), endpoint)
}

/// The messages one turn sends to `wire`, none for a system message, which goes first joined
/// with the others. A turn of calls is an assistant message with
/// `tool_calls` and any reasoning `wire`'s server streamed with it, and each result is a `tool`
/// message of its own. The format has no flag for a failed tool, so a failure's text goes back
/// as its content.
fn messages_of(turn: &Turn, wire: Wire) -> Vec<Value> {
    match turn {
        Turn::Message(message) if message.role == Role::System => Vec::new(),
        Turn::Message(message) => {
            let mut sent = json!({ "role": message.role, "content": message.content });
            if let Some(reasoning) = reasoning_of(message) {
                set_field(&mut sent, REASONING, Value::String(reasoning));
            }
            vec![sent]
        }
        Turn::Calls(turn) => {
            let content = Some(turn.text.as_str()).filter(|text| !text.is_empty());
            let calls: Vec<Value> = turn
                .calls
                .iter()
                .map(|call| {
                    let function =
                        json!({ "name": call.name, "arguments": arguments_text(&call.arguments) });
                    json!({ "id": call.id, "type": "function", "function": function })
                })
                .collect();
            let mut sent = json!({ "role": "assistant", "content": content, "tool_calls": calls });
            let streamed = turn.echo(wire).into_iter().flatten().filter_map(Value::as_object);
            for (field, value) in streamed.flatten() {
                set_field(&mut sent, field, value.clone());
            }
            vec![sent]
        }
        Turn::Results(outcomes) => outcomes
            .iter()
            .map(|outcome| {
                json!({ "role": "tool", "tool_call_id": outcome.call_id, "content": outcome.content })
            })
            .collect(),
    }
}

/// The reasoning an OpenAI-format reply streamed as `reasoning_content`, from the content
/// [`parse_event`] kept for it, when there was any.
pub(super) fn reasoning(echo: &[Value]) -> Option<&str> {
    echo.first()?.get(REASONING)?.as_str().filter(|reasoning| !reasoning.is_empty())
}

/// Keeps the reasoning a delta streamed, to send back with the reply: each text field's pieces
/// joined into one, and each `reasoning_details` item in the order it came. Nothing here
/// reaches the answer's text.
fn keep_reasoning(delta: &Value, progress: &mut Progress) {
    for field in REASONING_TEXT {
        let text = delta.get(field).and_then(Value::as_str).unwrap_or_default();
        if !text.is_empty()
            && let Some(Value::String(so_far)) = reasoning_field(progress, field, json!(""))
        {
            so_far.push_str(text);
        }
    }
    let details = delta.get(REASONING_DETAILS).and_then(Value::as_array);
    if let Some(details) = details.filter(|details| !details.is_empty())
        && let Some(Value::Array(so_far)) = reasoning_field(progress, REASONING_DETAILS, json!([]))
    {
        so_far.extend(details.iter().cloned());
    }
}

/// The reasoning kept so far in `field`, starting from `empty`, in the one object a reply's
/// reasoning is kept in, made on first use so a reply without reasoning keeps nothing.
fn reasoning_field<'a>(
    progress: &'a mut Progress,
    field: &str,
    empty: Value,
) -> Option<&'a mut Value> {
    if progress.echo.is_empty() {
        progress.echo.push(json!({}));
    }
    let fields = progress.echo.first_mut()?.as_object_mut()?;
    Some(fields.entry(field).or_insert(empty))
}

/// Whether the server at `base_url` takes `stream_options`. OpenAI, Azure, DeepSeek, xAI,
/// Fireworks and Ollama document it, OpenRouter documents ignoring it, and Mistral documents
/// refusing any field it doesn't list.
fn takes_stream_options(base_url: &str) -> bool {
    let parsed = Url::parse(base_url).ok();
    let host = parsed.as_ref().and_then(Url::host_str).unwrap_or_default().to_ascii_lowercase();
    let subdomain = format!(".{NO_STREAM_OPTIONS_DOMAIN}");
    !(host == NO_STREAM_OPTIONS_DOMAIN || host.ends_with(&subdomain))
}

/// Whether a refusal says the model takes no tools, as Ollama's `400` does.
pub fn refuses_tools(status: u16, body: &str) -> bool {
    status == StatusCode::BAD_REQUEST.as_u16() && body.contains(NO_TOOLS)
}

/// One streamed chunk: text from `choices[0].delta.content`, pieces of calls from its
/// `tool_calls`, or `[DONE]`. The calls go out whole, in index order, when the finish reason
/// arrives. Any finish reason or token counts the chunk carries go into the report, the
/// counts from a last chunk with no choices. Reasoning is kept to send back, never as text.
///
/// # Errors
///
/// Fails when the chunk is not JSON, is an error object, or has a call piece with no index.
pub fn parse_event(event: &sse::Event, progress: &mut Progress) -> Result<Vec<Step>, String> {
    if event.data.trim() == DONE {
        let mut steps = whole_calls(progress);
        steps.push(Step::Done);
        return Ok(steps);
    }
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    progress.report.note(&body, &REPORT);
    let delta = body.pointer("/choices/0/delta");
    if let Some(delta) = delta {
        keep_reasoning(delta, progress);
    }
    let pieces = delta.and_then(|delta| delta.get("tool_calls")).and_then(Value::as_array);
    for piece in pieces.into_iter().flatten() {
        gather(piece, progress)?;
    }
    let text = delta.and_then(|delta| delta.get("content")).and_then(Value::as_str);
    let text = text.unwrap_or_default().to_owned();
    let finished = body.pointer("/choices/0/finish_reason").is_some_and(|reason| !reason.is_null());
    Ok(match (finished, text.is_empty()) {
        (true, _) => {
            let mut steps = whole_calls(progress);
            steps.push(Step::Finished(text));
            steps
        }
        (false, true) => vec![],
        (false, false) => vec![Step::Text(text)],
    })
}

/// Adds one streamed piece of a call to the call at its index. The first piece names the call
/// and the tool; every piece may carry more of the argument text.
fn gather(piece: &Value, progress: &mut Progress) -> Result<(), String> {
    let index = piece
        .get("index")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("a tool call piece has no index: {piece}"))?;
    let field = |pointer: &str| piece.pointer(pointer).and_then(Value::as_str).unwrap_or_default();
    let open = progress.open.entry(index).or_default();
    if open.id.is_empty() {
        field("/id").clone_into(&mut open.id);
    }
    if open.name.is_empty() {
        field("/function/name").clone_into(&mut open.name);
    }
    open.arguments.push_str(field("/function/arguments"));
    Ok(())
}

/// Every call gathered so far, whole and in index order, leaving none open.
fn whole_calls(progress: &mut Progress) -> Vec<Step> {
    std::mem::take(&mut progress.open)
        .into_values()
        .map(|open| {
            let arguments = arguments_from(&open.arguments);
            Step::Call(ToolCall { id: open.id, name: open.name, arguments })
        })
        .collect()
}
