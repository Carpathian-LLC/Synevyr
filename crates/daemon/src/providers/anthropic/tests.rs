use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::{Reach, complete_request, models_request, parse_event, reach_of};
use crate::providers::conversation::Echo;
use crate::providers::tests::{call, data, message, outcome, weather_tool};
use crate::providers::{CallTurn, Endpoint, Progress, Report, Request, Step, ToolSpec, Turn, sse};
use crate::secrets::Secret;

fn endpoint() -> Endpoint {
    Endpoint {
        wire: Wire::Anthropic,
        base_url: "https://api.anthropic.test".into(),
        key: Some(Secret::new("k".into())),
    }
}

fn event(name: &str, data: &str) -> sse::Event {
    sse::Event { name: Some(name.into()), data: data.into() }
}

/// What `event` contributes to the reply, as the only event of its reply.
fn parse(event: &sse::Event) -> Result<Vec<Step>, String> {
    parse_event(event, &mut Progress::default())
}

/// Every step a reply of these events makes, in order, and what it keeps to send back.
fn stream(events: &[Value]) -> (Vec<Step>, Vec<Value>) {
    let mut progress = Progress::default();
    let steps = events
        .iter()
        .flat_map(|body| {
            let name = body["type"].as_str().unwrap();
            parse_event(&event(name, &body.to_string()), &mut progress).unwrap()
        })
        .collect();
    (steps, progress.echo)
}

/// The body `complete_request` sends for these turns and tools.
fn body_of(turns: &[Turn], tools: &[ToolSpec]) -> Value {
    let request = Request { model: "c", turns, tools };
    let built = complete_request(&reqwest::Client::new(), &endpoint(), &request).build().unwrap();
    serde_json::from_slice(built.body().unwrap().as_bytes().unwrap()).unwrap()
}

fn block_start(index: u64, block: &Value) -> Value {
    json!({"type": "content_block_start", "index": index, "content_block": block})
}

fn delta(index: u64, delta: &Value) -> Value {
    json!({"type": "content_block_delta", "index": index, "delta": delta})
}

fn json_piece(index: u64, piece: &str) -> Value {
    delta(index, &json!({"type": "input_json_delta", "partial_json": piece}))
}

fn block_stop(index: u64) -> Value {
    json!({"type": "content_block_stop", "index": index})
}

fn tool_use(id: &str, name: &str) -> Value {
    json!({"type": "tool_use", "id": id, "name": name, "input": {}})
}

#[test]
fn models_request_sends_the_key_and_api_version_headers() {
    let request = models_request(&reqwest::Client::new(), &endpoint()).build().unwrap();
    assert_eq!(request.url().as_str(), "https://api.anthropic.test/v1/models?limit=1000");
    assert_eq!(request.headers()["x-api-key"], "k");
    assert_eq!(request.headers()["anthropic-version"], "2023-06-01");
}

#[test]
fn complete_request_moves_system_messages_into_the_system_field() {
    let turns = [
        message(Role::System, "be brief"),
        message(Role::User, "hi"),
        message(Role::System, "no lists"),
    ];
    let request = Request { model: "claude", turns: &turns, tools: &[] };
    let built = complete_request(&reqwest::Client::new(), &endpoint(), &request).build().unwrap();
    assert_eq!(built.url().as_str(), "https://api.anthropic.test/v1/messages");
    let body = body_of(&turns, &[]);
    assert_eq!(body["system"], "be brief\n\nno lists");
    assert_eq!(body["messages"], json!([{"role": "user", "content": "hi"}]));
    assert_eq!(body["stream"], true);
    assert!(body["max_tokens"].as_u64().unwrap() > 0);
}

#[test]
fn complete_request_without_system_messages_sends_no_system_field() {
    let body = body_of(&[message(Role::User, "hi")], &[]);
    assert!(body.get("system").is_none(), "{body}");
}

