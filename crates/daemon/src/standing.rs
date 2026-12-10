//! Standing approvals, which chats and runs share. A person approving a waiting G2 call may let
//! the later G2 calls of the same tool in the same chat answer or run go without asking, up to
//! [`MAX_PREAUTHORIZED_CALLS`] of them for each approval. A G3 call never runs on one. Each
//! lives only as long as its run's task, its chat's answer, or the conversation the client
//! named for that answer, so it lapses when that ends or the daemon stops.

#[cfg(test)]
mod tests;

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{Grade, ToolCallInfo};

use crate::context::Call;
use crate::tool_admin;
use crate::tools::MAX_PREAUTHORIZED_CALLS;

/// The standing approvals a person gave one chat answer or run, in the order they came.
#[derive(Debug, Default)]
pub struct Grants {
    grants: Vec<Grant>,
}

/// One standing approval: later G2 calls of `tool` run without asking, up to
/// [`MAX_PREAUTHORIZED_CALLS`] of them.
#[derive(Debug)]
struct Grant {
    tool: String,
    /// The id of the call a person approved with it, which each call it lets run names.
    call: String,
    /// How many calls it let run so far.
    used: usize,
}

impl Grants {
    /// Lets later G2 calls of `tool` run on the approval a person gave with call `call`.
    /// `false` when that call already gave one, since a call takes one decision.
    pub fn give(&mut self, tool: &str, call: &str) -> bool {
        if self.grants.iter().any(|grant| grant.call == call) {
            return false;
        }
        self.grants.push(Grant { tool: tool.to_owned(), call: call.to_owned(), used: 0 });
        true
    }

    /// Takes back the approval given with call `call`.
    pub fn revoke(&mut self, call: &str) {
        self.grants.retain(|grant| grant.call != call);
    }

    /// The call whose approval lets a G2 call of `tool` run without asking, counting the call
    /// toward that approval's limit, or `None` when no approval of `tool` has room.
    pub fn spend(&mut self, tool: &str) -> Option<String> {
        let grant = self
            .grants
            .iter_mut()
            .find(|grant| grant.tool == tool && grant.used < MAX_PREAUTHORIZED_CALLS)?;
        grant.used = grant.used.saturating_add(1);
        Some(grant.call.clone())
    }
}

/// `INVALID_PARAMS` at `/standing` for a standing decision that doesn't approve.
pub fn only_approval() -> RpcError {
    let why = "Only an approval can stand. Send the decision without standing.";
    RpcError::invalid_field("/standing", why)
}

/// Gives the standing approval `grant` gives for the waiting call `waiting`, then approves the
/// call, and answers with it once it runs. Answers `None` when `grant` finds its chat answer
/// or run gone, or the call no longer waits. `revoke` takes the approval back unless the call
/// took the decision, so a decision cancelled before the call takes it, or sent after the
/// call stopped, leaves nothing standing.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/standing` when `waiting` is at G3, before anything is
/// given, or with `CANCELLED`.
pub async fn approve(
    call: &Call,
    waiting: &ToolCallInfo,
    grant: impl FnOnce() -> bool,
    revoke: impl FnOnce(),
) -> Result<Option<ToolCallInfo>, RpcError> {
    if waiting.grade >= Grade::G3 {
        let why = format!(
            "{} is at G3, and a G3 call asks every time. Approve this call without standing.",
            waiting.tool
        );
        return Err(RpcError::invalid_field("/standing", why));
    }
    if !grant() {
        return Ok(None);
    }
    let decided = match call.shared.gate.take(&waiting.id) {
        Some(decide) => tool_admin::deliver(&call.cancel, decide, true).await,
        None => Ok(None),
    };
    if !matches!(decided, Ok(Some(_))) {
        revoke();
    }
    decided
}
