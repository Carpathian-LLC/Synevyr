use serde_json::{Value, json};
use synevyr_protocol::methods::{ChatMessage, Role, Wire};
use synevyr_testkit::{FakeProvider, FakeSite, INPUT_TOKENS, OUTPUT_TOKENS, Page, Reply};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{
    Completion, Endpoint, ProviderError, Report, Request, ToolCall, ToolOutcome, ToolSpec, Turn,
    complete, error_message, http_client, join, list_models, sse,
};
use crate::secrets::Secret;

/// A call the model made to tool `name` with `arguments`, under the call id `id`. The
/// OpenAI, Anthropic and Gemini wire tests share it, and the helpers below.
pub(super) fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall { id: id.into(), name: name.into(), arguments }
}

/// What `role` said, `content`, as a turn of the conversation.
pub(super) fn message(role: Role, content: &str) -> Turn {
    Turn::Message(ChatMessage { role, content: content.into(), echo: None })
}

/// A tool that tells the weather in a city.
pub(super) fn weather_tool() -> ToolSpec {
    ToolSpec {
        name: "get_weather".into(),
        description: "The weather in a city.".into(),
        input_schema: json!({"type": "object", "properties": {"city": {"type": "string"}}}),
    }
}

/// What [`weather_tool`] returned for the call `call_id`: `content`, an error when `is_error`.
pub(super) fn outcome(call_id: &str, content: &str, is_error: bool) -> ToolOutcome {
    let (call_id, content) = (call_id.into(), content.into());
    ToolOutcome { call_id, name: "get_weather".into(), content, is_error }
}

/// A streamed event with no name that carries `text`.
pub(super) fn data(text: &str) -> sse::Event {
    sse::Event { name: None, data: text.into() }
}

fn endpoint(wire: Wire, base_url: String) -> Endpoint {
    Endpoint { wire, base_url, key: Some(Secret::new("test-key".into())) }
}

fn hello() -> Vec<Turn> {
    vec![message(Role::User, "hello")]
}

/// A request to model `m` with no tools.
fn ask(turns: &[Turn]) -> Request<'_> {
    Request { model: "m", turns, tools: &[] }
}

#[test]
fn join_uses_exactly_one_slash() {
    assert_eq!(join("https://a.test/v1/", "/models"), "https://a.test/v1/models");
    assert_eq!(join("https://a.test/v1", "models"), "https://a.test/v1/models");
}

#[tokio::test]
async fn complete_refused_body_cut_to_length_never_shows_part_of_the_key() {
    let echoed = format!("{}test-key", "a".repeat(296));
    let fake = FakeProvider::start(Wire::OpenAi, &["m"], Reply::Status(401, echoed)).await.unwrap();
    let ep = endpoint(Wire::OpenAi, fake.base_url());
    let error = complete(&http_client().unwrap(), &ep, &ask(&hello()), &mut |_| {}).await;
    let Err(ProviderError::Refused { body, .. }) = error else {
        panic!("expected a refusal: {error:?}");
    };
    assert!(!body.contains("test"), "{body}");
}

#[test]
fn error_message_reads_a_message_or_falls_back_to_the_object() {
    assert_eq!(error_message(&json!({"error": {"message": "no"}})), Some("no".into()));
    assert_eq!(error_message(&json!({"error": "flat"})), Some("\"flat\"".into()));
    assert_eq!(error_message(&json!({"choices": []})), None);
}

#[test]
fn completion_into_turn_reply_with_no_text_and_no_calls_is_no_turn() {
    // Anthropic refuses an assistant message with empty content anywhere but last.
    assert_eq!(Completion::default().into_turn(), None);
    let said = Completion { text: "Hi".into(), ..Completion::default() };
    let answer = ChatMessage { role: Role::Assistant, content: "Hi".into(), echo: None };
    assert_eq!(said.into_turn(), Some(Turn::Message(answer)));
}

#[tokio::test]
async fn list_models_every_wire_reads_its_providers_list_sorted() {
    for wire in [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini] {
        let fake =
            FakeProvider::start(wire, &["zeta", "alpha"], Reply::Text(vec![])).await.unwrap();
        let models = list_models(&http_client().unwrap(), &endpoint(wire, fake.base_url())).await;
        assert_eq!(models, Ok(vec!["alpha".to_owned(), "zeta".to_owned()]), "{wire:?}");
    }
}

#[tokio::test]
async fn complete_every_wire_streams_each_piece_and_returns_the_whole_reply_and_report() {
    let finish_reasons = [
        (Wire::OpenAi, "stop"),
        (Wire::AzureOpenAi, "stop"),
        (Wire::Anthropic, "end_turn"),
        (Wire::Gemini, "STOP"),
    ];
    for (wire, finish_reason) in finish_reasons {
        let reply = Reply::Text(vec!["Hel".into(), "lo".into()]);
        let fake = FakeProvider::start(wire, &["m"], reply).await.unwrap();
        let mut pieces = Vec::new();
        let completion = complete(
            &http_client().unwrap(),
            &endpoint(wire, fake.base_url()),
            &ask(&hello()),
            &mut |piece| pieces.push(piece.to_owned()),
        )
        .await
        .unwrap();
        let report = Report {
            finish_reason: Some(finish_reason.to_owned()),
            input_tokens: Some(INPUT_TOKENS),
            output_tokens: Some(OUTPUT_TOKENS),
        };
        assert_eq!(completion.text, "Hello", "{wire:?}");
        assert_eq!(completion.calls, [], "{wire:?}");
        assert_eq!(completion.report, report, "{wire:?}");
        assert_eq!(pieces, ["Hel", "lo"], "{wire:?}");
        assert_eq!(fake.requests().last().unwrap().model.as_deref(), Some("m"), "{wire:?}");
    }
}

