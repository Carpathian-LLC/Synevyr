//! A model step working toward a goal, and the instructions a person sends a step as it works.
//!
//! With a turn limit, a step's instruction is a goal. The model is offered
//! [`synevyr_protocol::methods::GOAL_TOOL`] to report the goal met, and a reply that calls no
//! tool goes back to it with a nudge to keep going, until it reports the goal met or uses up
//! its turns. A second model checks each report, as the `check` module says. The report only
//! ends the model's own work: the daemon records it as a call with the summary the model gave,
//! and never lets it or its check widen what the run may do, as `agent-rbac.md` section 7
//! requires.
//!
//! An instruction a person sends a running step joins the conversation as the model's next
//! turn starts, so the model reads it before it writes again.

use serde_json::{Value, json};
use synevyr_protocol::methods::{CallStatus, ChatMessage, GoalVerdict, Role, ToolCallInfo};
use synevyr_protocol::{ErrorCode, RpcError};

use super::{Conversation, Halt, Host, Place, round_limit};
use crate::providers::{Completion, ToolSpec, Turn};
use crate::state::StoredCall;

mod check;
#[cfg(test)]
mod tests;

/// The name the model calls [`synevyr_protocol::methods::GOAL_TOOL`] by.
pub(super) const CALLED: &str = "run_goal_met";

/// What goes back to the model when it reports the goal met without saying what it did.
const NO_SUMMARY: &str = "Say what you did in summary, then call run_goal_met again.";

/// What the model is told after a reply that called no tool, in a step working toward a goal.
const NUDGE: &str = "Keep working toward the goal. When it's met, call run_goal_met with a \
                     short summary of what you did.";

/// What goes before the instructions a person sent while the model worked.
const STEERED: &str = "A person sent an instruction while you worked:";

/// A step's goal: how many turns the step may take, and what the model said it did once it
/// reported the goal met.
pub(super) struct Goal {
    pub(super) turns: usize,
    pub(super) met: Option<String>,
}

/// How the model is offered [`synevyr_protocol::methods::GOAL_TOOL`].
pub(super) fn spec() -> ToolSpec {
    let summary =
        json!({"type": "string", "description": "What you did, and how it meets the goal."});
    ToolSpec {
        name: CALLED.to_owned(),
        description: "Report that the goal in your instructions is met. Your work on it ends \
                      after this turn, so call it only once the goal is met."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {"summary": summary},
            "required": ["summary"],
        }),
    }
}

/// `opening` with the system message that tells the model how a goal of `turns` turns works,
/// after the instructions and before the input.
pub(super) fn with_brief(mut opening: Vec<ChatMessage>, turns: usize) -> Vec<ChatMessage> {
    let content = format!(
        "Your instructions are a goal. You have up to {turns} turns to meet it. Each turn, \
         call the tools you need. When the goal is met, call {CALLED} with a short summary of \
         what you did. A reply that calls no tool doesn't end your work."
    );
    let brief = ChatMessage { role: Role::System, content, echo: None };
    let at = opening.iter().rposition(|said| said.role == Role::System).map_or(0, |at| at + 1);
    opening.insert(at, brief);
    opening
}

/// The message that brings the model `texts`, the instructions a person sent in the order
/// they came, or `None` for none.
pub(super) fn instruction(texts: &[String]) -> Option<ChatMessage> {
    if texts.is_empty() {
        return None;
    }
    let content = format!("{STEERED}\n\n{}", texts.join("\n\n"));
    Some(ChatMessage { role: Role::User, content, echo: None })
}

/// The summary in a goal report's `arguments`, trimmed, or `None` when it has none.
fn summary(arguments: &Value) -> Option<String> {
    let summary = arguments.get("summary").and_then(Value::as_str).map(str::trim);
    summary.filter(|summary| !summary.is_empty()).map(str::to_owned)
}

/// Why a step working toward a goal stopped at its turn limit of `turns`.
fn out_of_turns(turns: usize) -> RpcError {
    RpcError::new(
        ErrorCode::ROUND_LIMIT,
        format!(
            "The model didn't report the goal met in {turns} turns, so the step stopped. Raise \
             the turn limit, or split the goal into smaller steps."
        ),
    )
}

