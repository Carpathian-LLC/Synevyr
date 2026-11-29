//! Conformance: routing a conversation, streaming the reply, and cancelling mid-flight.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use synevyr_client::{Client, ClientError};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AddProviderParams, ChatMessage, CompleteParams, CompleteResult, Role, Wire,
};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon};

fn ask(model: Option<&str>) -> CompleteParams {
    CompleteParams {
        model: model.map(str::to_owned),
        messages: vec![ChatMessage { role: Role::User, content: "hello".into() }],
    }
}

async fn connect(client: &mut Client, catalog: &str, name: &str, fake: &FakeProvider) {
    let params = AddProviderParams {
        catalog: catalog.into(),
        name: Some(name.into()),
        base_url: Some(fake.base_url()),
        api_key: Some("k".into()),
    };
    client.add_provider(&params).await.unwrap();
}

fn code(result: Result<CompleteResult, ClientError>) -> ErrorCode {
    result.unwrap_err().rpc().map(|e| e.code).unwrap()
}

#[tokio::test]
async fn session_complete_every_wire_streams_deltas_and_returns_the_reply() {
    for (catalog, wire) in [
        ("openai", Wire::OpenAi),
        ("azure-openai", Wire::AzureOpenAi),
        ("anthropic", Wire::Anthropic),
        ("gemini", Wire::Gemini),
    ] {
        let daemon = TestDaemon::start().await.unwrap();
        let reply = Reply::Text(vec!["Hel".into(), "lo".into(), "!".into()]);
        let fake = FakeProvider::start(wire, &["m1"], reply).await.unwrap();
        let mut client = daemon.client().await.unwrap();
        connect(&mut client, catalog, "p", &fake).await;
        let mut pieces = Vec::new();
        let result =
            client.complete(&ask(None), |t| pieces.push(t.to_owned()), pending()).await.unwrap();
        assert_eq!(pieces, ["Hel", "lo", "!"], "{catalog}");
        assert_eq!(
            (result.provider.as_str(), result.model.as_str(), result.text.as_str()),
            ("p", "m1", "Hello!")
        );
    }
}

#[tokio::test]
async fn session_complete_routes_a_named_model_to_the_provider_that_offers_it() {
    let daemon = TestDaemon::start().await.unwrap();
    let first = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Text(vec!["from a".into()]))
        .await
        .unwrap();
    let second = FakeProvider::start(Wire::Anthropic, &["b"], Reply::Text(vec!["from b".into()]))
        .await
        .unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "openai", "one", &first).await;
    connect(&mut client, "anthropic", "two", &second).await;
    let result = client.complete(&ask(Some("b")), |_| {}, pending()).await.unwrap();
    assert_eq!((result.provider.as_str(), result.text.as_str()), ("two", "from b"));
    assert_eq!(second.requests().last().unwrap().model.as_deref(), Some("b"));
}

#[tokio::test]
async fn session_complete_with_no_provider_says_how_to_add_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.complete(&ask(None), |_| {}, pending()).await), ErrorCode::NO_PROVIDER);
}

#[tokio::test]
async fn session_complete_unknown_model_is_model_not_found() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Text(vec![])).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "openai", "one", &fake).await;
    assert_eq!(
        code(client.complete(&ask(Some("zzz")), |_| {}, pending()).await),
        ErrorCode::MODEL_NOT_FOUND
    );
}

#[tokio::test]
async fn session_complete_with_several_models_and_none_named_asks_for_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["a", "b"], Reply::Text(vec![])).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "openai", "one", &fake).await;
    assert_eq!(
        code(client.complete(&ask(None), |_| {}, pending()).await),
        ErrorCode::MODEL_REQUIRED
    );
}

#[tokio::test]
async fn session_complete_provider_error_is_provider_failed() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Status(429, "slow down".into()))
        .await
        .unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "openai", "one", &fake).await;
    let error = client.complete(&ask(None), |_| {}, pending()).await.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::PROVIDER_FAILED));
    assert!(error.to_string().contains("slow down"), "{error}");
}

#[tokio::test]
async fn session_complete_reply_cut_off_mid_stream_is_provider_failed() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::Gemini, &["a"], Reply::CutOff(vec!["half".into()]))
        .await
        .unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "gemini", "one", &fake).await;
    let error = client.complete(&ask(None), |_| {}, pending()).await.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::PROVIDER_FAILED));
    assert!(error.to_string().contains("cut off"), "{error}");
}

#[tokio::test]
async fn session_complete_empty_conversation_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let empty = CompleteParams { model: None, messages: vec![] };
    assert_eq!(code(client.complete(&empty, |_| {}, pending()).await), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn session_complete_cancelled_mid_reply_stops_the_provider_and_answers_cancelled() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Hold(vec!["partial".into()]))
        .await
        .unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "openai", "one", &fake).await;
    let (first_piece, arrived) = tokio::sync::oneshot::channel::<()>();
    let mut signal = Some(first_piece);
    let cancel = async { arrived.await.unwrap_or(()) };
    let result = client
        .complete(
            &ask(None),
            |_| {
                if let Some(signal) = signal.take() {
                    let _ = signal.send(());
                }
            },
            cancel,
        )
        .await;
    assert_eq!(code(result), ErrorCode::CANCELLED);
    fake.hung_up().await;
    assert_eq!(client.status().await.unwrap().providers, 1, "the connection is still usable");
}

#[tokio::test]
async fn session_complete_client_disconnecting_mid_reply_stops_the_provider() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::Anthropic, &["a"], Reply::Hold(vec!["partial".into()]))
        .await
        .unwrap();
    let mut client = daemon.client().await.unwrap();
    connect(&mut client, "anthropic", "one", &fake).await;
    let (first_piece, arrived) = tokio::sync::oneshot::channel::<()>();
    let mut signal = Some(first_piece);
    let call = tokio::spawn(async move {
        let _ = client
            .complete(
                &ask(None),
                |_| {
                    if let Some(signal) = signal.take() {
                        let _ = signal.send(());
                    }
                },
                pending(),
            )
            .await;
    });
    arrived.await.unwrap();
    call.abort();
    fake.hung_up().await;
}
