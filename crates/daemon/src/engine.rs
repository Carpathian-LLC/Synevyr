//! Drives workflow runs: each step in order, the output of one feeding the next, pausing at
//! approval steps until a person decides. Runs belong to the daemon, not to the connection that
//! started them, so a controller can start a run, disconnect, and check on it later. A run
//! waiting for a person, at an approval step or on a model step's tool call, outlives the
//! daemon too: it stays waiting when the daemon stops, and the next start picks it back up.

mod hooks;
mod model_step;
mod steering;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{
    CallStatus, ChatMessage, HookEvent, HookNotice, Role, RunInfo, RunStatus, StepKind, StepSpec,
    StepStatus,
};
use tokio::sync::{broadcast, oneshot};
use tokio_util::sync::CancellationToken;

use crate::context::{Shared, lock};
use crate::router;
use crate::state::{INTERRUPTED, RunPlan, StateError, StepResult, Store};
use crate::tool_loop::Resumed;

/// How often a streaming step announces its growing output, so watchers see it move without
/// a store read per token.
const PARTIAL_EVERY: Duration = Duration::from_millis(200);
/// How many change announcements a slow watcher may fall behind before it reloads.
const CHANGE_BUFFER: usize = 256;

/// The runs in progress, a channel announcing every change to any run, and one carrying every
/// notice a hook sends.
pub struct Engine {
    active: Mutex<HashMap<u64, Active>>,
    changes: broadcast::Sender<u64>,
    notices: broadcast::Sender<HookNotice>,
}

/// One run being driven.
struct Active {
    cancel: CancellationToken,
    /// The position of the approval step waiting for a decision, and where to send it.
    approval: Option<(usize, oneshot::Sender<bool>)>,
    partial: Option<(usize, String)>,
    /// The instructions and standing approvals a person sent the run.
    steering: steering::Steering,
}

/// Why a run stopped being driven before its last step.
enum End {
    Failed(String),
    Cancelled,
    /// The daemon stopped while an approval waited, so the run stays waiting for the next start.
    LeftWaiting,
}

/// Where driving a run starts.
enum Entry {
    /// At its first step, as `workflow.run` starts it.
    First,
    /// At the approval step it was left waiting on, already stored as waiting.
    Waiting,
    /// At the model step whose tool call it was left waiting on, already in the gate.
    Tool(Resumed),
}

/// What the step a run was left waiting on picks back up with.
enum Pending {
    /// The approval step's decision, once a person sends it.
    Approval(oneshot::Receiver<bool>),
    /// The model step's recorded rounds and the waiting call's place in the gate.
    Tool(Resumed),
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            active: Mutex::default(),
            changes: broadcast::channel(CHANGE_BUFFER).0,
            notices: broadcast::channel(CHANGE_BUFFER).0,
        }
    }
}

impl Engine {
    /// A receiver of the number of every run that changes from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<u64> {
        self.changes.subscribe()
    }

    /// Stops run `id`. Returns `false` when it isn't being driven.
    pub fn cancel(&self, id: u64) -> bool {
        self.lock().get(&id).map(|run| run.cancel.cancel()).is_some()
    }

    /// Delivers a decision to run `id`'s approval step and returns that step's position, or
    /// `None` when no step is waiting.
    pub fn decide(&self, id: u64, approve: bool) -> Option<usize> {
        let (position, sender) = self.lock().get_mut(&id).and_then(|run| run.approval.take())?;
        sender.send(approve).is_ok().then_some(position)
    }

    /// Run `id` as stored, with the output its running step has streamed so far, or `None`
    /// when there's no such run.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn load_run(&self, store: &Store, id: u64) -> Result<Option<RunInfo>, StateError> {
        // Read before the store: a step's result is saved before its partial is cleared, so a
        // step still stored as running always finds what it has streamed.
        let partial = self.lock().get(&id).and_then(|run| run.partial.clone());
        let info = store.run_info(id).await?;
        Ok(info.map(|info| with_partial(info, partial)))
    }

    fn announce(&self, id: u64) {
        // No watcher means no receiver, and nobody to tell.
        let _ = self.changes.send(id);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Active>> {
        lock(&self.active)
    }
}

/// Starts driving `plan` in the background, from its step `from`. The run stops when it ends,
/// is cancelled, or the daemon stops. A run waiting for approval when the daemon stops stays
/// waiting, for [`resume`] to pick back up.
pub fn start(shared: &Arc<Shared>, plan: RunPlan) {
    drive_in_background(shared, plan, Entry::First);
}

