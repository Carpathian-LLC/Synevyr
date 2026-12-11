//! A run's approval steps: each waits for a person's decision, or passes on its own when its
//! Play runs automatically.

use synevyr_protocol::methods::StepStatus;
use tokio::sync::oneshot;

use super::{Driver, End, Step, stopped};
use crate::state::{StateError, StepResult, StepSpec};

impl Driver<'_> {
    /// Waits at approval step `position` for a person's decision, or passes it on its own
    /// when its Play runs automatically.
    pub(super) async fn approval_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
    ) -> Result<Step, StateError> {
        if step.automatic {
            self.passed(position, input).await?;
            return Ok(Ok(input.to_owned()));
        }
        let decision = self.waiting(position).await?;
        self.decided(position, step, input, decision).await
    }

    /// Waits for `decision` on approval step `position` and records it. Approved, the step
    /// passes `input` on; rejected, the run fails. A stop of the daemon leaves it waiting, even
    /// with a decision already sent.
    pub(super) async fn decided(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
        decision: oneshot::Receiver<bool>,
    ) -> Result<Step, StateError> {
        let approved = match self.decision(decision).await {
            Ok(approved) => approved,
            Err(end) => return Ok(Err(end)),
        };
        let (status, error, next) = if approved {
            (StepStatus::Done, None, Ok(input.to_owned()))
        } else {
            let why = format!("Rejected at {}.", step.name);
            (StepStatus::Failed, Some("Rejected.".to_owned()), Err(End::Failed(why)))
        };
        self.ended(position, status, input, error).await?;
        Ok(next)
    }

    /// Marks step `position` as waiting for a person, and returns where their decision comes.
    pub(super) async fn waiting(
        &self,
        position: usize,
    ) -> Result<oneshot::Receiver<bool>, StateError> {
        let Self { shared, id, .. } = *self;
        let (decide, decision) = oneshot::channel();
        if let Some(run) = shared.engine.lock().get_mut(&id) {
            run.approval = Some((position, decide));
        }
        shared.store.begin_step(id, position, StepStatus::Waiting).await?;
        shared.engine.announce(id);
        Ok(decision)
    }

    /// Whether the person approved, once their `decision` comes, or why the run ends first.
    pub(super) async fn decision(&self, decision: oneshot::Receiver<bool>) -> Result<bool, End> {
        tokio::select! {
            // The stop cancels the call that sent a decision, so that call never says it took,
            // and the run must wait for it again at the next start.
            biased;
            () = self.cancel.cancelled() => Err(stopped(self.shared, End::LeftWaiting)),
            decision = decision => Ok(decision.unwrap_or(false)),
        }
    }

    /// Records step `position` as passed on its own, with `output`.
    pub(super) async fn passed(&self, position: usize, output: &str) -> Result<(), StateError> {
        self.shared.store.begin_step(self.id, position, StepStatus::Running).await?;
        self.ended(position, StepStatus::Done, output, None).await
    }

    /// Records step `position`, which asks no model, as ended with `status` and `output`.
    pub(super) async fn ended(
        &self,
        position: usize,
        status: StepStatus,
        output: &str,
        error: Option<String>,
    ) -> Result<(), StateError> {
        let output = output.to_owned();
        let result = StepResult { status, provider: None, model: None, output, error };
        self.shared.store.end_step(self.id, position, result).await?;
        self.shared.engine.announce(self.id);
        Ok(())
    }
}
