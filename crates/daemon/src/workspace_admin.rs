//! `workspace.create`, `workspace.list`, `workspace.rename`, `workspace.remove`,
//! `workspace.files`, `workspace.read`, `workspace.save`, `workspace.make`, `workspace.move`,
//! `workspace.delete` and `workspace.clear`: how a person makes the workspaces chats and runs
//! work in, and sees and edits what's in each.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, CreateWorkspaceParams, MAX_SHOWN_BYTES, MakeWorkspacePathParams, MoveWorkspacePathParams,
    RenameWorkspaceParams, SaveWorkspaceFileParams, WorkspaceFile, WorkspaceFileParams,
    WorkspaceFilesResult, WorkspaceInfo, WorkspaceParams, WorkspacePath, WorkspaceText,
    WorkspacesResult,
};
use synevyr_protocol::{ErrorCode, RpcError};
use synevyr_sandbox::{Folder, SandboxError};

use crate::context::{Call, internal, result};
use crate::state::{Store, WorkspaceRename, WorkspaceRow};
use crate::workspaces::{WorkspaceError, blocking};

/// Makes a workspace and its folder.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/name` or `/description` for one the daemon refuses,
/// `WORKSPACE_EXISTS` at `/name` when another workspace has the name, or when the folder can't
/// be made.
pub async fn create(call: &Call, params: CreateWorkspaceParams) -> Result<Value, RpcError> {
    let name = checked_name(&params.name)?;
    let description = crate::playbooks::described(&params.description)?;
    let workspaces = call.shared.tools.workspaces();
    let made = workspaces.create(&call.shared.store, &name, &description).await;
    let (row, folder) = made.map_err(refused)?.ok_or_else(|| taken(&name))?;
    result(methods::WORKSPACE_CREATE, &info(&call.shared.store, row, folder).await?)
}

/// Every workspace by name, with its folder and how much it holds. Deletes the folder of
/// each workspace removed whose folder outlived it.
///
/// # Errors
///
/// Fails when the store or a folder can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let every = call.shared.tools.workspaces().every(&call.shared.store).await?;
    let mut workspaces = Vec::with_capacity(every.len());
    for (row, folder) in every {
        workspaces.push(info(&call.shared.store, row, folder).await?);
    }
    result(methods::WORKSPACE_LIST, &WorkspacesResult { workspaces })
}

/// Gives a workspace a new name.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/name` for a name the daemon refuses, `WORKSPACE_NOT_FOUND`
/// at `/workspace` when no workspace has the id, or `WORKSPACE_EXISTS` at `/name` when another
/// workspace has the name.
pub async fn rename(call: &Call, params: RenameWorkspaceParams) -> Result<Value, RpcError> {
    let name = checked_name(&params.name)?;
    let workspaces = call.shared.tools.workspaces();
    match workspaces.rename(&call.shared.store, params.workspace, &name).await? {
        WorkspaceRename::Renamed { .. } => result(methods::WORKSPACE_RENAME, &Value::Null),
        WorkspaceRename::NotFound => Err(not_found(params.workspace)),
        WorkspaceRename::NameTaken => Err(taken(&name)),
    }
}

/// Stops the workspace's runs still going or waiting, then removes it with its run history
/// and deletes its folder.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id.
pub async fn remove(call: &Call, params: WorkspaceParams) -> Result<Value, RpcError> {
    for run in call.shared.store.going_runs(params.workspace).await? {
        crate::runs::stop(call, run).await?;
    }
    let workspaces = call.shared.tools.workspaces();
    if !workspaces.remove(&call.shared.store, params.workspace).await? {
        return Err(not_found(params.workspace));
    }
    result(methods::WORKSPACE_REMOVE, &Value::Null)
}

/// The files and folders in one workspace, each sorted by path.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id, or when the
/// folder can't be read.
pub async fn files(call: &Call, params: WorkspaceParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let listing = blocking(move || folder.files()).await.map_err(refused)?;
    let files = listing.files.into_iter();
    let files = files.map(|file| WorkspaceFile {
        path: file.path,
        bytes: file.bytes,
        modified_at: file.modified_at,
    });
    let (folders, truncated) = (listing.folders, listing.truncated);
    let files = WorkspaceFilesResult { files: files.collect(), folders, truncated };
    result(methods::WORKSPACE_FILES, &files)
}

/// Saves text to one file, making it and the folders above it when they aren't there yet.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id, or
/// `INVALID_PARAMS` at `/path` for a path that leaves the workspace, names a folder or passes a
/// limit.
pub async fn save(call: &Call, params: SaveWorkspaceFileParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let SaveWorkspaceFileParams { path, text, .. } = params;
    let written = blocking(move || folder.write(&path, &text)).await.map_err(refused)?;
    result(methods::WORKSPACE_SAVE, &WorkspacePath { path: written.path })
}

/// Makes one empty file or folder.
///
/// # Errors
///
/// Fails as [`save`] does, and with `INVALID_PARAMS` at `/path` when something is already
/// there.
pub async fn make(call: &Call, params: MakeWorkspacePathParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let MakeWorkspacePathParams { path, folder: is_folder, .. } = params;
    let path = blocking(move || folder.make(&path, is_folder)).await.map_err(refused)?;
    result(methods::WORKSPACE_MAKE, &WorkspacePath { path })
}

