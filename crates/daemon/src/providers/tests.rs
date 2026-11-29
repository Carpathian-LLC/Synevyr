use serde_json::json;
use synevyr_protocol::methods::{ChatMessage, Role, Wire};
use synevyr_testkit::{FakeProvider, Reply};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{
    Endpoint, ProviderError, complete, error_message, http_client, join, list_models, truncate,
};
use crate::secrets::Secret;

fn endpoint(wire: Wire, base_url: String) -> Endpoint {
    Endpoint { wire, base_url, key: Some(Secret::new("test-key".into())) }
}

fn hello() -> Vec<ChatMessage> {
    vec![ChatMessage { role: Role::User, content: "hello".into() }]
}

#[test]
fn join_uses_exactly_one_slash() {
    assert_eq!(join("https://a.test/v1/", "/models"), "https://a.test/v1/models");
    assert_eq!(join("https://a.test/v1", "models"), "https://a.test/v1/models");
}

#[test]
fn truncate_keeps_the_start_of_a_long_body() {
    assert_eq!(truncate(&"x".repeat(1_000)).len(), 300);
    assert_eq!(truncate("short"), "short");
}

#[test]
fn error_message_reads_a_message_or_falls_back_to_the_object() {
    assert_eq!(error_message(&json!({"error": {"message": "no"}})), Some("no".into()));
    assert_eq!(error_message(&json!({"error": "flat"})), Some("\"flat\"".into()));
    assert_eq!(error_message(&json!({"choices": []})), None);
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
async fn complete_every_wire_streams_each_piece_and_returns_the_whole_reply() {
    for wire in [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini] {
        let reply = Reply::Text(vec!["Hel".into(), "lo".into()]);
        let fake = FakeProvider::start(wire, &["m"], reply).await.unwrap();
        let mut pieces = Vec::new();
        let text = complete(
            &http_client().unwrap(),
            &endpoint(wire, fake.base_url()),
            "m",
            &hello(),
            &mut |piece| pieces.push(piece.to_owned()),
        )
        .await;
        assert_eq!(text, Ok("Hello".to_owned()), "{wire:?}");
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
            "m",
            &hello(),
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
        "m",
        &hello(),
        &mut |_| {},
    )
    .await;
    assert_eq!(error, Err(ProviderError::Refused { status: 401, body: "bad key".into() }));
}

#[tokio::test]
async fn list_models_unreachable_address_is_unreachable() {
    let gone = FakeProvider::closed_address().await.unwrap();
    let error = list_models(&http_client().unwrap(), &endpoint(Wire::OpenAi, gone)).await;
    assert!(matches!(error, Err(ProviderError::Unreachable(_))), "{error:?}");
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
        complete(&http_client().unwrap(), &ep, "m", &hello(), &mut |_| {}).await.unwrap();
        let seen = fake.requests().last().unwrap().headers.get(header).cloned();
        assert_eq!(seen.as_deref(), Some(value), "{wire:?}");
    }
}
