//! A run's model step handing a task to a helper.
//!
//! A model step of a run that isn't a helper's own is offered
//! [`synevyr_protocol::methods::HELPER_TOOL`] beside its other tools. When the model calls it
//! with a task, the daemon starts a helper, a run of its own with one model step that starts
//! from the task alone, and the call runs until the helper ends. The helper's answer goes back
//! to the model as the call's result. Like the goal report, the call is recorded at G0: the
//! helper's own calls are graded, and ask a person, as any run's are. A helper isn't offered
//! the tool, so a helper never starts another.

use synevyr_protocol::methods::{CallStatus, ToolCallInfo};

use super::role::own_spec;
use super::{Conversation, Halt, Helped, Host, Place};
use crate::providers::ToolSpec;

#[cfg(test)]
mod tests;

/// The name the model calls [`synevyr_protocol::methods::HELPER_TOOL`] by.
pub(super) const CALLED: &str = "run_start_helper";

/// What goes back to the model when its call leaves the task out.
const UNSAID: &str = "Say what the helper should do, then call run_start_helper again.";

/// How the model is offered [`synevyr_protocol::methods::HELPER_TOOL`].
pub(super) fn spec() -> ToolSpec {
    own_spec(
        CALLED,
        "Hand a task to a helper: another model that works on it alone, with the same tools, \
         and answers you. Use it for a side task whose steps you don't need to see, such as a \
         long search, so your own work stays on the main task. The helper starts with nothing \
         but the task, so say everything it needs to know.",
        &[("task", "What the helper should do, with everything it needs to know.")],
    )
}

/// The task a call's `arguments` hold, or `None` when it's missing or blank.
fn task_in(arguments: &serde_json::Value) -> Option<String> {
    let task = arguments.get("task").and_then(serde_json::Value::as_str).map(str::trim);
    task.filter(|task| !task.is_empty()).map(str::to_owned)
}

impl<H: Host> Conversation<'_, H> {
    /// Whether `called` is the helper tool, which only a step that can start helpers is
    /// offered.
    pub(super) fn is_helper_call(&self, called: &str) -> bool {
        self.host.helps() && called == CALLED
    }

    /// Settles the helper call at `place`. A call that leaves the task out fails, for the model
    /// to try again. Otherwise the call runs until the helper ends: done with its answer, or
    /// failed with why it didn't finish. When the step is stopped first, the call ends stopped.
    pub(super) async fn help(&mut self, place: Place, info: &mut ToolCallInfo) -> Result<(), Halt> {
        let Some(task) = task_in(&info.arguments) else {
            return self.change(place, info, CallStatus::Failed, Some(UNSAID.to_owned())).await;
        };
        self.change(place, info, CallStatus::Running, None).await?;
        match self.host.helper(&task).await? {
            Helped::Answered(answer) => {
                self.change(place, info, CallStatus::Done, Some(answer)).await
            }
            Helped::Failed(why) => self.change(place, info, CallStatus::Failed, Some(why)).await,
            Helped::Stopped => Err(Halt::Interrupted),
        }
    }
}