/// Moves or renames one file or folder.
///
/// # Errors
///
/// Fails as [`read`] does, and with `INVALID_PARAMS` at `/to` for a new path the rules refuse,
/// one something else is at, or one inside the folder being moved.
pub async fn move_path(call: &Call, params: MoveWorkspacePathParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let MoveWorkspacePathParams { path, to, .. } = params;
    let path = blocking(move || folder.rename(&path, &to)).await.map_err(refused)?;
    result(methods::WORKSPACE_MOVE, &WorkspacePath { path })
}

/// One file's size, and its text up to [`MAX_SHOWN_BYTES`] when it's text.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id,
/// `INVALID_PARAMS` at `/path` for a path that leaves the workspace or names a folder, or
/// `WORKSPACE_FILE_NOT_FOUND` at `/path` when no file is there.
pub async fn read(call: &Call, params: WorkspaceFileParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let path = params.path;
    let read = blocking(move || folder.read(&path, MAX_SHOWN_BYTES)).await.map_err(refused)?;
    let (path, bytes, text, truncated) = (read.path, read.bytes, read.text, read.truncated);
    result(methods::WORKSPACE_READ, &WorkspaceText { path, bytes, text, truncated })
}

/// Deletes one file, or one folder with everything in it.
///
/// # Errors
///
/// Fails as [`read`] does, or when the file can't be deleted.
pub async fn delete(call: &Call, params: WorkspaceFileParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.workspace).await?;
    let path = params.path;
    blocking(move || folder.delete(&path)).await.map_err(refused)?;
    result(methods::WORKSPACE_DELETE, &Value::Null)
}

/// Deletes every file and folder in one workspace, leaving it as it was when made.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id, or when
/// something in the workspace can't be deleted.
pub async fn clear(call: &Call, params: WorkspaceParams) -> Result<Value, RpcError> {
    let workspaces = call.shared.tools.workspaces();
    let found = workspaces.of(&call.shared.store, params.workspace).await?;
    let (row, _) = found.ok_or_else(|| not_found(params.workspace))?;
    workspaces.clear(&row).await.map_err(refused)?;
    result(methods::WORKSPACE_CLEAR, &Value::Null)
}

/// The error for a workspace id no workspace has, pointing at `/workspace`.
pub(crate) fn not_found(id: u64) -> RpcError {
    let why = format!("No workspace has the id {id}. Pick one from the list, or create one.");
    RpcError::with_field(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace", why)
}

/// Nothing when a workspace has the id `id`, or the error [`not_found`] gives.
pub(crate) async fn known(store: &Store, id: u64) -> Result<(), RpcError> {
    store.workspace(id).await?.map(drop).ok_or_else(|| not_found(id))
}

/// The folder of the workspace with id `id`.
async fn folder(call: &Call, id: u64) -> Result<Folder, RpcError> {
    let found = call.shared.tools.workspaces().of(&call.shared.store, id).await?;
    found.map(|(_, folder)| folder).ok_or_else(|| not_found(id))
}

/// `row` with its folder, how much the folder holds and the skills it has turned off.
async fn info(store: &Store, row: WorkspaceRow, folder: Folder) -> Result<WorkspaceInfo, RpcError> {
    let shown = folder.root().display().to_string();
    let usage = blocking(move || folder.usage()).await.map_err(refused)?;
    let files = u64::try_from(usage.files).unwrap_or(u64::MAX);
    let WorkspaceRow { id, name, description } = row;
    let (bytes, more) = (usage.bytes, usage.more);
    let skills_off = store.skills_off(Some(id)).await?;
    Ok(WorkspaceInfo { id, name, description, folder: shown, files, bytes, more, skills_off })
}

/// `name` trimmed, or an error at `/name` when the daemon refuses it.
fn checked_name(name: &str) -> Result<String, RpcError> {
    crate::names::named(name, "The workspace").map_err(|why| RpcError::invalid_field("/name", why))
}

/// The error for a name another workspace has, pointing at `/name`.
fn taken(name: &str) -> RpcError {
    let why = format!("A workspace called {name} already exists. Choose another name.");
    RpcError::with_field(ErrorCode::WORKSPACE_EXISTS, "/name", why)
}

/// The protocol's error for a folder operation that failed: one a person can fix points at
/// `/path`, or at `/to` for a move's new path, and the rest are the daemon's.
fn refused(error: WorkspaceError) -> RpcError {
    match error {
        WorkspaceError::Sandbox(SandboxError::NotFound(path)) => RpcError::with_field(
            ErrorCode::WORKSPACE_FILE_NOT_FOUND,
            "/path",
            SandboxError::NotFound(path).to_string(),
        ),
        WorkspaceError::Sandbox(SandboxError::Refused(why)) => {
            RpcError::invalid_field("/path", why)
        }
        WorkspaceError::Sandbox(SandboxError::TargetRefused(why)) => {
            RpcError::invalid_field("/to", why)
        }
        WorkspaceError::Sandbox(
            SandboxError::Io { .. }
            | SandboxError::RuntimeMissing(_)
            | SandboxError::RuntimeAltered(_)
            | SandboxError::Unpack(_)
            | SandboxError::Engine(_),
        )
        | WorkspaceError::Store(_)
        | WorkspaceError::Worker(_) => internal(error.to_string()),
    }
}
