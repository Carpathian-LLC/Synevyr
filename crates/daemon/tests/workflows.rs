//! Conformance: saving workflows, running them, approvals, cancelling, and watching a run.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use synevyr_client::Client;
use synevyr_daemon::state::{INTERRUPTED, Store};
use synevyr_daemon::{Daemon, DaemonError, MemoryStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    RunInfo, RunStatus, SaveWorkflowParams, StepKind, StepSpec, StepStatus, WorkflowSpec,
};
use synevyr_testkit::{FakeProvider, Reply, TestDaemon, code, connected_daemon, refusal, watched};

/// Far longer than an approval takes to land; reached only when `run.approve` never answers.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

fn model(name: &str, instruction: &str) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Model,
        model: None,
        instruction: instruction.into(),
        playbook: None,
    }
}

fn approval(name: &str) -> StepSpec {
    StepSpec {
        name: name.into(),
        kind: StepKind::Approval,
        model: None,
        instruction: String::new(),
        playbook: None,
    }
}

/// A save of a new workflow called `review` with `steps`.
fn workflow(steps: Vec<StepSpec>) -> SaveWorkflowParams {
    let workflow =
        WorkflowSpec { name: "review".into(), description: "Reviews a draft".into(), steps };
    SaveWorkflowParams { workflow, replaces: None }
}

fn statuses(run: &RunInfo) -> Vec<StepStatus> {
    run.steps.iter().map(|step| step.status).collect()
}

/// Watches run `run` until its first step has streamed `partial`, then stops watching.
async fn until_streamed(client: &mut Client, run: u64, partial: &str) {
    let (streaming, started) = tokio::sync::oneshot::channel::<()>();
    let mut streaming = Some(streaming);
    let on_change = |info: &RunInfo| {
        if info.steps.first().is_some_and(|step| step.output == partial)
            && let Some(streaming) = streaming.take()
        {
            let _ = streaming.send(());
        }
    };
    let watch = client.watch_run(run, on_change, async {
        let _ = started.await;
    });
    assert_eq!(code(watch.await), ErrorCode::CANCELLED);
}

/// A daemon with a run of Draft, Check and Send, waiting at Check on the "draft" Draft wrote,
/// and the fake provider that wrote it.
async fn waiting_at_check() -> (TestDaemon, u64, FakeProvider) {
    let (daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    let steps = vec![model("Draft", "Write it."), approval("Check"), model("Send", "Send it.")];
    client.save_workflow(&workflow(steps)).await.unwrap();
    let run = client.run_workflow("review", "the brief").await.unwrap();
    assert_eq!(watched(&mut client, run.id).await.summary.status, RunStatus::Waiting);
    (daemon, run.id, fake)
}

#[tokio::test]
async fn workflow_run_feeds_each_steps_output_into_the_next_and_succeeds() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["out".into()])).await;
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
    let bodies = fake.completions();
    assert_eq!(bodies[0]["messages"][0]["content"], "Write it.");
    assert_eq!(bodies[0]["messages"][1]["content"], "the brief");
    assert_eq!(bodies[1]["messages"][1]["content"], "out");
}

#[tokio::test]
async fn watch_run_streams_each_change_before_answering() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let mut seen = Vec::new();
    let last = client.watch_run(run.id, |r| seen.push(r.summary.status), pending()).await.unwrap();
    assert_eq!(seen.last(), Some(&RunStatus::Succeeded));
    assert_eq!(last.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn approval_step_waits_then_approve_lets_the_run_finish() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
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
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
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
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    assert_eq!(code(client.approve_run(run.id, true).await), ErrorCode::RUN_NOT_WAITING);
}

#[tokio::test]
async fn run_cancel_while_a_model_streams_stops_the_provider_and_the_run() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["partial".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", ""), model("Send", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    until_streamed(&mut client, run.id, "partial").await;
    let cancelled = client.cancel_run(run.id).await.unwrap();
    assert_eq!(cancelled.status, RunStatus::Cancelled);
    let info = client.run(run.id).await.unwrap();
    assert_eq!(statuses(&info), [StepStatus::Failed, StepStatus::Skipped]);
    fake.hung_up().await;
}

