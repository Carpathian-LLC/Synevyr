//! The tool loop: asks a model, runs the tools it calls, sends back what they returned and
//! asks again, until the model answers without calling one. Chats and workflow model steps
//! both answer through it, so every model call routes, records and runs tools the same way.
//!
//! A round asks the model once. When the reply calls tools, the round is recorded with the
//! [`Host`], then each call settles in order: it runs at once, or first waits in the gate for a
//! person when its grade needs one. The next round sends the results back. One answer takes
//! at most [`MAX_ROUNDS`] rounds.
//!
//! An answer may take on a playbook: its instructions go first, then its skills and the
//! memories a person kept for it, the model is offered only its tools, and the tools it
//! pre-authorizes run without asking a person, never at G3.

mod briefing;
mod role;
mod settle;
#[cfg(test)]
mod tests;

use std::future::Future;

use synevyr_protocol::methods::{CallStatus, ChatMessage, CompleteResult, Grade, ToolCallInfo};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio_util::sync::CancellationToken;

use crate::context::{Shared, failed, internal};
use crate::model_log::{Caller, Recording};
use crate::providers::{self, Completion, Endpoint, ProviderError, Turn};
use crate::state::{StateError, StoredCall, StoredRound};
use crate::tools::{MAX_ROUNDS, Waiting};
use crate::{catalog, router};
use role::Role;

pub(crate) use settle::finished;

/// What goes back to the model for a call a person declined.
pub const DECLINED: &str =
    "A person declined this call, so it didn't run. Go on without it, or say what you need it for.";

/// What goes between two rounds' text in the answer.
const SEPARATOR: &str = "\n\n";

/// Where one call sits in an answer: its round, and its place in that round, both counting
/// from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The round.
    pub round: usize,
    /// The call's place in the round.
    pub seq: usize,
}

/// Where the loop reports as it goes. A chat sends each change to its client; a workflow run
/// records it in the store, where watchers read it.
pub trait Host: Send {
    /// Passes on a piece of the answer as it streams.
    fn text(&mut self, text: &str);

    /// The id of the call at `place`, unique on this machine.
    fn call_id(&self, place: Place) -> String;

    /// The run the calls belong to, or `None` for a chat.
    fn run(&self) -> Option<u64>;

    /// Records `tools`, by the names clients use, as the tools the answer offers in every
    /// round, before its first round's calls are recorded. Only an answer that can be picked
    /// back up after a restart keeps them.
    fn fixed_tools(
        &mut self,
        tools: Vec<String>,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        drop(tools);
        std::future::ready(Ok(()))
    }

    /// Records round `round`'s calls as the model made them, before any of them runs.
    fn round(
        &mut self,
        round: usize,
        stored: &StoredRound,
    ) -> impl Future<Output = Result<(), StateError>> + Send;

    /// Passes on the call at `place` each time it changes.
    fn changed(
        &mut self,
        place: Place,
        call: &ToolCallInfo,
    ) -> impl Future<Output = Result<(), StateError>> + Send;
}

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
}

/// The provider and model an answer goes to.
struct Route {
    provider: String,
    model: String,
    /// The platform's name, which a provider's errors start with.
    label: &'static str,
    endpoint: Endpoint,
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
}

/// Answers `ask`, offering the model every tool, or only its playbook's, unless it refused
/// tools before, and reporting to `host` as it goes. The tools offered stay the same in every
/// round. `resumed` picks back up a model step whose call waited when the daemon stopped, on
/// the model and with the tools the step started with. Dropping the future drops the provider
/// connection or the running tool.
///
/// # Errors
///
/// Halts when the playbook isn't saved, routing or the provider fails, the provider a resumed
/// step started on is gone, the model can't call the tools its playbook lists or refuses
/// tools after its first round, the model keeps calling past [`MAX_ROUNDS`], the chat or run
/// stops, or the store fails.
pub async fn converse<H: Host>(
    shared: &Shared,
    ask: Ask<'_>,
    host: &mut H,
    resumed: Option<Resumed>,
) -> Result<CompleteResult, Halt> {
    let recorded = resumed.as_ref().map(|resumed| resumed.tools.as_slice()).unwrap_or_default();
    let mut role = Role::of(shared, ask.playbook, recorded).await?;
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
        if let Some(error) = role.refuses(&route.model) {
            return Err(Halt::Failed(error));
        }
        role.tools.clear();
    }
    let opening = role.opening(ask.messages).into_iter();
    let turns = opening.filter_map(|said| providers::turn_of(said, &route.provider, &route.model));
    let turns = turns.collect();
    let written = String::new();
    let mut answer = Conversation { shared, ask, host, route, role, takes_tools, turns, written };
    let first = match resumed {
        Some(Resumed { rounds, waiting, .. }) => answer.rebuild(rounds, waiting).await?,
        None => 0,
    };
    for round in first..MAX_ROUNDS {
        if let Some(last) = answer.round(round).await? {
            return Ok(answer.answered(&last));
        }
    }
    Err(Halt::Failed(round_limit()))
}

