//! Workflow runs: starting one, following it, and everything a person sends it as it goes.

use std::future::Future;

use synevyr_protocol::methods::{
    self, ApproveRunParams, ListRunsParams, RunChangedParams, RunInfo, RunParams, RunSummary,
    RunWorkflowParams, RunsResult, SteerRunParams,
};

use super::Client;
use crate::ClientError;

#[cfg(test)]
mod tests;

impl Client {
    /// Starts a run of `workflow` on `input`, with this client as its controller.
    ///
    /// # Errors
    ///
    /// Fails when no workflow has that name, or with `INVALID_PARAMS` pointing at `/input` when
    /// the input is blank.
    pub async fn run_workflow(
        &mut self,
        workflow: &str,
        input: &str,
    ) -> Result<RunSummary, ClientError> {
        let (workflow, input) = (workflow.to_owned(), input.to_owned());
        self.start_run(&RunWorkflowParams { workflow, input, max_turns: None }).await
    }

    /// Starts a run as `params` asks, with this client as its controller. With
    /// `params.max_turns`, each model step works toward its instruction as a goal for up to
    /// that many turns.
    ///
    /// # Errors
    ///
    /// Fails when no workflow has that name, or with `INVALID_PARAMS` pointing at `/input` when
    /// the input is blank or at `/max_turns` when the limit is out of range.
    pub async fn start_run(
        &mut self,
        params: &RunWorkflowParams,
    ) -> Result<RunSummary, ClientError> {
        self.call(methods::WORKFLOW_RUN, params).await
    }

    /// The most recent runs, newest first, of `workflow` or of every workflow, with every older
    /// run of theirs still waiting for approval.
    ///
    /// # Errors
    ///
    /// Fails when the connection breaks.
    pub async fn runs(&mut self, workflow: Option<&str>) -> Result<RunsResult, ClientError> {
        let params = ListRunsParams { workflow: workflow.map(str::to_owned) };
        self.call(methods::RUN_LIST, &params).await
    }

    /// One run with every step.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run.
    pub async fn run(&mut self, run: u64) -> Result<RunInfo, ClientError> {
        self.call(methods::RUN_GET, &RunParams { run }).await
    }

    /// Follows run `run`: `on_change` gets the run now and after every change, until it
    /// finishes or waits for approval, which is what the call returns. When `cancel` resolves
    /// first, the watch stops with `CANCELLED` and the run carries on.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run, the watch is cancelled, or the connection breaks.
    pub async fn watch_run(
        &mut self,
        run: u64,
        mut on_change: impl FnMut(&RunInfo),
        cancel: impl Future<Output = ()>,
    ) -> Result<RunInfo, ClientError> {
        let on_note = |changed: RunChangedParams| on_change(&changed.run);
        self.stream(methods::RUN_WATCH, &RunParams { run }, on_note, cancel).await
    }

    /// Approves, or with `approve` false rejects, the step run `run` is waiting on. When a
    /// model step's tool call is what waits, `true` runs the call and `false` declines it.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run or it isn't waiting.
    pub async fn approve_run(
        &mut self,
        run: u64,
        approve: bool,
    ) -> Result<RunSummary, ClientError> {
        self.decide_run(&ApproveRunParams { run, approve, standing: false }).await
    }

    /// Decides what the run waits on as `params` asks. With `params.standing`, the waiting
    /// tool call runs and the run's later G2 calls of the same tool run without asking.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run or it isn't waiting, or with `INVALID_PARAMS` at
    /// `/standing` when a standing approval can't apply: a rejection, an approval step, or a
    /// G3 call.
    pub async fn decide_run(
        &mut self,
        params: &ApproveRunParams,
    ) -> Result<RunSummary, ClientError> {
        self.call(methods::RUN_APPROVE, params).await
    }

    /// Sends run `run`'s model `instruction`, which it reads as its next turn starts.
    /// `on_queued` gets the run once the daemon has queued the instruction, and the call
    /// answers once the model has it. When `cancel` resolves first, the daemon takes the
    /// instruction back unless the model already has it.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run, the run finished first, the instruction is blank, or
    /// the call is cancelled.
    pub async fn steer_run(
        &mut self,
        run: u64,
        instruction: &str,
        mut on_queued: impl FnMut(&RunInfo),
        cancel: impl Future<Output = ()>,
    ) -> Result<RunSummary, ClientError> {
        let params = SteerRunParams { run, instruction: instruction.to_owned() };
        let on_note = |queued: RunChangedParams| on_queued(&queued.run);
        self.stream(methods::RUN_STEER, &params, on_note, cancel).await
    }

    /// Stops run `run`. A finished run is left as it is.
    ///
    /// # Errors
    ///
    /// Fails when there's no such run.
    pub async fn cancel_run(&mut self, run: u64) -> Result<RunSummary, ClientError> {
        self.call(methods::RUN_CANCEL, &RunParams { run }).await
    }
}
