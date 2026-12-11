//! Workspaces: the projects a person makes, each a folder where models write files and run
//! code for the chats and runs that name it.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams,
    RenameWorkspaceParams, SaveWorkspaceFileParams, WorkspaceFileParams, WorkspaceFilesResult,
    WorkspaceInfo, WorkspaceParams, WorkspacePath, WorkspaceText, WorkspacesResult,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Makes the workspace `params` describes, with its folder.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` for a name or description the daemon refuses, or
    /// `WORKSPACE_EXISTS` when another workspace has the name, with
    /// [`synevyr_protocol::RpcError::field`] pointing at the param to fix.
    pub async fn create_workspace(
        &mut self,
        params: &CreateWorkspaceParams,
    ) -> Result<WorkspaceInfo, ClientError> {
        self.call(methods::WORKSPACE_CREATE, params).await
    }

    /// Every workspace by name, with its folder and how much it holds.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn workspaces(&mut self) -> Result<WorkspacesResult, ClientError> {
        self.call(methods::WORKSPACE_LIST, &json!({})).await
    }

    /// Gives the workspace `params` names its new name.
    ///
    /// # Errors
    ///
    /// Fails as [`Client::create_workspace`] does, or with `WORKSPACE_NOT_FOUND` when no
    /// workspace has the id.
    pub async fn rename_workspace(
        &mut self,
        params: &RenameWorkspaceParams,
    ) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKSPACE_RENAME, params).await.map(drop)
    }

    /// Removes the workspace `params` names and deletes its folder.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id.
    pub async fn remove_workspace(&mut self, params: &WorkspaceParams) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKSPACE_REMOVE, params).await.map(drop)
    }

    /// The files in the workspace `params` names, sorted by path.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id.
    pub async fn workspace_files(
        &mut self,
        params: &WorkspaceParams,
    ) -> Result<WorkspaceFilesResult, ClientError> {
        self.call(methods::WORKSPACE_FILES, params).await
    }

    /// The file `params` names: its size, and its text when it's text.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` for a path that leaves the workspace, `WORKSPACE_NOT_FOUND`
    /// when no workspace has the id, or `WORKSPACE_FILE_NOT_FOUND` when no file is at the path,
    /// with [`synevyr_protocol::RpcError::field`] pointing at the param to fix.
    pub async fn read_workspace_file(
        &mut self,
        params: &WorkspaceFileParams,
    ) -> Result<WorkspaceText, ClientError> {
        self.call(methods::WORKSPACE_READ, params).await
    }

    /// Saves the text `params` holds to its file, making the file and the folders above it
    /// when they aren't there yet.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` at `/path` for a path that leaves the workspace, names a
    /// folder or passes a limit, or `WORKSPACE_NOT_FOUND` when no workspace has the id.
    pub async fn save_workspace_file(
        &mut self,
        params: &SaveWorkspaceFileParams,
    ) -> Result<WorkspacePath, ClientError> {
        self.call(methods::WORKSPACE_SAVE, params).await
    }

    /// Makes the empty file or folder `params` names.
    ///
    /// # Errors
    ///
    /// Fails as [`Client::save_workspace_file`] does, and with `INVALID_PARAMS` at `/path`
    /// when something is already there.
    pub async fn make_workspace_path(
        &mut self,
        params: &MakeWorkspacePathParams,
    ) -> Result<WorkspacePath, ClientError> {
        self.call(methods::WORKSPACE_MAKE, params).await
    }

    /// Moves or renames the file or folder `params` names.
    ///
    /// # Errors
    ///
    /// Fails as [`Client::read_workspace_file`] does, and with `INVALID_PARAMS` at `/path`
    /// when something else is at the new path or a folder would move inside itself.
    pub async fn move_workspace_path(
        &mut self,
        params: &MoveWorkspacePathParams,
    ) -> Result<WorkspacePath, ClientError> {
        self.call(methods::WORKSPACE_MOVE, params).await
    }

    /// Deletes the file `params` names, or the folder there with everything in it.
    ///
    /// # Errors
    ///
    /// Fails as [`Client::read_workspace_file`] does.
    pub async fn delete_workspace_file(
        &mut self,
        params: &WorkspaceFileParams,
    ) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKSPACE_DELETE, params).await.map(drop)
    }

    /// Deletes every file and folder in the workspace `params` names.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id.
    pub async fn clear_workspace(&mut self, params: &WorkspaceParams) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKSPACE_CLEAR, params).await.map(drop)
    }
}