/// Picks back up every run left waiting for a person when the daemon last stopped, so
/// `run.approve`, `tool.decide` and `run.cancel` work on it again. Approved, it goes on from
/// where it waited; rejected, it goes on as a run rejected or declined before the stop would.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn resume(shared: &Arc<Shared>) -> Result<(), StateError> {
    for plan in shared.store.waiting_runs().await? {
        match plan.steps.get(plan.from).map(|step| step.kind) {
            Some(StepKind::Model) => resume_call(shared, plan).await?,
            Some(StepKind::Approval) | None => drive_in_background(shared, plan, Entry::Waiting),
        }
    }
    Ok(())
}

/// Picks back up a run whose model step waits on a tool call, putting the call back in the
/// gate before the run's task starts. A run whose call can't be found can't go on, so it
/// fails. So does one whose step began on a provider no longer connected, since the step goes
/// on only with the model that began it, before anyone approves a call whose result could go
/// nowhere.
async fn resume_call(shared: &Arc<Shared>, plan: RunPlan) -> Result<(), StateError> {
    let rounds = shared.store.step_rounds(plan.id, plan.from).await?;
    let last = rounds.last().map(|round| round.calls.as_slice()).unwrap_or_default();
    let call = last.iter().find(|call| call.info.status == CallStatus::Waiting);
    let Some(call) = call.map(|call| call.info.id.clone()) else {
        let why = Some(INTERRUPTED.to_owned());
        return shared.store.finish_run(plan.id, RunStatus::Failed, why).await;
    };
    let providers = shared.store.providers().await?;
    let began =
        rounds.last().map(|round| router::pinned(&round.provider, &round.model, &providers));
    if let (Some(Err(error)), Some(step)) = (began, plan.steps.get(plan.from)) {
        let (result, why) = failed_step(step, &error);
        shared.store.end_step(plan.id, plan.from, result).await?;
        return shared.store.finish_run(plan.id, RunStatus::Failed, Some(why)).await;
    }
    let tools = shared.store.step_tools(plan.id, plan.from).await?;
    let steers = shared.store.step_steers(plan.id, plan.from).await?;
    let waiting = shared.gate.wait(&call, Some(plan.id));
    drive_in_background(shared, plan, Entry::Tool(Resumed { rounds, tools, waiting, steers }));
    Ok(())
}

/// Drives `plan` in the background, entering it at `entry`, and records how it ends.
fn drive_in_background(shared: &Arc<Shared>, plan: RunPlan, entry: Entry) {
    let cancel = shared.stopping.child_token();
    // A run already waiting takes a decision from now, before its task first runs.
    let (approval, pending) = match entry {
        Entry::First => (None, None),
        Entry::Waiting => {
            let (decide, decision) = oneshot::channel();
            (Some((plan.from, decide)), Some(Pending::Approval(decision)))
        }
        Entry::Tool(resumed) => (None, Some(Pending::Tool(resumed))),
    };
    let steering = steering::Steering::default();
    let active = Active { cancel: cancel.clone(), approval, partial: None, steering };
    shared.engine.lock().insert(plan.id, active);
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move {
        let RunPlan { id, controller, steps, from, input, max_turns } = plan;
        let max_turns = max_turns.map(|turns| usize::try_from(turns).unwrap_or(usize::MAX));
        let controller = controller.as_str();
        let driver = Driver { shared: &shared, id, controller, cancel: &cancel, max_turns };
        let ended = ending(driver.drive(&steps, from, input, pending).await);
        if let Some((status, error)) = ended.clone() {
            // A store that can't record the end leaves the run for the next start to repair.
            let _ = shared.store.finish_run(id, status, error).await;
        }
        shared.engine.lock().remove(&id);
        shared.engine.announce(id);
        let event = match ended {
            Some((RunStatus::Succeeded, _)) => Some(HookEvent::Finished),
            Some((RunStatus::Failed, _)) => Some(HookEvent::Failed),
            _ => None,
        };
        if let Some(event) = event {
            hooks::fire(&shared, id, event).await;
        }
    });
}

/// The status and error to record for a run that stopped being driven, or `None` when it
/// stays waiting for the next start.
fn ending(ended: Result<Option<End>, StateError>) -> Option<(RunStatus, Option<String>)> {
    match ended {
        Ok(None) => Some((RunStatus::Succeeded, None)),
        Ok(Some(End::Cancelled)) => Some((RunStatus::Cancelled, None)),
        Ok(Some(End::Failed(why))) => Some((RunStatus::Failed, Some(why))),
        Ok(Some(End::LeftWaiting)) => None,
        Err(error) => Some((RunStatus::Failed, Some(error.to_string()))),
    }
}