impl<H: Host> Conversation<'_, H> {
    /// Asks the model once and settles the calls it made. The model's last reply once it
    /// answered without calling a tool.
    async fn round(&mut self, round: usize) -> Result<Option<Completion>, Halt> {
        let (completion, mut recording) = self.ask_model(round).await?;
        if completion.calls.is_empty() {
            return Ok(Some(completion));
        }
        if round.saturating_add(1) >= MAX_ROUNDS {
            return Err(Halt::Failed(round_limit()));
        }
        let stored = self.stored(round, &completion).await?;
        if round == 0 {
            self.host.fixed_tools(self.role.names(&self.shared.tools)).await?;
        }
        self.host.round(round, &stored).await?;
        let results = self.settle(round, stored.calls, None, Some(&mut recording)).await?;
        // The line goes out with the round's calls as they ended.
        drop(recording);
        self.turns.extend(completion.into_turn());
        self.turns.push(Turn::Results(results));
        Ok(None)
    }

    /// Asks the model for round `round`, recording the call. A model that refuses the tools
    /// is marked as taking none. In the first round it's asked again without them, unless
    /// its playbook lists tools; a later round sends back what the tools returned, so the
    /// answer fails rather than go on with fewer tools than it started with.
    async fn ask_model(&mut self, round: usize) -> Result<(Completion, Recording), Halt> {
        loop {
            // Later rounds send the conversation again, which the first round's line holds.
            let sent: Vec<ChatMessage> = if round == 0 { self.opened_with() } else { Vec::new() };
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
            if let Some(error) = self.role.refuses(&self.route.model) {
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

    /// Round `round`'s calls as the store keeps them, each pending, at the grade its tool runs
    /// at now.
    async fn stored(&self, round: usize, completion: &Completion) -> Result<StoredRound, Halt> {
        let raised = self.shared.store.tool_grades().await?;
        let calls = (0..).zip(&completion.calls).map(|(seq, call)| {
            let tool = self.role.offered(&self.shared.tools, &call.name);
            let info = ToolCallInfo {
                id: self.host.call_id(Place { round, seq }),
                tool: tool
                    .as_ref()
                    .map_or_else(|| call.name.clone(), |tool| tool.name().to_owned()),
                // A tool that doesn't exist, or wasn't offered, never runs, so no grade holds it
                // back.
                grade: tool.map_or(Grade::G0, |tool| tool.graded(&raised)),
                arguments: call.arguments.clone(),
                status: CallStatus::Pending,
                result: None,
            };
            StoredCall { provider_id: call.id.clone(), called: call.name.clone(), info }
        });
        Ok(StoredRound {
            provider: self.route.provider.clone(),
            model: self.route.model.clone(),
            text: completion.text.clone(),
            calls: calls.collect(),
            echo: completion.echo().cloned(),
        })
    }

    /// The answer, once the model gave it in `last`, with what a later chat turn sends back.
    fn answered(self, last: &Completion) -> CompleteResult {
        let no_tools = !self.takes_tools;
        let Route { provider, model, .. } = self.route;
        let echo = providers::carried(&self.turns, last, &provider, &model);
        CompleteResult { provider, model, text: self.written, no_tools, echo }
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

/// The provider and model `model` names, or the only model when `None`, with its endpoint.
/// The provider and model of `began`, a round a resumed step recorded, when there is one.
async fn route(
    shared: &Shared,
    model: Option<&str>,
    began: Option<&StoredRound>,
) -> Result<Route, RpcError> {
    let providers = shared.store.providers().await?;
    let route = match began {
        Some(round) => router::pinned(&round.provider, &round.model, &providers)?,
        None => router::resolve(model, &providers)?,
    };
    let preset = catalog::find(&route.provider.catalog)
        .ok_or_else(|| internal(format!("{} has an unknown catalog entry", route.provider.name)))?;
    let endpoint = shared.endpoint(&route.provider).await?;
    Ok(Route { provider: route.provider.name, model: route.model, label: preset.label, endpoint })
}

fn round_limit() -> RpcError {
    RpcError::new(
        ErrorCode::ROUND_LIMIT,
        format!(
            "The model called tools for {MAX_ROUNDS} rounds without answering, so it was \
             stopped. Ask for a smaller part of the task."
        ),
    )
}
