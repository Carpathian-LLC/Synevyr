//! The commands the workspace switcher, the Overview, the Files screen and the Skills screen
//! call: make, list, rename and remove workspaces, turn a skill off or on in one, list the files
//! and folders in one, show, save, make, move and delete them, clear a workspace, and open its
//! folder in the system's file manager.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams, RenameWorkspaceParams,
    SaveWorkspaceFileParams, SwitchSkillParams, WorkspaceFileParams, WorkspaceFilesResult,
    WorkspaceInfo, WorkspaceParams, WorkspacePath, WorkspaceText,
};
use tauri::{AppHandle, Runtime, State};

use super::logs::FileManager;
use super::off_the_main_thread;
use crate::backend::Backend;
use crate::error::{CommandError, FolderError};

#[tauri::command]
pub async fn create_workspace(
    backend: State<'_, Backend>,
    name: String,
    description: String,
) -> Result<WorkspaceInfo, CommandError> {
    backend.create_workspace(&CreateWorkspaceParams { name, description }).await
}

#[tauri::command]
pub async fn workspaces(backend: State<'_, Backend>) -> Result<Vec<WorkspaceInfo>, CommandError> {
    backend.workspaces().await
}

#[tauri::command]
pub async fn rename_workspace(
    backend: State<'_, Backend>,
    workspace: u64,
    name: String,
) -> Result<(), CommandError> {
    backend.rename_workspace(&RenameWorkspaceParams { workspace, name }).await
}

#[tauri::command]
pub async fn remove_workspace(
    backend: State<'_, Backend>,
    workspace: u64,
) -> Result<(), CommandError> {
    backend.remove_workspace(&WorkspaceParams { workspace }).await
}

#[tauri::command]
pub async fn switch_skill(
    backend: State<'_, Backend>,
    name: String,
    workspace: u64,
    on: bool,
) -> Result<(), CommandError> {
    backend.switch_skill(&SwitchSkillParams { name, workspace, on }).await
}

#[tauri::command]
pub async fn workspace_files(
    backend: State<'_, Backend>,
    workspace: u64,
) -> Result<WorkspaceFilesResult, CommandError> {
    backend.workspace_files(&WorkspaceParams { workspace }).await
}

#[tauri::command]
pub async fn read_workspace_file(
    backend: State<'_, Backend>,
    workspace: u64,
    path: String,
) -> Result<WorkspaceText, CommandError> {
    backend.read_workspace_file(&WorkspaceFileParams { workspace, path }).await
}

#[tauri::command]
pub async fn save_workspace_file(
    backend: State<'_, Backend>,
    workspace: u64,
    path: String,
    text: String,
) -> Result<WorkspacePath, CommandError> {
    backend.save_workspace_file(&SaveWorkspaceFileParams { workspace, path, text }).await
}

#[tauri::command]
pub async fn make_workspace_path(
    backend: State<'_, Backend>,
    workspace: u64,
    path: String,
    folder: bool,
) -> Result<WorkspacePath, CommandError> {
    backend.make_workspace_path(&MakeWorkspacePathParams { workspace, path, folder }).await
}

#[tauri::command]
pub async fn move_workspace_path(
    backend: State<'_, Backend>,
    workspace: u64,
    path: String,
    to: String,
) -> Result<WorkspacePath, CommandError> {
    backend.move_workspace_path(&MoveWorkspacePathParams { workspace, path, to }).await
}

#[tauri::command]
pub async fn delete_workspace_file(
    backend: State<'_, Backend>,
    workspace: u64,
    path: String,
) -> Result<(), CommandError> {
    backend.delete_workspace_file(&WorkspaceFileParams { workspace, path }).await
}

#[tauri::command]
pub async fn clear_workspace(
    backend: State<'_, Backend>,
    workspace: u64,
) -> Result<(), CommandError> {
    backend.clear_workspace(&WorkspaceParams { workspace }).await
}

/// Opens the folder of the workspace with id `workspace` in the system's file manager. The
/// window names a workspace, never a folder, so it can open no folder the daemon doesn't list.
/// The call waits on the system, so it runs off the main thread and the window keeps
/// responding meanwhile.
#[tauri::command]
pub async fn open_workspace_folder<R: Runtime>(
    app: AppHandle<R>,
    backend: State<'_, Backend>,
    file_manager: State<'_, FileManager<R>>,
    workspace: u64,
) -> Result<(), CommandError> {
    let folder = folder_of(backend.workspaces().await?, workspace)?;
    let (open, opening) = (file_manager.0, folder.clone());
    let opened = off_the_main_thread(move || open(&app, &opening)).await;
    Ok(opened.map_err(|source| FolderError { folder, source })?)
}

/// The folder of the workspace with id `workspace` among `workspaces`, or a refusal at
/// `/workspace` when none has the id.
fn folder_of(workspaces: Vec<WorkspaceInfo>, workspace: u64) -> Result<PathBuf, CommandError> {
    let found = workspaces.into_iter().find(|info| info.id == workspace);
    found.map(|info| PathBuf::from(info.folder)).ok_or_else(|| CommandError {
        code: ErrorCode::WORKSPACE_NOT_FOUND.0,
        message: format!("No workspace has the id {workspace}. Pick one from the list."),
        field: Some("/workspace".to_owned()),
    })
}
