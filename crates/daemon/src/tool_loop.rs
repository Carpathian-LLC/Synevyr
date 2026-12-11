//! The tool loop: asks a model, runs the tools it calls, sends back what they returned and
//! asks again, until the model answers without calling one. Chats and the model steps of runs
//! both answer through it, so every model call routes, records and runs tools the same way.
//!
//! A round asks the model once. When the reply calls tools, the round is recorded with the
//! [`Host`], then each call settles in order: it runs at once, or first waits in the gate for a
//! person when its grade needs one. The next round sends the results back. One answer takes
//! at most [`MAX_ROUNDS`] rounds.
//!
//! An answer may take on a playbook: its instructions go first, then its skills and the
//! memories a person kept for it, the model is offered only its tools, and the tools it
//! pre-authorizes run without asking a person, never at G3. A run's person may also give a
//! call standing approval, which lets the run's later G2 calls of that tool run unasked.
//!
//! A step of a run may work toward a goal over several turns, and a person may send a running
//! step an instruction, which the model reads on its next turn. The `goal` module has both.
//! Any step of a run may stop on a problem the model reports it can't get past, as the
//! `blocked` module says, and before each round after the first the model reads how many
//! rounds it has used and has left and how long it has worked, as the `budget` module says.

mod blocked;
mod briefing;
mod budget;
mod goal;
mod helper;
mod host;
mod plain;
mod role;
mod route;
mod settle;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use synevyr_protocol::methods::{ChatMessage, CompleteResult};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio_util::sync::CancellationToken;

use crate::context::{Shared, failed};
use crate::model_log::{Caller, Recording};
use crate::providers::{self, Completion, ProviderError, Turn};
use crate::state::{StateError, StoredRound};
use crate::tools::{MAX_ROUNDS, Waiting};
use budget::Budget;
use goal::Goal;
use role::Role;
use route::{Route, route};

pub(crate) use goal::verdict;
pub use host::{Helped, Host, Place};
pub use plain::ask_plain;
pub(crate) use settle::finished;

/// What goes back to the model for a call a person declined.
pub const DECLINED: &str =
    "A person declined this call, so it didn't run. Go on without it, or say what you need it for.";

/// What goes between two rounds' text in the answer.
const SEPARATOR: &str = "\n\n";

/// What the loop is asked to answer.
pub struct Ask<'a> {
    /// The model to ask, or `None` for the playbook's model, or else the only one.
    pub model: Option<&'a str>,
    /// The conversation so far.
    pub messages: &'a [ChatMessage],
    /// Who asked, for the model log.
    pub caller: Caller,
    /// Fires when the chat or run stops.
    pub cancel: &'a CancellationToken,
    /// The name of the playbook the model takes on, or `None` for none.
    pub playbook: Option<&'a str>,
    /// How many turns the model may take toward the goal its instructions set, or `None` to
    /// answer once, as a chat does.
    pub max_turns: Option<usize>,
    /// The workspace whose folder the model's file and code tools reach, or `None` for a run
    /// started without one.
    pub workspace: Option<u64>,
}

/// Why the loop stopped before the model answered.
#[derive(Debug)]
pub enum Halt {
    /// Routing or the provider failed, or the model kept calling tools past the round limit.
    Failed(RpcError),
    /// The chat or run stopped while the model wrote or a tool ran, work that can't be picked
    /// back up, or a chat or a person stopped it while a call waited. The call ends stopped.
    Interrupted,
    /// The daemon stopped while a run's call waited for a person. The call stays as it was
    /// stored, waiting, for the next start to pick back up.
    WhileWaiting,
    /// The store couldn't be read or written.
    Store(StateError),
}

impl From<StateError> for Halt {
    fn from(error: StateError) -> Self {
        Self::Store(error)
    }
}

impl From<RpcError> for Halt {
    fn from(error: RpcError) -> Self {
        Self::Failed(error)
    }
}

/// A model step picked back up after a restart while one of its calls waited: every round it
/// recorded, the tools it started with, and that call's place in the gate, taken before the
/// run's task starts. The step goes on with the provider and model of its last round.
pub struct Resumed {
    /// The rounds, in order. The call waits in the last one.
    pub rounds: Vec<StoredRound>,
    /// The tools the step started with, by the names clients use, or none when the step was
    /// recorded before the daemon kept them.
    pub tools: Vec<String>,
    /// The waiting call's place in the gate.
    pub waiting: Waiting,
    /// The instructions a person sent the step, by the round the model read them in.
    pub steers: HashMap<usize, Vec<String>>,
}

