//! The commands the Workflows screen calls: list a workspace's workflows, save one with its
//! boxes, places and arrows, remove one, and start a run of one.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{
    RunSummary, RunWorkflowParams, SaveWorkflowParams, WorkflowInfo, WorkflowParams,
};
use tauri::State;

use crate::backend::Backend;
use crate::error::CommandError;

/// Every workflow in the workspace with id `workspace`, by name.
#[tauri::command]
pub async fn workflows(
    backend: State<'_, Backend>,
    workspace: u64,
) -> Result<Vec<WorkflowInfo>, CommandError> {
    backend.workflows(workspace).await
}

/// Saves the workflow the canvas holds. The console sends it as `save`, with `replaces`
/// naming the saved workflow it edits, so an edit or a rename never saves a second one.
#[tauri::command]
pub async fn save_workflow(
    backend: State<'_, Backend>,
    save: SaveWorkflowParams,
) -> Result<WorkflowInfo, CommandError> {
    backend.save_workflow(&save).await
}

/// Deletes the workflow `name` in the workspace with id `workspace`.
#[tauri::command]
pub async fn remove_workflow(
    backend: State<'_, Backend>,
    workspace: u64,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_workflow(&WorkflowParams { workspace, name }).await
}

/// Starts a run of a workflow. With `run.automatic`, every box runs without stopping: waits
/// pass and a You Decide rule takes the first arrow that matches.
#[tauri::command]
pub async fn run_workflow(
    backend: State<'_, Backend>,
    run: RunWorkflowParams,
) -> Result<RunSummary, CommandError> {
    backend.start_workflow_run(&run).await
}
