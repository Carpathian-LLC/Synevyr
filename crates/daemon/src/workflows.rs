//! `workflow.save`, `workflow.list`, `workflow.remove` and `workflow.run`.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use serde_json::Value;
use synevyr_protocol::hidden::hidden;
use synevyr_protocol::methods::{
    self, RemoveWorkflowParams, RunWorkflowParams, SaveWorkflowParams, StepKind, StepSpec,
    WorkflowSpec, WorkflowsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::engine;
use crate::state::{RunPlan, WorkflowSave};

/// The longest name a workflow or step can have.
const MAX_NAME: usize = 64;
/// The most steps a workflow can have.
const MAX_STEPS: usize = 50;

/// Checks the workflow and saves it: as an edit of the workflow saved as `replaces`, renaming
/// that one when the names differ, or as a new workflow when there's no `replaces`. Names
/// are saved trimmed, so `replaces` is trimmed the same way before it's looked up, and
/// checked no further.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` naming the first thing wrong with the workflow or with a
/// blank `replaces`, `PLAYBOOK_NOT_FOUND` when a step names a
/// playbook that isn't saved, or `WORKFLOW_EXISTS` when another workflow holds its name,
/// pointing at that param in the error's data. A refused save changes nothing, so it never
/// overwrites or deletes another workflow.
pub async fn save(call: &Call, params: SaveWorkflowParams) -> Result<Value, RpcError> {
    let spec = checked(params.workflow)?;
    let replaces = replaced(params.replaces, "The workflow being edited")?;
    let name = spec.name.clone();
    match call.shared.store.save_workflow_over(spec, replaces).await? {
        WorkflowSave::Saved(saved) => result(methods::WORKFLOW_SAVE, &saved),
        WorkflowSave::NameTaken => {
            let why = format!("A workflow called {name} is already saved. Choose another name.");
            Err(RpcError::with_field(ErrorCode::WORKFLOW_EXISTS, "/name", why))
        }
        WorkflowSave::NoPlaybook(at, playbook) => {
            Err(crate::playbooks::not_found(&format!("/steps/{at}/playbook"), &playbook))
        }
    }
}

/// Every workflow with its most recent run.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let workflows = call.shared.store.workflows().await?;
    result(methods::WORKFLOW_LIST, &WorkflowsResult { workflows })
}

/// Deletes a workflow and keeps its runs.
///
/// # Errors
///
/// Fails with `WORKFLOW_NOT_FOUND` when there's no workflow by that name.
pub async fn remove(call: &Call, params: RemoveWorkflowParams) -> Result<Value, RpcError> {
    if !call.shared.store.remove_workflow(&params.name).await? {
        return Err(not_found(&params.name));
    }
    result(methods::WORKFLOW_REMOVE, &Value::Null)
}

/// Starts a run, with the calling client as its controller, and answers at once.
///
/// # Errors
///
/// Fails with `WORKFLOW_NOT_FOUND` when there's no workflow by that name, or with
/// `INVALID_PARAMS` pointing at `/input` when the input is blank, leaving the first step
/// nothing to work on, or at `/max_turns` when the turn limit is 0 or above
/// [`methods::MAX_TURNS`].
pub async fn run(call: &Call, params: RunWorkflowParams) -> Result<Value, RpcError> {
    if params.input.trim().is_empty() {
        let why = "The run needs an input for the first step to work on.";
        return Err(RpcError::invalid_field("/input", why));
    }
    let max_turns = params.max_turns;
    if max_turns.is_some_and(|turns| turns == 0 || turns > methods::MAX_TURNS) {
        let why = format!("A run takes 1 to {} turns a step.", methods::MAX_TURNS);
        return Err(RpcError::invalid_field("/max_turns", why));
    }
    let started =
        call.shared.store.start_run_of(&params.workflow, &call.client, &params.input, max_turns);
    let (run, steps) = started.await?.ok_or_else(|| not_found(&params.workflow))?;
    let controller = run.controller.clone();
    let plan = RunPlan { id: run.id, controller, steps, from: 0, input: params.input, max_turns };
    engine::start(&Arc::clone(&call.shared), plan);
    result(methods::WORKFLOW_RUN, &run)
}

