//! Conformance: a run of a playbook's Plays, its approvals, cancelling it, watching it, and
//! what a daemon restart leaves of it.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use synevyr_client::Client;
use synevyr_daemon::state::INTERRUPTED;
use synevyr_daemon::{Daemon, DaemonError, MemoryStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{PlaySpec, RunInfo, RunStatus, StepStatus};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, at, code, connected_daemon, make_workspace, model_play,
    playbook_of, refusal, run_of, wait_play, watched,
};

/// Far longer than an approval takes to land; reached only when `run.approve` never answers.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// Saves the playbook `review` holding `plays`, and starts a run of all of them on `input`.
async fn started(client: &mut Client, plays: Vec<PlaySpec>, input: &str) -> u64 {
    client.save_playbook(&playbook_of("review", &[], plays)).await.unwrap();
    client.run_playbook(&run_of("review", input)).await.unwrap().id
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

/// Draft, Check and Send.
fn draft_check_send() -> Vec<PlaySpec> {
    vec![model_play("Draft", "Write it."), wait_play("Check"), model_play("Send", "Send it.")]
}

/// A daemon with a run of [`draft_check_send`], waiting at Check on the "draft" Draft wrote,
/// and the fake provider that wrote it.
async fn waiting_at_check() -> (TestDaemon, u64, FakeProvider) {
    let (daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    let run = started(&mut client, draft_check_send(), "the brief").await;
    assert_eq!(watched(&mut client, run).await.summary.status, RunStatus::Waiting);
    (daemon, run, fake)
}

#[tokio::test]
async fn playbook_run_feeds_each_plays_output_into_the_next_and_succeeds() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["out".into()])).await;
    let plays = vec![model_play("Draft", "Write it."), model_play("Polish", "Tighten it.")];
    client.save_playbook(&playbook_of("review", &[], plays)).await.unwrap();
    let run = client.run_playbook(&run_of("review", "the brief")).await.unwrap();
    assert_eq!(run.controller, "synevyr-testkit/0");
    let done = watched(&mut client, run.id).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(statuses(&done), [StepStatus::Done, StepStatus::Done]);
    assert_eq!(
        (done.steps[1].provider.as_deref(), done.steps[1].model.as_deref()),
        (Some("ollama"), Some("m1"))
    );
    let bodies = fake.completions();
    assert_eq!(bodies[0]["messages"][1]["content"], "Write it.");
    assert_eq!(bodies[0]["messages"][2]["content"], "the brief");
    assert_eq!(bodies[1]["messages"][2]["content"], "out");
}

#[tokio::test]
async fn watch_run_streams_each_change_before_answering() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    let run = started(&mut client, vec![model_play("Draft", "Write it.")], "x").await;
    let mut seen = Vec::new();
    let last = client.watch_run(run, |r| seen.push(r.summary.status), pending()).await.unwrap();
    assert_eq!(seen.last(), Some(&RunStatus::Succeeded));
    assert_eq!(last.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn wait_play_waits_then_approve_lets_the_run_finish() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    let run = started(&mut client, draft_check_send(), "x").await;
    let waiting = watched(&mut client, run).await;
    assert_eq!(waiting.summary.status, RunStatus::Waiting);
    assert_eq!(statuses(&waiting), [StepStatus::Done, StepStatus::Waiting, StepStatus::Pending]);
    assert_eq!(waiting.steps[1].output, "");
    client.approve_run(run, true).await.unwrap();
    let done = watched(&mut client, run).await;
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    assert_eq!(done.steps[1].output, "draft");
}

#[tokio::test]
async fn approval_rejected_fails_the_run_and_skips_the_rest() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["draft".into()])).await;
    let run = started(&mut client, draft_check_send(), "x").await;
    watched(&mut client, run).await;
    let rejected = client.approve_run(run, false).await.unwrap();
    assert_eq!(rejected.status, RunStatus::Failed);
    let info = client.run(run).await.unwrap();
    assert_eq!(info.summary.error.as_deref(), Some("Rejected at Check."));
    assert_eq!(statuses(&info), [StepStatus::Done, StepStatus::Failed, StepStatus::Skipped]);
}

#[tokio::test]
async fn run_approve_when_nothing_waits_is_run_not_waiting() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    let run = started(&mut client, vec![model_play("Draft", "Write it.")], "x").await;
    watched(&mut client, run).await;
    assert_eq!(code(client.approve_run(run, true).await), ErrorCode::RUN_NOT_WAITING);
}

