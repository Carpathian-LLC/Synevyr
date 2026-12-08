//! `tool.list`, `tool.grade` and `tool.decide`.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, DecideCallParams, GradeToolParams, ToolCallInfo, ToolsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::context::{Call, cancelled, result};
use crate::tools::{Decision, Registry, Tool};

/// Every tool models can call, with the grade each runs at.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let tools = call.shared.tools.infos(&call.shared.store).await?;
    result(methods::TOOL_LIST, &ToolsResult { tools })
}

/// Sets the grade a tool's calls run at from now on. A call already made keeps the grade it
/// was made at.
///
/// # Errors
///
/// Fails with `TOOL_NOT_FOUND` at `/tool` when no tool has that name, and with
/// `GRADE_BELOW_FLOOR` at `/grade` below the tool's floor.
pub async fn grade(call: &Call, params: GradeToolParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    // Held to the write, so no integration removed or refreshed meanwhile loses its tool after
    // the lookup and then gets its grade back, which the next tool of that name would inherit.
    let _changing = shared.tools.integrated().changing().await;
    let tool = found(&shared.tools, &params.tool, "/tool")?;
    let floor = tool.floor();
    if params.grade < floor {
        let (name, floor) = (tool.name(), floor.as_str());
        let why = match &tool {
            Tool::Builtin(_) => format!("{name} can't run below {floor}, the grade it starts at."),
            Tool::Integrated(_) => format!(
                "{name} comes from an integration, so it can't run below {floor}. G0 is kept for \
                 tools Synevyr ships that only read."
            ),
        };
        return Err(RpcError::with_field(ErrorCode::GRADE_BELOW_FLOOR, "/grade", why));
    }
    // The store keeps only a grade set away from the one the tool starts at, so a start that
    // changes later holds.
    let set = (params.grade != tool.start()).then_some(params.grade);
    shared.store.set_tool_grade(tool.name(), set).await?;
    result(methods::TOOL_GRADE, &tool.info(params.grade))
}

/// The tool `name` names, or `TOOL_NOT_FOUND` pointing at `field`, the param that holds the
/// name.
///
/// # Errors
///
/// Fails with `TOOL_NOT_FOUND` when no tool has that name.
pub fn found(tools: &Registry, name: &str, field: &str) -> Result<Tool, RpcError> {
    tools.find(name).ok_or_else(|| no_tool(name, field))
}

/// `TOOL_NOT_FOUND` for `name`, which the param at `field` holds.
pub fn no_tool(name: &str, field: &str) -> RpcError {
    let why = format!("There's no tool named {name}.");
    RpcError::with_field(ErrorCode::TOOL_NOT_FOUND, field, why)
}

/// Approves or declines a call waiting for a person, and answers with it once it's running or
/// declined.
///
/// # Errors
///
/// Fails with `CALL_NOT_WAITING` at `/call` when no call with that id waits, or `CANCELLED`.
pub async fn decide(call: &Call, params: DecideCallParams) -> Result<Value, RpcError> {
    let decided = match call.shared.gate.take(&params.call) {
        Some(decide) => deliver(&call.cancel, decide, params.approve).await?,
        None => None,
    };
    let Some(info) = decided else {
        let why = format!(
            "No tool call {} is waiting for a decision. It was decided already, or its chat or \
             run stopped.",
            params.call
        );
        return Err(RpcError::with_field(ErrorCode::CALL_NOT_WAITING, "/call", why));
    };
    result(methods::TOOL_DECIDE, &info)
}

/// Sends a decision through `decide`, taken out of the gate, and returns the call once it's
/// running or declined, or `None` when its chat or run stopped before it took the decision.
/// Cancelling stops the wait, not the decision.
///
/// # Errors
///
/// Fails with `CANCELLED` when `cancel` fires first, or in the same moment as the call takes
/// the decision.
pub async fn deliver(
    cancel: &CancellationToken,
    decide: oneshot::Sender<Decision>,
    approve: bool,
) -> Result<Option<ToolCallInfo>, RpcError> {
    let (taken, took) = oneshot::channel();
    if decide.send(Decision { approve, taken }).is_err() {
        return Ok(None);
    }
    tokio::select! {
        // A stop that arrives with the call's answer wins, as it does in the tool loop's own
        // wait, so a cancelled caller is never told the call took.
        biased;
        () = cancel.cancelled() => Err(cancelled()),
        took = took => Ok(took.ok()),
    }
}
