//! Drives the runs of playbooks' Plays: each step in order, the output of one feeding the
//! next, pausing at approval steps until a person decides. Runs belong to the daemon, not to
//! the connection that started them, so a controller can start a run, disconnect, and check on
//! it later. A run waiting for a person, at an approval step or on a model step's tool call,
//! outlives the daemon too: it stays waiting when the daemon stops, and the next start picks
//! it back up. `workflow` drives a workflow's run, which follows arrows from box to box.

mod approval;
mod helper;
mod model_step;
mod review;
mod steering;
#[cfg(test)]
mod tests;
mod workflow;

pub use workflow::{WorkflowPlan, start_workflow};

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{
    CallStatus, ChatMessage, Role, RunInfo, RunStatus, StepKind, StepStatus,
};
use tokio::sync::{broadcast, oneshot};
use tokio_util::sync::CancellationToken;

use crate::context::{Shared, lock};
use crate::router;
use crate::state::{INTERRUPTED, RunPlan, StateError, StepResult, StepSpec, Store};
use crate::tool_loop::Resumed;

/// How often a streaming step announces its growing output, so watchers see it move without
/// a store read per token.
const PARTIAL_EVERY: Duration = Duration::from_millis(200);
/// How many change announcements a slow watcher may fall behind before it reloads.
const CHANGE_BUFFER: usize = 256;

/// The runs in progress, and a channel announcing every change to any run.
pub struct Engine {
    active: Mutex<HashMap<u64, Active>>,
    changes: broadcast::Sender<u64>,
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
    /// At its first step, as `playbook.run` starts it.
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
        Self { active: Mutex::default(), changes: broadcast::channel(CHANGE_BUFFER).0 }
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
            Some(StepKind::Approval | StepKind::Review) | None => {
                drive_in_background(shared, plan, Entry::Waiting);
            }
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
    // A run already waiting takes a decision from now, before its task first runs.
    let (approval, pending) = match entry {
        Entry::First => (None, None),
        Entry::Waiting => {
            let (decide, decision) = oneshot::channel();
            (Some((plan.from, decide)), Some(Pending::Approval(decision)))
        }
        Entry::Tool(resumed) => (None, Some(Pending::Tool(resumed))),
    };
    let cancel = driven(shared, plan.id, approval);
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move {
        let RunPlan { id, controller, steps, from, input, setup } = plan;
        let max_turns = setup.max_turns.map(|turns| usize::try_from(turns).unwrap_or(usize::MAX));
        let (controller, workspace) = (controller.as_str(), setup.workspace);
        let cancel = &cancel;
        let driver = Driver { shared: &shared, id, controller, cancel, max_turns, workspace };
        let ended = driver.drive(&steps, from, input, pending).await;
        end_driving(&shared, id, ended).await;
    });
}

/// Registers run `id` as driven, with `approval` already waiting when it was left waiting,
/// and returns what stops it: a run, or the daemon stopping.
fn driven(
    shared: &Shared,
    id: u64,
    approval: Option<(usize, oneshot::Sender<bool>)>,
) -> CancellationToken {
    let cancel = shared.stopping.child_token();
    let steering = steering::Steering::default();
    let active = Active { cancel: cancel.clone(), approval, partial: None, steering };
    shared.engine.lock().insert(id, active);
    cancel
}

/// Records how run `id` ended, as `ended` says, and stops driving it.
async fn end_driving(shared: &Shared, id: u64, ended: Result<Option<End>, StateError>) {
    if let Some((status, error)) = ending(ended) {
        // A store that can't record the end leaves the run for the next start to repair.
        let _ = shared.store.finish_run(id, status, error).await;
    }
    shared.engine.lock().remove(&id);
    shared.engine.announce(id);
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
    /// The workspace whose folder each model step's file and code tools reach.
    workspace: Option<u64>,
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
        // A run picked back up past its first step reads its task from the store.
        let task = match from {
            0 => input.clone(),
            _ => self.shared.store.run_input(self.id).await?.unwrap_or_else(|| input.clone()),
        };
        let mut carry = input;
        for (position, step) in steps.iter().enumerate().skip(from) {
            let outcome = match (step.kind, pending.take()) {
                (StepKind::Model, Some(Pending::Tool(resumed))) => {
                    let work = handed(steps, position, &task, &carry);
                    self.model_step(position, step, &work, Some(resumed)).await?
                }
                (StepKind::Model, None | Some(Pending::Approval(_))) => {
                    let work = handed(steps, position, &task, &carry);
                    self.model_step(position, step, &work, None).await?
                }
                (StepKind::Approval, Some(Pending::Approval(decision))) => {
                    self.decided(position, step, &carry, decision).await?
                }
                (StepKind::Approval, None | Some(Pending::Tool(_))) => {
                    self.approval_step(position, step, &carry).await?
                }
                (StepKind::Review, _) => self.review_step(position, step, &carry).await?,
            };
            match outcome {
                Ok(output) => carry = output,
                Err(end) => return Ok(Some(end)),
            }
        }
        Ok(None)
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

/// What model step `position` of `steps` works on: where it stands in the run, the run's
/// `task`, and `input`, what the step before handed on. A run of one step works on `input`
/// alone.
fn handed(steps: &[StepSpec], position: usize, task: &str, input: &str) -> String {
    let Some(step) = steps.get(position).filter(|_| steps.len() > 1) else {
        return input.to_owned();
    };
    let place = format!(
        "This is step {} of {} in this run: {}. Everything you need is below, so start the work \
         now.",
        position + 1,
        steps.len(),
        step.name,
    );
    if input == task {
        format!("{place}\n\nThe task:\n{task}")
    } else {
        format!("{place}\n\nThe run's task:\n{task}\n\nWhat the step before handed on:\n{input}")
    }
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
