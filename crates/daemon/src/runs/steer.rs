//! What a person sends a run while it goes: `run.steer`, an instruction its model reads on its
//! next turn, and `run.approve` or `tool.decide` with `standing`, which lets its later calls of
//! a tool run without asking.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ApproveRunParams, CallStatus, RunChangedParams, RunInfo, SteerRunParams, StepKind,
    StepStatus, ToolCallInfo,
};
use synevyr_protocol::{ErrorCode, RpcError};

use super::{load, not_waiting};
use crate::context::{Call, cancelled, result, send_notification};
use crate::standing;

/// Sends `instruction` to run `run`'s model, which reads it as its next turn starts. Sends the
/// run as `run.changed` once the instruction is queued, and answers with the run once the
/// model has it. An instruction sent while the run waits for a person reaches the model once
/// the run goes on. Without a goal, a step whose model has already answered takes one more
/// turn to read it.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/instruction` when it's blank, `RUN_NOT_FOUND`,
/// `RUN_FINISHED` when the run ended before its model could read it, or `CANCELLED`, which
/// takes the instruction back unless the model already has it.
pub async fn steer(call: &Call, params: SteerRunParams) -> Result<Value, RpcError> {
    let instruction = params.instruction.trim();
    if instruction.is_empty() {
        let why = "The instruction is blank. Say what the model should do next.";
        return Err(RpcError::invalid_field("/instruction", why));
    }
    let run = load(call, params.run).await?;
    let engine = &call.shared.engine;
    let queued = if run.summary.finished_at.is_some() {
        None
    } else {
        engine.steer(params.run, instruction.to_owned())
    };
    let Some((number, mut read)) = queued else {
        return Err(finished(params.run));
    };
    let note = RunChangedParams { request: call.id.clone(), run };
    send_notification(&call.out, methods::RUN_CHANGED, &note);
    let read = tokio::select! {
        biased;
        () = call.cancel.cancelled() => {
            if engine.withdraw(params.run, number) {
                return Err(cancelled());
            }
            read.await
        }
        read = &mut read => read,
    };
    read.map_err(|_| finished(params.run))?;
    result(methods::RUN_STEER, &load(call, params.run).await?.summary)
}

/// `RUN_FINISHED` for run `run`.
fn finished(run: u64) -> RpcError {
    let why = format!("Run {run} has finished, so its model can't read an instruction.");
    RpcError::new(ErrorCode::RUN_FINISHED, why)
}

/// Approves the tool call run `run` waits on and lets the run's later G2 calls of the same
/// tool run without asking, up to [`crate::tools::MAX_PREAUTHORIZED_CALLS`] of them, each
/// recorded with the call approved here as its grant. Cancelled once the call has the
/// decision, the call still runs, and the standing approval is taken back.
pub(super) async fn standing(call: &Call, params: &ApproveRunParams) -> Result<Value, RpcError> {
    if !params.approve {
        return Err(standing::only_approval());
    }
    let run = load(call, params.run).await?;
    let waits = |kind| run.steps.iter().any(|s| s.kind == kind && s.status == StepStatus::Waiting);
    if waits(StepKind::Approval) {
        let why = "The run waits at an approval step, which asks every time. Approve it without \
                   standing.";
        return Err(RpcError::invalid_field("/standing", why));
    }
    let Some(waiting) = waiting_call(&run, |_| true) else {
        return Err(not_waiting(params.run));
    };
    if stand(call, params.run, waiting).await?.is_none() {
        return Err(not_waiting(params.run));
    }
    result(methods::RUN_APPROVE, &load(call, params.run).await?.summary)
}

/// `tool.decide` with `standing` for call `id` of run `run`: approves the call and lets the
/// run's later G2 calls of the same tool run without asking, as `run.approve` with `standing`
/// does. Answers with the call once it runs, or `None` when there's no such run or the call
/// doesn't wait.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/standing` when the call is G3, `CANCELLED`, or when the
/// store can't be read.
pub async fn stand_call(call: &Call, run: u64, id: &str) -> Result<Option<ToolCallInfo>, RpcError> {
    let shared = &call.shared;
    let Some(info) = shared.engine.load_run(&shared.store, run).await? else {
        return Ok(None);
    };
    match waiting_call(&info, |waiting| waiting.id == id) {
        Some(waiting) => stand(call, run, waiting).await,
        None => Ok(None),
    }
}

/// The call `run` waits on that `wanted` takes, if it waits on one.
fn waiting_call(run: &RunInfo, wanted: impl Fn(&ToolCallInfo) -> bool) -> Option<&ToolCallInfo> {
    let mut calls = run.steps.iter().flat_map(|step| &step.calls);
    calls.find(|call| call.status == CallStatus::Waiting && wanted(call))
}

/// Gives run `run` a standing approval for its waiting call `waiting`, then approves the call,
/// as [`standing::approve`] does.
async fn stand(
    call: &Call,
    run: u64,
    waiting: &ToolCallInfo,
) -> Result<Option<ToolCallInfo>, RpcError> {
    let engine = &call.shared.engine;
    let grant = || engine.grant(run, &waiting.tool, &waiting.id);
    let revoke = || engine.revoke(run, &waiting.id);
    standing::approve(call, waiting, grant, revoke).await
}