#[test]
fn complete_request_without_tools_sends_the_same_bytes_as_before_tools() {
    let turns = [
        message(Role::System, "be brief"),
        message(Role::User, "hi"),
        message(Role::Assistant, "hey"),
    ];
    let request = Request { model: "c", turns: &turns, tools: &[] };
    let built = complete_request(&reqwest::Client::new(), &endpoint(), &request).build().unwrap();
    let body = std::str::from_utf8(built.body().unwrap().as_bytes().unwrap()).unwrap();
    assert_eq!(
        body,
        r#"{"max_tokens":8192,"messages":[{"content":"hi","role":"user"},{"content":"hey","role":"assistant"}],"model":"c","stream":true,"system":"be brief"}"#
    );
}

/// The body `complete_request` sends `model` for one user message.
fn body_for(model: &str) -> Value {
    let turns = [message(Role::User, "hi")];
    let request = Request { model, turns: &turns, tools: &[] };
    let built = complete_request(&reqwest::Client::new(), &endpoint(), &request).build().unwrap();
    serde_json::from_slice(built.body().unwrap().as_bytes().unwrap()).unwrap()
}

#[test]
fn reach_of_each_model_on_anthropics_list_is_its_longest_reply_and_thinking() {
    let newer = Reach { max_tokens: 128_000, adaptive: true };
    let listed = [
        ("claude-fable-5-2", newer),
        ("claude-mythos-5-1", newer),
        ("claude-fable-5", newer),
        ("claude-opus-5-5", newer),
        ("claude-opus-5", newer),
        ("claude-opus-4-8", newer),
        ("claude-opus-4-6", newer),
        ("claude-sonnet-5-5", newer),
        ("claude-sonnet-4-6", newer),
        ("claude-haiku-5-5", newer),
        ("claude-haiku-4-5-20251001", Reach { max_tokens: 64_000, adaptive: false }),
    ];
    for (model, reach) in listed {
        assert_eq!(reach_of(model), reach, "{model}");
    }
}

#[test]
fn reach_of_an_id_from_another_platform_reads_the_family_and_version_after_claude() {
    let newer = Reach { max_tokens: 128_000, adaptive: true };
    assert_eq!(reach_of("anthropic.claude-opus-4-6-v1:0"), newer);
    assert_eq!(reach_of("us.anthropic.claude-sonnet-5-5"), newer);
    assert_eq!(reach_of("claude-opus-4-7[1m]"), newer);
}

#[test]
fn reach_of_an_older_or_unknown_model_is_the_default_without_thinking() {
    let default = Reach { max_tokens: 8_192, adaptive: false };
    for model in ["claude-opus-4-5", "claude-opus-4-20250514", "claude-3-5-sonnet-20241022", "c"] {
        assert_eq!(reach_of(model), default, "{model}");
    }
}

#[test]
fn complete_request_to_a_newer_model_asks_for_its_longest_reply_and_adaptive_thinking() {
    let body = body_for("claude-opus-5-5");
    assert_eq!(body["max_tokens"], 128_000);
    assert_eq!(body["thinking"], json!({"type": "adaptive"}));
}

#[test]
fn complete_request_to_claude_haiku_4_5_asks_for_its_longest_reply_and_no_thinking() {
    let body = body_for("claude-haiku-4-5");
    assert_eq!(body["max_tokens"], 64_000);
    assert!(body.get("thinking").is_none(), "{body}");
}

#[test]
fn complete_request_with_tools_offers_each_with_its_input_schema() {
    let body = body_of(&[message(Role::User, "weather?")], &[weather_tool()]);
    let expected = json!([{
        "name": "get_weather",
        "description": "The weather in a city.",
        "input_schema": {"type": "object", "properties": {"city": {"type": "string"}}},
    }]);
    assert_eq!(body["tools"], expected);
}

#[test]
fn complete_request_tool_turns_send_tool_use_blocks_and_one_user_message_of_results() {
    let calls = vec![
        call("toolu_a", "get_weather", json!({"city": "Kyiv"})),
        call("toolu_b", "get_weather", json!({"city": "Lviv"})),
    ];
    let turns = [
        message(Role::User, "weather?"),
        Turn::Calls(CallTurn::new("Checking.".into(), calls)),
        Turn::Results(vec![
            outcome("toolu_a", "sunny", false),
            outcome("toolu_b", "timed out", true),
        ]),
    ];
    let expected = json!([
        {"role": "user", "content": "weather?"},
        {"role": "assistant", "content": [
            {"type": "text", "text": "Checking."},
            {"type": "tool_use", "id": "toolu_a", "name": "get_weather", "input": {"city": "Kyiv"}},
            {"type": "tool_use", "id": "toolu_b", "name": "get_weather", "input": {"city": "Lviv"}},
        ]},
        {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "toolu_a", "content": "sunny"},
            {"type": "tool_result", "tool_use_id": "toolu_b", "content": "timed out",
             "is_error": true},
        ]},
    ]);
    assert_eq!(body_of(&turns, &[])["messages"], expected);
}

