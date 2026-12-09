//! Workspaces: the folders where models write files and run code, one for each playbook and
//! one general one for answers given without a playbook.

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, WorkspaceFileParams, WorkspaceFilesResult, WorkspaceParams, WorkspaceText,
    WorkspacesResult,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Every workspace, the general one first, with its folder and how much it holds.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn workspaces(&mut self) -> Result<WorkspacesResult, ClientError> {
        self.call(methods::WORKSPACE_LIST, &json!({})).await
    }

    /// The files in the workspace `params` names, sorted by path.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has the name given.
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
    /// Fails with `INVALID_PARAMS` for a path that leaves the workspace, `PLAYBOOK_NOT_FOUND`
    /// when no playbook has the name given, or `WORKSPACE_FILE_NOT_FOUND` when no file is at
    /// the path, with [`synevyr_protocol::RpcError::field`] pointing at the param to fix.
    pub async fn read_workspace_file(
        &mut self,
        params: &WorkspaceFileParams,
    ) -> Result<WorkspaceText, ClientError> {
        self.call(methods::WORKSPACE_READ, params).await
    }

    /// Deletes the file `params` names, along with any folder it leaves empty.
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
    /// Fails with `PLAYBOOK_NOT_FOUND` when no playbook has the name given.
    pub async fn clear_workspace(&mut self, params: &WorkspaceParams) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKSPACE_CLEAR, params).await.map(drop)
    }
}
