//! Drives a workflow's run. From every box no arrow goes to, it runs the box, checks the rules
//! on the arrows that leave it, and goes on down every arrow whose rules all match, side by
//! side, with the box's answer. The run ends when no arrow is left to follow. A playbook's box
//! runs the playbook as a run of its own, which this run waits on; a Wait for My OK box waits
//! for a person. `rules` checks the arrows.

mod rules;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};

use futures_util::stream::{FuturesUnordered, StreamExt};
use synevyr_protocol::methods::{
    BoxWork, MAX_BOXES, RunInfo, RunPlaybookParams, RunStatus, StepKind, StepStatus, WorkflowBox,
    WorkflowSpec,
};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use super::{Driver, End, Step, driven, end_driving, stopped};
use crate::context::{Shared, lock};
use crate::state::{PlayStart, RunPlan, RunSetup, StateError, StepResult, StepSpec};

/// What a Wait for My OK box's step is called.
const WAIT_STEP: &str = "Wait for My OK";

/// A workflow's run for the engine to drive, as `workflow.run` recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowPlan {
    /// The run's number.
    pub id: u64,
    /// The client that started it, which each box's run is started for too.
    pub controller: String,
    /// The workflow as it was saved when the run started.
    pub workflow: WorkflowSpec,
    /// What the first boxes work on.
    pub input: String,
    /// The workspace the run works in, and each model Play's turn limit.
    pub setup: RunSetup,
    /// Whether every box goes without stopping.
    pub automatic: bool,
}

/// How a box's run ended, for the workflow's run.
enum Outcome {
    /// It succeeded, and its last step answered this.
    Answered(String),
    /// It couldn't start, or didn't succeed, for this reason.
    Failed(String),
    /// The workflow's run was stopped first.
    Stopped(End),
}

/// Where the run goes after a box: each box an arrow it took leads to, with the box's answer,
/// or why the run ends here.
type Next<'a> = Result<Vec<(&'a WorkflowBox, String)>, End>;

/// One workflow's run being driven.
struct Walk<'a> {
    driver: Driver<'a>,
    plan: &'a WorkflowPlan,
    /// The run each playbook's box started, to stop when this run ends first.
    started: Mutex<Vec<u64>>,
    /// Held while a step waits for a person, since a run takes one decision at a time.
    asking: tokio::sync::Mutex<()>,
}

/// Starts driving `plan` in the background. The run ends when no arrow is left to follow, a
/// box fails, a person rejects a wait, or it is stopped. A box's run still going then is
/// stopped too.
pub fn start_workflow(shared: &Arc<Shared>, plan: WorkflowPlan) {
    let cancel = driven(shared, plan.id, None);
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move {
        let (controller, workspace) = (plan.controller.as_str(), plan.setup.workspace);
        // The run asks no model to work on a step itself: each box's run has the turn limit.
        let (id, cancel, max_turns) = (plan.id, &cancel, None);
        let driver = Driver { shared: &shared, id, controller, cancel, max_turns, workspace };
        let asking = tokio::sync::Mutex::default();
        let walk = Walk { driver, plan: &plan, started: Mutex::default(), asking };
        let ended = walk.follow().await;
        if !matches!(ended, Ok(None)) {
            for run in lock(&walk.started).iter() {
                shared.engine.cancel(*run);
            }
        }
        end_driving(&shared, plan.id, ended).await;
    });
}

impl<'a> Walk<'a> {
    /// Follows the workflow from every box no arrow goes to, until no arrow is left to follow
    /// or a box ends the run. Stops after [`MAX_BOXES`] box visits, so arrows that loop back
    /// end.
    async fn follow(&self) -> Result<Option<End>, StateError> {
        let first = starts(&self.plan.workflow).into_iter();
        let mut going: FuturesUnordered<_> =
            first.map(|at| self.visit(at, self.plan.input.clone())).collect();
        let mut visits = going.len();
        while let Some(visited) = going.next().await {
            let next = match visited? {
                Ok(next) => next,
                Err(end) => return Ok(Some(end)),
            };
            for (at, answer) in next {
                visits += 1;
                if visits > MAX_BOXES {
                    let why =
                        format!("The run went through {MAX_BOXES} boxes, the most a run may.");
                    return Ok(Some(End::Failed(why)));
                }
                going.push(self.visit(at, answer));
            }
        }
        Ok(None)
    }