#[test]
fn complete_request_call_turn_without_text_sends_no_empty_text_block() {
    let calls = vec![call("toolu_a", "get_weather", json!({}))];
    let turns = [message(Role::User, "hi"), Turn::Calls(CallTurn::new(String::new(), calls))];
    let content = &body_of(&turns, &[])["messages"][1]["content"];
    assert_eq!(content.as_array().map(Vec::len), Some(1), "{content}");
}

#[test]
fn complete_request_call_turn_streamed_here_sends_its_blocks_back_unchanged() {
    let blocks = vec![
        json!({"type": "thinking", "thinking": "Look it up.", "signature": "sig"}),
        json!({"type": "tool_use", "id": "toolu_a", "name": "get_weather", "input": {}}),
    ];
    let calls = vec![call("toolu_a", "get_weather", json!({}))];
    let echo = Echo { wire: Wire::Anthropic, content: blocks.clone() };
    let turns = [
        message(Role::User, "hi"),
        Turn::Calls(CallTurn::with_echo(String::new(), calls, Some(echo))),
    ];
    assert_eq!(body_of(&turns, &[])["messages"][1]["content"], Value::Array(blocks));
}

#[test]
fn complete_request_call_turn_streamed_by_another_wire_is_rebuilt_from_its_calls() {
    let calls = vec![call("call_a", "get_weather", json!({}))];
    let echo = Echo { wire: Wire::Gemini, content: vec![json!({"functionCall": {}})] };
    let turns = [
        message(Role::User, "hi"),
        Turn::Calls(CallTurn::with_echo(String::new(), calls, Some(echo))),
    ];
    let expected =
        json!([{"type": "tool_use", "id": "call_a", "name": "get_weather", "input": {}}]);
    assert_eq!(body_of(&turns, &[])["messages"][1]["content"], expected);
}

#[test]
fn complete_request_call_whose_arguments_arent_an_object_sends_an_empty_input() {
    let calls = vec![call("toolu_a", "get_weather", json!("{\"city\": \"Ky"))];
    let turns = [message(Role::User, "hi"), Turn::Calls(CallTurn::new(String::new(), calls))];
    let block = &body_of(&turns, &[])["messages"][1]["content"][0];
    assert_eq!(block["input"], json!({}), "{block}");
}

#[test]
fn parse_event_text_delta_is_text() {
    let data =
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#;
    assert_eq!(parse(&event("content_block_delta", data)), Ok(vec![Step::Text("Hi".into())]));
}

