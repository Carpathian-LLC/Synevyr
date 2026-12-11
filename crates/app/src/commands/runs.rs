//! The commands the Playbooks, Runs and Approvals screens and a run's page call: start a run,
//! follow it, decide what it waits on, send its model an instruction, stop it and delete it.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{ApproveRunParams, RunInfo, RunPlaybookParams, RunSummary};
use tauri::State;
use tauri::ipc::Channel;

use crate::backend::Backend;
use crate::error::CommandError;

/// Starts a run of a playbook's Plays in order, or of the one Play `run.play` names, in the
/// workspace `run.workspace` names. With `run.max_turns`, from 1 to 64, each model Play works
/// toward its goal for up to that many turns; without it, each answers once.
#[tauri::command]
pub async fn run_playbook(
    backend: State<'_, Backend>,
    run: RunPlaybookParams,
) -> Result<RunSummary, CommandError> {
    backend.start_playbook_run(&run).await
}

/// The most recent runs of `playbook`, or of every playbook, in workspace `workspace`, or in
/// every workspace, newest first.
#[tauri::command]
pub async fn runs(
    backend: State<'_, Backend>,
    playbook: Option<String>,
    workspace: Option<u64>,
) -> Result<Vec<RunSummary>, CommandError> {
    backend.runs(playbook.as_deref(), workspace).await
}

/// Run `run` with every step.
#[tauri::command]
pub async fn run(backend: State<'_, Backend>, run: u64) -> Result<RunInfo, CommandError> {
    backend.run(run).await
}

/// Sends run `run` to `on_change` now and on every change until it finishes or waits, or
/// until the window cancels `request`.
#[tauri::command]
pub async fn watch_run(
    backend: State<'_, Backend>,
    request: String,
    run: u64,
    on_change: Channel<RunInfo>,
) -> Result<RunInfo, CommandError> {
    backend
        .watch_run(request, run, |info| {
            // A window that closed mid-watch can't receive the rest; the run carries on.
            let _ = on_change.send(info.clone());
        })
        .await
}

/// Decides what run `run` waits on. `standing`, which the window may leave out, also lets the
/// run's later G2 calls of the waiting call's tool run without asking.
#[tauri::command]
pub async fn approve_run(
    backend: State<'_, Backend>,
    run: u64,
    approve: bool,
    standing: Option<bool>,
) -> Result<RunSummary, CommandError> {
    let standing = standing.unwrap_or_default();
    backend.decide_run(&ApproveRunParams { run, approve, standing }).await
}

/// Sends run `run`'s model `instruction`, which it reads as its next turn starts. The run goes
/// to `on_queued` once the daemon has queued the instruction, and the command answers once the
/// model reads it. Cancelling `request` takes the instruction back, unless the model has it.
#[tauri::command]
pub async fn steer_run(
    backend: State<'_, Backend>,
    request: String,
    run: u64,
    instruction: String,
    on_queued: Channel<RunInfo>,
) -> Result<RunSummary, CommandError> {
    backend
        .steer_run(request, run, &instruction, |queued| {
            // A window that closed mid-send can't receive it; the instruction still goes.
            let _ = on_queued.send(queued.clone());
        })
        .await
}

/// Stops run `run`. A finished run is left as it is.
#[tauri::command]
pub async fn cancel_run(backend: State<'_, Backend>, run: u64) -> Result<RunSummary, CommandError> {
    backend.cancel_run(run).await
}

/// Deletes finished run `run` and its steps. A run still going or waiting stays.
#[tauri::command]
pub async fn delete_run(backend: State<'_, Backend>, run: u64) -> Result<(), CommandError> {
    backend.delete_run(run).await
}

/// Deletes every finished run in workspace `workspace`. Runs still going stay.
#[tauri::command]
pub async fn clear_runs(backend: State<'_, Backend>, workspace: u64) -> Result<(), CommandError> {
    backend.clear_runs(workspace).await
}
