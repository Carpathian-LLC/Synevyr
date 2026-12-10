//! `tool.list`, `tool.grade`, `tool.auto` and `tool.decide`.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, AutoToolParams, DecideCallParams, GradeToolParams, ToolCallInfo, ToolsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::context::{Call, cancelled, result};
use crate::state::CallAt;
use crate::tools::{Decision, Registry, Tool};
use crate::{runs, standing};

/// Every tool models can call, with the grade each runs at, leaving out a tool whose level the
/// person doesn't hold.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let mut tools = shared.tools.infos(&shared.store).await?;
    let held = |name: &str| shared.tools.find(name).is_none_or(|tool| tool.held(&shared.account));
    tools.retain(|info| held(&info.name));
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
    let auto = shared.store.auto_tools().await?.contains(tool.name());
    result(methods::TOOL_GRADE, &tool.info(params.grade, auto))
}

/// Sets a tool to Auto, so its calls run without asking at any grade, or takes it off. Only
/// a person sets it, so it's taken only from the app and the command line: a model or an
/// agent's harness never puts its own tools on Auto. A call already waiting keeps waiting.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/auto` from any other client, and with `TOOL_NOT_FOUND` at
/// `/tool` when no tool has that name.
pub async fn auto(call: &Call, params: AutoToolParams) -> Result<Value, RpcError> {
    if !methods::is_person_client(&call.client) {
        let why = "Only a person can turn Auto on or off, from the Synevyr app or the synevyr \
                   command line.";
        return Err(RpcError::with_field(ErrorCode::INVALID_PARAMS, "/auto", why));
    }
    let shared = &call.shared;
    // Held to the write, as for a grade, so no integration removed meanwhile leaves its tool
    // on Auto for the next tool of that name.
    let _changing = shared.tools.integrated().changing().await;
    let tool = found(&shared.tools, &params.tool, "/tool")?;
    shared.store.set_tool_auto(tool.name(), params.auto).await?;
    let grade = tool.graded(&shared.store.tool_grades().await?);
    result(methods::TOOL_AUTO, &tool.info(grade, params.auto))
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
/// declined. With `standing`, the approval also lets the later G2 calls of the same tool in
/// the same chat answer or run go without asking, as [`standing::approve`] does.
///
/// # Errors
///
/// Fails with `CALL_NOT_WAITING` at `/call` when no call with that id waits, or `CANCELLED`.
/// With `standing`, fails with `INVALID_PARAMS` at `/standing` when it comes with a decline
/// or the call is G3.
pub async fn decide(call: &Call, params: DecideCallParams) -> Result<Value, RpcError> {
    let decided = if params.standing {
        stand(call, &params).await?
    } else {
        match call.shared.gate.take(&params.call) {
            Some(decide) => deliver(&call.cancel, decide, params.approve).await?,
            None => None,
        }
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

/// Approves the call `params` names with a standing approval for the chat answer or run it
/// belongs to, and answers with it once it runs, or `None` when no call with that id waits.
async fn stand(call: &Call, params: &DecideCallParams) -> Result<Option<ToolCallInfo>, RpcError> {
    if !params.approve {
        return Err(standing::only_approval());
    }
    let chats = &call.shared.chats;
    if let Some((chat, waiting)) = chats.waiting(&params.call) {
        let grant = || chats.grant(&chat, &waiting.tool, &waiting.id);
        let revoke = || chats.revoke(&chat, &waiting.id);
        return standing::approve(call, &waiting, grant, revoke).await;
    }
    match CallAt::parse(&params.call) {
        Some(at) => runs::stand_call(call, at.run, &params.call).await,
        None => Ok(None),
    }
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
