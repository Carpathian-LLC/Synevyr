use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

use super::{complete_request, models_request, parse_event, parse_models};
use crate::providers::{Endpoint, Step, sse};
use crate::secrets::Secret;

fn endpoint() -> Endpoint {
    Endpoint {
        wire: Wire::Gemini,
        base_url: "https://gemini.example.test".into(),
        key: Some(Secret::new("k".into())),
    }
}

fn data(text: &str) -> sse::Event {
    sse::Event { name: None, data: text.into() }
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
    let messages = [
        ChatMessage { role: Role::System, content: "be brief".into() },
        ChatMessage { role: Role::User, content: "hi".into() },
        ChatMessage { role: Role::Assistant, content: "hello".into() },
    ];
    let request = complete_request(&reqwest::Client::new(), &endpoint(), "gemini-flash", &messages)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(
        request.url().as_str(),
        "https://gemini.example.test/v1beta/models/gemini-flash:streamGenerateContent?alt=sse"
    );
    let body: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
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
fn complete_request_model_id_with_a_slash_cannot_escape_the_path() {
    let request = complete_request(&reqwest::Client::new(), &endpoint(), "../x", &[])
        .unwrap()
        .build()
        .unwrap();
    assert!(request.url().path().starts_with("/v1beta/models/"), "{}", request.url());
    assert!(!request.url().path().contains("/../"), "{}", request.url());
}

#[test]
fn parse_event_joins_the_text_of_every_part() {
    let event = data(r#"{"candidates":[{"content":{"parts":[{"text":"Hel"},{"text":"lo"}]}}]}"#);
    assert_eq!(parse_event(&event), Ok(Step::Text("Hello".into())));
}

#[test]
fn parse_event_chunk_without_text_is_skipped() {
    assert_eq!(parse_event(&data(r#"{"candidates":[{"content":{"parts":[]}}]}"#)), Ok(Step::Skip));
}

#[test]
fn parse_event_finish_reason_finishes_the_reply_with_any_last_text() {
    let last = r#"{"candidates":[{"content":{"parts":[{"text":"end"}]},"finishReason":"STOP"}]}"#;
    assert_eq!(parse_event(&data(last)), Ok(Step::Finished("end".into())));
    let bare = r#"{"candidates":[{"finishReason":"MAX_TOKENS"}]}"#;
    assert_eq!(parse_event(&data(bare)), Ok(Step::Finished(String::new())));
}

#[test]
fn parse_event_error_object_is_an_error() {
    let event = data(r#"{"error":{"code":429,"message":"quota"}}"#);
    assert_eq!(parse_event(&event), Err("quota".into()));
}
