//! Workspaces: the ones a person makes, one for each project, where chats keep files and run
//! code.

use synevyr_protocol::methods::{
    CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams, RenameWorkspaceParams,
    SaveWorkspaceFileParams, SwitchSkillParams, WorkspaceFileParams, WorkspaceFilesResult,
    WorkspaceInfo, WorkspaceParams, WorkspacePath, WorkspaceText,
};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Makes the workspace `params` describes, with its folder.
    pub async fn create_workspace(
        &self,
        params: &CreateWorkspaceParams,
    ) -> Result<WorkspaceInfo, CommandError> {
        Ok(self.client().await?.create_workspace(params).await?)
    }

    /// Every workspace by name, with how much each holds.
    pub async fn workspaces(&self) -> Result<Vec<WorkspaceInfo>, CommandError> {
        Ok(self.client().await?.workspaces().await?.workspaces)
    }

    /// Gives the workspace `params` names its new name.
    pub async fn rename_workspace(
        &self,
        params: &RenameWorkspaceParams,
    ) -> Result<(), CommandError> {
        Ok(self.client().await?.rename_workspace(params).await?)
    }

    /// Turns the skill `params` names off in its workspace, or back on.
    pub async fn switch_skill(&self, params: &SwitchSkillParams) -> Result<(), CommandError> {
        Ok(self.client().await?.switch_skill(params).await?)
    }

    /// Removes the workspace `params` names and deletes its folder.
    pub async fn remove_workspace(&self, params: &WorkspaceParams) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_workspace(params).await?)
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

    /// Saves text to the workspace file `params` names.
    pub async fn save_workspace_file(
        &self,
        params: &SaveWorkspaceFileParams,
    ) -> Result<WorkspacePath, CommandError> {
        Ok(self.client().await?.save_workspace_file(params).await?)
    }

    /// Makes the empty file or folder `params` names.
    pub async fn make_workspace_path(
        &self,
        params: &MakeWorkspacePathParams,
    ) -> Result<WorkspacePath, CommandError> {
        Ok(self.client().await?.make_workspace_path(params).await?)
    }

    /// Moves or renames the file or folder `params` names.
    pub async fn move_workspace_path(
        &self,
        params: &MoveWorkspacePathParams,
    ) -> Result<WorkspacePath, CommandError> {
        Ok(self.client().await?.move_workspace_path(params).await?)
    }

    /// Deletes the workspace file or folder `params` names.
    pub async fn delete_workspace_file(
        &self,
        params: &WorkspaceFileParams,
    ) -> Result<(), CommandError> {
        Ok(self.client().await?.delete_workspace_file(params).await?)
    }

    /// Deletes every file in the workspace `params` names, leaving it as it was when made.
    pub async fn clear_workspace(&self, params: &WorkspaceParams) -> Result<(), CommandError> {
        Ok(self.client().await?.clear_workspace(params).await?)
    }
}
