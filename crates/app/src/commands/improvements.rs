//! The commands a playbook's page calls to improve it: ask a model to suggest a change to a
//! playbook, and keep or discard what it suggests.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{PlaybookInfo, SuggestParams, SuggestionInfo};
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