#[tokio::test]
async fn run_cancel_of_a_finished_run_leaves_it_as_it_is() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    watched(&mut client, run.id).await;
    assert_eq!(client.cancel_run(run.id).await.unwrap().status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_failing_step_fails_the_run_naming_the_step() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Status(500, "boom".into())).await;
    client.save_workflow(&workflow(vec![model("Draft", ""), model("Send", "")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    let failed = watched(&mut client, run.id).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    assert!(failed.summary.error.as_deref().unwrap().starts_with("Draft: "));
    assert_eq!(statuses(&failed), [StepStatus::Failed, StepStatus::Skipped]);
}

#[tokio::test]
async fn workflow_list_shows_the_last_run_and_runs_list_filters() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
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
async fn workflow_run_with_blank_input_points_at_the_input_and_starts_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&workflow(vec![approval("Approve")])).await.unwrap();
    let error = client.run_workflow("review", " \n ").await.unwrap_err();
    let refused = error.rpc().unwrap();
    assert_eq!((refused.code, refused.field()), (ErrorCode::INVALID_PARAMS, Some("/input")));
    assert_eq!(client.runs(None).await.unwrap().runs, []);
}

#[tokio::test]
async fn workflow_save_with_no_steps_is_invalid_params() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.save_workflow(&workflow(Vec::new())).await), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn workflow_save_with_a_blank_step_name_points_at_that_step_in_the_error_data() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let spec = workflow(vec![model("Draft", ""), model(" ", "")]);
    let error = client.save_workflow(&spec).await.unwrap_err();
    let refused = error.rpc().unwrap();
    assert_eq!((refused.code, refused.field()), (ErrorCode::INVALID_PARAMS, Some("/steps/1/name")));
}

/// `save` made an edit of the workflow saved as `replaces`.
fn editing(replaces: &str, save: SaveWorkflowParams) -> SaveWorkflowParams {
    SaveWorkflowParams { replaces: Some(replaces.into()), ..save }
}

/// A save of a new workflow called `name` with one approval step called `step`.
fn approving(name: &str, step: &str) -> SaveWorkflowParams {
    let mut save = workflow(vec![approval(step)]);
    save.workflow.name = name.into();
    save
}

/// Each saved workflow's name and its first step's name, by workflow name.
async fn saved(client: &mut Client) -> Vec<(String, String)> {
    let workflows = client.workflows().await.unwrap().workflows;
    workflows.into_iter().map(|w| (w.name, w.steps.first().unwrap().name.clone())).collect()
}

fn pair(workflow: &str, step: &str) -> (String, String) {
    (workflow.into(), step.into())
}

#[tokio::test]
async fn workflow_save_new_with_a_name_another_workflow_holds_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("review", "First")).await.unwrap();
    let again = client.save_workflow(&approving("review", "Second")).await;
    assert_eq!(refusal(again), (ErrorCode::WORKFLOW_EXISTS, Some("/name".into())));
    assert_eq!(saved(&mut client).await, [pair("review", "First")]);
}

#[tokio::test]
async fn workflow_save_renaming_onto_a_name_another_workflow_holds_is_refused_and_keeps_both() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("draft", "Draft")).await.unwrap();
    client.save_workflow(&approving("review", "Review")).await.unwrap();
    let renamed = client.save_workflow(&editing("draft", approving("review", "Moved"))).await;
    assert_eq!(refusal(renamed), (ErrorCode::WORKFLOW_EXISTS, Some("/name".into())));
    assert_eq!(saved(&mut client).await, [pair("draft", "Draft"), pair("review", "Review")]);
}

#[tokio::test]
async fn workflow_save_renaming_to_a_free_name_moves_the_workflow() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("draft", "Draft")).await.unwrap();
    client.save_workflow(&editing("draft", approving("review", "Draft"))).await.unwrap();
    assert_eq!(saved(&mut client).await, [pair("review", "Draft")]);
}

