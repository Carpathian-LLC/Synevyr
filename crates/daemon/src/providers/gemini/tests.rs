use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::{complete_request, models_request, parse_event, parse_models};
use crate::providers::conversation::Echo;
use crate::providers::tests::{call, data, message, outcome, weather_tool};
use crate::providers::{CallTurn, Endpoint, Progress, Report, Request, Step, ToolSpec, Turn, sse};
use crate::secrets::Secret;

fn endpoint() -> Endpoint {
    Endpoint {
        wire: Wire::Gemini,
        base_url: "https://gemini.example.test".into(),
        key: Some(Secret::new("k".into())),
    }
}

/// What `event` contributes to the reply, as the only event of its reply.
fn parse(event: &sse::Event) -> Result<Vec<Step>, String> {
    parse_event(event, &mut Progress::default())
}

/// Every step a reply of these chunks makes, in order, and what it keeps to send back.
fn stream(chunks: &[Value]) -> (Vec<Step>, Vec<Value>) {
    let mut progress = Progress::default();
    let steps = chunks
        .iter()
        .flat_map(|chunk| parse_event(&data(&chunk.to_string()), &mut progress).unwrap())
        .collect();
    (steps, progress.echo)
}

/// A chunk of these parts, finished with `finish` when it's given.
fn chunk(parts: &Value, finish: Option<&str>) -> Value {
    let mut candidate = json!({"content": {"role": "model", "parts": parts}});
    if let Some(reason) = finish {
        candidate["finishReason"] = json!(reason);
    }
    json!({"candidates": [candidate]})
}

/// The body `complete_request` sends for these turns and tools.
fn body_of(turns: &[Turn], tools: &[ToolSpec]) -> Value {
    let request = Request { model: "g", turns, tools };
    let built =
        complete_request(&reqwest::Client::new(), &endpoint(), &request).unwrap().build().unwrap();
    serde_json::from_slice(built.body().unwrap().as_bytes().unwrap()).unwrap()
}

#[test]
fn models_request_sends_the_key_in_a_header_never_the_url() {
    let request = models_request(&reqwest::Client::new(), &endpoint()).build().unwrap();
    assert_eq!(request.url().as_str(), "https://gemini.example.test/v1beta/models?pageSize=1000");
    assert_eq!(request.headers()["x-goog-api-key"], "k");
}

#[test]
fn parse_models_keeps_chat_models_and_strips_the_prefix() {
    let body = json!({"models": [
        {"name": "models/gemini-flash", "supportedGenerationMethods": ["generateContent", "countTokens"]},
        {"name": "models/embedding-001", "supportedGenerationMethods": ["embedContent"]},
    ]});
    assert_eq!(parse_models(&body), Some(vec!["gemini-flash".to_owned()]));
}

#[test]
fn parse_models_wrong_shape_is_none() {
    assert_eq!(parse_models(&json!({"data": []})), None);
}

#[test]
fn complete_request_maps_roles_and_system_instruction() {
    let turns = [
        message(Role::System, "be brief"),
        message(Role::User, "hi"),
        message(Role::Assistant, "hello"),
    ];
    let request = Request { model: "gemini-flash", turns: &turns, tools: &[] };
    let built =
        complete_request(&reqwest::Client::new(), &endpoint(), &request).unwrap().build().unwrap();
    assert_eq!(
        built.url().as_str(),
        "https://gemini.example.test/v1beta/models/gemini-flash:streamGenerateContent?alt=sse"
    );
    let body = body_of(&turns, &[]);
    assert_eq!(body["systemInstruction"], json!({"parts": [{"text": "be brief"}]}));
    assert_eq!(
        body["contents"],
        json!([
            {"role": "user", "parts": [{"text": "hi"}]},
            {"role": "model", "parts": [{"text": "hello"}]},
        ])
    );
}

