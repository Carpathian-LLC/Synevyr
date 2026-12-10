//! The commands the Workspaces screen calls: list the workspaces and their files, show a
//! file, delete one or all of them, and open a workspace's folder in the system's file manager.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    WorkspaceFileParams, WorkspaceFilesResult, WorkspaceInfo, WorkspaceParams, WorkspaceText,
};
use tauri::{AppHandle, Runtime, State};

use super::logs::FileManager;
use super::off_the_main_thread;
use crate::backend::Backend;
use crate::error::{CommandError, FolderError};

#[tauri::command]
pub async fn workspaces(backend: State<'_, Backend>) -> Result<Vec<WorkspaceInfo>, CommandError> {
    backend.workspaces().await
}

#[tauri::command]
pub async fn workspace_files(
    backend: State<'_, Backend>,
    playbook: Option<String>,
) -> Result<WorkspaceFilesResult, CommandError> {
    backend.workspace_files(&WorkspaceParams { playbook }).await
}

#[tauri::command]
pub async fn read_workspace_file(
    backend: State<'_, Backend>,
    playbook: Option<String>,
    path: String,
) -> Result<WorkspaceText, CommandError> {
    backend.read_workspace_file(&WorkspaceFileParams { playbook, path }).await
}

#[tauri::command]
pub async fn delete_workspace_file(
    backend: State<'_, Backend>,
    playbook: Option<String>,
    path: String,
) -> Result<(), CommandError> {
    backend.delete_workspace_file(&WorkspaceFileParams { playbook, path }).await
}

#[tauri::command]
pub async fn clear_workspace(
    backend: State<'_, Backend>,
    playbook: Option<String>,
) -> Result<(), CommandError> {
    backend.clear_workspace(&WorkspaceParams { playbook }).await
}

/// Opens the folder of `playbook`'s workspace, or the general one when the window leaves it
/// out, in the system's file manager. The window names a workspace, never a folder, so it can
/// open no folder the daemon doesn't list. The call waits on the system, so it runs off the
/// main thread and the window keeps responding meanwhile.
#[tauri::command]
pub async fn open_workspace_folder<R: Runtime>(
    app: AppHandle<R>,
    backend: State<'_, Backend>,
    file_manager: State<'_, FileManager<R>>,
    playbook: Option<String>,
) -> Result<(), CommandError> {
    let folder = folder_of(backend.workspaces().await?, playbook)?;
    let (open, opening) = (file_manager.0, folder.clone());
    let opened = off_the_main_thread(move || open(&app, &opening)).await;
    Ok(opened.map_err(|source| FolderError { folder, source })?)
}

/// The folder of `playbook`'s workspace among `workspaces`, or a refusal at `/playbook` when
/// none belongs to it.
fn folder_of(
    workspaces: Vec<WorkspaceInfo>,
    playbook: Option<String>,
) -> Result<PathBuf, CommandError> {
    let found = workspaces.into_iter().find(|workspace| workspace.playbook == playbook);
    found.map(|workspace| PathBuf::from(workspace.folder)).ok_or_else(|| CommandError {
        code: ErrorCode::PLAYBOOK_NOT_FOUND.0,
        message: format!(
            "No playbook is called {}. Pick one from the workspace list.",
            playbook.unwrap_or_default()
        ),
        field: Some("/playbook".to_owned()),
    })
}
