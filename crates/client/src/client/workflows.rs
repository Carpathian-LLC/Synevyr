//! Workflows: chains of playbooks a workspace keeps, joined by arrows whose rules choose the
//! path a run takes.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ListWorkflowsParams, RunSummary, RunWorkflowParams, SaveWorkflowParams, WorkflowInfo,
    WorkflowParams, WorkflowsResult,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// Every workflow in the workspace with id `workspace`, by name.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id.
    pub async fn workflows(&mut self, workspace: u64) -> Result<WorkflowsResult, ClientError> {
        self.call(methods::WORKFLOW_LIST, &ListWorkflowsParams { workspace }).await
    }

    /// One workflow, with its boxes and arrows.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND`, or `WORKFLOW_NOT_FOUND` when the workspace has no
    /// workflow by that name.
    pub async fn workflow(&mut self, params: &WorkflowParams) -> Result<WorkflowInfo, ClientError> {
        self.call(methods::WORKFLOW_GET, params).await
    }

    /// Saves a workflow in its workspace: a new one when `params.replaces` is `None`,
    /// otherwise an edit of the saved one it names, renamed when the names differ.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` saying what's wrong with the workflow, `PLAYBOOK_NOT_FOUND`
    /// for a box whose playbook isn't saved, or `WORKFLOW_EXISTS` when another workflow in the
    /// workspace holds its name, with [`synevyr_protocol::RpcError::field`] pointing at the
    /// param to fix.
    pub async fn save_workflow(
        &mut self,
        params: &SaveWorkflowParams,
    ) -> Result<WorkflowInfo, ClientError> {
        self.call(methods::WORKFLOW_SAVE, params).await
    }

    /// Deletes a workflow. Its runs stay in the history.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND`, or `WORKFLOW_NOT_FOUND` when the workspace has no
    /// workflow by that name.
    pub async fn remove_workflow(&mut self, params: &WorkflowParams) -> Result<(), ClientError> {
        self.call::<_, Value>(methods::WORKFLOW_REMOVE, params).await.map(drop)
    }

    /// Starts a run of a workflow with this client as its controller. The run is watched,
    /// approved and stopped like any other.
    ///
    /// # Errors
    ///
    /// Fails with `WORKFLOW_NOT_FOUND`, or `INVALID_PARAMS` pointing at `/workflow` when it has
    /// no boxes, or at `/input` when the input is blank.
    pub async fn run_workflow(
        &mut self,
        params: &RunWorkflowParams,
    ) -> Result<RunSummary, ClientError> {
        self.call(methods::WORKFLOW_RUN, params).await
    }
}
