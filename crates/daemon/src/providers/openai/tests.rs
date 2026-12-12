use proptest::prelude::*;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Role, Wire};

use super::{complete_request, models_request, parse_event, parse_models, refuses_tools};
use crate::providers::conversation::Echo;
use crate::providers::tests::{call, data, message, outcome, weather_tool};
use crate::providers::{CallTurn, Endpoint, Progress, Report, Request, Step, Turn, sse};
use crate::secrets::Secret;

fn endpoint(wire: Wire, key: Option<&str>) -> Endpoint {
    Endpoint {
        wire,
        base_url: "https://api.example.test/v1/".into(),
        key: key.map(|k| Secret::new(k.into())),
    }
}

/// What `event` contributes to the reply, as the only event of its reply.
fn parse(event: &sse::Event) -> Result<Vec<Step>, String> {
    parse_event(event, &mut Progress::default())
}

/// Every step a reply of these chunks makes, in order.
fn stream(chunks: &[&str]) -> Vec<Step> {
    let mut progress = Progress::default();
    chunks.iter().flat_map(|chunk| parse_event(&data(chunk), &mut progress).unwrap()).collect()
}

fn header(request: &reqwest::Request, name: &str) -> Option<String> {
    request.headers().get(name).map(|v| v.to_str().unwrap().to_owned())
}

/// The body `complete_request` sends for `request` to `endpoint`, as text.
fn body_of(endpoint: &Endpoint, request: &Request<'_>) -> String {
    let built = complete_request(&reqwest::Client::new(), endpoint, request).build().unwrap();
    String::from_utf8(built.body().unwrap().as_bytes().unwrap().to_vec()).unwrap()
}

/// A chunk carrying one piece of the call at `index`.
fn call_piece(index: usize, piece: &str) -> String {
    json!({"choices": [{"index": 0, "delta": {"tool_calls": [
        {"index": index, "function": {"arguments": piece}}
    ]}, "finish_reason": null}]})
    .to_string()
}

/// The chunk that opens the call at `index`, as OpenAI streams it: id and name whole, no
/// arguments yet.
fn call_start(index: usize, id: &str, name: &str) -> String {
    json!({"choices": [{"index": 0, "delta": {"tool_calls": [
        {"index": index, "id": id, "type": "function", "function": {"name": name, "arguments": ""}}
    ]}, "finish_reason": null}]})
    .to_string()
}

const CALLS_FINISHED: &str = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}"#;

#[test]
fn models_request_sends_the_key_as_a_bearer_token() {
    let request = models_request(&reqwest::Client::new(), &endpoint(Wire::OpenAi, Some("k")))
        .build()
        .unwrap();
    assert_eq!(request.url().as_str(), "https://api.example.test/v1/models");
    assert_eq!(header(&request, "authorization").as_deref(), Some("Bearer k"));
}

#[test]
fn models_request_azure_sends_the_key_in_its_own_header() {
    let request = models_request(&reqwest::Client::new(), &endpoint(Wire::AzureOpenAi, Some("k")))
        .build()
        .unwrap();
    assert_eq!(header(&request, "api-key").as_deref(), Some("k"));
    assert_eq!(header(&request, "authorization"), None);
}

#[test]
fn models_request_without_a_key_sends_no_auth() {
    let request =
        models_request(&reqwest::Client::new(), &endpoint(Wire::OpenAi, None)).build().unwrap();
    assert_eq!(header(&request, "authorization"), None);
}

#[test]
fn complete_request_without_tools_streams_the_conversation_and_asks_for_usage() {
    let turns = [message(Role::User, "hi")];
    let request = Request { model: "m", turns: &turns, tools: &[] };
    let built = complete_request(&reqwest::Client::new(), &endpoint(Wire::OpenAi, None), &request)
        .build()
        .unwrap();
    assert_eq!(built.url().as_str(), "https://api.example.test/v1/chat/completions");
    assert_eq!(
        body_of(&endpoint(Wire::OpenAi, None), &request),
        r#"{"messages":[{"content":"hi","role":"user"}],"model":"m","stream":true,"stream_options":{"include_usage":true}}"#
    );
}

