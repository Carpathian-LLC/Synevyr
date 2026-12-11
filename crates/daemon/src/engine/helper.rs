//! Runs another run waits on: a workflow box's run, and the helper a model step hands a task
//! to. A helper is a run of its own with one model step, in the same playbook and workspace,
//! that starts from the task alone, so a long search or a side question doesn't fill the
//! step's own conversation. Its answer goes back to the step that asked.

use std::sync::Arc;

use synevyr_protocol::methods::{RunInfo, RunStatus, StepKind, StepStatus};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;

use super::{End, stopped};
use crate::context::Shared;
use crate::state::{HelperRun, RunPlan, RunSetup, StateError, StepSpec};
use crate::tool_loop::Helped;

/// The name a helper's one step goes by, which its run shows as the Play it runs.
const HELPER_STEP: &str = "Helper";

/// What a helper's model reads before its task.
const BRIEF: &str = "You're a helper. Another model handed you the task below, and your \
                     answer goes back to it. You start fresh: nothing else from its work is \
                     here, so work from the task alone. Answer with what the task asks for, \
                     and say plainly what you couldn't find or do.";

/// How a run another run waits on ended.
pub(super) enum Outcome {
    /// It succeeded, and its last step answered this.
    Answered(String),
    /// It couldn't start, or didn't succeed, for this reason.
    Failed(String),
    /// The run that waited was stopped first.
    Stopped(End),
}

/// The model step a helper is started for, and how its helper works.
pub(super) struct Helping<'a> {
    pub(super) shared: &'a Arc<Shared>,
    /// The run whose step asks.
    pub(super) parent: u64,
    /// The client that started that run, which the helper is started for too.
    pub(super) controller: &'a str,
    /// The model the step asked for, if it named one.
    pub(super) model: Option<&'a str>,
    /// The playbook whose instructions and tools the step works with.
    pub(super) playbook: Option<&'a str>,
    /// Whether the step's Play runs every call without asking, which the helper's calls do too.
    pub(super) automatic: bool,
    /// The step's turn limit and workspace.
    pub(super) setup: RunSetup,
    /// Fires when the run that asks is stopped.
    pub(super) cancel: &'a CancellationToken,
}

impl Helping<'_> {
    /// Starts a helper on `task`, waits for its run to end, and says how it went. When the run
    /// that asks is stopped first, the helper's run stops too.
    pub(super) async fn help(&self, task: &str) -> Result<Helped, StateError> {
        let shared = self.shared;
        let step = StepSpec {
            name: HELPER_STEP.to_owned(),
            kind: StepKind::Model,
            model: self.model.map(str::to_owned),
            instruction: BRIEF.to_owned(),
            playbook: self.playbook.map(str::to_owned),
            automatic: self.automatic,
        };
        let (controller, setup) = (self.controller.to_owned(), self.setup);
        let helper = HelperRun {
            parent: self.parent,
            step: step.clone(),
            task: task.to_owned(),
            controller: controller.clone(),
            setup,
        };
        // Watch before it starts, so its end can't come before the watch.
        let changes = shared.engine.subscribe();
        let Some(run) = shared.store.start_helper_run(helper).await? else {
            return Ok(Helped::Failed(format!("Run {} is gone.", self.parent)));
        };
        let (id, input) = (run.id, task.to_owned());
        super::start(shared, RunPlan { id, controller, steps: vec![step], from: 0, input, setup });
        Ok(match ended(shared, id, changes, self.cancel).await? {
            Outcome::Answered(answer) => Helped::Answered(answer),
            Outcome::Failed(why) => Helped::Failed(why),
            Outcome::Stopped(_) => Helped::Stopped,
        })
    }
}

/// Waits for run `run` to end, watching `changes`, and says how it ended. When `cancel` fires
/// first, it stops that run too.
pub(super) async fn ended(
    shared: &Shared,
    run: u64,
    mut changes: Receiver<u64>,
    cancel: &CancellationToken,
) -> Result<Outcome, StateError> {
    loop {
        let Some(info) = shared.store.run_info(run).await? else {
            return Ok(Outcome::Failed(format!("Run {run} is gone.")));
        };
        if info.summary.finished_at.is_some() {
            return Ok(outcome(info));
        }
        loop {
            let news = tokio::select! {
                biased;
                () = cancel.cancelled() => {
                    shared.engine.cancel(run);
                    return Ok(Outcome::Stopped(stopped(shared, End::LeftWaiting)));
                }
                news = changes.recv() => news,
            };
            match news {
                Ok(other) if other != run => {}
                Ok(_) | Err(RecvError::Lagged(_)) => break,
                Err(RecvError::Closed) => {
                    return Ok(Outcome::Stopped(stopped(shared, End::LeftWaiting)));
                }
            }
        }
    }
}

/// How the finished run `info` ended: its last finished step's answer when it succeeded.
fn outcome(info: RunInfo) -> Outcome {
    match info.summary.status {
        RunStatus::Succeeded => {
            let last = info.steps.into_iter().rev().find(|step| step.status == StepStatus::Done);
            Outcome::Answered(last.map(|step| step.output).unwrap_or_default())
        }
        RunStatus::Cancelled => Outcome::Failed("Its run was stopped.".to_owned()),
        RunStatus::Failed | RunStatus::Running | RunStatus::Waiting => {
            Outcome::Failed(info.summary.error.unwrap_or_else(|| "Its run failed.".to_owned()))
        }
    }
}
