//! Conformance: saving workflows, running them, approvals, cancelling, and watching a run.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Daemon, DaemonError, MemoryStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AddProviderParams, RunInfo, RunStatus, StepKind, StepSpec, StepStatus, Wire, WorkflowSpec,
};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon};

/// Far longer than an approval takes to land; reached only when `run.approve` never answers.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

fn model(name: &str, instruction: &str) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Model,
        model: None,
        instruction: instruction.into(),
    }
}

fn approval(name: &str) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Approval,
        model: None,
        instruction: String::new(),
    }
}

fn workflow(steps: Vec<StepSpec>) -> WorkflowSpec {
    WorkflowSpec { name: "review".into(), description: "Reviews a draft".into(), steps }
}

async fn connected(daemon: &TestDaemon, reply: Reply) -> (Client, FakeProvider) {
    let fake = FakeProvider::start(Wire::OpenAi, &["m1"], reply).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let params = AddProviderParams {
        catalog: "ollama".into(),
        name: None,
        base_url: Some(fake.base_url()),
        api_key: None,
    };
    client.add_provider(&params).await.unwrap();
    (client, fake)
}

async fn watched(client: &mut Client, run: u64) -> RunInfo {
    client.watch_run(run, |_| {}, pending()).await.unwrap()
}

fn code<T: std::fmt::Debug>(result: Result<T, ClientError>) -> ErrorCode {
    result.unwrap_err().rpc().map(|e| e.code).unwrap()
}

fn statuses(run: &RunInfo) -> Vec<StepStatus> {
    run.steps.iter().map(|step| step.status).collect()
}

#[tokio::test]
async fn workflow_run_feeds_each_steps_output_into_the_next_and_succeeds() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, fake) = connected(&daemon, Reply::Text(vec!["out".into()])).await;
    let steps = vec![model("Draft", "Write it."), model("Polish", "Tighten it.")];
    client.save_workflow(&workflow(steps)).await.unwrap();
    let run = client.run_workflow("review", "the brief").await.unwrap();
    assert_eq!(run.controller, "synevyr-testkit/0");
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(statuses(&done), [StepStatus::Done, StepStatus::Done]);
    assert_eq!(
        (done.steps[1].provider.as_deref(), done.steps[1].model.as_deref()),
        (Some("ollama"), Some("m1"))
    );
    let bodies: Vec<_> =
        fake.requests().into_iter().filter(|r| r.method == "POST").map(|r| r.body).collect();
    assert_eq!(bodies[0]["messages"][0]["content"], "Write it.");
    assert_eq!(bodies[0]["messages"][1]["content"], "the brief");
    assert_eq!(bodies[1]["messages"][1]["content"], "out");
}

#[tokio::test]
async fn watch_run_streams_each_change_before_answering() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let mut seen = Vec::new();
    let last = client.watch_run(run.id, |r| seen.push(r.summary.status), pending()).await.unwrap();
    assert_eq!(seen.last(), Some(&RunStatus::Succeeded));
    assert_eq!(last.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn approval_step_waits_then_approve_lets_the_run_finish() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["draft".into()])).await;
    let steps = vec![model("Draft", ""), approval("Check"), model("Send", "")];
    client.save_workflow(&workflow(steps)).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let waiting = watched(&mut client, run.id).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    assert_eq!(statuses(&waiting), [StepStatus::Done, StepStatus::Waiting, StepStatus::Pending]);
    assert_eq!(waiting.steps[1].output, "");
    client.approve_run(run.id, true).await.unwrap();
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(done.steps[1].output, "draft");
}

#[tokio::test]
async fn approval_rejected_fails_the_run_and_skips_the_rest() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["draft".into()])).await;
    let steps = vec![model("Draft", ""), approval("Check"), model("Send", "")];
    client.save_workflow(&workflow(steps)).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    let rejected = client.approve_run(run.id, false).await.unwrap();
    assert_eq!(rejected.status, RunStatus::Failed);
    let info = client.run(run.id).await.unwrap();
    assert_eq!(info.summary.error.as_deref(), Some("Rejected at Check."));
    assert_eq!(statuses(&info), [StepStatus::Done, StepStatus::Failed, StepStatus::Skipped]);
}