/// The workflow an edit names may be gone, removed from another window meanwhile. The save
/// keeps the user's work as a new workflow, and there's nothing of the old one to delete.
#[tokio::test]
async fn workflow_save_replacing_a_workflow_that_is_not_saved_saves_it_and_deletes_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("draft", "Draft")).await.unwrap();
    client.save_workflow(&editing("gone", approving("review", "Review"))).await.unwrap();
    assert_eq!(saved(&mut client).await, [pair("draft", "Draft"), pair("review", "Review")]);
}

#[tokio::test]
async fn workflow_save_editing_under_the_same_name_replaces_its_steps() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("review", "First")).await.unwrap();
    client.save_workflow(&editing("review", approving("review", "Second"))).await.unwrap();
    assert_eq!(saved(&mut client).await, [pair("review", "Second")]);
}

/// The saved name was trimmed, so `replaces` is trimmed the same way before it's looked up.
#[tokio::test]
async fn workflow_save_with_replaces_padded_by_spaces_edits_that_workflow() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_workflow(&approving("draft", "Draft")).await.unwrap();
    client.save_workflow(&editing(" draft ", approving("review", "Draft"))).await.unwrap();
    assert_eq!(saved(&mut client).await, [pair("review", "Draft")]);
}

/// `replaces` can only find a name already saved, so a name saved before the daemon refused
/// a hidden character in one can still be edited and renamed.
#[tokio::test]
async fn workflow_save_replacing_a_name_saved_with_a_bidi_override_renames_it_to_a_clean_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let old = "draft\u{202e}";
    let store = Store::open(&daemon.home().state_file()).unwrap();
    store.save_workflow_over(approving(old, "Draft").workflow, None).await.unwrap();
    client.save_workflow(&editing(old, approving("draft", "Draft"))).await.unwrap();
    assert_eq!(saved(&mut client).await, [pair("draft", "Draft")]);
}

#[tokio::test]
async fn workflow_save_with_a_blank_replaces_is_refused_at_replaces_and_saves_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let blank = client.save_workflow(&editing("  ", approving("review", "Review"))).await;
    assert_eq!(refusal(blank), (ErrorCode::INVALID_PARAMS, Some("/replaces".into())));
    assert_eq!(saved(&mut client).await, []);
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
async fn a_run_waiting_when_the_daemon_stops_is_approved_after_restart_and_runs_its_last_step() {
    let (daemon, run, fake) = waiting_at_check().await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.run(run).await.unwrap().summary.status, RunStatus::Waiting);
    client.approve_run(run, true).await.unwrap();
    let done = watched(&mut client, run).await;
    assert_eq!(statuses(&done), [StepStatus::Done; 3]);
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let messages = &fake.completions()[1]["messages"];
    let sent = (messages[0]["content"].as_str(), messages[1]["content"].as_str());
    assert_eq!(sent, (Some("Send it."), Some("draft")));
}

#[tokio::test]
async fn a_run_waiting_when_the_daemon_stops_is_rejected_after_restart_and_fails() {
    let (daemon, run, fake) = waiting_at_check().await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.approve_run(run, false).await.unwrap().status, RunStatus::Failed);
    let info = client.run(run).await.unwrap();
    assert_eq!(info.summary.error.as_deref(), Some("Rejected at Check."));
    assert_eq!(statuses(&info), [StepStatus::Done, StepStatus::Failed, StepStatus::Skipped]);
    assert_eq!(fake.completions().len(), 1);
}

#[tokio::test]
async fn run_cancel_after_restart_stops_a_run_left_waiting() {
    let (daemon, run, _fake) = waiting_at_check().await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.cancel_run(run).await.unwrap().status, RunStatus::Cancelled);
}

#[tokio::test]
async fn a_run_in_a_model_step_when_the_daemon_stops_fails_as_interrupted() {
    let (daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["partial".into()])).await;
    client.save_workflow(&workflow(vec![model("Draft", ""), approval("Check")])).await.unwrap();
    let run = client.run_workflow("review", "x").await.unwrap();
    until_streamed(&mut client, run.id, "partial").await;
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let info = daemon.client().await.unwrap().run(run.id).await.unwrap();
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
    assert_eq!(statuses(&info), [StepStatus::Failed, StepStatus::Skipped]);
}