#[tokio::test]
async fn run_cancel_while_a_model_streams_stops_the_provider_and_the_run() {
    let (_daemon, mut client, fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["partial".into()])).await;
    let plays = vec![model_play("Draft", "Write it."), model_play("Send", "Send it.")];
    let run = started(&mut client, plays, "x").await;
    until_streamed(&mut client, run, "partial").await;
    let cancelled = client.cancel_run(run).await.unwrap();
    assert_eq!(cancelled.status, RunStatus::Cancelled);
    let info = client.run(run).await.unwrap();
    assert_eq!(statuses(&info), [StepStatus::Failed, StepStatus::Skipped]);
    fake.hung_up().await;
}

#[tokio::test]
async fn run_cancel_of_a_finished_run_leaves_it_as_it_is() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    let run = started(&mut client, vec![model_play("Draft", "Write it.")], "x").await;
    watched(&mut client, run).await;
    assert_eq!(client.cancel_run(run).await.unwrap().status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_failing_play_fails_the_run_naming_the_play() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Status(500, "boom".into())).await;
    let plays = vec![model_play("Draft", "Write it."), model_play("Send", "Send it.")];
    let run = started(&mut client, plays, "x").await;
    let failed = watched(&mut client, run).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    assert!(failed.summary.error.as_deref().unwrap().starts_with("Draft: "));
    assert_eq!(statuses(&failed), [StepStatus::Failed, StepStatus::Skipped]);
}

#[tokio::test]
async fn run_list_of_a_playbook_lists_its_runs_and_leaves_out_the_rest() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    let run = started(&mut client, vec![model_play("Draft", "Write it.")], "x").await;
    watched(&mut client, run).await;
    let listed = client.runs(Some("review"), None).await.unwrap().runs;
    assert_eq!(listed.iter().map(|run| run.id).collect::<Vec<_>>(), [run]);
    assert_eq!(client.runs(Some("other"), None).await.unwrap().runs, []);
}

#[tokio::test]
async fn unknown_runs_are_run_not_found() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.run(99).await), ErrorCode::RUN_NOT_FOUND);
    assert_eq!(code(client.cancel_run(99).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn playbook_run_with_blank_input_points_at_the_input_and_starts_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client.save_playbook(&playbook_of("review", &[], vec![wait_play("Approve")])).await.unwrap();
    let started = client.run_playbook(&run_of("review", " \n ")).await;
    assert_eq!(refusal(started), at(ErrorCode::INVALID_PARAMS, "/input"));
    assert_eq!(client.runs(None, None).await.unwrap().runs, []);
}

#[tokio::test]
async fn run_approve_with_another_approval_next_answers_once_its_own_step_is_done() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    let run = started(&mut client, vec![wait_play("First"), wait_play("Second")], "x").await;
    watched(&mut client, run).await;
    let approved = tokio::time::timeout(ANSWER_LIMIT, client.approve_run(run, true)).await;
    let approved = approved.expect("run.approve waited for the next approval as well").unwrap();
    assert_eq!(approved.steps_done, 1);
}

#[tokio::test]
async fn bind_second_daemon_on_a_served_home_leaves_its_runs_going() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    let run = started(&mut client, vec![wait_play("Check")], "x").await;
    watched(&mut client, run).await;
    let second = Daemon::bind(daemon.home(), Arc::new(MemoryStore::default())).await;
    assert!(matches!(second, Err(DaemonError::AlreadyRunning(_))));
    assert_eq!(client.run(run).await.unwrap().summary.status, RunStatus::Waiting);
    client.approve_run(run, true).await.unwrap();
    assert_eq!(watched(&mut client, run).await.summary.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn a_run_waiting_when_the_daemon_stops_is_approved_after_restart_and_runs_its_last_play() {
    let (daemon, run, fake) = waiting_at_check().await;
    let daemon = daemon.restart().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.run(run).await.unwrap().summary.status, RunStatus::Waiting);
    client.approve_run(run, true).await.unwrap();
    let done = watched(&mut client, run).await;
    assert_eq!(statuses(&done), [StepStatus::Done; 3]);
    assert_eq!(done.summary.status, RunStatus::Succeeded);
    let messages = &fake.completions()[1]["messages"];
    let sent = (messages[1]["content"].as_str(), messages[2]["content"].as_str());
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
async fn a_run_in_a_model_play_when_the_daemon_stops_fails_as_interrupted() {
    let (daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["partial".into()])).await;
    let plays = vec![model_play("Draft", "Write it."), wait_play("Check")];
    let run = started(&mut client, plays, "x").await;
    until_streamed(&mut client, run, "partial").await;
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let info = daemon.client().await.unwrap().run(run).await.unwrap();
    assert_eq!(
        (info.summary.status, info.summary.error.as_deref()),
        (RunStatus::Failed, Some(INTERRUPTED))
    );
    assert_eq!(statuses(&info), [StepStatus::Failed, StepStatus::Skipped]);
}