#[tokio::test]
async fn complete_every_wire_stream_cut_off_before_its_end_is_an_error_not_a_reply() {
    for wire in [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini] {
        let fake =
            FakeProvider::start(wire, &["m"], Reply::CutOff(vec!["Hal".into()])).await.unwrap();
        let mut pieces = Vec::new();
        let result = complete(
            &http_client().unwrap(),
            &endpoint(wire, fake.base_url()),
            &ask(&hello()),
            &mut |piece| pieces.push(piece.to_owned()),
        )
        .await;
        assert!(
            matches!(&result, Err(ProviderError::Unreachable(why)) if why.contains("cut off")),
            "{wire:?}: {result:?}"
        );
        assert_eq!(pieces, ["Hal"], "{wire:?}");
    }
}

#[tokio::test]
async fn complete_provider_error_status_is_refused_with_its_body() {
    let fake = FakeProvider::start(Wire::OpenAi, &["m"], Reply::Status(401, "bad key".into()))
        .await
        .unwrap();
    let error = complete(
        &http_client().unwrap(),
        &endpoint(Wire::OpenAi, fake.base_url()),
        &ask(&hello()),
        &mut |_| {},
    )
    .await;
    assert_eq!(error, Err(ProviderError::Refused { status: 401, body: "bad key".into() }));
}

/// A closed port is refused on every OS, in the system's own words: "Connection refused" on
/// macOS and Linux, "actively refused it" on Windows.
#[tokio::test]
async fn list_models_unreachable_address_is_unreachable_naming_the_refusal() {
    let gone = FakeProvider::closed_address().await.unwrap();
    let error = list_models(&http_client().unwrap(), &endpoint(Wire::OpenAi, gone)).await;
    let Err(ProviderError::Unreachable(why)) = error else {
        panic!("expected an unreachable provider: {error:?}");
    };
    assert!(why.contains("refused"), "{why}");
}

/// A connection that drops partway through a streamed chunk, rather than between events. The
/// HTTP client says only "error decoding response body", and the cause under it says the
/// connection ended early.
#[tokio::test]
async fn complete_connection_dropped_mid_chunk_names_why_without_the_address() {
    let body = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hal".to_vec();
    let page = Page::Interrupted { content_type: "text/event-stream".to_owned(), body };
    let site = FakeSite::start(vec![("/v1/chat/completions", page)]).await.unwrap();
    let ep = endpoint(Wire::OpenAi, site.url("/v1"));

    let error = complete(&http_client().unwrap(), &ep, &ask(&hello()), &mut |_| {}).await;

    let Err(ProviderError::Unreachable(why)) = error else {
        panic!("expected an unreachable provider: {error:?}");
    };
    assert!(why.contains("end of file before message length reached"), "{why}");
    assert!(!why.contains("127.0.0.1"), "{why}");
}

/// A provider address that answers every request with a redirect to `location`.
async fn redirecting_to(location: String) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut head = [0_u8; 4096];
            let _ = stream.read(&mut head).await;
            let reply = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nlocation: {location}\r\n\
                 content-length: 0\r\nconnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes()).await;
        }
    });
    address
}

#[tokio::test]
async fn list_models_redirect_is_refused_so_the_key_never_reaches_another_host() {
    for wire in [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini] {
        let elsewhere = FakeProvider::start(wire, &["m"], Reply::Text(vec![])).await.unwrap();
        // Another name for this machine, so the redirect crosses to a different host.
        let target = elsewhere.base_url().replace("127.0.0.1", "localhost");
        let base_url = redirecting_to(format!("{target}/models")).await;
        let result = list_models(&http_client().unwrap(), &endpoint(wire, base_url)).await;
        assert!(
            matches!(result, Err(ProviderError::Refused { status: 307, .. })),
            "{wire:?}: {result:?}"
        );
        assert!(elsewhere.requests().is_empty(), "{wire:?} followed the redirect");
    }
}

#[tokio::test]
async fn complete_sends_the_key_the_way_each_wire_expects() {
    let cases = [
        (Wire::OpenAi, "authorization", "Bearer test-key"),
        (Wire::AzureOpenAi, "api-key", "test-key"),
        (Wire::Anthropic, "x-api-key", "test-key"),
        (Wire::Gemini, "x-goog-api-key", "test-key"),
    ];
    for (wire, header, value) in cases {
        let fake = FakeProvider::start(wire, &["m"], Reply::Text(vec!["x".into()])).await.unwrap();
        let ep = endpoint(wire, fake.base_url());
        complete(&http_client().unwrap(), &ep, &ask(&hello()), &mut |_| {}).await.unwrap();
        let seen = fake.requests().last().unwrap().headers.get(header).cloned();
        assert_eq!(seen.as_deref(), Some(value), "{wire:?}");
    }
}
