//! A run's review steps: a model reads the run so far and saves suggested changes to the
//! step's playbook, which wait for a person to keep or discard. The input passes on unchanged,
//! so a review can sit anywhere in a playbook without changing what the next Play gets.

use synevyr_protocol::RpcError;
use synevyr_protocol::methods::StepStatus;

use super::{Driver, End, Step, failed_step, stopped};
use crate::model_log::{Caller, RunStep};
use crate::state::{INTERRUPTED, StateError, StepSpec};
use crate::suggestions::{ReviewAsk, review_and_record};

impl Driver<'_> {
    /// Has a model review the run so far at step `position` and records its suggestion. The
    /// step's output is the suggestion's reason. A failed review fails the run.
    pub(super) async fn review_step(
        &self,
        position: usize,
        step: &StepSpec,
        input: &str,
    ) -> Result<Step, StateError> {
        let Self { shared, id, cancel, .. } = *self;
        shared.store.begin_step(id, position, StepStatus::Running).await?;
        shared.engine.announce(id);
        match self.reviewed(position, step).await? {
            Ok(reason) => {
                self.ended(position, StepStatus::Done, &reason, None).await?;
                Ok(Ok(input.to_owned()))
            }
            // A stop in the middle of the model call can't be picked back up.
            Err(_) if cancel.is_cancelled() => {
                Ok(Err(stopped(shared, End::Failed(INTERRUPTED.to_owned()))))
            }
            Err(error) => {
                let (result, why) = failed_step(step, &error);
                shared.store.end_step(id, position, result).await?;
                shared.engine.announce(id);
                Ok(Err(End::Failed(why)))
            }
        }
    }

    /// The reason of the suggestion step `position` records, or why it couldn't record one.
    async fn reviewed(
        &self,
        position: usize,
        step: &StepSpec,
    ) -> Result<Result<String, RpcError>, StateError> {
        let Self { shared, id, controller, cancel, .. } = *self;
        // The store holds the playbook's name, since a rename while the run waited moved it.
        let name = shared.store.step_playbook(id, position).await?.unwrap_or_default();
        let Some(playbook) = shared.store.playbook(&name).await? else {
            return Ok(Err(crate::playbooks::not_found("/playbook", &name)));
        };
        let run = shared.engine.load_run(&shared.store, id).await?;
        let at = RunStep { run: id, step: position, step_name: step.name.clone() };
        let ask = ReviewAsk {
            run: run.as_ref(),
            model: step.model.as_deref(),
            focus: &step.instruction,
            caller: Caller { client: controller.to_owned(), step: Some(at) },
            cancel,
        };
        Ok(review_and_record(shared, &playbook, ask).await.map(|recorded| recorded.reason))
    }
}
