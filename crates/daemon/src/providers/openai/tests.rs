use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};

use super::{complete_request, models_request, parse_event, parse_models};
use crate::providers::{Endpoint, Step, sse};
use crate::secrets::Secret;

fn endpoint(wire: Wire, key: Option<&str>) -> Endpoint {
    Endpoint {
        wire,
        base_url: "https://api.example.test/v1/".into(),
        key: key.map(|k| Secret::new(k.into())),
    }
}

fn data(text: &str) -> sse::Event {
    sse::Event { name: None, data: text.into() }
}

fn header(request: &reqwest::Request, name: &str) -> Option<String> {
    request.headers().get(name).map(|v| v.to_str().unwrap().to_owned())
}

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
fn complete_request_streams_the_conversation_as_sent() {
    let messages = [ChatMessage { role: Role::User, content: "hi".into() }];
    let request =
        complete_request(&reqwest::Client::new(), &endpoint(Wire::OpenAi, None), "m", &messages)
            .build()
            .unwrap();
    assert_eq!(request.url().as_str(), "https://api.example.test/v1/chat/completions");
    let body: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"model": "m", "messages": [{"role": "user", "content": "hi"}], "stream": true})
    );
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
    assert_eq!(parse_event(&event), Ok(Step::Text("Hel".into())));
}

#[test]
fn parse_event_role_only_or_empty_delta_is_skipped() {
    assert_eq!(
        parse_event(&data(r#"{"choices":[{"delta":{"role":"assistant"}}]}"#)),
        Ok(Step::Skip)
    );
    assert_eq!(parse_event(&data(r#"{"choices":[{"delta":{"content":""}}]}"#)), Ok(Step::Skip));
}

#[test]
fn parse_event_finish_reason_finishes_the_reply_with_any_last_text() {
    let last = r#"{"choices":[{"delta":{"content":"end"},"finish_reason":"stop"}]}"#;
    assert_eq!(parse_event(&data(last)), Ok(Step::Finished("end".into())));
    let bare = r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#;
    assert_eq!(parse_event(&data(bare)), Ok(Step::Finished(String::new())));
    let open = r#"{"choices":[{"delta":{"content":"x"},"finish_reason":null}]}"#;
    assert_eq!(parse_event(&data(open)), Ok(Step::Text("x".into())));
}

#[test]
fn parse_event_done_marker_ends_the_stream() {
    assert_eq!(parse_event(&data("[DONE]")), Ok(Step::Done));
}

#[test]
fn parse_event_error_object_is_an_error() {
    let event = data(r#"{"error":{"message":"rate limited","type":"x"}}"#);
    assert_eq!(parse_event(&event), Err("rate limited".into()));
}

#[test]
fn parse_event_text_that_is_not_json_is_an_error() {
    assert!(parse_event(&data("not json")).is_err());
}
