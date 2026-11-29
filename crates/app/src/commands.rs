//! The commands the console window calls, one per thing it shows or changes. Each hands the
//! work to [`Backend`], which reaches the daemon over the same protocol as every client.

use synevyr_protocol::methods::{
    AddProviderParams, CatalogEntry, ChatMessage, CompleteParams, CompleteResult, ModelsResult,
    ProviderInfo, RunInfo, RunSummary, StatusResult, WorkflowInfo, WorkflowSpec,
};
use tauri::State;
use tauri::ipc::Channel;

use crate::backend::Backend;
use crate::error::CommandError;

#[tauri::command]
pub async fn status(backend: State<'_, Backend>) -> Result<StatusResult, CommandError> {
    backend.status().await
}

/// Whether the daemon runs inside this app, and so stops when the window closes.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn runs_its_own_daemon(backend: State<'_, Backend>) -> bool {
    backend.runs_its_own_daemon()
}

#[tauri::command]
pub async fn catalog(backend: State<'_, Backend>) -> Result<Vec<CatalogEntry>, CommandError> {
    backend.catalog().await
}

#[tauri::command]
pub async fn providers(backend: State<'_, Backend>) -> Result<Vec<ProviderInfo>, CommandError> {
    backend.providers().await
}

#[tauri::command]
pub async fn add_provider(
    backend: State<'_, Backend>,
    catalog: String,
    name: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
) -> Result<ProviderInfo, CommandError> {
    backend.add_provider(&AddProviderParams { catalog, name, base_url, api_key }).await
}

#[tauri::command]
pub async fn remove_provider(
    backend: State<'_, Backend>,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_provider(&name).await
}

#[tauri::command]
pub async fn models(backend: State<'_, Backend>) -> Result<ModelsResult, CommandError> {
    backend.models().await
}

#[tauri::command]
pub async fn ask(
    backend: State<'_, Backend>,
    request: String,
    model: Option<String>,
    messages: Vec<ChatMessage>,
    on_delta: Channel<String>,
) -> Result<CompleteResult, CommandError> {
    let params = CompleteParams { model, messages };
    backend
        .ask(request, &params, |piece| {
            // A window that closed mid-answer can't receive the rest; the answer still ends.
            let _ = on_delta.send(piece.to_owned());
        })
        .await
}

#[tauri::command]
pub async fn workflows(backend: State<'_, Backend>) -> Result<Vec<WorkflowInfo>, CommandError> {
    backend.workflows().await
}

#[tauri::command]
pub async fn save_workflow(
    backend: State<'_, Backend>,
    spec: WorkflowSpec,
) -> Result<WorkflowInfo, CommandError> {
    backend.save_workflow(&spec).await
}

#[tauri::command]
pub async fn remove_workflow(
    backend: State<'_, Backend>,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_workflow(&name).await
}

#[tauri::command]
pub async fn run_workflow(
    backend: State<'_, Backend>,
    workflow: String,
    input: String,
) -> Result<RunSummary, CommandError> {
    backend.run_workflow(&workflow, &input).await
}

#[tauri::command]
pub async fn runs(
    backend: State<'_, Backend>,
    workflow: Option<String>,
) -> Result<Vec<RunSummary>, CommandError> {
    backend.runs(workflow.as_deref()).await
}

#[tauri::command]
pub async fn run(backend: State<'_, Backend>, run: u64) -> Result<RunInfo, CommandError> {
    backend.run(run).await
}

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

#[tauri::command]
pub async fn approve_run(
    backend: State<'_, Backend>,
    run: u64,
    approve: bool,
) -> Result<RunSummary, CommandError> {
    backend.approve_run(run, approve).await
}

#[tauri::command]
pub async fn cancel_run(backend: State<'_, Backend>, run: u64) -> Result<RunSummary, CommandError> {
    backend.cancel_run(run).await
}

#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn cancel(backend: State<'_, Backend>, request: String) {
    backend.cancel(&request);
}
