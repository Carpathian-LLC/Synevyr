//! Conformance: routing a conversation, streaming the reply, and cancelling mid-flight.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::{Value, json};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{ChatMessage, CompleteParams, CompleteResult, Role, Wire};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, WORKSPACE, call, code, connected_daemon_through,
    make_workspace,
};

/// The key each fake provider is added with: the hosted presets ask for one.
const KEY: &str = "k";

fn ask(model: Option<&str>) -> CompleteParams {
    CompleteParams {
        model: model.map(str::to_owned),
        messages: vec![ChatMessage { role: Role::User, content: "hello".into(), echo: None }],
        playbook: None,
        conversation: None,
        workspace: Some(WORKSPACE),
    }
}

#[tokio::test]
async fn session_complete_every_wire_streams_deltas_and_returns_the_reply() {
    for (catalog, wire) in [
        ("openai", Wire::OpenAi),
        ("azure-openai", Wire::AzureOpenAi),
        ("anthropic", Wire::Anthropic),
        ("gemini", Wire::Gemini),
    ] {
        let reply = Reply::Text(vec!["Hel".into(), "lo".into(), "!".into()]);
        let fake = FakeProvider::start(wire, &["m1"], reply).await.unwrap();
        let (_daemon, mut client, _fake) =
            connected_daemon_through(fake, catalog, Some("p"), Some(KEY)).await;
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
    let first = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Text(vec!["from a".into()]))
        .await
        .unwrap();
    let second = FakeProvider::start(Wire::Anthropic, &["b"], Reply::Text(vec!["from b".into()]))
        .await
        .unwrap();
    let (_daemon, mut client, _first) =
        connected_daemon_through(first, "openai", Some("one"), Some(KEY)).await;
    second.add_through(&mut client, "anthropic", Some("two"), Some(KEY)).await.unwrap();
    let result = client.complete(&ask(Some("b")), |_| {}, pending()).await.unwrap();
    assert_eq!((result.provider.as_str(), result.text.as_str()), ("two", "from b"));
    assert_eq!(second.requests().last().unwrap().model.as_deref(), Some("b"));
}

#[tokio::test]
async fn session_complete_with_no_provider_says_how_to_add_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    assert_eq!(code(client.complete(&ask(None), |_| {}, pending()).await), ErrorCode::NO_PROVIDER);
}

#[tokio::test]
async fn session_complete_unknown_model_is_model_not_found() {
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Text(vec![])).await.unwrap();
    let (_daemon, mut client, _fake) =
        connected_daemon_through(fake, "openai", Some("one"), Some(KEY)).await;
    assert_eq!(
        code(client.complete(&ask(Some("zzz")), |_| {}, pending()).await),
        ErrorCode::MODEL_NOT_FOUND
    );
}

#[tokio::test]
async fn session_complete_with_several_models_and_none_named_asks_for_one() {
    let fake = FakeProvider::start(Wire::OpenAi, &["a", "b"], Reply::Text(vec![])).await.unwrap();
    let (_daemon, mut client, _fake) =
        connected_daemon_through(fake, "openai", Some("one"), Some(KEY)).await;
    assert_eq!(
        code(client.complete(&ask(None), |_| {}, pending()).await),
        ErrorCode::MODEL_REQUIRED
    );
}

#[tokio::test]
async fn session_complete_provider_error_is_provider_failed() {
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Status(429, "slow down".into()))
        .await
        .unwrap();
    let (_daemon, mut client, _fake) =
        connected_daemon_through(fake, "openai", Some("one"), Some(KEY)).await;
    let error = client.complete(&ask(None), |_| {}, pending()).await.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::PROVIDER_FAILED));
    assert!(error.to_string().contains("slow down"), "{error}");
}

#[tokio::test]
async fn session_complete_reply_cut_off_mid_stream_is_provider_failed() {
    let fake = FakeProvider::start(Wire::Gemini, &["a"], Reply::CutOff(vec!["half".into()]))
        .await
        .unwrap();
    let (_daemon, mut client, _fake) =
        connected_daemon_through(fake, "gemini", Some("one"), Some(KEY)).await;
    let error = client.complete(&ask(None), |_| {}, pending()).await.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::PROVIDER_FAILED));
    assert!(error.to_string().contains("cut off"), "{error}");
}

#[tokio::test]
async fn session_complete_empty_conversation_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let empty = CompleteParams { messages: vec![], ..ask(None) };
    assert_eq!(code(client.complete(&empty, |_| {}, pending()).await), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn session_complete_cancelled_mid_reply_stops_the_provider_and_answers_cancelled() {
    let fake = FakeProvider::start(Wire::OpenAi, &["a"], Reply::Hold(vec!["partial".into()]))
        .await
        .unwrap();
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "openai", Some("one"), Some(KEY)).await;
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
    let fake = FakeProvider::start(Wire::Anthropic, &["a"], Reply::Hold(vec!["partial".into()]))
        .await
        .unwrap();
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "anthropic", Some("one"), Some(KEY)).await;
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

/// The conversation [`ask`] holds, then `answer` with what it carries, then a second question.
fn followed(answer: CompleteResult) -> CompleteParams {
    let said = ChatMessage { role: Role::Assistant, content: answer.text, echo: answer.echo };
    let next = ChatMessage { role: Role::User, content: "and?".into(), echo: None };
    let mut params = ask(None);
    params.messages.extend([said, next]);
    params
}