#[test]
fn complete_request_without_tools_sends_the_same_bytes_as_before_tools() {
    let turns = [
        message(Role::System, "be brief"),
        message(Role::User, "hi"),
        message(Role::Assistant, "hey"),
    ];
    let request = Request { model: "g", turns: &turns, tools: &[] };
    let built =
        complete_request(&reqwest::Client::new(), &endpoint(), &request).unwrap().build().unwrap();
    let body = std::str::from_utf8(built.body().unwrap().as_bytes().unwrap()).unwrap();
    assert_eq!(
        body,
        r#"{"contents":[{"parts":[{"text":"hi"}],"role":"user"},{"parts":[{"text":"hey"}],"role":"model"}],"systemInstruction":{"parts":[{"text":"be brief"}]}}"#
    );
}

#[test]
fn complete_request_model_id_with_a_slash_cannot_escape_the_path() {
    let request = Request { model: "../x", turns: &[], tools: &[] };
    let built =
        complete_request(&reqwest::Client::new(), &endpoint(), &request).unwrap().build().unwrap();
    assert!(built.url().path().starts_with("/v1beta/models/"), "{}", built.url());
    assert!(!built.url().path().contains("/../"), "{}", built.url());
}

#[test]
fn complete_request_with_tools_declares_each_function_with_its_json_schema() {
    let body = body_of(&[message(Role::User, "weather?")], &[weather_tool()]);
    let expected = json!([{"functionDeclarations": [{
        "name": "get_weather",
        "description": "The weather in a city.",
        "parametersJsonSchema": {"type": "object", "properties": {"city": {"type": "string"}}},
    }]}]);
    assert_eq!(body["tools"], expected);
}

#[test]
fn complete_request_tool_turns_send_function_calls_and_responses_without_foreign_ids() {
    let calls = vec![
        call("call_a", "get_weather", json!({"city": "Kyiv"})),
        call("call_b", "get_weather", json!({"city": "Lviv"})),
    ];
    let turns = [
        message(Role::User, "weather?"),
        Turn::Calls(CallTurn::new("Checking.".into(), calls)),
        Turn::Results(vec![
            outcome("call_a", "sunny", false),
            outcome("call_b", "timed out", true),
        ]),
    ];
    let expected = json!([
        {"role": "user", "parts": [{"text": "weather?"}]},
        {"role": "model", "parts": [
            {"text": "Checking."},
            {"functionCall": {"name": "get_weather", "args": {"city": "Kyiv"}}},
            {"functionCall": {"name": "get_weather", "args": {"city": "Lviv"}}},
        ]},
        {"role": "user", "parts": [
            {"functionResponse": {"name": "get_weather", "response": {"output": "sunny"}}},
            {"functionResponse": {"name": "get_weather", "response": {"error": "timed out"}}},
        ]},
    ]);
    assert_eq!(body_of(&turns, &[])["contents"], expected);
}

#[test]
fn complete_request_call_turn_streamed_here_sends_its_parts_back_and_answers_its_ids() {
    let parts = vec![
        json!({"functionCall": {"id": "fc1", "name": "get_weather", "args": {}}, "thoughtSignature": "sig"}),
    ];
    let echo = Echo { wire: Wire::Gemini, content: parts.clone() };
    let calls = vec![call("fc1", "get_weather", json!({}))];
    let turns = [
        message(Role::User, "weather?"),
        Turn::Calls(CallTurn::with_echo(String::new(), calls, Some(echo))),
        Turn::Results(vec![outcome("fc1", "sunny", false)]),
    ];
    let contents = body_of(&turns, &[])["contents"].clone();
    assert_eq!(contents[1]["parts"], Value::Array(parts));
    let response = json!({"functionResponse": {
        "id": "fc1", "name": "get_weather", "response": {"output": "sunny"}}});
    assert_eq!(contents[2]["parts"], json!([response]));
}

#[test]
fn complete_request_call_whose_arguments_arent_an_object_sends_empty_args() {
    let calls = vec![call("call_a", "get_weather", json!("{\"city\": \"Ky"))];
    let turns = [message(Role::User, "hi"), Turn::Calls(CallTurn::new(String::new(), calls))];
    let part = &body_of(&turns, &[])["contents"][1]["parts"][0];
    assert_eq!(part["functionCall"]["args"], json!({}), "{part}");
}

