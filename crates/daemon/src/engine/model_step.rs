//! A run's model step: asks its model through the tool loop, records each round and call in
//! the store, and streams the output so far to watchers.

use std::sync::Arc;
use std::time::Instant;

use synevyr_protocol::methods::{GoalCheck, StepStatus, ToolCallInfo};

use super::helper::Helping;
use super::{Driver, End, PARTIAL_EVERY, Step, conversation, failed_step, stopped};
use crate::context::Shared;
use crate::model_log::{Caller, RunStep};
use crate::state::{CallAt, INTERRUPTED, RunSetup, StateError, StepResult, StepSpec, StoredRound};
use crate::tool_loop::{self, Ask, Halt, Helped, Host, Place, Resumed};

impl Driver<'_> {
    /// Asks step `position`'s model with `input` and records the answer as the step's output.
    /// `resumed` picks the step back up where one of its calls waited before a restart.
    pub(super) async fn model_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
        resumed: Option<Resumed>,
    ) -> Result<Step, StateError> {
        let Self { shared, id, controller, cancel, max_turns, workspace } = *self;
        if resumed.is_none() {
            shared.store.begin_step(id, position, StepStatus::Running).await?;
            shared.engine.announce(id);
        }
        // The playbook's instructions, when the step names one, go before the step's own. The
        // store holds the name, since a rename while the run waited moved it there.
        let playbook = shared.store.step_playbook(id, position).await?;
        let messages = conversation(&step.instruction, input);
        let at = RunStep { run: id, step: position, step_name: step.name.clone() };
        let ask = Ask {
            model: step.model.as_deref(),
            messages: &messages,
            caller: Caller { client: controller.to_owned(), step: Some(at) },
            cancel,
            playbook: playbook.as_deref(),
            max_turns,
            workspace,
        };
        let helping = self.helping(step, playbook.as_deref()).await?;
        let mut host =
            RunHost { shared, run: id, position, last: None, automatic: step.automatic, helping };
        let (result, next) = match tool_loop::converse(shared, ask, &mut host, resumed).await {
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
            Err(Halt::Failed(error)) => {
                let (result, why) = failed_step(step, &error);
                (result, Err(End::Failed(why)))
            }
            // A streamed reply or a running tool can't be picked back up, so a stop in the
            // middle of one fails the run.
            Err(Halt::Interrupted) => {
                return Ok(Err(stopped(shared, End::Failed(INTERRUPTED.to_owned()))));
            }
            Err(Halt::WhileWaiting) => return Ok(Err(stopped(shared, End::LeftWaiting))),
            Err(Halt::Store(error)) => return Err(error),
        };
        shared.store.end_step(id, position, result).await?;
        if let Some(run) = shared.engine.lock().get_mut(&id) {
            run.partial = None;
        }
        shared.engine.announce(id);
        Ok(next)
    }

    /// How `step`, working with `playbook`, hands tasks to helpers, or `None` when this run is
    /// a helper's own, which starts none.
    async fn helping<'a>(
        &'a self,
        step: &'a StepSpec,
        playbook: Option<&'a str>,
    ) -> Result<Option<Helping<'a>>, StateError> {
        if self.shared.store.is_helper(self.id).await? {
            return Ok(None);
        }
        // The limit started as a u32, so it fits back in one.
        let max_turns = self.max_turns.map(|turns| u32::try_from(turns).unwrap_or(u32::MAX));
        Ok(Some(Helping {
            shared: self.shared,
            parent: self.id,
            controller: self.controller,
            model: step.model.as_deref(),
            playbook,
            automatic: step.automatic,
            setup: RunSetup { max_turns, workspace: self.workspace },
            cancel: self.cancel,
        }))
    }
}

/// Model step `position` of run `run`, as the tool loop reports to it.
struct RunHost<'a> {
    shared: &'a Arc<Shared>,
    run: u64,
    position: usize,
    /// When the output so far was last announced.
    last: Option<Instant>,
    /// Whether every call runs without asking, as the step's Play was set to.
    automatic: bool,
    /// How the step hands tasks to helpers, or `None` when it's a helper's own.
    helping: Option<Helping<'a>>,
}

impl RunHost<'_> {
    fn at(&self, place: Place) -> CallAt {
        CallAt { run: self.run, position: self.position, round: place.round, seq: place.seq }
    }
}

impl Host for RunHost<'_> {
    fn text(&mut self, text: &str) {
        let Self { shared, run, position, last, .. } = self;
        if let Some(active) = shared.engine.lock().get_mut(run) {
            active.partial.get_or_insert_with(|| (*position, String::new())).1.push_str(text);
        }
        // The first piece is announced at once, so a watcher sees the step start writing.
        if last.is_none_or(|at| at.elapsed() >= PARTIAL_EVERY) {
            *last = Some(Instant::now());
            shared.engine.announce(*run);
        }
    }

    fn call_id(&self, place: Place) -> String {
        self.at(place).id()
    }

    fn run(&self) -> Option<u64> {
        Some(self.run)
    }

    async fn fixed_tools(&mut self, tools: Vec<String>) -> Result<(), StateError> {
        self.shared.store.record_step_tools(self.run, self.position, tools).await
    }

    async fn round(&mut self, round: usize, stored: &StoredRound) -> Result<(), StateError> {
        self.shared.store.record_round(self.run, self.position, round, stored.clone()).await?;
        self.shared.engine.announce(self.run);
        Ok(())
    }

    async fn changed(&mut self, place: Place, call: &ToolCallInfo) -> Result<(), StateError> {
        let (result, grant) = (call.result.clone(), call.grant.clone());
        self.shared.store.update_call(self.at(place), call.status, result, grant).await?;
        self.shared.engine.announce(self.run);
        Ok(())
    }

    async fn steers(&mut self, round: usize) -> Result<Vec<String>, StateError> {
        let taken = self.shared.engine.take_steers(self.run);
        if taken.is_empty() {
            return Ok(Vec::new());
        }
        let (texts, read): (Vec<String>, Vec<_>) = taken.into_iter().unzip();
        self.shared.store.record_steers(self.run, self.position, round, texts.clone()).await?;
        for read in read {
            // A sender that gave up already is told nothing; the model reads it either way.
            let _ = read.send(());
        }
        self.shared.engine.announce(self.run);
        Ok(texts)
    }

    async fn goal_checked(&mut self, check: &GoalCheck) -> Result<(), StateError> {
        self.shared.store.record_goal_check(self.run, self.position, check.clone()).await?;
        self.shared.engine.announce(self.run);
        Ok(())
    }

    fn steered(&self) -> bool {
        self.shared.engine.steered(self.run)
    }

    fn standing(&mut self, tool: &str) -> Option<String> {
        self.shared.engine.standing(self.run, tool)
    }

    fn automatic(&self) -> bool {
        self.automatic
    }

    fn helps(&self) -> bool {
        self.helping.is_some()
    }

    async fn helper(&mut self, task: &str) -> Result<Helped, StateError> {
        match &self.helping {
            Some(helping) => helping.help(task).await,
            None => Ok(Helped::Failed("A helper can't start another helper.".to_owned())),
        }
    }
}
