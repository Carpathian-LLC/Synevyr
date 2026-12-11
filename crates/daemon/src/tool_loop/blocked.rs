//! A run's model step reporting a problem it can't get past.
//!
//! Every model step of a run is offered [`synevyr_protocol::methods::BLOCKED_TOOL`] beside its
//! other tools. When the model calls it with what it tried and what blocked it, the step stops
//! there and fails with that report, so a run nobody watches ends with the reason in view
//! rather than a model that guesses or calls the same tools until its turns run out. Like the
//! goal report, the call only ends the model's own work: it's recorded at G0 and never changes
//! what the run may do. A chat isn't offered it, since a person reads every reply there.

use serde_json::Value;
use synevyr_protocol::methods::{CallStatus, ToolCallInfo};
use synevyr_protocol::{ErrorCode, RpcError};

use super::role::own_spec;
use super::{Conversation, Halt, Host, Place};
use crate::providers::ToolSpec;

#[cfg(test)]
mod tests;

/// The name the model calls [`synevyr_protocol::methods::BLOCKED_TOOL`] by.
pub(super) const CALLED: &str = "run_blocked";

/// What goes back to the model when its report leaves out what it tried or what blocked it.
const UNSAID: &str = "Say what you tried and what blocked you, then call run_blocked again.";

/// What the report's call holds once the step stops on it.
const STOPPED: &str = "Reported. The step stopped here.";

/// How the model is offered [`synevyr_protocol::methods::BLOCKED_TOOL`].
pub(super) fn spec() -> ToolSpec {
    own_spec(
        CALLED,
        "Report a problem you can't get past, so the step stops and a person reads your \
         report. Call it when going on would mean guessing, or repeating what already failed. \
         Your work on the step ends with this call.",
        &[
            ("tried", "What you tried, and what happened."),
            ("blocked", "What stops you, and what would get you past it."),
        ],
    )
}

/// The report a call's `arguments` hold, as the step's error shows it, or `None` when what
/// the model tried or what blocked it is missing or blank.
fn report_in(arguments: &Value) -> Option<String> {
    let said = |name: &str| {
        let text = arguments.get(name).and_then(Value::as_str).map(str::trim);
        text.filter(|text| !text.is_empty())
    };
    let (tried, blocked) = (said("tried")?, said("blocked")?);
    Some(format!(
        "The model stopped on a problem it couldn't get past.\nWhat it tried: {tried}\nWhat \
         blocked it: {blocked}"
    ))
}

impl<H: Host> Conversation<'_, H> {
    /// Whether `called` is the problem report, which only a run's step is offered.
    pub(super) fn is_blocked_call(&self, called: &str) -> bool {
        self.host.run().is_some() && called == CALLED
    }

    /// Settles the problem report at `place`. A report that leaves out what the model tried or
    /// what blocked it fails, for the model to try again. Otherwise the call is done and the
    /// step stops, failing with `STEP_BLOCKED` and the report as its error.
    pub(super) async fn blocked(
        &mut self,
        place: Place,
        info: &mut ToolCallInfo,
    ) -> Result<(), Halt> {
        let Some(report) = report_in(&info.arguments) else {
            return self.change(place, info, CallStatus::Failed, Some(UNSAID.to_owned())).await;
        };
        self.change(place, info, CallStatus::Done, Some(STOPPED.to_owned())).await?;
        Err(Halt::Failed(RpcError::new(ErrorCode::STEP_BLOCKED, report)))
    }
}
