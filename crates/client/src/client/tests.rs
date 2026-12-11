use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use synevyr_protocol::message::encode;
use synevyr_protocol::methods::{ChatMessage, CompleteParams, Role};
use synevyr_protocol::{ErrorCode, Message, Notification, Request, RequestId, Response, RpcError};
use tokio::io::DuplexStream;
use tokio_util::codec::{Framed, LinesCodec};

use super::Client;
use crate::ClientError;

/// The daemon's end of an in-memory connection, driven line by line by the test.
pub(super) struct Script(pub(super) Framed<DuplexStream, LinesCodec>);

impl Script {
    pub(super) async fn read(&mut self) -> Message {
        Message::parse(&self.0.next().await.unwrap().unwrap()).unwrap()
    }

    pub(super) async fn request(&mut self) -> Request {
        match self.read().await {
            Message::Request(request) => request,
            other @ (Message::Notification(_) | Message::Response(_)) => {
                panic!("expected a request, got {other:?}")
            }
        }
    }

    pub(super) async fn write(&mut self, message: &impl serde::Serialize) {
        self.0.send(encode(message).unwrap().trim_end().to_owned()).await.unwrap();
    }

    async fn agree(&mut self) {
        let hello = self.request().await;
        assert_eq!(hello.method, "protocol.version");
        let agreed = json!({"version": {"major": 1, "minor": 0}, "daemon": "9.9.9"});
        self.write(&Response::ok(hello.id, agreed)).await;
    }
}

pub(super) async fn connected() -> (tokio::task::JoinHandle<Client>, Script) {
    let (ours, theirs) = tokio::io::duplex(64 * 1024);
    let client = tokio::spawn(async move { Client::over(Box::new(ours), "test/1").await.unwrap() });
    let mut script = Script(Framed::new(theirs, LinesCodec::new()));
    script.agree().await;
    (client, script)
}

pub(super) fn hello_params() -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage { role: Role::User, content: "hi".into(), echo: None }],
        playbook: None,
        conversation: None,
        workspace: Some(1),
    }
}

#[tokio::test]
async fn call_line_longer_than_any_message_is_refused_not_buffered() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move { client.status().await });
    let _ = script.request().await;
    let huge = "x".repeat(synevyr_protocol::message::MAX_LINE + 1);
    script.0.send(huge).await.unwrap();
    assert!(matches!(call.await.unwrap(), Err(crate::ClientError::Io(_))));
}

#[tokio::test]
async fn over_negotiates_first_and_records_the_daemon_version() {
    let (client, _script) = connected().await;
    assert_eq!(client.await.unwrap().version().daemon, "9.9.9");
}

#[tokio::test]
async fn over_daemon_refusing_every_version_is_an_rpc_error() {
    let (ours, theirs) = tokio::io::duplex(4096);
    let client = tokio::spawn(async move { Client::over(Box::new(ours), "test/1").await });
    let mut script = Script(Framed::new(theirs, LinesCodec::new()));
    let hello = script.request().await;
    let refusal = RpcError::new(ErrorCode::VERSION_UNSUPPORTED, "update");
    script.write(&Response::err(Some(hello.id), refusal)).await;
    let error = client.await.unwrap().err().unwrap();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::VERSION_UNSUPPORTED));
}

#[tokio::test]
async fn call_skips_messages_for_other_requests() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move { client.status().await });
    let request = script.request().await;
    script.write(&Notification::new("session.delta", json!({"request": 99, "text": "x"}))).await;
    script.write(&Response::ok(RequestId::Number(99), json!({}))).await;
    let status = json!({"daemon": "1", "protocol": {"major": 1, "minor": 0}, "uptime_seconds": 3, "providers": 0});
    script.write(&Response::ok(request.id, status)).await;
    assert_eq!(call.await.unwrap().unwrap().uptime_seconds, 3);
}

#[tokio::test]
async fn complete_passes_only_this_requests_deltas_then_returns_the_result() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        let mut seen = String::new();
        let result =
            client.complete(&hello_params(), |t| seen.push_str(t), std::future::pending()).await;
        (result, seen)
    });
    let request = script.request().await;
    let RequestId::Number(n) = request.id else { panic!("numeric ids") };
    for (id, text) in [(n, "Hel"), (n + 50, "other"), (n, "lo")] {
        script
            .write(&Notification::new("session.delta", json!({"request": id, "text": text})))
            .await;
    }
    let done = json!({"provider": "p", "model": "m", "text": "Hello"});
    script.write(&Response::ok(request.id, done)).await;
    let (result, seen) = call.await.unwrap();
    assert_eq!(result.unwrap().text, "Hello");
    assert_eq!(seen, "Hello");
}

#[tokio::test]
async fn complete_cancel_sends_cancel_for_this_request_and_returns_the_daemons_answer() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let call = tokio::spawn(async move {
        client.complete(&hello_params(), |_| {}, async { stopped.await.unwrap_or(()) }).await
    });
    let request = script.request().await;
    stop.send(()).unwrap();
    let Message::Notification(cancel) = script.read().await else { panic!("expected $/cancel") };
    assert_eq!(cancel.method, "$/cancel");
    assert_eq!(cancel.params, json!({"id": serde_json::to_value(&request.id).unwrap()}));
    let error = RpcError::new(ErrorCode::CANCELLED, "Cancelled before it finished.");
    script.write(&Response::err(Some(request.id), error)).await;
    let error = call.await.unwrap().unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::CANCELLED));
}

#[tokio::test]
async fn call_error_the_daemon_could_not_address_is_the_calls_error_not_closed() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move { client.status().await });
    let _ = script.request().await;
    let refusal = RpcError::new(ErrorCode::INVALID_REQUEST, "Line is longer than allowed.");
    script.write(&Response::err(None, refusal)).await;
    drop(script);
    let error = call.await.unwrap().unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::INVALID_REQUEST), "{error}");
}

#[tokio::test]
async fn complete_error_the_daemon_could_not_address_ends_the_stream_with_it() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        client.complete(&hello_params(), |_| {}, std::future::pending()).await
    });
    let _ = script.request().await;
    let refusal = RpcError::new(ErrorCode::INVALID_REQUEST, "Line is longer than allowed.");
    script.write(&Response::err(None, refusal)).await;
    drop(script);
    let error = call.await.unwrap().unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::INVALID_REQUEST), "{error}");
}

#[tokio::test]
async fn call_daemon_hanging_up_is_closed() {
    let (client, script) = connected().await;
    let mut client = client.await.unwrap();
    drop(script);
    assert!(matches!(client.status().await, Err(ClientError::Closed)));
}

#[tokio::test]
async fn connect_with_no_daemon_says_how_to_start_one() {
    let folder = tempfile::tempdir().unwrap();
    let home = synevyr_protocol::Home::at(folder.path().join("home"));
    let error = Client::connect(&home, "test/1").await.err().unwrap();
    assert!(matches!(error, ClientError::NotRunning { .. }), "{error}");
    let message = error.to_string();
    assert!(message.contains("Synevyr app"), "{message}");
    synevyr_testkit::assert_names_no_command(&message);
}
