//! `run.list`, `run.get`, `run.watch`, `run.approve`, `run.cancel` and `run.steer`.

mod steer;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ApproveRunParams, ListRunsParams, RunChangedParams, RunInfo, RunParams, RunsResult,
    StepStatus,
};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio::sync::broadcast::{self, error::RecvError};

use crate::context::{Call, cancelled, internal, result, send_notification};
use crate::tool_admin;

pub use steer::{stand_call, steer};

/// The most recent runs, newest first, with every run still waiting for approval however old.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call, params: ListRunsParams) -> Result<Value, RpcError> {
    let runs = call.shared.store.runs(params.playbook).await?;
    result(methods::RUN_LIST, &RunsResult { runs })
}

/// One run with every step, including what its running step has streamed so far.
///
/// # Errors
///
/// Fails with `RUN_NOT_FOUND` when there's no run with that number.
pub async fn get(call: &Call, params: RunParams) -> Result<Value, RpcError> {
    result(methods::RUN_GET, &load(call, params.run).await?)
}

/// Sends the run as `run.changed` now and on every change, and answers with it once it
/// finishes or waits for approval.
///
/// # Errors
///
/// Fails with `RUN_NOT_FOUND` when there's no run with that number, or `CANCELLED`.
pub async fn watch(call: &Call, params: RunParams) -> Result<Value, RpcError> {
    let mut updates = call.shared.engine.subscribe();
    loop {
        let run = load(call, params.run).await?;
        let note = RunChangedParams { request: call.id.clone(), run: run.clone() };
        send_notification(&call.out, methods::RUN_CHANGED, &note);
        if run.summary.status.is_resting() {
            return result(methods::RUN_WATCH, &run);
        }
        next_change(call, &mut updates, params.run).await?;
    }
}

/// Approves or rejects the step run `run` is waiting on, and answers once the run has moved
/// on: past that step after an approval, finished after a rejection. A workflow's run asking
/// whether to take a path moves past the step either way, since a path not taken ends nothing.
/// A later approval step the run reaches doesn't hold the answer back. A model step waiting
/// on a tool call has the call approved or declined, as `tool.decide` would, and answers once
/// the call is running or declined. With `standing`, the run's later G2 calls of the same
/// tool run without asking.
///
/// # Errors
///
/// Fails with `RUN_NOT_FOUND`, or `RUN_NOT_WAITING` when nothing in the run is waiting. With
/// `standing`, fails with `INVALID_PARAMS` at `/standing` when it comes with a rejection, the
/// run waits at an approval step, or the waiting call is G3.
pub async fn approve(call: &Call, params: ApproveRunParams) -> Result<Value, RpcError> {
    if params.standing {
        return steer::standing(call, &params).await;
    }
    let mut updates = call.shared.engine.subscribe();
    load(call, params.run).await?;
    let Some(position) = call.shared.engine.decide(params.run, params.approve) else {
        return approve_call(call, &params).await;
    };
    loop {
        next_change(call, &mut updates, params.run).await?;
        let run = load(call, params.run).await?;
        let passed = run.steps.get(position).is_some_and(|step| step.status == StepStatus::Done);
        if run.summary.finished_at.is_some() || passed {
            return result(methods::RUN_APPROVE, &run.summary);
        }
    }
}

/// Approves or declines the tool call run `run` waits on, and answers with the run once the
/// call is running or declined.
async fn approve_call(call: &Call, params: &ApproveRunParams) -> Result<Value, RpcError> {
    let decided = match call.shared.gate.take_for_run(params.run) {
        Some(decide) => tool_admin::deliver(&call.cancel, decide, params.approve).await?,
        None => None,
    };
    if decided.is_none() {
        return Err(not_waiting(params.run));
    }
    result(methods::RUN_APPROVE, &load(call, params.run).await?.summary)
}

/// `RUN_NOT_WAITING` for run `run`.
fn not_waiting(run: u64) -> RpcError {
    RpcError::new(ErrorCode::RUN_NOT_WAITING, format!("Run {run} isn't waiting for an approval."))
}

/// Stops run `run`, and answers once it has recorded how it ended. A finished run is left
/// as it is.
///
/// # Errors
///
/// Fails with `RUN_NOT_FOUND` when there's no run with that number.
pub async fn cancel(call: &Call, params: RunParams) -> Result<Value, RpcError> {
    let mut updates = call.shared.engine.subscribe();
    let run = load(call, params.run).await?;
    if run.summary.status.is_resting() && run.summary.finished_at.is_some() {
        return result(methods::RUN_CANCEL, &run.summary);
    }
    if call.shared.engine.cancel(params.run) {
        while load(call, params.run).await?.summary.finished_at.is_none() {
            next_change(call, &mut updates, params.run).await?;
        }
    }
    result(methods::RUN_CANCEL, &load(call, params.run).await?.summary)
}

/// Run `id` with every step, including what its running step has streamed so far.
///
/// # Errors
///
/// Fails with `RUN_NOT_FOUND` when there's no run with that number.
pub async fn load(call: &Call, id: u64) -> Result<RunInfo, RpcError> {
    let shared = &call.shared;
    shared
        .engine
        .load_run(&shared.store, id)
        .await?
        .ok_or_else(|| RpcError::new(ErrorCode::RUN_NOT_FOUND, format!("There's no run {id}.")))
}

/// Waits until run `id` changes. A watcher that fell behind takes that as a change, since it
/// reloads the run either way.
async fn next_change(
    call: &Call,
    updates: &mut broadcast::Receiver<u64>,
    id: u64,
) -> Result<(), RpcError> {
    loop {
        let update = tokio::select! {
            () = call.cancel.cancelled() => return Err(cancelled()),
            update = updates.recv() => update,
        };
        match update {
            Ok(run) if run == id => return Ok(()),
            Ok(_) => {}
            Err(RecvError::Lagged(_)) => return Ok(()),
            Err(RecvError::Closed) => return Err(internal("The run engine stopped.")),
        }
    }
}
