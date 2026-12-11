//! Runs of a playbook: starting one, following it, and everything a person sends it as it goes.

use synevyr_protocol::methods::{ApproveRunParams, RunInfo, RunPlaybookParams, RunSummary};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// Starts a run of a playbook's Plays, or of one, as `params` asks, with this app as its
    /// controller.
    pub async fn start_playbook_run(
        &self,
        params: &RunPlaybookParams,
    ) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.run_playbook(params).await?)
    }

    /// The most recent runs of `playbook`, or of every playbook, in workspace `workspace`, or in
    /// every workspace, newest first.
    pub async fn runs(
        &self,
        playbook: Option<&str>,
        workspace: Option<u64>,
    ) -> Result<Vec<RunSummary>, CommandError> {
        Ok(self.client().await?.runs(playbook, workspace).await?.runs)
    }

    /// Run `run` with every step.
    pub async fn run(&self, run: u64) -> Result<RunInfo, CommandError> {
        Ok(self.client().await?.run(run).await?)
    }

    /// Passes run `run` to `on_change` now and on every change until it finishes or waits,
    /// or until [`Self::cancel`] is called with the same `request`.
    pub async fn watch_run(
        &self,
        request: String,
        run: u64,
        on_change: impl FnMut(&RunInfo),
    ) -> Result<RunInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let last = client.watch_run(run, on_change, stopped).await;
        self.forget_stream(&request);
        Ok(last?)
    }

    /// Decides what the run waits on as `params` asks, with `standing` letting the run's later
    /// G2 calls of the waiting call's tool run without asking.
    pub async fn decide_run(&self, params: &ApproveRunParams) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.decide_run(params).await?)
    }

    /// Sends run `run`'s model `instruction`. `on_queued` gets the run once the daemon has
    /// queued it, and the call answers once the model reads it. [`Self::cancel`] with the same
    /// `request` takes the instruction back, unless the model already has it.
    pub async fn steer_run(
        &self,
        request: String,
        run: u64,
        instruction: &str,
        on_queued: impl FnMut(&RunInfo),
    ) -> Result<RunSummary, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let read = client.steer_run(run, instruction, on_queued, stopped).await;
        self.forget_stream(&request);
        Ok(read?)
    }

    /// Stops run `run`. A finished run is left as it is.
    pub async fn cancel_run(&self, run: u64) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.cancel_run(run).await?)
    }

    /// Deletes finished run `run` and its steps.
    pub async fn delete_run(&self, run: u64) -> Result<(), CommandError> {
        Ok(self.client().await?.delete_run(run).await?)
    }

    /// Deletes every finished run in workspace `workspace`. Runs still going stay.
    pub async fn clear_runs(&self, workspace: u64) -> Result<(), CommandError> {
        Ok(self.client().await?.clear_runs(workspace).await?)
    }
}
