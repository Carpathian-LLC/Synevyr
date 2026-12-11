//! The commands the Playbooks and Playbook Library screens call to move a playbook between the
//! Playbook Library and a workspace, and to bring a workspace copy up to date.

#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{CopyPlaybookParams, PlaybookInfo};
use tauri::State;

use crate::backend::Backend;
use crate::error::CommandError;

/// Copies the playbook `name` as a new one called `copy`, into the workspace `workspace`
/// names, or into the Playbook Library when there's none.
#[tauri::command]
pub async fn copy_playbook(
    backend: State<'_, Backend>,
    name: String,
    workspace: Option<u64>,
    copy: String,
) -> Result<PlaybookInfo, CommandError> {
    backend.copy_playbook(&CopyPlaybookParams { name, workspace, copy }).await
}

/// Brings the workspace playbook `name` up to date with the Playbook Library playbook it
/// copies.
#[tauri::command]
pub async fn update_playbook(
    backend: State<'_, Backend>,
    name: String,
) -> Result<PlaybookInfo, CommandError> {
    backend.update_playbook(&name).await
}