#[test]
fn parse_event_message_stop_ends_the_stream() {
    assert_eq!(parse(&event("message_stop", r#"{"type":"message_stop"}"#)), Ok(vec![Step::Done]));
}

#[test]
fn parse_event_type_field_is_used_when_the_event_is_unnamed() {
    assert_eq!(parse(&data(r#"{"type":"message_stop"}"#)), Ok(vec![Step::Done]));
}

#[test]
fn parse_event_bookkeeping_events_contribute_nothing() {
    for name in ["message_start", "content_block_start", "ping", "message_delta"] {
        assert_eq!(parse(&event(name, &format!(r#"{{"type":"{name}"}}"#))), Ok(vec![]));
    }
}

#[test]
fn parse_event_error_event_is_an_error() {
    let data = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
    assert_eq!(parse(&event("error", data)), Err("Overloaded".into()));
}

#[test]
fn parse_event_notes_prompt_tokens_at_the_start_and_the_stop_reason_at_the_end() {
    let mut progress = Progress::default();
    let start =
        r#"{"type":"message_start","message":{"usage":{"input_tokens":12,"output_tokens":1}}}"#;
    let delta = r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"},"usage":{"output_tokens":30}}"#;
    parse_event(&event("message_start", start), &mut progress).unwrap();
    parse_event(&event("message_delta", delta), &mut progress).unwrap();
    let expected = Report {
        finish_reason: Some("max_tokens".into()),
        input_tokens: Some(12),
        output_tokens: Some(30),
    };
    assert_eq!(progress.report, expected);
}

#[test]
fn parse_event_tool_input_split_across_deltas_arrives_whole_at_the_block_stop() {
    let (steps, _) = stream(&[
        block_start(0, &tool_use("toolu_a", "get_weather")),
        json_piece(0, ""),
        json_piece(0, "{\"city\": \"Ky"),
        json_piece(0, "iv\"}"),
        block_stop(0),
    ]);
    let expected = vec![Step::Call(call("toolu_a", "get_weather", json!({"city": "Kyiv"})))];
    assert_eq!(steps, expected);
}

#[test]
fn parse_event_tool_with_no_input_pieces_is_called_with_an_empty_object() {
    let (steps, _) = stream(&[block_start(0, &tool_use("toolu_a", "now")), block_stop(0)]);
    assert_eq!(steps, vec![Step::Call(call("toolu_a", "now", json!({})))]);
}

#[test]
fn parse_event_tool_input_cut_off_is_called_with_its_text_and_kept_with_an_empty_input() {
    let (steps, echo) = stream(&[
        block_start(0, &tool_use("toolu_a", "get_weather")),
        json_piece(0, "{\"city\": \"Ky"),
        block_stop(0),
    ]);
    let expected = vec![Step::Call(call("toolu_a", "get_weather", json!("{\"city\": \"Ky")))];
    assert_eq!(steps, expected);
    assert_eq!(echo, vec![tool_use("toolu_a", "get_weather")]);
}

#[test]
fn parse_event_text_then_two_calls_stream_in_order_and_are_kept_to_send_back() {
    let (steps, echo) = stream(&[
        block_start(0, &json!({"type": "text", "text": ""})),
        delta(0, &json!({"type": "text_delta", "text": "Let me check."})),
        block_stop(0),
        block_start(1, &tool_use("toolu_a", "get_weather")),
        json_piece(1, "{\"city\":\"Kyiv\"}"),
        block_stop(1),
        block_start(2, &tool_use("toolu_b", "get_time")),
        json_piece(2, "{\"zone\":\"EET\"}"),
        block_stop(2),
    ]);
    let expected = vec![
        Step::Text("Let me check.".into()),
        Step::Call(call("toolu_a", "get_weather", json!({"city": "Kyiv"}))),
        Step::Call(call("toolu_b", "get_time", json!({"zone": "EET"}))),
    ];
    assert_eq!(steps, expected);
    let kept = json!([
        {"type": "text", "text": "Let me check."},
        {"type": "tool_use", "id": "toolu_a", "name": "get_weather", "input": {"city": "Kyiv"}},
        {"type": "tool_use", "id": "toolu_b", "name": "get_time", "input": {"zone": "EET"}},
    ]);
    assert_eq!(Value::Array(echo), kept);
}

#[test]
fn parse_event_thinking_is_kept_with_its_signature_and_never_streamed_as_text() {
    let (steps, echo) = stream(&[
        block_start(0, &json!({"type": "thinking", "thinking": ""})),
        delta(0, &json!({"type": "thinking_delta", "thinking": "Look it "})),
        delta(0, &json!({"type": "thinking_delta", "thinking": "up."})),
        delta(0, &json!({"type": "signature_delta", "signature": "EqQB"})),
        block_stop(0),
        block_start(1, &tool_use("toolu_a", "get_weather")),
        block_stop(1),
    ]);
    assert_eq!(steps, vec![Step::Call(call("toolu_a", "get_weather", json!({})))]);
    let thinking = json!({"type": "thinking", "thinking": "Look it up.", "signature": "EqQB"});
    assert_eq!(echo.first(), Some(&thinking));
}

#[test]
fn parse_event_delta_for_a_block_that_never_started_is_an_error() {
    let piece = json_piece(3, "{}").to_string();
    assert!(parse(&event("content_block_delta", &piece)).is_err());
}
