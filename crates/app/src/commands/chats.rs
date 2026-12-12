//! The commands Chat's history calls: list a workspace's saved chats, open one and delete one.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{ChatSummary, SavedChat};
use tauri::State;

use crate::backend::Backend;
use crate::error::CommandError;

/// The chats saved in the workspace with id `workspace`, newest first.
#[tauri::command]
pub async fn chats(
    backend: State<'_, Backend>,
    workspace: u64,
) -> Result<Vec<ChatSummary>, CommandError> {
    backend.chats(workspace).await
}

/// Saved chat `id` with every message in it.
#[tauri::command]
pub async fn chat(backend: State<'_, Backend>, id: String) -> Result<SavedChat, CommandError> {
    backend.chat(&id).await
}

/// Deletes saved chat `id`.
#[tauri::command]
pub async fn delete_chat(backend: State<'_, Backend>, id: String) -> Result<(), CommandError> {
    backend.delete_chat(&id).await
}
