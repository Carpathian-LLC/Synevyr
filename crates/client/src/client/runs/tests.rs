use std::future::pending;

use serde_json::{Value, json};
use synevyr_protocol::methods::{ApproveRunParams, RunPlaybookParams, RunWorkflowParams};
use synevyr_protocol::{ErrorCode, Message, Notification, RequestId, Response, RpcError};

use super::super::tests::connected;

/// Run 7 as the daemon answers with it.
fn summary() -> Value {
    json!({"id": 7, "playbook": "draft", "controller": "test/1", "status": "running",
        "steps_done": 0, "steps_total": 1, "error": null, "started_at": 1, "finished_at": null})
}

/// Run 7 with no steps, as `run.changed` carries it for request `request`.
fn queued(request: &RequestId) -> Notification {
    let mut run = summary();
    run["input"] = json!("x");
    run["steps"] = json!([]);
    Notification::new("run.changed", json!({"request": request, "run": run}))
}

#[tokio::test]
async fn steer_run_shows_the_run_once_queued_and_returns_it_once_the_daemon_answers() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        let mut seen = Vec::new();
        let steered =
            client.steer_run(7, "Cite sources.", |run| seen.push(run.summary.id), pending()).await;
        (steered, seen)
    });
    let request = script.request().await;
    assert_eq!(request.method, "run.steer");
    assert_eq!(request.params, json!({"run": 7, "instruction": "Cite sources."}));
    script.write(&queued(&request.id)).await;
    script.write(&Response::ok(request.id, summary())).await;
    let (steered, seen) = call.await.unwrap();
    assert_eq!((steered.unwrap().id, seen), (7, vec![7]));
}

#[tokio::test]
async fn steer_run_cancel_sends_cancel_for_this_request_and_returns_the_daemons_answer() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let call = tokio::spawn(async move {
        let cancel = async { stopped.await.unwrap_or(()) };
        client.steer_run(7, "Cite sources.", |_| {}, cancel).await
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
async fn run_playbook_sends_the_turn_limit() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let params = RunPlaybookParams {
        playbook: "draft".into(),
        play: None,
        input: "x".into(),
        max_turns: Some(5),
        workspace: None,
        automatic: vec![],
    };
    let call = tokio::spawn(async move { client.run_playbook(&params).await });
    let request = script.request().await;
    assert_eq!(request.method, "playbook.run");
    assert_eq!(request.params, json!({"playbook": "draft", "input": "x", "max_turns": 5}));
    script.write(&Response::ok(request.id, summary())).await;
    assert_eq!(call.await.unwrap().unwrap().id, 7);
}

#[tokio::test]
async fn run_workflow_sends_the_workspace_and_whether_every_box_runs_automatically() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let params = RunWorkflowParams {
        workspace: 2,
        workflow: "Audit".into(),
        input: "x".into(),
        automatic: true,
        max_turns: None,
    };
    let call = tokio::spawn(async move { client.run_workflow(&params).await });
    let request = script.request().await;
    assert_eq!(request.method, "workflow.run");
    let sent = json!({"workspace": 2, "workflow": "Audit", "input": "x", "automatic": true});
    assert_eq!(request.params, sent);
    script.write(&Response::ok(request.id, summary())).await;
    assert_eq!(call.await.unwrap().unwrap().id, 7);
}

#[tokio::test]
async fn decide_run_sends_standing_and_approve_run_leaves_it_out() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        let standing = ApproveRunParams { run: 7, approve: true, standing: true };
        client.decide_run(&standing).await.unwrap();
        client.approve_run(7, true).await
    });
    let request = script.request().await;
    assert_eq!(request.params, json!({"run": 7, "approve": true, "standing": true}));
    script.write(&Response::ok(request.id, summary())).await;
    let request = script.request().await;
    assert_eq!(request.params, json!({"run": 7, "approve": true}));
    script.write(&Response::ok(request.id, summary())).await;
    assert_eq!(call.await.unwrap().unwrap().id, 7);
}

#[tokio::test]
async fn runs_sends_the_workspace_and_leaves_it_out_when_absent() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call = tokio::spawn(async move {
        let scoped = client.runs(None, Some(4)).await;
        (scoped, client.runs(None, None).await)
    });
    for expected in [Some(json!(4)), None] {
        let request = script.request().await;
        assert_eq!(request.method, "run.list");
        assert_eq!(request.params.get("workspace").cloned(), expected);
        script.write(&Response::ok(request.id, json!({"runs": []}))).await;
    }
    let (scoped, every) = call.await.unwrap();
    assert!(scoped.unwrap().runs.is_empty() && every.unwrap().runs.is_empty());
}

#[tokio::test]
async fn delete_run_and_clear_runs_send_the_run_and_the_workspace() {
    let (client, mut script) = connected().await;
    let mut client = client.await.unwrap();
    let call =
        tokio::spawn(async move { (client.delete_run(3).await, client.clear_runs(5).await) });
    let request = script.request().await;
    assert_eq!((request.method.as_str(), &request.params), ("run.delete", &json!({"run": 3})));
    script.write(&Response::ok(request.id, Value::Null)).await;
    let request = script.request().await;
    assert_eq!((request.method.as_str(), &request.params), ("run.clear", &json!({"workspace": 5})));
    script.write(&Response::ok(request.id, Value::Null)).await;
    let (deleted, cleared) = call.await.unwrap();
    assert!(deleted.is_ok() && cleared.is_ok());
}