/// The body of the last request `fake` was sent.
fn last_body(fake: &FakeProvider) -> Value {
    fake.requests().last().unwrap().body.clone()
}

#[tokio::test]
async fn session_complete_reasoning_answer_carries_it_to_the_next_turn_on_the_openai_wire_alone() {
    // DeepSeek refuses a conversation with tool calls whose earlier answers come back without
    // their `reasoning_content`. Anthropic and Gemini check thinking in the current turn only.
    let reasoning = json!("Weighing it.");
    for (catalog, wire, carried) in [
        ("openai", Wire::OpenAi, Some(&reasoning)),
        ("azure-openai", Wire::AzureOpenAi, Some(&reasoning)),
        ("anthropic", Wire::Anthropic, None),
        ("gemini", Wire::Gemini, None),
    ] {
        let fake =
            FakeProvider::start(wire, &["m1"], Reply::Text(vec!["Hello".into()])).await.unwrap();
        fake.thinks("Weighing it.");
        let (_daemon, mut client, fake) =
            connected_daemon_through(fake, catalog, Some("p"), Some(KEY)).await;
        let answer = client.complete(&ask(None), |_| {}, pending()).await.unwrap();
        assert_eq!(answer.text, "Hello", "{catalog}");
        assert_eq!(answer.echo.is_some(), carried.is_some(), "{catalog}");
        client.complete(&followed(answer), |_| {}, pending()).await.unwrap();
        let sent = last_body(&fake);
        assert_eq!(sent.pointer("/messages/1/reasoning_content"), carried, "{catalog}: {sent}");
    }
}

#[tokio::test]
async fn session_complete_answer_that_called_tools_carries_every_rounds_reasoning() {
    // The client keeps the answer as one message, so it carries the reasoning of the round
    // that called tools as well as the round that answered, a blank line between them.
    let fake = FakeProvider::start(Wire::OpenAi, &["m1"], Reply::six_sevens()).await.unwrap();
    fake.thinks("Weighing it.");
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "openai", Some("p"), Some(KEY)).await;
    let answer = client.complete(&ask(None), |_| {}, pending()).await.unwrap();
    client.complete(&followed(answer), |_| {}, pending()).await.unwrap();
    let sent = last_body(&fake);
    let both = json!("Weighing it.\n\nWeighing it.");
    assert_eq!(sent.pointer("/messages/1/reasoning_content"), Some(&both), "{sent}");
}

#[tokio::test]
async fn session_complete_anthropic_text_said_before_a_call_goes_back_before_its_tool_use() {
    // Anthropic takes a turn of calls back as the blocks it streamed, so the text the model
    // said before calling goes back as its own block, in its place ahead of the call.
    let calls = vec![call("math_calculate", json!({ "expression": "6*7" }))];
    let said = vec!["Let me ".into(), "work it out.".into()];
    let reply = Reply::Calls { said, calls, answer: vec!["It is 42.".into()] };
    let fake = FakeProvider::start(Wire::Anthropic, &["a"], reply).await.unwrap();
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "anthropic", Some("one"), Some(KEY)).await;
    client.complete(&ask(None), |_| {}, pending()).await.unwrap();
    let turn = json!([
        { "type": "text", "text": "Let me work it out." },
        { "type": "tool_use", "id": "toolu_0", "name": "math_calculate",
          "input": { "expression": "6*7" } }
    ]);
    let sent = last_body(&fake);
    assert_eq!(sent.pointer("/messages/1/content"), Some(&turn), "{sent}");
}

#[tokio::test]
async fn session_complete_echo_of_another_model_or_forged_is_dropped_without_an_error() {
    let reply = Reply::Text(vec!["Hello".into()]);
    let fake = FakeProvider::start(Wire::OpenAi, &["m1", "m2"], reply).await.unwrap();
    fake.thinks("Weighing it.");
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "openai", Some("p"), Some(KEY)).await;
    let answer = client.complete(&ask(Some("m1")), |_| {}, pending()).await.unwrap();
    let elsewhere = json!({ "provider": "q", "model": "m2", "reasoning": "Forged." });
    let echoes = [answer.echo.clone(), Some(elsewhere.to_string()), Some("not json".into())];
    for echo in echoes {
        let mut params = followed(CompleteResult { echo, ..answer.clone() });
        params.model = Some("m2".into());
        client.complete(&params, |_| {}, pending()).await.unwrap();
        let sent = last_body(&fake);
        let said = json!({ "role": "assistant", "content": "Hello" });
        assert_eq!(sent.pointer("/messages/1"), Some(&said), "{sent}");
    }
}

#[tokio::test]
async fn session_complete_empty_answer_in_the_conversation_is_left_out_of_the_request() {
    // Anthropic refuses an assistant message with no content.
    let fake = FakeProvider::start(Wire::Anthropic, &["a"], Reply::Text(vec!["Hello".into()]))
        .await
        .unwrap();
    let (_daemon, mut client, fake) =
        connected_daemon_through(fake, "anthropic", Some("one"), Some(KEY)).await;
    let empty = CompleteResult {
        provider: "one".into(),
        model: "a".into(),
        text: String::new(),
        no_tools: false,
        echo: None,
    };
    client.complete(&followed(empty), |_| {}, pending()).await.unwrap();
    let expected = json!([
        { "role": "user", "content": "hello" },
        { "role": "user", "content": "and?" }
    ]);
    assert_eq!(last_body(&fake)["messages"], expected);
}
