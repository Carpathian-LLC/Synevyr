//! Which arrows a box's answer takes. Every rule on an arrow must match. Arrows marked
//! Otherwise are checked only when no other arrow from the box was taken. An arrow whose rules
//! include You Decide is taken only when the person says so, once its other rules match; when
//! the run goes without stopping, the first such arrow is taken and the rest are not.

use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    Arrow, ArrowRule, BoxWork, ChatMessage, GoalVerdict, Role, StepKind, StepStatus, WorkflowBox,
};

use super::Walk;
use crate::engine::{End, stopped};
use crate::model_log::Caller;
use crate::state::{StateError, StepSpec};
use crate::tool_loop::{ask_plain, verdict};

/// What the model deciding on an arrow is told.
const JUDGE: &str = "You decide which way a workflow goes. You get what a path is for, in the \
                     person's words, and the answer the last step gave. Decide whether the \
                     answer fits that path. Reply with JSON only, in this form: {\"met\": true, \
                     \"reason\": \"one sentence on why\"}.";

/// What a step asking about a path records when the path is taken.
const TAKEN: &str = "Taken.";
/// What a step asking about a path records when the person says no.
const NOT_TAKEN: &str = "Not taken.";

/// The boxes the arrows `arrows` go to, or why the run ends here.
type Taken = Result<Vec<u32>, End>;

impl<'a> Walk<'a> {
    /// The boxes the arrows leaving box `from` lead to for `answer`, in arrow order.
    pub(super) async fn next(
        &self,
        from: u32,
        answer: &str,
    ) -> Result<Result<Vec<&'a WorkflowBox>, End>, StateError> {
        let leaving = self.plan.workflow.arrows.iter().filter(|arrow| arrow.from == from);
        let (otherwise, first): (Vec<&Arrow>, Vec<&Arrow>) =
            leaving.partition(|arrow| arrow.rules.contains(&ArrowRule::Otherwise));
        let mut taken = match self.taken(&first, answer).await? {
            Ok(taken) => taken,
            Err(end) => return Ok(Err(end)),
        };
        if taken.is_empty() {
            taken = match self.taken(&otherwise, answer).await? {
                Ok(taken) => taken,
                Err(end) => return Ok(Err(end)),
            };
        }
        let boxes = &self.plan.workflow.boxes;
        Ok(Ok(taken.iter().filter_map(|to| boxes.iter().find(|at| at.id == *to)).collect()))
    }

    /// The boxes those of `arrows` whose rules all match `answer` go to, asking the person
    /// about each one that has them decide.
    async fn taken(&self, arrows: &[&Arrow], answer: &str) -> Result<Taken, StateError> {
        let (mut taken, mut asking) = (Vec::new(), Vec::new());
        for arrow in arrows {
            match self.matches(arrow, answer).await {
                Ok(false) => {}
                Ok(true) if arrow.rules.contains(&ArrowRule::YouDecide) => asking.push(arrow.to),
                Ok(true) => taken.push(arrow.to),
                Err(end) => return Ok(Err(end)),
            }
        }
        if self.plan.automatic {
            asking.truncate(1);
        }
        for to in asking {
            match self.ask(to).await? {
                Ok(true) => taken.push(to),
                Ok(false) => {}
                Err(end) => return Ok(Err(end)),
            }
        }
        Ok(Ok(taken))
    }

    /// Whether every rule on `arrow` but You Decide matches `answer`. The rules a model
    /// decides are checked last, and only when the rest match.
    async fn matches(&self, arrow: &Arrow, answer: &str) -> Result<bool, End> {
        let mut purposes = Vec::new();
        for rule in &arrow.rules {
            let fits = match rule {
                ArrowRule::Always | ArrowRule::YouDecide | ArrowRule::Otherwise => true,
                ArrowRule::AnswerMentions { words } => mentions(answer, words),
                ArrowRule::FileExists { file } => self.file_exists(file).await,
                ArrowRule::ModelDecides { purpose } => {
                    purposes.push(purpose);
                    true
                }
            };
            if !fits {
                return Ok(false);
            }
        }
        for purpose in purposes {
            if !self.model_decides(purpose, answer).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the run's workspace holds a file at `file`.
    async fn file_exists(&self, file: &str) -> bool {
        let Some(workspace) = self.plan.setup.workspace else {
            return false;
        };
        let folder = self.driver.shared.tools.workspaces().folder(workspace);
        let file = file.to_owned();
        crate::workspaces::blocking(move || folder.read(&file, 0)).await.is_ok()
    }

    /// Whether a model finds that `answer` fits the path that is for `purpose`. A reply that
    /// isn't a verdict takes the path no further; a model that can't be asked fails the run.
    async fn model_decides(&self, purpose: &str, answer: &str) -> Result<bool, End> {
        let shared = self.driver.shared;
        let said = |role, content: String| ChatMessage { role, content, echo: None };
        let asked = format!("What the path is for:\n{purpose}\n\nThe answer:\n{answer}");
        let messages = [said(Role::System, JUDGE.to_owned()), said(Role::User, asked)];
        let caller = Caller { client: self.plan.controller.clone(), step: None };
        match ask_plain(shared, None, caller, &messages, self.driver.cancel).await {
            Ok(reply) => Ok(verdict(&reply).verdict == GoalVerdict::Met),
            Err(error) if error.code == ErrorCode::CANCELLED => {
                Err(stopped(shared, End::LeftWaiting))
            }
            Err(error) => Err(End::Failed(format!(
                "A model couldn't decide on the path for \"{purpose}\": {}",
                error.message
            ))),
        }
    }

    /// Asks the person whether to go to box `to`, as a step of this run, and says whether
    /// they said yes. When the run goes without stopping, the step passes on its own.
    async fn ask(&self, to: u32) -> Result<Result<bool, End>, StateError> {
        let step = StepSpec {
            name: format!("Go to {}?", self.label(to)),
            kind: StepKind::Approval,
            model: None,
            instruction: String::new(),
            playbook: None,
            automatic: self.plan.automatic,
        };
        let driver = &self.driver;
        let position = driver.shared.store.add_step(driver.id, to, step).await?;
        if self.plan.automatic {
            driver.passed(position, TAKEN).await?;
            return Ok(Ok(true));
        }
        let _asking = self.asking.lock().await;
        let decision = driver.waiting(position).await?;
        let yes = match driver.decision(decision).await {
            Ok(yes) => yes,
            Err(end) => return Ok(Err(end)),
        };
        let said = if yes { TAKEN } else { NOT_TAKEN };
        driver.ended(position, StepStatus::Done, said, None).await?;
        Ok(Ok(yes))
    }

    /// What box `to` is called on the canvas: its playbook, or Wait for My OK.
    fn label(&self, to: u32) -> &str {
        let found = self.plan.workflow.boxes.iter().find(|at| at.id == to);
        match found.map(|at| &at.work) {
            Some(BoxWork::Playbook { playbook }) => playbook,
            Some(BoxWork::Wait) | None => super::WAIT_STEP,
        }
    }
}

/// Whether `answer` mentions `words`, in any case.
fn mentions(answer: &str, words: &str) -> bool {
    answer.to_lowercase().contains(&words.trim().to_lowercase())
}