    /// Runs box `at` on `input`, then picks the arrows its answer takes.
    async fn visit(&self, at: &'a WorkflowBox, input: String) -> Result<Next<'a>, StateError> {
        let done = match &at.work {
            BoxWork::Playbook { playbook } => {
                let playbook = self.saved_playbook(at.id, playbook).await?;
                self.playbook_box(&playbook, &input).await?
            }
            BoxWork::Wait => self.wait_box(&input).await?,
        };
        let answer = match done {
            Ok(answer) => answer,
            Err(end) => return Ok(Err(end)),
        };
        Ok(self
            .next(at.id, &answer)
            .await?
            .map(|boxes| boxes.into_iter().map(|next| (next, answer.clone())).collect()))
    }

    /// The playbook box `id` runs as the workflow is saved now, which follows a playbook
    /// renamed since the run started, or `playbook`, the one it ran then, once the workflow
    /// or the box is gone.
    async fn saved_playbook(&self, id: u32, playbook: &str) -> Result<String, StateError> {
        let Some(workspace) = self.plan.setup.workspace else {
            return Ok(playbook.to_owned());
        };
        let saved = self.driver.shared.store.workflow(workspace, &self.plan.workflow.name).await?;
        let boxes = saved.map(|info| info.workflow.boxes).unwrap_or_default();
        let now = boxes.into_iter().find(|at| at.id == id).and_then(|at| match at.work {
            BoxWork::Playbook { playbook } => Some(playbook),
            BoxWork::Wait => None,
        });
        Ok(now.unwrap_or_else(|| playbook.to_owned()))
    }

    /// Runs `playbook` on `input` as a run of its own, recorded as a step of this run, and
    /// answers with its last step's answer. Its failure fails this run.
    async fn playbook_box(&self, playbook: &str, input: &str) -> Result<Step, StateError> {
        let Driver { shared, id, .. } = self.driver;
        let step = StepSpec {
            name: playbook.to_owned(),
            kind: StepKind::Model,
            model: None,
            instruction: String::new(),
            playbook: Some(playbook.to_owned()),
            automatic: self.plan.automatic,
        };
        let position = shared.store.add_step(id, step).await?;
        shared.store.begin_step(id, position, StepStatus::Running).await?;
        shared.engine.announce(id);
        let (status, output, error, next) = match self.box_run(position, playbook, input).await? {
            Outcome::Answered(answer) => (StepStatus::Done, answer.clone(), None, Ok(answer)),
            Outcome::Failed(why) => {
                let end = End::Failed(format!("{playbook}: {why}"));
                (StepStatus::Failed, String::new(), Some(why), Err(end))
            }
            Outcome::Stopped(end) => return Ok(Err(end)),
        };
        let result = StepResult { status, provider: None, model: None, output, error };
        shared.store.end_step(id, position, result).await?;
        shared.engine.announce(id);
        Ok(next)
    }

    /// Starts the run of `playbook` for step `position`, and waits for it to end.
    async fn box_run(
        &self,
        position: usize,
        playbook: &str,
        input: &str,
    ) -> Result<Outcome, StateError> {
        let Driver { shared, id, .. } = self.driver;
        // Watch before it starts, so its end can't come before the watch.
        let changes = shared.engine.subscribe();
        let run = match self.start_box_run(playbook, input).await? {
            Ok(run) => run,
            Err(why) => return Ok(Outcome::Failed(why)),
        };
        lock(&self.started).push(run);
        shared.store.record_started_run(id, position, run).await?;
        shared.engine.announce(id);
        self.box_run_end(run, changes).await
    }

    /// Records and starts a run of `playbook` on `input`, every Play automatic when this run
    /// is, and returns its number, or why it couldn't start.
    async fn start_box_run(
        &self,
        playbook: &str,
        input: &str,
    ) -> Result<Result<u64, String>, StateError> {
        let shared = self.driver.shared;
        let info = match crate::playbooks::usable(shared, "/playbook", playbook).await {
            Ok(info) => info,
            Err(error) => return Ok(Err(error.message)),
        };
        let plays = info.playbook.plays.into_iter().map(|play| play.name);
        let WorkflowPlan { controller, setup, .. } = self.plan;
        let params = RunPlaybookParams {
            playbook: playbook.to_owned(),
            play: None,
            input: input.to_owned(),
            max_turns: setup.max_turns,
            workspace: setup.workspace,
            automatic: if self.plan.automatic { plays.collect() } else { Vec::new() },
        };
        let started = shared.store.start_playbook_run(&params, controller, *setup).await?;
        let (run, steps) = match started {
            PlayStart::Started(run, steps) => (run, steps),
            PlayStart::NoPlaybook => {
                return Ok(Err(crate::playbooks::not_found("/playbook", playbook).message));
            }
            PlayStart::NoPlays => return Ok(Err(format!("{playbook} has no Plays to run."))),
            PlayStart::NoPlay | PlayStart::NoAutomatic(_) => {
                return Ok(Err(format!("{playbook} changed as the run started it.")));
            }
        };
        let (id, controller, input, setup) = (run.id, controller.clone(), params.input, *setup);
        super::start(shared, RunPlan { id, controller, steps, from: 0, input, setup });
        Ok(Ok(run.id))
    }

    /// Waits for run `run`, a box's, to end, watching `changes`, and says how it ended. When
    /// this run is stopped first, it stops that run too.
    async fn box_run_end(
        &self,
        run: u64,
        mut changes: Receiver<u64>,
    ) -> Result<Outcome, StateError> {
        let shared = self.driver.shared;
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
                    () = self.driver.cancel.cancelled() => {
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

    /// Waits for a person's OK, recorded as a step of this run, and passes `input` on. A
    /// rejection fails the run.
    async fn wait_box(&self, input: &str) -> Result<Step, StateError> {
        let step = StepSpec {
            name: WAIT_STEP.to_owned(),
            kind: StepKind::Approval,
            model: None,
            instruction: String::new(),
            playbook: None,
            automatic: self.plan.automatic,
        };
        let position = self.driver.shared.store.add_step(self.driver.id, step.clone()).await?;
        let _asking = self.asking.lock().await;
        self.driver.approval_step(position, &step, input).await
    }
}

/// The boxes a run starts at: every box no arrow goes to, or the first box when every box has
/// an arrow going to it.
fn starts(workflow: &WorkflowSpec) -> Vec<&WorkflowBox> {
    let boxes = &workflow.boxes;
    let free: Vec<&WorkflowBox> =
        boxes.iter().filter(|at| !workflow.arrows.iter().any(|arrow| arrow.to == at.id)).collect();
    if free.is_empty() { boxes.iter().min_by_key(|at| at.id).into_iter().collect() } else { free }
}

/// How a box's finished run `info` ended: its last finished step's answer when it succeeded.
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