#[test]
fn parse_event_joins_the_text_of_every_part() {
    let event = data(r#"{"candidates":[{"content":{"parts":[{"text":"Hel"},{"text":"lo"}]}}]}"#);
    assert_eq!(parse(&event), Ok(vec![Step::Text("Hello".into())]));
}

#[test]
fn parse_event_thought_part_is_kept_to_send_back_and_never_text() {
    let thought = json!({"text": "Weighing it.", "thought": true, "thoughtSignature": "sig"});
    let (steps, echo) =
        stream(&[chunk(&json!([thought]), None), chunk(&json!([{"text": "Sunny"}]), Some("STOP"))]);
    assert_eq!(steps, [Step::Finished("Sunny".into())]);
    assert_eq!(echo, [thought, json!({"text": "Sunny"})]);
}

#[test]
fn parse_event_chunk_without_text_contributes_nothing() {
    assert_eq!(parse(&data(r#"{"candidates":[{"content":{"parts":[]}}]}"#)), Ok(vec![]));
}

#[test]
fn parse_event_finish_reason_finishes_the_reply_with_any_last_text() {
    let last = r#"{"candidates":[{"content":{"parts":[{"text":"end"}]},"finishReason":"STOP"}]}"#;
    assert_eq!(parse(&data(last)), Ok(vec![Step::Finished("end".into())]));
    let bare = r#"{"candidates":[{"finishReason":"MAX_TOKENS"}]}"#;
    assert_eq!(parse(&data(bare)), Ok(vec![Step::Finished(String::new())]));
}

#[test]
fn parse_event_error_object_is_an_error() {
    let event = data(r#"{"error":{"code":429,"message":"quota"}}"#);
    assert_eq!(parse(&event), Err("quota".into()));
}

#[test]
fn parse_event_notes_the_running_token_counts_and_the_finish_reason() {
    let mut progress = Progress::default();
    let early = r#"{"candidates":[{"content":{"parts":[{"text":"a"}]}}],"usageMetadata":{"promptTokenCount":8,"candidatesTokenCount":1}}"#;
    let last = r#"{"candidates":[{"finishReason":"MAX_TOKENS"}],"usageMetadata":{"promptTokenCount":8,"candidatesTokenCount":20}}"#;
    parse_event(&data(early), &mut progress).unwrap();
    parse_event(&data(last), &mut progress).unwrap();
    let expected = Report {
        finish_reason: Some("MAX_TOKENS".into()),
        input_tokens: Some(8),
        output_tokens: Some(20),
    };
    assert_eq!(progress.report, expected);
}

#[test]
fn parse_event_text_then_two_calls_without_ids_are_numbered_in_order() {
    let (steps, _) = stream(&[
        chunk(&json!([{"text": "Let me check."}]), None),
        chunk(&json!([{"functionCall": {"name": "get_weather", "args": {"city": "Kyiv"}}}]), None),
        chunk(
            &json!([{"functionCall": {"name": "get_time", "args": {"zone": "EET"}}}]),
            Some("STOP"),
        ),
    ]);
    let expected = vec![
        Step::Text("Let me check.".into()),
        Step::Call(call("call_0", "get_weather", json!({"city": "Kyiv"}))),
        Step::Call(call("call_1", "get_time", json!({"zone": "EET"}))),
        Step::Finished(String::new()),
    ];
    assert_eq!(steps, expected);
}

#[test]
fn parse_event_call_with_an_id_keeps_it_and_every_part_is_kept_with_its_signature() {
    let parts = json!([
        {"functionCall": {"id": "fc1", "name": "get_weather", "args": {}}, "thoughtSignature": "sig"},
        {"functionCall": {"id": "fc2", "name": "now"}},
    ]);
    let (steps, echo) = stream(&[chunk(&parts, Some("STOP"))]);
    let expected = vec![
        Step::Call(call("fc1", "get_weather", json!({}))),
        Step::Call(call("fc2", "now", json!({}))),
        Step::Finished(String::new()),
    ];
    assert_eq!(steps, expected);
    assert_eq!(Value::Array(echo), parts);
}

#[test]
fn parse_event_call_without_a_name_is_an_error() {
    let nameless = chunk(&json!([{"functionCall": {"args": {}}}]), None).to_string();
    assert!(parse(&data(&nameless)).is_err());
}