#[tokio::test]
async fn run_approve_when_nothing_waits_is_run_not_waiting() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    assert_eq!(code(client.approve_run(run.id, true).await), ErrorCode::RUN_NOT_WAITING);
}

#[tokio::test]
async fn run_cancel_while_a_model_streams_stops_the_provider_and_the_run() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, fake) = connected(&daemon, Reply::Hold(vec!["partial".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", ""), model("Send", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let (streaming, started) = tokio::sync::oneshot::channel::<()>();
    let mut streaming = Some(streaming);
    let on_change = |info: &RunInfo| {
        if info.steps[0].output == "partial"
            && let Some(streaming) = streaming.take()
        {
            let _ = streaming.send(());
        }
    };
    let watch = client.watch_run(run.id, on_change, async {
        let _ = started.await;
    });
    assert_eq!(code(watch.await), ErrorCode::CANCELLED);
    let cancelled = client.cancel_run(run.id).await.unwrap();
    assert_eq!(cancelled.status, RunStatus::Cancelled);
    let info = client.run(run.id).await.unwrap();
    assert_eq!(statuses(&info), [StepStatus::Failed, StepStatus::Skipped]);
    fake.hung_up().await;
}

#[tokio::test]
async fn run_cancel_of_a_finished_run_leaves_it_as_it_is() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    assert_eq!(client.cancel_run(run.id).await.unwrap().status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_failing_step_fails_the_run_naming_the_step() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Status(500, "boom".into())).await;
    client.save_workflow(&workflow(vec![model("Draft", ""), model("Send", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let failed = watched(&mut client, run.id).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    assert!(failed.summary.error.as_deref().unwrap().starts_with("Draft: "));
    assert_eq!(statuses(&failed), [StepStatus::Failed, StepStatus::Skipped]);
}

#[tokio::test]
async fn workflow_list_shows_the_last_run_and_runs_list_filters() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    let listed = client.workflows().await.unwrap().workflows;
    assert_eq!(listed[0].last_run.as_ref().map(|r| r.id), Some(run.id));
    assert_eq!(client.runs(Some("review")).await.unwrap().runs.len(), 1);
    assert_eq!(client.runs(Some("other")).await.unwrap().runs, []);
}

#[tokio::test]
async fn unknown_workflows_and_runs_have_their_own_errors() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.run_workflow("nope", "x").await), ErrorCode::WORKFLOW_NOT_FOUND);
    assert_eq!(code(client.remove_workflow("nope").await), ErrorCode::WORKFLOW_NOT_FOUND);
    assert_eq!(code(client.run(99).await), ErrorCode::RUN_NOT_FOUND);
    assert_eq!(code(client.cancel_run(99).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn workflow_save_with_no_steps_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.save_workflow(&workflow(Vec::new())).await), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn run_approve_with_another_approval_next_answers_once_its_own_step_is_done() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&workflow(vec![approval("First"), approval("Second")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    let approved = tokio::time::timeout(ANSWER_LIMIT, client.approve_run(run.id, true)).await;
    let approved = approved.expect("run.approve waited for the next approval as well").unwrap();
    assert_eq!(approved.steps_done, 1);
}

#[tokio::test]
async fn bind_second_daemon_on_a_served_home_leaves_its_runs_going() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&workflow(vec![approval("Check")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    let second = Daemon::bind(daemon.home(), Arc::new(MemoryStore::default())).await;
    assert!(matches!(second, Err(DaemonError::AlreadyRunning(_))));
    assert_eq!(client.run(run.id).await.unwrap().summary.status, RunStatus::Waiting);
    client.approve_run(run.id, true).await.unwrap();
    assert_eq!(watched(&mut client, run.id).await.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_run_waiting_when_the_daemon_stops_is_failed_after_restart() {
    let daemon = TestDaemon::start().await.unwrap();
    let (mut client, _fake) = connected(&daemon, Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![approval("Check")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let info = daemon.client().await.unwrap().run(run.id).await.unwrap();
    assert_eq!(info.summary.status, RunStatus::Failed);
    assert_eq!(info.summary.error.as_deref(), Some(synevyr_daemon::state::INTERRUPTED));
}
