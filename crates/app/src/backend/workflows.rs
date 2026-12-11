//! Workflows: the chains of playbooks each workspace keeps, joined by arrows with rules.

use synevyr_protocol::methods::{
    RunSummary, RunWorkflowParams, SaveWorkflowParams, WorkflowInfo, WorkflowParams,
};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Every workflow in the workspace with id `workspace`, by name.
    pub async fn workflows(&self, workspace: u64) -> Result<Vec<WorkflowInfo>, CommandError> {
        Ok(self.client().await?.workflows(workspace).await?.workflows)
    }

    /// Saves a workflow, or edits the saved one `params.replaces` names.
    pub async fn save_workflow(
        &self,
        params: &SaveWorkflowParams,
    ) -> Result<WorkflowInfo, CommandError> {
        Ok(self.client().await?.save_workflow(params).await?)
    }

    /// Deletes the workflow `params` names. Its runs stay in the history.
    pub async fn remove_workflow(&self, params: &WorkflowParams) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_workflow(params).await?)
    }

    /// Starts a run of a workflow, as `params` asks, with this app as its controller.
    pub async fn start_workflow_run(
        &self,
        params: &RunWorkflowParams,
    ) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.run_workflow(params).await?)
    }
}
