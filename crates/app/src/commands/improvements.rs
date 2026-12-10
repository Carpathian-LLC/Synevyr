//! The commands a playbook's page and the workflow editor call to improve what runs: ask a
//! model to suggest a change to a playbook, keep or discard what it suggests, and save the
//! hooks a workflow's runs set off.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{
    HookInfo, HookSpec, PlaybookInfo, SaveHookParams, SuggestParams, SuggestionInfo,
};
use tauri::State;

use crate::backend::Backend;
use crate::error::CommandError;

/// Asks a model to review `playbook`, and the finished `run` that used it when the window
/// names one, and returns what it suggests. Cancelling `request` stops the model's answer.
#[tauri::command]
pub async fn suggest_playbook(
    backend: State<'_, Backend>,
    request: String,
    playbook: String,
    run: Option<u64>,
) -> Result<SuggestionInfo, CommandError> {
    backend.suggest(request, &SuggestParams { playbook, run, model: None }).await
}

/// The suggestions waiting on `playbook`, or on every playbook, newest first.
#[tauri::command]
pub async fn suggestions(
    backend: State<'_, Backend>,
    playbook: Option<String>,
) -> Result<Vec<SuggestionInfo>, CommandError> {
    backend.suggestions(playbook.as_deref()).await
}

/// Applies suggestion `id`, which a person pressed Keep on, and returns its playbook.
#[tauri::command]
pub async fn keep_suggestion(
    backend: State<'_, Backend>,
    id: u64,
) -> Result<PlaybookInfo, CommandError> {
    backend.keep_suggestion(id).await
}

/// Discards suggestion `id`.
#[tauri::command]
pub async fn discard_suggestion(backend: State<'_, Backend>, id: u64) -> Result<(), CommandError> {
    backend.discard_suggestion(id).await
}

/// The hooks on `workflow`, for its editor's Hooks tab.
#[tauri::command]
pub async fn hooks(
    backend: State<'_, Backend>,
    workflow: String,
) -> Result<Vec<HookInfo>, CommandError> {
    backend.hooks(Some(&workflow)).await
}

/// Saves `hook`, over the saved hook `id` names, or as a new one when the window sends none.
#[tauri::command]
pub async fn save_hook(
    backend: State<'_, Backend>,
    hook: HookSpec,
    id: Option<u64>,
) -> Result<HookInfo, CommandError> {
    backend.save_hook(&SaveHookParams { hook, id }).await
}

/// Deletes hook `id`.
#[tauri::command]
pub async fn remove_hook(backend: State<'_, Backend>, id: u64) -> Result<(), CommandError> {
    backend.remove_hook(id).await
}