/// One answer being worked out.
struct Conversation<'a, H> {
    shared: &'a Shared,
    ask: Ask<'a>,
    host: &'a mut H,
    route: Route,
    /// The playbook the answer is given in, and so the tools the model may call.
    role: Role,
    /// Whether the model takes tools. One that refused them before is offered none.
    takes_tools: bool,
    /// Everything sent to the model so far.
    turns: Vec<Turn>,
    /// The answer so far: each round's text, a blank line between two.
    written: String,
    /// The goal the step works toward, or `None` to answer once.
    goal: Option<Goal>,
    /// The messages added since the model was last asked, which the next model-log line says
    /// were sent.
    told: Vec<ChatMessage>,
    /// When the answer began, and the note the model read before the current round.
    budget: Budget,
}

/// Answers `ask`, offering the model every tool, or only its playbook's, unless it refused
/// tools before, and reporting to `host` as it goes. The tools offered stay the same in every
/// round. With a turn limit the model is also offered [`synevyr_protocol::methods::GOAL_TOOL`]
/// and goes on until it reports the goal met. A run's step is also offered
/// [`synevyr_protocol::methods::BLOCKED_TOOL`], to stop on a problem it can't get past.
/// `resumed` picks back up a model step whose call waited when the daemon stopped, on the
/// model and with the tools the step started with. Dropping the future drops the provider
/// connection or the running tool.
///
/// # Errors
///
/// Halts when the playbook isn't saved, routing or the provider fails, the provider a resumed
/// step started on is gone, the model can't call the tools its playbook or goal needs or
/// refuses tools after its first round, the model keeps calling past [`MAX_ROUNDS`] or doesn't
/// report its goal met within its turns, the model reports a problem it can't get past, the
/// chat or run stops, or the store fails.
pub async fn converse<H: Host>(
    shared: &Shared,
    ask: Ask<'_>,
    host: &mut H,
    resumed: Option<Resumed>,
) -> Result<CompleteResult, Halt> {
    let recorded = resumed.as_ref().map(|resumed| resumed.tools.as_slice()).unwrap_or_default();
    let mut role = Role::of(shared, ask.playbook, ask.workspace, recorded).await?;
    let goal = ask.max_turns.map(|turns| Goal { turns, met: None });
    role.offer_reports(goal.is_some(), host.run().is_some(), host.helps());
    // A step picked back up goes on with the model that began it, the one model that takes
    // back what it sent.
    let began = resumed.as_ref().and_then(|resumed| resumed.rounds.last());
    let route = route(shared, ask.model.or(role.model.as_deref()), began).await?;
    let takes_tools = if resumed.is_some() {
        true
    } else {
        let refused = shared.store.models_without_tools().await?;
        !refused.contains(&(route.provider.clone(), route.model.clone()))
    };
    if !takes_tools {
        if let Some(error) = role.refuses(&route.model, goal.is_some()) {
            return Err(Halt::Failed(error));
        }
        role.tools.clear();
    }
    let turns = opening_turns(&role, goal.as_ref(), ask.messages, &route);
    let (written, told, budget) = (String::new(), Vec::new(), Budget::start());
    let mut answer = Conversation {
        shared,
        ask,
        host,
        route,
        role,
        takes_tools,
        turns,
        written,
        goal,
        told,
        budget,
    };
    let first = match resumed {
        Some(Resumed { rounds, waiting, steers, .. }) => {
            answer.rebuild(rounds, steers, waiting).await?
        }
        None => 0,
    };
    if answer.met() {
        return Ok(answer.answered(&Completion::default()));
    }
    for round in first..answer.limit() {
        answer.steer(round).await?;
        answer.budget(round);
        if let Some(last) = answer.round(round).await? {
            return Ok(answer.answered(&last));
        }
    }
    Err(Halt::Failed(answer.out_of_rounds()))
}

/// The turns an answer opens with, as `route`'s model takes them: `role`'s instructions, the
/// brief on how `goal` works when the step has one, then `messages`.
fn opening_turns(
    role: &Role,
    goal: Option<&Goal>,
    messages: &[ChatMessage],
    route: &Route,
) -> Vec<Turn> {
    let opening = match goal {
        Some(goal) => goal::with_brief(role.opening(messages), goal.turns),
        None => role.opening(messages),
    };
    let turns = opening.into_iter();
    turns.filter_map(|said| providers::turn_of(said, &route.provider, &route.model)).collect()
}

