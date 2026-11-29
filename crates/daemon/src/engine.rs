//! Drives workflow runs: each step in order, the output of one feeding the next, pausing at
//! approval steps until a person decides. Runs belong to the daemon, not to the connection that
//! started them, so a controller can start a run, disconnect, and check on it later.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{
    ChatMessage, Role, RunInfo, RunStatus, StepKind, StepSpec, StepStatus,
};
use tokio::sync::{broadcast, oneshot};
use tokio_util::sync::CancellationToken;

use crate::context::{Shared, lock};
use crate::session;
use crate::state::{INTERRUPTED, StateError, StepResult, Store};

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
}

/// Why a run ended early.
enum End {
    Failed(String),
    Cancelled,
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

/// Starts driving run `id` through `steps` from `input`, in the background. The run stops
/// when it ends, is cancelled, or the daemon stops.
pub fn start(shared: &Arc<Shared>, id: u64, steps: Vec<StepSpec>, input: String) {
    let cancel = shared.stopping.child_token();
    let active = Active { cancel: cancel.clone(), approval: None, partial: None };
    shared.engine.lock().insert(id, active);
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move {
        let ended = Driver { shared: &shared, id, cancel: &cancel }.drive(&steps, input).await;
        let (status, error) = match ended {
            Ok(None) => (RunStatus::Succeeded, None),
            Ok(Some(End::Cancelled)) => (RunStatus::Cancelled, None),
            Ok(Some(End::Failed(why))) => (RunStatus::Failed, Some(why)),
            Err(error) => (RunStatus::Failed, Some(error.to_string())),
        };
        // A store that can't record the end leaves the run for the next start to repair.
        let _ = shared.store.finish_run(id, status, error).await;
        shared.engine.lock().remove(&id);
        shared.engine.announce(id);
    });
}

/// One run being driven: what every step needs to record its progress and notice a stop.
struct Driver<'a> {
    shared: &'a Shared,
    id: u64,
    cancel: &'a CancellationToken,
}

/// What a step produced for the next one, or why the run ends here.
type Step = Result<String, End>;

impl Driver<'_> {
    async fn drive(&self, steps: &[StepSpec], input: String) -> Result<Option<End>, StateError> {
        let mut carry = input;
        for (position, step) in steps.iter().enumerate() {
            let outcome = match step.kind {
                StepKind::Model => self.model_step(position, step, &carry).await?,
                StepKind::Approval => self.approval_step(position, step, &carry).await?,
            };
            match outcome {
                Ok(output) => carry = output,
                Err(end) => return Ok(Some(end)),
            }
        }
        Ok(None)
    }

    async fn model_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
    ) -> Result<Step, StateError> {
        let Self { shared, id, cancel } = *self;
        shared.store.begin_step(id, position, StepStatus::Running).await?;
        shared.engine.announce(id);
        let messages = conversation(&step.instruction, input);
        // The first piece is announced at once, so a watcher sees the step start writing.
        let mut last: Option<Instant> = None;
        let mut on_text = |text: &str| {
            if let Some(run) = shared.engine.lock().get_mut(&id) {
                run.partial.get_or_insert_with(|| (position, String::new())).1.push_str(text);
            }
            if last.is_none_or(|at| at.elapsed() >= PARTIAL_EVERY) {
                last = Some(Instant::now());
                shared.engine.announce(id);
            }
        };
        let reply = session::answer(shared, step.model.as_deref(), &messages, &mut on_text);
        let outcome = tokio::select! {
            () = cancel.cancelled() => return Ok(Err(stopped(shared))),
            outcome = reply => outcome,
        };
        let (result, next) = match outcome {
            Ok(answer) => {
                let done = StepResult {
                    status: StepStatus::Done,
                    provider: Some(answer.provider),
                    model: Some(answer.model),
                    output: answer.text.clone(),
                    error: None,
                };
                (done, Ok(answer.text))
            }
            Err(error) => {
                (failure(&error), Err(End::Failed(format!("{}: {}", step.name, error.message))))
            }
        };
        shared.store.end_step(id, position, result).await?;
        if let Some(run) = shared.engine.lock().get_mut(&id) {
            run.partial = None;
        }
        shared.engine.announce(id);
        Ok(next)
    }

    async fn approval_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
    ) -> Result<Step, StateError> {
        let Self { shared, id, cancel } = *self;
        let (decide, decision) = oneshot::channel();
        if let Some(run) = shared.engine.lock().get_mut(&id) {
            run.approval = Some((position, decide));
        }
        shared.store.begin_step(id, position, StepStatus::Waiting).await?;
        shared.engine.announce(id);
        let approved = tokio::select! {
            () = cancel.cancelled() => return Ok(Err(stopped(shared))),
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
/// still running.
fn with_partial(mut info: RunInfo, partial: Option<(usize, String)>) -> RunInfo {
    if let Some((position, text)) = partial
        && let Some(step) = info.steps.get_mut(position)
        && step.status == StepStatus::Running
    {
        step.output = text;
    }
    info
}

/// The step's instruction as the system message, then its input.
fn conversation(instruction: &str, input: &str) -> Vec<ChatMessage> {
    let instruction = instruction.trim();
    let system = (!instruction.is_empty())
        .then(|| ChatMessage { role: Role::System, content: instruction.to_owned() });
    system
        .into_iter()
        .chain([ChatMessage { role: Role::User, content: input.to_owned() }])
        .collect()
}

/// A cancelled run ends as cancelled, unless the daemon itself is stopping.
fn stopped(shared: &Shared) -> End {
    if shared.stopping.is_cancelled() {
        End::Failed(INTERRUPTED.to_owned())
    } else {
        End::Cancelled
    }
}

fn failure(error: &RpcError) -> StepResult {
    StepResult {
        status: StepStatus::Failed,
        provider: None,
        model: None,
        output: String::new(),
        error: Some(error.message.clone()),
    }
}