#[test]
fn complete_request_several_system_messages_sends_one_joined_first() {
    let turns = [
        message(Role::System, "brief"),
        message(Role::System, "play"),
        message(Role::User, "hi"),
    ];
    let request = Request { model: "m", turns: &turns, tools: &[] };
    let body: Value = serde_json::from_str(&body_of(&endpoint(Wire::OpenAi, None), &request))
        .unwrap();
    assert_eq!(
        body["messages"],
        json!([{"role": "system", "content": "brief\n\nplay"}, {"role": "user", "content": "hi"}])
    );
}

#[test]
fn complete_request_to_mistral_leaves_out_stream_options_which_it_rejects() {
    let turns = [message(Role::User, "hi")];
    let request = Request { model: "m", turns: &turns, tools: &[] };
    for base_url in ["https://api.mistral.ai/v1", "https://codestral.mistral.ai/v1/"] {
        let mistral = Endpoint { base_url: base_url.into(), ..endpoint(Wire::OpenAi, None) };
        let body: Value = serde_json::from_str(&body_of(&mistral, &request)).unwrap();
        assert_eq!(body.get("stream_options"), None, "{base_url}");
    }
}

#[test]
fn complete_request_with_tools_offers_each_as_a_function() {
    let turns = [message(Role::User, "weather?")];
    let tools = [weather_tool()];
    let request = Request { model: "m", turns: &turns, tools: &tools };
    let body: Value =
        serde_json::from_str(&body_of(&endpoint(Wire::OpenAi, None), &request)).unwrap();
    let expected = json!([{"type": "function", "function": {
        "name": "get_weather",
        "description": "The weather in a city.",
        "parameters": {"type": "object", "properties": {"city": {"type": "string"}}},
    }}]);
    assert_eq!(body["tools"], expected);
}

#[test]
fn complete_request_with_tool_turns_sends_the_calls_and_one_tool_message_per_result() {
    let calls = vec![
        call("call_a", "get_weather", json!({"city": "Kyiv"})),
        call("call_b", "get_weather", json!({"city": "Lviv"})),
    ];
    let turns = [
        message(Role::User, "weather?"),
        Turn::Calls(CallTurn::new(String::new(), calls)),
        Turn::Results(vec![outcome("call_a", "sunny", false), outcome("call_b", "rain", false)]),
    ];
    let request = Request { model: "m", turns: &turns, tools: &[weather_tool()] };
    let body: Value =
        serde_json::from_str(&body_of(&endpoint(Wire::OpenAi, None), &request)).unwrap();
    let expected = json!([
        {"role": "user", "content": "weather?"},
        {"role": "assistant", "content": null, "tool_calls": [
            {"id": "call_a", "type": "function",
             "function": {"name": "get_weather", "arguments": "{\"city\":\"Kyiv\"}"}},
            {"id": "call_b", "type": "function",
             "function": {"name": "get_weather", "arguments": "{\"city\":\"Lviv\"}"}},
        ]},
        {"role": "tool", "tool_call_id": "call_a", "content": "sunny"},
        {"role": "tool", "tool_call_id": "call_b", "content": "rain"},
    ]);
    assert_eq!(body["messages"], expected);
}

#[test]
fn complete_request_call_turn_with_text_sends_the_text_as_content() {
    let calls = vec![call("call_a", "get_weather", json!({}))];
    let turns = [message(Role::User, "hi"), Turn::Calls(CallTurn::new("Checking.".into(), calls))];
    let request = Request { model: "m", turns: &turns, tools: &[] };
    let body: Value =
        serde_json::from_str(&body_of(&endpoint(Wire::OpenAi, None), &request)).unwrap();
    assert_eq!(body["messages"][1]["content"], "Checking.");
}