impl<H: Host> Conversation<'_, H> {
    /// Asks the model once and settles the calls it made. The model's last reply once it
    /// answered without calling a tool, or once it reported its goal met.
    async fn round(&mut self, round: usize) -> Result<Option<Completion>, Halt> {
        let (completion, mut recording) = self.ask_model(round).await?;
        if completion.calls.is_empty() {
            drop(recording);
            return self.replied(round, completion).await;
        }
        if round.saturating_add(1) >= self.limit() && !self.reports(&completion) {
            return Err(Halt::Failed(self.out_of_rounds()));
        }
        let stored = self.stored(round, &completion).await?;
        self.record(round, &stored).await?;
        let results = self.settle(round, stored.calls, None, Some(&mut recording)).await?;
        // The line goes out with the round's calls as they ended.
        drop(recording);
        if self.met() {
            return Ok(Some(completion));
        }
        self.turns.extend(completion.into_turn());
        self.turns.push(Turn::Results(results));
        Ok(None)
    }

    /// Records round `round` as `stored` holds it, after the tools the answer offers when it's
    /// the first.
    async fn record(&mut self, round: usize, stored: &StoredRound) -> Result<(), Halt> {
        if round == 0 {
            self.host.fixed_tools(self.role.names(&self.shared.tools)).await?;
        }
        self.host.round(round, stored).await?;
        Ok(())
    }

    /// Asks the model for round `round`, recording the call. A model that refuses the tools
    /// is marked as taking none. In the first round it's asked again without them, unless
    /// its playbook lists tools; a later round sends back what the tools returned, so the
    /// answer fails rather than go on with fewer tools than it started with.
    async fn ask_model(&mut self, round: usize) -> Result<(Completion, Recording), Halt> {
        let told = std::mem::take(&mut self.told);
        loop {
            // Later rounds send the conversation again, which the first round's line holds,
            // with any message added since the last round.
            let sent: Vec<ChatMessage> = if round == 0 { self.opened_with() } else { told.clone() };
            let Route { provider, model, .. } = &self.route;
            let caller = self.ask.caller.clone();
            let mut recording =
                self.shared.model_log.begin(provider, model, caller, &sent).in_round(round);
            let outcome = self.ask_once(&mut recording).await?;
            let outcome = outcome.map_err(|e| e.without_key(&self.route.endpoint));
            let refused = matches!(outcome, Err(ProviderError::NoTools(_)));
            let outcome = outcome.map_err(|e| failed(self.route.label, &e));
            recording.finish(&outcome);
            let error = match outcome {
                Ok(completion) => return Ok((completion, recording)),
                Err(error) if refused && !self.role.tools.is_empty() => error,
                Err(error) => return Err(Halt::Failed(error)),
            };
            drop(recording);
            self.shared.store.mark_without_tools(&self.route.provider, &self.route.model).await?;
            self.takes_tools = false;
            if let Some(error) = self.role.refuses(&self.route.model, self.goal.is_some()) {
                return Err(Halt::Failed(error));
            }
            if round > 0 {
                return Err(Halt::Failed(error));
            }
            self.role.tools.clear();
        }
    }

    /// The messages the conversation opened with, the playbook's instructions first, before
    /// any round's calls.
    fn opened_with(&self) -> Vec<ChatMessage> {
        let messages = self.turns.iter().map_while(|turn| match turn {
            Turn::Message(message) => Some(message.clone()),
            Turn::Calls(_) | Turn::Results(_) => None,
        });
        messages.collect()
    }

    /// Asks the model once with the conversation so far, streaming its text to the host and
    /// `recording`.
    async fn ask_once(
        &mut self,
        recording: &mut Recording,
    ) -> Result<Result<Completion, ProviderError>, Halt> {
        let Self { shared, ask, host, route, role, turns, written, .. } = self;
        let request = providers::Request { model: &route.model, turns, tools: &role.tools };
        let mut starts_round = true;
        let mut forward = |piece: &str| {
            recording.push(piece);
            pass_on(&mut **host, written, piece, starts_round);
            starts_round = false;
        };
        let asked = providers::complete(&shared.http, &route.endpoint, &request, &mut forward);
        tokio::select! {
            () = ask.cancel.cancelled() => Err(Halt::Interrupted),
            outcome = asked => Ok(outcome),
        }
    }

    /// The answer, once the model gave it in `last`, with what a later chat turn sends back.
    /// A step that reported its goal met without writing anything answers with the summary
    /// it gave.
    fn answered(self, last: &Completion) -> CompleteResult {
        let no_tools = !self.takes_tools;
        let Route { provider, model, .. } = self.route;
        let echo = providers::carried(&self.turns, last, &provider, &model);
        let text = match self.goal.and_then(|goal| goal.met) {
            Some(summary) if self.written.trim().is_empty() => summary,
            Some(_) | None => self.written,
        };
        CompleteResult { provider, model, text, no_tools, echo }
    }
}

/// Passes `piece` to `host` and adds it to the answer in `written`, after a blank line when it
/// starts a round's text and the answer already holds some.
fn pass_on<H: Host + ?Sized>(host: &mut H, written: &mut String, piece: &str, starts_round: bool) {
    if starts_round && !written.is_empty() {
        host.text(SEPARATOR);
        written.push_str(SEPARATOR);
    }
    host.text(piece);
    written.push_str(piece);
}

/// Why an answer stopped when its model kept calling tools for [`MAX_ROUNDS`] rounds.
fn round_limit() -> RpcError {
    RpcError::new(
        ErrorCode::ROUND_LIMIT,
        format!(
            "The model called tools for {MAX_ROUNDS} rounds without answering, so it was \
             stopped. Ask for a smaller part of the task."
        ),
    )
}
