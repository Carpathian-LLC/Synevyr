use futures_util::StreamExt;
use serde_json::{Value, json};
use synevyr_protocol::methods::{CallStatus, CompleteResult, ToolCallInfo};
use synevyr_protocol::{Message, Notification, Request, RequestId, Response};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use super::super::Client;
use super::super::tests::{Script, connected, hello_params};
use crate::ClientError;

/// A `session.tool` notification for request `request`, of call `c-1` at `status`.
fn tool(request: &RequestId, status: &str) -> Notification {
    let call = json!({"id": "c-1", "tool": "web.fetch", "grade": "G2",
        "arguments": {"url": "https://example.com"}, "status": status, "result": null});
    Notification::new("session.tool", json!({"request": request, "call": call}))
}

fn delta(request: &RequestId) -> Notification {
    Notification::new("session.delta", json!({"request": request, "text": "Fetched."}))
}

fn answer() -> Value {
    json!({"provider": "p", "model": "m", "text": "Fetched."})
}

/// A conversation running on its own task, and the test's handles on it.
struct Talk {
    /// Each status `on_call` was shown, in order.
    statuses: mpsc::UnboundedReceiver<CallStatus>,
    /// Each piece of the reply `on_delta` got.
    deltas: mpsc::UnboundedReceiver<String>,
    /// Decides the first call `on_call` was shown.
    approve: oneshot::Sender<bool>,
    /// Resolves the conversation's `cancel`.
    stop: oneshot::Sender<()>,
    /// The conversation's outcome.
    call: JoinHandle<Result<CompleteResult, ClientError>>,
}

fn converse(mut client: Client) -> Talk {
    let (status_tx, statuses) = mpsc::unbounded_channel();
    let (delta_tx, deltas) = mpsc::unbounded_channel();
    let (approve, approval) = oneshot::channel::<bool>();
    let (stop, stopped) = oneshot::channel::<()>();
    let call = tokio::spawn(async move {
        let mut approval = Some(approval);
        let on_call = move |call: &ToolCallInfo| {
            let _ = status_tx.send(call.status);
            approval.take().map(|approval| async move { approval.await.unwrap_or(false) })
        };
        let on_delta = move |text: &str| drop(delta_tx.send(text.to_owned()));
        let cancel = async { stopped.await.unwrap_or(()) };
        client.converse(&hello_params(), on_delta, on_call, cancel).await
    });
    Talk { statuses, deltas, approve, stop, call }
}

/// The next request, which must be a `tool.decide`.
async fn decision(script: &mut Script) -> Request {
    let decide = script.request().await;
    assert_eq!(decide.method, "tool.decide");
    decide
}

#[tokio::test]
async fn converse_sends_the_decision_on_a_waiting_call_and_shows_every_change() {
    let (client, mut script) = connected().await;
    let mut talk = converse(client.await.unwrap());
    let request = script.request().await;
    script.write(&tool(&request.id, "waiting")).await;
    assert_eq!(talk.statuses.recv().await, Some(CallStatus::Waiting));
    talk.approve.send(true).unwrap();
    let decide = decision(&mut script).await;
    assert_eq!(decide.params, json!({"call": "c-1", "approve": true}));
    script.write(&tool(&request.id, "running")).await;
    script.write(&Response::ok(decide.id, json!({}))).await;
    script.write(&tool(&request.id, "done")).await;
    script.write(&Response::ok(request.id, answer())).await;
    assert_eq!(talk.call.await.unwrap().unwrap().text, "Fetched.");
    let mut later = Vec::new();
    while let Some(status) = talk.statuses.recv().await {
        later.push(status);
    }
    assert_eq!(later, [CallStatus::Running, CallStatus::Done]);
    drop(talk.stop);
}

#[tokio::test]
async fn converse_drops_a_decision_whose_call_stopped_waiting_and_ignores_other_requests() {
    let (client, mut script) = connected().await;
    let mut talk = converse(client.await.unwrap());
    let request = script.request().await;
    let RequestId::Number(n) = request.id else { panic!("numeric ids") };
    script.write(&tool(&RequestId::Number(n + 50), "running")).await;
    script.write(&tool(&request.id, "waiting")).await;
    script.write(&tool(&request.id, "stopped")).await;
    assert_eq!(talk.statuses.recv().await, Some(CallStatus::Waiting));
    assert_eq!(talk.statuses.recv().await, Some(CallStatus::Stopped));
    let _ = talk.approve.send(true);
    script.write(&delta(&request.id)).await;
    assert!(talk.deltas.recv().await.is_some());
    script.write(&Response::ok(request.id, answer())).await;
    assert!(talk.call.await.unwrap().is_ok());
    assert!(script.0.next().await.is_none(), "the client sent a decision for a stopped call");
    drop(talk.stop);
}

#[tokio::test]
async fn converse_cancel_drops_the_pending_decision_and_sends_cancel() {
    let (client, mut script) = connected().await;
    let mut talk = converse(client.await.unwrap());
    let request = script.request().await;
    script.write(&tool(&request.id, "waiting")).await;
    assert_eq!(talk.statuses.recv().await, Some(CallStatus::Waiting));
    talk.stop.send(()).unwrap();
    let Message::Notification(cancel) = script.read().await else { panic!("expected $/cancel") };
    assert_eq!(cancel.method, "$/cancel");
    let _ = talk.approve.send(true);
    script.write(&delta(&request.id)).await;
    assert!(talk.deltas.recv().await.is_some());
    script.write(&Response::ok(request.id, answer())).await;
    assert!(talk.call.await.unwrap().is_ok());
    assert!(script.0.next().await.is_none(), "the client sent a decision after cancelling");
}

#[tokio::test]
async fn complete_declines_every_call_that_waits() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        client.complete(&hello_params(), |_| {}, std::future::pending()).await
    });
    let request = script.request().await;
    script.write(&tool(&request.id, "waiting")).await;
    let decide = decision(&mut script).await;
    assert_eq!(decide.params, json!({"call": "c-1", "approve": false}));
    script.write(&tool(&request.id, "declined")).await;
    script.write(&Response::ok(request.id, answer())).await;
    assert_eq!(call.await.unwrap().unwrap().text, "Fetched.");
}