/// One run being driven: what every step needs to record its progress and notice a stop.
struct Driver<'a> {
    shared: &'a Arc<Shared>,
    id: u64,
    /// The client that started the run, which the model log names for each step.
    controller: &'a str,
    cancel: &'a CancellationToken,
    /// How many turns each model step may take toward its goal, or `None` to answer once.
    max_turns: Option<usize>,
}

/// What a step produced for the next one, or why the run ends here.
type Step = Result<String, End>;

impl Driver<'_> {
    /// Drives `steps` from position `from` on, with `input` as that step's input. `pending`
    /// brings what step `from` picks back up with when it was waiting before this started.
    async fn drive(
        &self,
        steps: &[StepSpec],
        from: usize,
        input: String,
        mut pending: Option<Pending>,
    ) -> Result<Option<End>, StateError> {
        let mut carry = input;
        for (position, step) in steps.iter().enumerate().skip(from) {
            let outcome = match (step.kind, pending.take()) {
                (StepKind::Model, Some(Pending::Tool(resumed))) => {
                    self.model_step(position, step, &carry, Some(resumed)).await?
                }
                (StepKind::Model, None | Some(Pending::Approval(_))) => {
                    self.model_step(position, step, &carry, None).await?
                }
                (StepKind::Approval, Some(Pending::Approval(decision))) => {
                    self.decided(position, step, &carry, decision).await?
                }
                (StepKind::Approval, None | Some(Pending::Tool(_))) => {
                    self.approval_step(position, step, &carry).await?
                }
            };
            match outcome {
                Ok(output) => carry = output,
                Err(end) => return Ok(Some(end)),
            }
        }
        Ok(None)
    }

    async fn approval_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
    ) -> Result<Step, StateError> {
        let Self { shared, id, .. } = *self;
        let (decide, decision) = oneshot::channel();
        if let Some(run) = shared.engine.lock().get_mut(&id) {
            run.approval = Some((position, decide));
        }
        shared.store.begin_step(id, position, StepStatus::Waiting).await?;
        shared.engine.announce(id);
        hooks::fire(shared, id, HookEvent::Waiting).await;
        self.decided(position, step, input, decision).await
    }

    /// Waits for `decision` on approval step `position` and records it. Approved, the step
    /// passes `input` on; rejected, the run fails. A stop of the daemon leaves it waiting, even
    /// with a decision already sent.
    async fn decided(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
        decision: oneshot::Receiver<bool>,
    ) -> Result<Step, StateError> {
        let Self { shared, id, cancel, .. } = *self;
        let approved = tokio::select! {
            // The stop cancels the call that sent a decision, so that call never says it took,
            // and the run must wait for it again at the next start.
            biased;
            () = cancel.cancelled() => return Ok(Err(stopped(shared, End::LeftWaiting))),
            decision = decision => decision.unwrap_or(false),
        };
        let (status, error, next) = if approved {
            (StepStatus::Done, None, Ok(input.to_owned()))
        } else {
            let why = format!("Rejected at {}.", step.name);
            (StepStatus::Failed, Some("Rejected.".to_owned()), Err(End::Failed(why)))
        };
        let result =
            StepResult { status, provider: None, model: None, output: input.to_owned(), error };
        shared.store.end_step(id, position, result).await?;
        shared.engine.announce(id);
        Ok(next)
    }
}

/// `info` with `partial`, a step's position and what it has streamed, in that step if it is
/// still running or waits on one of its tool calls.
fn with_partial(mut info: RunInfo, partial: Option<(usize, String)>) -> RunInfo {
    if let Some((position, text)) = partial
        && let Some(step) = info.steps.get_mut(position)
        && matches!(step.status, StepStatus::Running | StepStatus::Waiting)
    {
        step.output = text;
    }
    info
}

/// The step's instruction as the system message, then its input.
fn conversation(instruction: &str, input: &str) -> Vec<ChatMessage> {
    let instruction = instruction.trim();
    let said = |role, content: &str| ChatMessage { role, content: content.to_owned(), echo: None };
    let system = (!instruction.is_empty()).then(|| said(Role::System, instruction));
    system.into_iter().chain([said(Role::User, input)]).collect()
}

/// A cancelled run ends as cancelled, unless the daemon itself is stopping: then it ends as
/// `when_stopping`.
fn stopped(shared: &Shared, when_stopping: End) -> End {
    if shared.stopping.is_cancelled() { when_stopping } else { End::Cancelled }
}

/// What model step `step` records when it fails with `error`, and why the run failed.
fn failed_step(step: &StepSpec, error: &RpcError) -> (StepResult, String) {
    let result = StepResult {
        status: StepStatus::Failed,
        provider: None,
        model: None,
        output: String::new(),
        error: Some(error.message.clone()),
    };
    (result, format!("{}: {}", step.name, error.message))
}
