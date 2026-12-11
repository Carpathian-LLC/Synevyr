//! The check a second model makes of a model's report that its step's goal is met.
//!
//! The check is a plain request: no tools, and a fresh context holding only the step's goal,
//! its input, what the model wrote and the summary it gave. It asks for a JSON verdict. The
//! verdict is another model's reading of the work, not proof, and it decides only whether the
//! model's own work goes on: it never changes a grade, a tool list or an approval, as
//! `agent-rbac.md` section 7 requires.

use serde::Deserialize;
use synevyr_protocol::methods::{ChatMessage, GoalCheck, GoalVerdict, Role};
use synevyr_protocol::{ErrorCode, RpcError};

use super::super::{Conversation, Halt, Host, plain};

#[cfg(test)]
mod tests;

/// The checking model's instructions.
const CHECKER: &str = "You check another model's work. It was given a goal and an input, and \
                       it reported the goal met. Read the goal, the input, what the model wrote \
                       and its summary, then decide whether the goal is met. You can't run \
                       tools, and you see nothing beyond the next message. Reply with JSON \
                       only, in this form: {\"met\": true, \"reason\": \"one or two sentences \
                       on why\"}.";

/// What stands in for a part of the check request that's empty.
const NONE_GIVEN: &str = "(none)";

/// Why a reply that isn't a verdict leaves the report unchecked.
const NOT_A_VERDICT: &str = "The checking model's reply wasn't a verdict in the form asked for.";

/// What goes back to the model when the check found its goal met.
pub(super) const CHECKED_MET: &str =
    "Goal reported met, and a second model's check agreed. Your work on it ends after this turn.";

/// What goes back to the model when the check couldn't be made, so its own report stands.
pub(super) const UNCHECKED: &str = "Goal reported met. A second model couldn't check it, so your \
                                    report stands, and your work on it ends after this turn.";

/// A verdict as the checking model writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    met: bool,
    reason: String,
}

/// The messages that ask a second model whether the goal in `opening`, the step's instruction
/// and input, is met by `answer`, what the model wrote, and `summary`, what it said it did.
pub(super) fn check_request(
    opening: &[ChatMessage],
    answer: &str,
    summary: &str,
) -> Vec<ChatMessage> {
    let joined = |role: Role| {
        let parts: Vec<&str> = opening
            .iter()
            .filter(|said| said.role == role)
            .map(|said| said.content.trim())
            .collect();
        given(&parts.join("\n\n")).to_owned()
    };
    let (goal, input) = (joined(Role::System), joined(Role::User));
    let content = format!(
        "Goal:\n{goal}\n\nInput:\n{input}\n\nWhat the model wrote:\n{}\n\nThe model's \
         summary:\n{}",
        given(answer.trim()),
        given(summary),
    );
    let said = |role, content: String| ChatMessage { role, content, echo: None };
    vec![said(Role::System, CHECKER.to_owned()), said(Role::User, content)]
}

/// `text`, or [`NONE_GIVEN`] when it's empty.
fn given(text: &str) -> &str {
    if text.is_empty() { NONE_GIVEN } else { text }
}

/// The verdict in `reply`: the JSON object asked for, alone or in one fenced block, with a
/// reason. Anything else leaves the report unchecked. A workflow's arrow that a model decides
/// on asks for the same JSON.
pub(crate) fn verdict(reply: &str) -> GoalCheck {
    let trimmed = reply.trim();
    let unfenced = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|inside| inside.strip_suffix("```"))
        .unwrap_or(trimmed);
    match serde_json::from_str::<Written>(unfenced.trim()) {
        Ok(Written { met, reason }) if !reason.trim().is_empty() => {
            let verdict = if met { GoalVerdict::Met } else { GoalVerdict::NotMet };
            GoalCheck { verdict, reason: reason.trim().to_owned() }
        }
        Ok(_) | Err(_) => unchecked(NOT_A_VERDICT),
    }
}

/// A check that couldn't be made, for `why`.
fn unchecked(why: &str) -> GoalCheck {
    GoalCheck { verdict: GoalVerdict::Unchecked, reason: why.to_owned() }
}

/// What goes back to the model when the check found its goal not met, for `reason`.
pub(super) fn not_met(reason: &str) -> String {
    format!(
        "A second model checked your report and found the goal not met: {reason} Keep working \
         toward the goal, then call run_goal_met again."
    )
}

/// Why a step ended when the check found its goal not met, for `reason`, with no turns left.
pub(super) fn not_met_at_last(reason: &str) -> RpcError {
    RpcError::new(
        ErrorCode::ROUND_LIMIT,
        format!(
            "The model reported the goal met on its last turn, but a second model's check \
             found it not met: {reason}"
        ),
    )
}

impl<H: Host> Conversation<'_, H> {
    /// What a second model finds of the model's report that the goal is met, with `summary`.
    /// A failed check request leaves the report unchecked, with why.
    pub(super) async fn check_report(&mut self, summary: &str) -> Result<GoalCheck, Halt> {
        let messages = check_request(self.ask.messages, &self.written, summary);
        let caller = self.ask.caller.clone();
        let cancel = self.ask.cancel;
        match plain::asked(self.shared, &self.route, caller, &messages, cancel).await {
            Ok(reply) => Ok(verdict(&reply)),
            Err(Halt::Failed(error)) => {
                Ok(unchecked(&format!("The check request failed: {}", error.message)))
            }
            Err(halt) => Err(halt),
        }
    }
}