/// `WORKFLOW_NOT_FOUND` for `name`.
pub fn not_found(name: &str) -> RpcError {
    RpcError::new(ErrorCode::WORKFLOW_NOT_FOUND, format!("No workflow is called {name}."))
}

/// `spec` with its names and description trimmed, or an error pointing at what's wrong with
/// it.
fn checked(spec: WorkflowSpec) -> Result<WorkflowSpec, RpcError> {
    let name =
        named(&spec.name, "The workflow").map_err(|why| RpcError::invalid_field("/name", why))?;
    if spec.steps.is_empty() {
        return Err(RpcError::invalid_field("/steps", format!("{name} needs at least one step.")));
    }
    if spec.steps.len() > MAX_STEPS {
        let why = format!("{name} has {} steps. The most is {MAX_STEPS}.", spec.steps.len());
        return Err(RpcError::invalid_field("/steps", why));
    }
    let steps = spec
        .steps
        .into_iter()
        .enumerate()
        .map(|(at, step)| checked_step(at, step))
        .collect::<Result<_, _>>()?;
    let description = crate::playbooks::described(&spec.description)?;
    Ok(WorkflowSpec { name, description, steps })
}

/// The step at index `at` trimmed, or an error pointing at its field under `/steps/{at}`.
fn checked_step(at: usize, step: StepSpec) -> Result<StepSpec, RpcError> {
    let invalid =
        |key: &str, why: String| RpcError::invalid_field(&format!("/steps/{at}/{key}"), why);
    let name = named(&step.name, "Every step").map_err(|why| invalid("name", why))?;
    let model = trimmed(step.model);
    let instruction = step.instruction.trim().to_owned();
    let playbook = trimmed(step.playbook);
    let extra = match (&model, instruction.is_empty(), &playbook) {
        (Some(_), _, _) => Some("model"),
        (None, false, _) => Some("instruction"),
        (None, true, Some(_)) => Some("playbook"),
        (None, true, None) => None,
    };
    if let (StepKind::Approval, Some(key)) = (step.kind, extra) {
        let why = format!("{name} is an approval, so it takes no model, instruction or playbook.");
        return Err(invalid(key, why));
    }
    Ok(StepSpec { name, kind: step.kind, model, instruction, playbook })
}

/// `value` trimmed, or `None` when it's blank.
pub(crate) fn trimmed(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// `replaces` trimmed, as the name it looks up was when it was saved, or an error at
/// `/replaces` when it's blank. It's never held to the other rules of [`named`]: it can only
/// find a name already saved, so a name saved under older rules can still be edited and
/// renamed. `what` says what it names, such as "The workflow being edited". Playbooks and
/// skills follow the same rule.
pub(crate) fn replaced(replaces: Option<String>, what: &str) -> Result<Option<String>, RpcError> {
    let Some(old) = replaces else {
        return Ok(None);
    };
    let old = old.trim();
    if old.is_empty() {
        return Err(RpcError::invalid_field("/replaces", format!("{what} needs a name.")));
    }
    Ok(Some(old.to_owned()))
}

/// `name` trimmed, when it is 1 to 64 characters with no character that hides text on screen,
/// such as a line break or a bidi override. The reason for a name that isn't never repeats it,
/// since the name is what's wrong. Playbook and skill names follow the same rule.
pub(crate) fn named(name: &str, what: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("{what} needs a name."));
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("The name is longer than {MAX_NAME} characters."));
    }
    if name.chars().any(|c| hidden(c).is_some()) {
        let why = "The name has a line break, tab or other hidden character. Use one line of text.";
        return Err(why.to_owned());
    }
    Ok(name.to_owned())
}
