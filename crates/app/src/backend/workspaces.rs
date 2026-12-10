//! Workspaces: the folders where the agents write and run code, one for general chats and one
//! for each playbook.

use synevyr_protocol::methods::{
    WorkspaceFileParams, WorkspaceFilesResult, WorkspaceInfo, WorkspaceParams, WorkspaceText,
};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Every workspace, the general one first, with how much each holds.
    pub async fn workspaces(&self) -> Result<Vec<WorkspaceInfo>, CommandError> {
        Ok(self.client().await?.workspaces().await?.workspaces)
    }

    /// The files in the workspace `params` names.
    pub async fn workspace_files(
        &self,
        params: &WorkspaceParams,
    ) -> Result<WorkspaceFilesResult, CommandError> {
        Ok(self.client().await?.workspace_files(params).await?)
    }

    /// The text of the workspace file `params` names.
    pub async fn read_workspace_file(
        &self,
        params: &WorkspaceFileParams,
    ) -> Result<WorkspaceText, CommandError> {
        Ok(self.client().await?.read_workspace_file(params).await?)
    }

    /// Deletes the workspace file `params` names.
    pub async fn delete_workspace_file(
        &self,
        params: &WorkspaceFileParams,
    ) -> Result<(), CommandError> {
        Ok(self.client().await?.delete_workspace_file(params).await?)
    }

    /// Deletes every file in the workspace `params` names.
    pub async fn clear_workspace(&self, params: &WorkspaceParams) -> Result<(), CommandError> {
        Ok(self.client().await?.clear_workspace(params).await?)
    }
}
