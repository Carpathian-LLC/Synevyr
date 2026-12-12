//! Conformance: run history belongs to a workspace. Every run starts in one. A person lists
//! one workspace's runs, deletes one finished run, or clears every finished run in a
//! workspace. A run still going or waiting for an approval stays, until its workspace is
//! deleted, which stops it first.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CreateWorkspaceParams, RunPlaybookParams, RunStatus, RunSummary, WorkspaceParams,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, WORKSPACE, at, code, connected_daemon, model_play,
    playbook_of, refusal, run_of, wait_play, watched,
};

/// Makes workspace `name` and returns its id.
async fn workspace(client: &mut Client, name: &str) -> u64 {
    let params = CreateWorkspaceParams { name: name.into(), description: String::new() };
    client.create_workspace(&params).await.unwrap().id
}

/// Runs playbook `playbook` in `workspace` and watches it until it finishes or waits.
async fn ran_in(client: &mut Client, playbook: &str, workspace: u64) -> (u64, RunSummary) {
    let params = RunPlaybookParams { workspace: Some(workspace), ..run_of(playbook, "x") };
    let run = client.run_playbook(&params).await.unwrap().id;
    (run, watched(client, run).await.summary)
}

/// A daemon whose model answers "a", with a playbook `done` that finishes and a playbook
/// `held` that waits for an approval. The model answers while the [`FakeProvider`] is kept.
async fn daemon_with_playbooks() -> (TestDaemon, Client, FakeProvider) {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], Reply::Text(vec!["a".into()])).await;
    let done = playbook_of("done", &[], vec![model_play("Draft", "Write it.")]);
    client.save_playbook(&done).await.unwrap();
    client.save_playbook(&playbook_of("held", &[], vec![wait_play("Check")])).await.unwrap();
    (daemon, client, fake)
}

/// The ids `run.list` gives for `workspace`.
async fn listed(client: &mut Client, workspace: Option<u64>) -> Vec<u64> {
    client.runs(None, workspace).await.unwrap().runs.iter().map(|run| run.id).collect()
}

#[tokio::test]
async fn run_list_of_a_workspace_leaves_out_the_other_workspaces_runs() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let atlas = workspace(&mut client, "Atlas").await;
    let other = workspace(&mut client, "Other").await;
    let (mine, _) = ran_in(&mut client, "done", atlas).await;
    let (theirs, _) = ran_in(&mut client, "done", other).await;
    assert_eq!(listed(&mut client, Some(atlas)).await, [mine]);
    assert_eq!(listed(&mut client, None).await, [theirs, mine]);
}

#[tokio::test]
async fn run_delete_of_a_finished_run_takes_it_out_of_the_history() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let atlas = workspace(&mut client, "Atlas").await;
    let (run, summary) = ran_in(&mut client, "done", atlas).await;
    assert_eq!(summary.status, RunStatus::Succeeded, "{:?}", summary.error);
    client.delete_run(run).await.unwrap();
    assert_eq!(listed(&mut client, Some(atlas)).await, Vec::<u64>::new());
    assert_eq!(code(client.run(run).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn run_delete_of_a_waiting_run_is_run_still_going_and_keeps_it() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let atlas = workspace(&mut client, "Atlas").await;
    let (run, summary) = ran_in(&mut client, "held", atlas).await;
    assert_eq!(summary.status, RunStatus::Waiting);
    assert_eq!(code(client.delete_run(run).await), ErrorCode::RUN_STILL_GOING);
    assert_eq!(listed(&mut client, Some(atlas)).await, [run]);
}

#[tokio::test]
async fn run_delete_of_an_unknown_run_is_run_not_found() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.delete_run(99).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn run_clear_deletes_the_workspaces_finished_runs_and_keeps_the_rest() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let atlas = workspace(&mut client, "Atlas").await;
    let other = workspace(&mut client, "Other").await;
    ran_in(&mut client, "done", atlas).await;
    let (waiting, _) = ran_in(&mut client, "held", atlas).await;
    let (elsewhere, _) = ran_in(&mut client, "done", other).await;
    client.clear_runs(atlas).await.unwrap();
    assert_eq!(listed(&mut client, Some(atlas)).await, [waiting]);
    assert_eq!(listed(&mut client, Some(other)).await, [elsewhere]);
}

#[tokio::test]
async fn run_clear_for_a_missing_workspace_is_workspace_not_found() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    assert_eq!(code(client.clear_runs(99).await), ErrorCode::WORKSPACE_NOT_FOUND);
}

#[tokio::test]
async fn playbook_run_without_a_workspace_is_invalid_params_at_workspace() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let params = RunPlaybookParams { workspace: None, ..run_of("done", "x") };
    let refused = refusal(client.run_playbook(&params).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/workspace"));
    assert_eq!(listed(&mut client, None).await, Vec::<u64>::new());
}

/// How many of the newest runs `run.list` returns.
const LISTED: usize = 100;

#[tokio::test]
async fn workspace_remove_with_a_running_run_older_than_the_runs_listed_stops_and_deletes_it() {
    let (_daemon, mut client, _fake) =
        connected_daemon(&["m1"], Reply::Hold(vec!["a".into()])).await;
    let long = playbook_of("long", &[], vec![model_play("Draft", "Write it.")]);
    client.save_playbook(&long).await.unwrap();
    client.save_playbook(&playbook_of("held", &[], vec![wait_play("Check")])).await.unwrap();
    let running = client.run_playbook(&run_of("long", "x")).await.unwrap().id;
    for _ in 0..LISTED {
        let (newer, _) = ran_in(&mut client, "held", WORKSPACE).await;
        client.cancel_run(newer).await.unwrap();
    }
    client.remove_workspace(&WorkspaceParams { workspace: WORKSPACE }).await.unwrap();
    assert_eq!(code(client.run(running).await), ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn workspace_remove_stops_its_waiting_run_and_deletes_it() {
    let (_daemon, mut client, _fake) = daemon_with_playbooks().await;
    let atlas = workspace(&mut client, "Atlas").await;
    let (run, summary) = ran_in(&mut client, "held", atlas).await;
    assert_eq!(summary.status, RunStatus::Waiting);
    client.remove_workspace(&WorkspaceParams { workspace: atlas }).await.unwrap();
    assert_eq!(code(client.run(run).await), ErrorCode::RUN_NOT_FOUND);
    assert_eq!(listed(&mut client, None).await, Vec::<u64>::new());
}
