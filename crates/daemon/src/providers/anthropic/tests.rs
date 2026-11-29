use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

use super::{complete_request, models_request, parse_event};
use crate::providers::{Endpoint, Step, sse};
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

fn message(role: Role, content: &str) -> ChatMessage {
    ChatMessage { role, content: content.into() }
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
    let messages = [
        message(Role::System, "be brief"),
        message(Role::User, "hi"),
        message(Role::System, "no lists"),
    ];
    let request = complete_request(&reqwest::Client::new(), &endpoint(), "claude", &messages)
        .build()
        .unwrap();
    assert_eq!(request.url().as_str(), "https://api.anthropic.test/v1/messages");
    let body: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
    assert_eq!(body["system"], "be brief\n\nno lists");
    assert_eq!(body["messages"], json!([{"role": "user", "content": "hi"}]));
    assert_eq!(body["stream"], true);
    assert!(body["max_tokens"].as_u64().unwrap() > 0);
}

#[test]
fn complete_request_without_system_messages_sends_no_system_field() {
    let messages = [message(Role::User, "hi")];
    let request =
        complete_request(&reqwest::Client::new(), &endpoint(), "c", &messages).build().unwrap();
    let body: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
    assert!(body.get("system").is_none(), "{body}");
}

#[test]
fn parse_event_text_delta_is_text() {
    let data =
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#;
    assert_eq!(parse_event(&event("content_block_delta", data)), Ok(Step::Text("Hi".into())));
}

#[test]
fn parse_event_message_stop_ends_the_stream() {
    assert_eq!(parse_event(&event("message_stop", r#"{"type":"message_stop"}"#)), Ok(Step::Done));
}

#[test]
fn parse_event_type_field_is_used_when_the_event_is_unnamed() {
    let unnamed = sse::Event { name: None, data: r#"{"type":"message_stop"}"#.into() };
    assert_eq!(parse_event(&unnamed), Ok(Step::Done));
}

#[test]
fn parse_event_bookkeeping_events_are_skipped() {
    for name in ["message_start", "content_block_start", "ping", "message_delta"] {
        assert_eq!(parse_event(&event(name, &format!(r#"{{"type":"{name}"}}"#))), Ok(Step::Skip));
    }
}

#[test]
fn parse_event_error_event_is_an_error() {
    let data = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
    assert_eq!(parse_event(&event("error", data)), Err("Overloaded".into()));
}
