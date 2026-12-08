//! Google's Gemini API.

#[cfg(test)]
mod tests;

use reqwest::{Client, RequestBuilder, Url};
use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::conversation::arguments_object;
use super::{
    CallTurn, Endpoint, Progress, ProviderError, ReportFields, Request, Step, ToolCall,
    ToolOutcome, Turn, error_message, join, key_of, set_field, sse,
};

/// How many models one listing returns, the API's maximum.
const MODEL_PAGE: &str = "1000";
/// Models that can hold a conversation list this method.
const CHAT_METHOD: &str = "generateContent";
/// The prefix Gemini puts on every model name.
const MODEL_PREFIX: &str = "models/";
/// Every chunk may carry the running token counts; the last carries the finish reason.
const REPORT: ReportFields = ReportFields {
    finish_reason: "/candidates/0/finishReason",
    input_tokens: "/usageMetadata/promptTokenCount",
    output_tokens: "/usageMetadata/candidatesTokenCount",
};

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
/// `model` and takes system messages as `systemInstruction`. Tools go in `tools` only when the
/// request offers some.
///
/// # Errors
///
/// Fails when the model id can't form a valid URL with the provider's address.
pub fn complete_request(
    http: &Client,
    endpoint: &Endpoint,
    request: &Request<'_>,
) -> Result<RequestBuilder, ProviderError> {
    let mut url = Url::parse(&join(&endpoint.base_url, "v1beta/models"))
        .map_err(|e| ProviderError::Unexpected(e.to_string()))?;
    url.path_segments_mut()
        .map_err(|()| ProviderError::Unexpected("the provider address has no path".to_owned()))?
        .push(&format!("{}:streamGenerateContent", request.model));
    url.query_pairs_mut().append_pair("alt", "sse");
    let system: Vec<Value> = request
        .turns
        .iter()
        .filter_map(|turn| match turn {
            Turn::Message(message) if message.role == Role::System => {
                Some(json!({ "text": message.content }))
            }
            Turn::Message(_) | Turn::Calls(_) | Turn::Results(_) => None,
        })
        .collect();
    let mut body = json!({ "contents": contents_of(request.turns) });
    if !system.is_empty() {
        set_field(&mut body, "systemInstruction", json!({ "parts": system }));
    }
    if !request.tools.is_empty() {
        let declarations = request.tools.iter().map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "parametersJsonSchema": tool.input_schema,
            })
        });
        let declarations: Value = declarations.collect();
        set_field(&mut body, "tools", json!([{ "functionDeclarations": declarations }]));
    }
    Ok(authorized(http.post(url).json(&body), endpoint))
}

/// The conversation as Gemini's `contents`, system messages left out. A turn of calls sends
/// the parts Gemini streamed for it when it has them, since each thought signature must go
/// back on the part it came on, and otherwise a text part and a `functionCall` part per call.
/// Each result is a `functionResponse` part, carrying its call's id only when Gemini issued
/// that id, so Gemini is never sent an id it didn't give.
fn contents_of(turns: &[Turn]) -> Vec<Value> {
    let mut contents = Vec::new();
    let mut issued: Vec<&str> = Vec::new();
    for turn in turns {
        match turn {
            Turn::Message(message) if message.role == Role::System => {}
            Turn::Message(message) => {
                let role = if message.role == Role::Assistant { "model" } else { "user" };
                contents.push(json!({ "role": role, "parts": [{ "text": message.content }] }));
            }
            Turn::Calls(turn) => {
                let echo = turn.echo(Wire::Gemini);
                issued = echo
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|part| part.pointer("/functionCall/id").and_then(Value::as_str))
                    .collect();
                let parts = echo.map_or_else(|| parts_of(turn), <[Value]>::to_vec);
                contents.push(json!({ "role": "model", "parts": parts }));
            }
            Turn::Results(outcomes) => {
                let parts: Vec<Value> = outcomes
                    .iter()
                    .map(|outcome| {
                        response_part(outcome, issued.contains(&outcome.call_id.as_str()))
                    })
                    .collect();
                contents.push(json!({ "role": "user", "parts": parts }));
            }
        }
    }
    contents
}

/// A turn of calls as parts, rebuilt from its text and calls.
fn parts_of(turn: &CallTurn) -> Vec<Value> {
    let text = Some(&turn.text).filter(|text| !text.is_empty());
    let text = text.map(|text| json!({ "text": text }));
    let calls = turn.calls.iter().map(|call| {
        json!({ "functionCall": { "name": call.name, "args": arguments_object(&call.arguments) } })
    });
    text.into_iter().chain(calls).collect()
}

/// One result as a `functionResponse` part: its content under `output`, or under `error` when
/// the tool failed, as Gemini documents.
fn response_part(outcome: &ToolOutcome, with_id: bool) -> Value {
    let key = if outcome.is_error { "error" } else { "output" };
    let mut response = json!({ "name": outcome.name, "response": { key: outcome.content } });
    if with_id {
        set_field(&mut response, "id", Value::String(outcome.call_id.clone()));
    }
    json!({ "functionResponse": response })
}

/// One streamed chunk: the text of every part of the first candidate but a thought, and each
/// `functionCall` part as a whole call. Every part is kept as it came, to send back, thoughts
/// included. Any finish reason or token counts the chunk carries go into the report.
///
/// # Errors
///
/// Fails when the chunk is not JSON, is an error object, or calls a function with no name.
pub fn parse_event(event: &sse::Event, progress: &mut Progress) -> Result<Vec<Step>, String> {
    let body: Value = serde_json::from_str(&event.data).map_err(|e| e.to_string())?;
    if let Some(message) = error_message(&body) {
        return Err(message);
    }
    progress.report.note(&body, &REPORT);
    let parts = body.pointer("/candidates/0/content/parts").and_then(Value::as_array);
    let parts = parts.map(Vec::as_slice).unwrap_or_default();
    // A part marked `thought` is the model's thinking, which Gemini documents as no part of
    // the answer.
    let said = parts.iter().filter(|part| part.get("thought") != Some(&Value::Bool(true)));
    let text: String = said.filter_map(|part| part.get("text").and_then(Value::as_str)).collect();
    let mut steps = Vec::new();
    for part in parts {
        if let Some(call) = part.get("functionCall") {
            steps.push(Step::Call(call_of(call, progress)?));
        }
        progress.echo.push(part.clone());
    }
    let finished =
        body.pointer("/candidates/0/finishReason").is_some_and(|reason| !reason.is_null());
    if finished {
        steps.push(Step::Finished(text));
    } else if !text.is_empty() {
        steps.insert(0, Step::Text(text));
    }
    Ok(steps)
}

/// A `functionCall` as a call. One without an id, as Gemini sent before Gemini 3, takes
/// `call_<n>`, its position in the reply.
fn call_of(call: &Value, progress: &mut Progress) -> Result<ToolCall, String> {
    let name = call
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("a function call has no name: {call}"))?;
    let given = call.get("id").and_then(Value::as_str).map(str::to_owned);
    let id = given.unwrap_or_else(|| format!("call_{}", progress.calls));
    progress.calls = progress.calls.saturating_add(1);
    let arguments = call.get("args").cloned().unwrap_or_else(|| json!({}));
    Ok(ToolCall { id, name: name.to_owned(), arguments })
}