#[test]
fn refuses_tools_reads_ollamas_400_for_a_model_without_tools() {
    let ollama = r#"{"error":{"message":"registry.ollama.ai/library/gemma:2b does not support tools","type":"invalid_request_error","param":null,"code":null}}"#;
    assert!(refuses_tools(400, ollama));
    assert!(!refuses_tools(400, r#"{"error":{"message":"bad request"}}"#));
    assert!(!refuses_tools(500, ollama));
}

#[test]
fn parse_models_reads_every_id() {
    let body = json!({"object": "list", "data": [{"id": "a"}, {"id": "b"}]});
    assert_eq!(parse_models(&body), Some(vec!["a".to_owned(), "b".to_owned()]));
}

#[test]
fn parse_models_wrong_shape_is_none() {
    assert_eq!(parse_models(&json!({"models": []})), None);
    assert_eq!(parse_models(&json!({"data": [{"name": "a"}]})), None);
}

#[test]
fn parse_event_reads_the_delta_text() {
    let event = data(r#"{"choices":[{"delta":{"content":"Hel"}}]}"#);
    assert_eq!(parse(&event), Ok(vec![Step::Text("Hel".into())]));
}

#[test]
fn parse_event_role_only_or_empty_delta_contributes_nothing() {
    assert_eq!(parse(&data(r#"{"choices":[{"delta":{"role":"assistant"}}]}"#)), Ok(vec![]));
    assert_eq!(parse(&data(r#"{"choices":[{"delta":{"content":""}}]}"#)), Ok(vec![]));
}

#[test]
fn parse_event_finish_reason_finishes_the_reply_with_any_last_text() {
    let last = r#"{"choices":[{"delta":{"content":"end"},"finish_reason":"stop"}]}"#;
    assert_eq!(parse(&data(last)), Ok(vec![Step::Finished("end".into())]));
    let bare = r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#;
    assert_eq!(parse(&data(bare)), Ok(vec![Step::Finished(String::new())]));
    let open = r#"{"choices":[{"delta":{"content":"x"},"finish_reason":null}]}"#;
    assert_eq!(parse(&data(open)), Ok(vec![Step::Text("x".into())]));
}

#[test]
fn parse_event_done_marker_ends_the_stream() {
    assert_eq!(parse(&data("[DONE]")), Ok(vec![Step::Done]));
}

#[test]
fn parse_event_error_object_is_an_error() {
    let event = data(r#"{"error":{"message":"rate limited","type":"x"}}"#);
    assert_eq!(parse(&event), Err("rate limited".into()));
}

#[test]
fn parse_event_text_that_is_not_json_is_an_error() {
    assert!(parse(&data("not json")).is_err());
}

#[test]
fn parse_event_notes_the_finish_reason_and_usage_and_keeps_them_past_null_usage() {
    let mut progress = Progress::default();
    for chunk in [
        r#"{"choices":[{"delta":{},"finish_reason":"length"}],"usage":null}"#,
        r#"{"choices":[],"usage":{"prompt_tokens":4,"completion_tokens":9}}"#,
        r#"{"choices":[{"delta":{"content":"x"},"finish_reason":null}],"usage":null}"#,
    ] {
        parse_event(&data(chunk), &mut progress).unwrap();
    }
    let expected = Report {
        finish_reason: Some("length".into()),
        input_tokens: Some(4),
        output_tokens: Some(9),
    };
    assert_eq!(progress.report, expected);
}

#[test]
fn parse_event_usage_chunk_after_the_finish_contributes_its_counts_and_nothing_else() {
    let mut progress = Progress::default();
    let usage = r#"{"id":"c","choices":[],"usage":{"prompt_tokens":4,"completion_tokens":9,"total_tokens":13}}"#;
    assert_eq!(parse_event(&data(usage), &mut progress), Ok(vec![]));
    assert_eq!((progress.report.input_tokens, progress.report.output_tokens), (Some(4), Some(9)));
}

#[test]
fn parse_event_tool_call_arguments_split_across_chunks_arrive_whole_at_the_finish() {
    let start = call_start(0, "call_a", "get_weather");
    let (first, second) = (call_piece(0, "{\"ci"), call_piece(0, "ty\": \"Kyiv\"}"));
    let steps = stream(&[&start, &first, &second, CALLS_FINISHED]);
    let expected = vec![
        Step::Call(call("call_a", "get_weather", json!({"city": "Kyiv"}))),
        Step::Finished(String::new()),
    ];
    assert_eq!(steps, expected);
}

#[test]
fn parse_event_two_calls_in_one_reply_come_in_index_order() {
    let chunks = [
        call_start(0, "call_a", "get_weather"),
        call_piece(0, "{\"city\":"),
        call_start(1, "call_b", "get_time"),
        call_piece(1, "{\"zone\":\"EET\"}"),
        call_piece(0, "\"Kyiv\"}"),
        CALLS_FINISHED.to_owned(),
    ];
    let steps = stream(&chunks.iter().map(String::as_str).collect::<Vec<_>>());
    let expected = vec![
        Step::Call(call("call_a", "get_weather", json!({"city": "Kyiv"}))),
        Step::Call(call("call_b", "get_time", json!({"zone": "EET"}))),
        Step::Finished(String::new()),
    ];
    assert_eq!(steps, expected);
}

#[test]
fn parse_event_text_before_a_call_streams_as_text_and_the_call_follows() {
    let text =
        r#"{"choices":[{"index":0,"delta":{"content":"Let me check."},"finish_reason":null}]}"#;
    let start = call_start(0, "call_a", "get_weather");
    let piece = call_piece(0, "{}");
    let steps = stream(&[text, &start, &piece, CALLS_FINISHED]);
    let expected = vec![
        Step::Text("Let me check.".into()),
        Step::Call(call("call_a", "get_weather", json!({}))),
        Step::Finished(String::new()),
    ];
    assert_eq!(steps, expected);
}

#[test]
fn parse_event_arguments_that_are_not_json_are_kept_as_text() {
    let start = call_start(0, "call_a", "get_weather");
    let piece = call_piece(0, "{\"city\": Kyiv");
    let steps = stream(&[&start, &piece, CALLS_FINISHED]);
    let kept = Step::Call(call("call_a", "get_weather", Value::String("{\"city\": Kyiv".into())));
    assert_eq!(steps.first(), Some(&kept));
}

#[test]
fn parse_event_tool_call_piece_without_an_index_is_an_error() {
    let piece = r#"{"choices":[{"delta":{"tool_calls":[{"function":{"arguments":"{}"}}]}}]}"#;
    assert!(parse(&data(piece)).is_err());
}

/// A chunk whose delta is `delta`.
fn delta_chunk(delta: &Value) -> String {
    json!({"choices": [{"index": 0, "delta": delta, "finish_reason": null}]}).to_string()
}

/// Every step a reply of these chunks makes, and what it keeps to send back.
fn kept(chunks: &[String]) -> (Vec<Step>, Vec<Value>) {
    let mut progress = Progress::default();
    let steps =
        chunks.iter().flat_map(|chunk| parse_event(&data(chunk), &mut progress).unwrap()).collect();
    (steps, progress.echo)
}

#[test]
fn parse_event_reasoning_is_kept_to_send_back_and_never_streams_as_text() {
    // DeepSeek and llama.cpp stream `reasoning_content`; vLLM, Groq and OpenRouter `reasoning`.
    let (steps, echo) = kept(&[
        delta_chunk(&json!({"role": "assistant", "reasoning_content": "Weigh"})),
        delta_chunk(&json!({"reasoning_content": "ing.", "content": null})),
        delta_chunk(&json!({"reasoning": "Also."})),
        delta_chunk(&json!({"reasoning_content": "", "content": "Hi"})),
    ]);
    assert_eq!(steps, [Step::Text("Hi".into())]);
    assert_eq!(echo, [json!({"reasoning_content": "Weighing.", "reasoning": "Also."})]);
}

#[test]
fn parse_event_reasoning_details_are_kept_whole_in_the_order_they_came() {
    let first = json!({"type": "reasoning.text", "text": "Weigh", "index": 0});
    let second = json!({"type": "reasoning.text", "text": "ing.", "index": 0});
    let encrypted = json!({"type": "reasoning.encrypted", "data": "opaque", "index": 1});
    let (steps, echo) = kept(&[
        delta_chunk(&json!({"reasoning_details": [first]})),
        delta_chunk(&json!({"reasoning_details": [second, encrypted]})),
    ]);
    assert_eq!(steps, []);
    assert_eq!(echo, [json!({"reasoning_details": [first, second, encrypted]})]);
}

#[test]
fn parse_event_reply_without_reasoning_keeps_nothing_to_send_back() {
    let start = call_start(0, "call_a", "get_weather");
    let piece = call_piece(0, "{}");
    let text = delta_chunk(&json!({"content": "Checking.", "reasoning_content": null}));
    let (_, echo) = kept(&[text, start, piece, CALLS_FINISHED.to_owned()]);
    assert_eq!(echo, Vec::<Value>::new());
}

/// The assistant message a turn of one call, streamed with `echo`, sends to the OpenAI format.
fn call_message(echo: Echo) -> Value {
    let calls = vec![call("call_a", "get_weather", json!({}))];
    let turns = [
        message(Role::User, "hi"),
        Turn::Calls(CallTurn::with_echo(String::new(), calls, Some(echo))),
    ];
    let request = Request { model: "m", turns: &turns, tools: &[] };
    let body: Value =
        serde_json::from_str(&body_of(&endpoint(Wire::OpenAi, None), &request)).unwrap();
    body["messages"][1].clone()
}

#[test]
fn complete_request_call_turn_streamed_here_sends_its_reasoning_back_on_the_assistant_message() {
    let details = json!([{"type": "reasoning.encrypted", "data": "opaque", "index": 0}]);
    let fields = json!({"reasoning_content": "Weighing.", "reasoning_details": details});
    let message = call_message(Echo { wire: Wire::OpenAi, content: vec![fields] });
    let expected = json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [{"id": "call_a", "type": "function",
                        "function": {"name": "get_weather", "arguments": "{}"}}],
        "reasoning_content": "Weighing.",
        "reasoning_details": details,
    });
    assert_eq!(message, expected);
}

#[test]
fn complete_request_call_turn_streamed_by_another_wire_sends_no_reasoning() {
    let block = json!({"type": "thinking", "thinking": "Weighing.", "signature": "sig"});
    let message = call_message(Echo { wire: Wire::Anthropic, content: vec![block] });
    let fields: Vec<&str> = message.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(fields, ["content", "role", "tool_calls"]);
}

proptest! {
    #[test]
    fn parse_event_any_split_of_the_arguments_reassembles_the_same_json(
        city in any::<String>(),
        days in any::<u32>(),
        cuts in proptest::collection::vec(any::<prop::sample::Index>(), 0..8),
    ) {
        let arguments = json!({"city": city, "days": days});
        let text = arguments.to_string();
        let boundaries: Vec<usize> =
            text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
        let mut bounds: Vec<usize> =
            cuts.iter().map(|cut| boundaries[cut.index(boundaries.len())]).collect();
        bounds.extend([0, text.len()]);
        bounds.sort_unstable();
        bounds.dedup();
        let mut chunks = vec![call_start(0, "call_a", "get_weather")];
        chunks.extend(bounds.windows(2).map(|w| call_piece(0, &text[w[0]..w[1]])));
        chunks.push(CALLS_FINISHED.to_owned());
        let steps = stream(&chunks.iter().map(String::as_str).collect::<Vec<_>>());
        prop_assert_eq!(steps.first(), Some(&Step::Call(call("call_a", "get_weather", arguments))));
    }
}