impl<H: Host> Conversation<'_, H> {
    /// How many rounds the answer may take: the goal's turns, or [`crate::tools::MAX_ROUNDS`].
    pub(super) fn limit(&self) -> usize {
        self.goal.as_ref().map_or(crate::tools::MAX_ROUNDS, |goal| goal.turns)
    }

    /// Whether the model reported the goal met.
    pub(super) fn met(&self) -> bool {
        self.goal.as_ref().is_some_and(|goal| goal.met.is_some())
    }

    /// Whether `called` is the goal report, which a step offers only with a goal.
    pub(super) fn is_goal_call(&self, called: &str) -> bool {
        self.goal.is_some() && called == CALLED
    }

    /// Whether `completion` reports the goal met among its calls.
    pub(super) fn reports(&self, completion: &Completion) -> bool {
        completion.calls.iter().any(|call| self.is_goal_call(&call.name))
    }

    /// Why the answer stopped at its last round without an answer.
    pub(super) fn out_of_rounds(&self) -> RpcError {
        self.goal.as_ref().map_or_else(round_limit, |goal| out_of_turns(goal.turns))
    }

    /// Settles the goal report at `place`. A report that doesn't say what the model did fails,
    /// for the model to try again. Otherwise a second model checks it, and the host records
    /// what the check found. Found met, or not checked, the report is done and its summary is
    /// what the step reports. Found not met, the reason goes back to the model, which works
    /// on, or the step fails with it when `place` is the last turn.
    pub(super) async fn report(
        &mut self,
        place: Place,
        info: &mut ToolCallInfo,
    ) -> Result<(), Halt> {
        let Some(summary) = summary(&info.arguments) else {
            let why = Some(NO_SUMMARY.to_owned());
            return self.change(place, info, CallStatus::Failed, why).await;
        };
        let checked = self.check_report(&summary).await?;
        self.host.goal_checked(&checked).await?;
        let said = match checked.verdict {
            GoalVerdict::Met => check::CHECKED_MET,
            GoalVerdict::Unchecked => check::UNCHECKED,
            GoalVerdict::NotMet => {
                let why = Some(check::not_met(&checked.reason));
                self.change(place, info, CallStatus::Failed, why).await?;
                if place.round.saturating_add(1) >= self.limit() {
                    return Err(Halt::Failed(check::not_met_at_last(&checked.reason)));
                }
                return Ok(());
            }
        };
        if let Some(goal) = self.goal.as_mut() {
            goal.met = Some(summary);
        }
        self.change(place, info, CallStatus::Done, Some(said.to_owned())).await
    }

    /// Notes a goal report among `calls`, a round recorded before a restart, that was done.
    pub(super) fn noted(&mut self, calls: &[StoredCall]) {
        let reported = calls
            .iter()
            .rev()
            .find(|call| call.info.status == CallStatus::Done && self.is_goal_call(&call.called));
        if let (Some(call), Some(goal)) = (reported, self.goal.as_mut()) {
            goal.met = summary(&call.info.arguments);
        }
    }

    /// Adds the instructions a person sent since the last turn, as the model reads them in
    /// round `round`.
    pub(super) async fn steer(&mut self, round: usize) -> Result<(), Halt> {
        let texts = self.host.steers(round).await?;
        if let Some(message) = instruction(&texts) {
            self.add_message(message);
        }
        Ok(())
    }

    /// What comes of the reply in round `round` that called no tool: the answer, unless the
    /// step works toward a goal or an instruction waits for the model. Then the reply is
    /// recorded as a round of its own and the model goes on, with a nudge toward the goal.
    pub(super) async fn replied(
        &mut self,
        round: usize,
        completion: Completion,
    ) -> Result<Option<Completion>, Halt> {
        let last = round.saturating_add(1) >= self.limit();
        if self.goal.is_none() && (last || !self.host.steered()) {
            return Ok(Some(completion));
        }
        if last {
            return Err(Halt::Failed(self.out_of_rounds()));
        }
        let stored = self.stored(round, &completion).await?;
        self.record(round, &stored).await?;
        self.went_on(completion.text);
        Ok(None)
    }

    /// Adds `text`, a reply that called no tool, to the conversation, then the nudge toward
    /// the goal when there is one.
    pub(super) fn went_on(&mut self, text: String) {
        if !text.is_empty() {
            let said = ChatMessage { role: Role::Assistant, content: text, echo: None };
            self.turns.push(Turn::Message(said));
        }
        if self.goal.is_some() {
            let nudge = ChatMessage { role: Role::User, content: NUDGE.to_owned(), echo: None };
            self.add_message(nudge);
        }
    }

    /// Adds `message` to the conversation, and to what the next model-log line says was sent.
    fn add_message(&mut self, message: ChatMessage) {
        self.told.push(message.clone());
        self.turns.push(Turn::Message(message));
    }
}
