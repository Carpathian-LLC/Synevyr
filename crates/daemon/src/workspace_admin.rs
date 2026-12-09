//! `workspace.list`, `workspace.files`, `workspace.read`, `workspace.delete` and
//! `workspace.clear`: how a person sees and tidies the folders models keep files and run code
//! in.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, MAX_SHOWN_BYTES, WorkspaceFile, WorkspaceFileParams, WorkspaceFilesResult, WorkspaceInfo,
    WorkspaceParams, WorkspaceText, WorkspacesResult,
};
use synevyr_protocol::{ErrorCode, RpcError};
use synevyr_sandbox::{Folder, SandboxError};

use crate::context::{Call, internal, result};
use crate::workspaces::{WorkspaceError, blocking};

/// Every workspace, the general one first, with its folder and how much it holds. Deletes
/// the folder of each playbook removed since the last time.
///
/// # Errors
///
/// Fails when the store or a folder can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let every = call.shared.tools.workspaces().every(&call.shared.store).await?;
    let mut workspaces = Vec::with_capacity(every.len());
    for (playbook, folder) in every {
        let shown = folder.root().display().to_string();
        let usage = blocking(move || folder.usage()).await.map_err(refused)?;
        let files = u64::try_from(usage.files).unwrap_or(u64::MAX);
        let (bytes, more) = (usage.bytes, usage.more);
        workspaces.push(WorkspaceInfo { playbook, folder: shown, files, bytes, more });
    }
    result(methods::WORKSPACE_LIST, &WorkspacesResult { workspaces })
}

/// The files in one workspace, sorted by path.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has the name given, or when
/// the folder can't be read.
pub async fn files(call: &Call, params: WorkspaceParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.playbook.as_deref()).await?;
    let listing = blocking(move || folder.files()).await.map_err(refused)?;
    let files = listing.files.into_iter();
    let files = files.map(|file| WorkspaceFile {
        path: file.path,
        bytes: file.bytes,
        modified_at: file.modified_at,
    });
    let files = WorkspaceFilesResult { files: files.collect(), truncated: listing.truncated };
    result(methods::WORKSPACE_FILES, &files)
}

/// One file's size, and its text up to [`MAX_SHOWN_BYTES`] when it's text.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has the name given,
/// `INVALID_PARAMS` at `/path` for a path that leaves the workspace or names a folder, or
/// `WORKSPACE_FILE_NOT_FOUND` at `/path` when no file is there.
pub async fn read(call: &Call, params: WorkspaceFileParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.playbook.as_deref()).await?;
    let path = params.path;
    let read = blocking(move || folder.read(&path, MAX_SHOWN_BYTES)).await.map_err(refused)?;
    let (path, bytes, text, truncated) = (read.path, read.bytes, read.text, read.truncated);
    result(methods::WORKSPACE_READ, &WorkspaceText { path, bytes, text, truncated })
}

/// Deletes one file, and each folder above it that it leaves empty.
///
/// # Errors
///
/// Fails as [`read`] does, or when the file can't be deleted.
pub async fn delete(call: &Call, params: WorkspaceFileParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.playbook.as_deref()).await?;
    let path = params.path;
    blocking(move || folder.delete(&path)).await.map_err(refused)?;
    result(methods::WORKSPACE_DELETE, &Value::Null)
}

/// Deletes every file and folder in one workspace.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has the name given, or when
/// something in the workspace can't be deleted.
pub async fn clear(call: &Call, params: WorkspaceParams) -> Result<Value, RpcError> {
    let folder = folder(call, params.playbook.as_deref()).await?;
    blocking(move || folder.clear()).await.map_err(refused)?;
    result(methods::WORKSPACE_CLEAR, &Value::Null)
}

/// The workspace of `playbook`, or the general one when it's `None`.
async fn folder(call: &Call, playbook: Option<&str>) -> Result<Folder, RpcError> {
    let found = call.shared.tools.workspaces().of(&call.shared.store, playbook).await?;
    found.ok_or_else(|| crate::playbooks::not_found("/playbook", playbook.unwrap_or_default()))
}

/// The protocol's error for a folder operation that failed: one a person can fix points at
/// `/path`, and the rest are the daemon's.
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
