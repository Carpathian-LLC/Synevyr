//! `workflow.save`, `workflow.list`, `workflow.remove` and `workflow.run`.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, RemoveWorkflowParams, RunWorkflowParams, StepKind, StepSpec, WorkflowSpec,
    WorkflowsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::engine;

/// The longest name a workflow or step can have.
const MAX_NAME: usize = 64;
/// The most steps a workflow can have.
const MAX_STEPS: usize = 50;

/// Checks `spec` and saves it, replacing the workflow of the same name.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` naming the first thing wrong with the workflow.
pub async fn save(call: &Call, spec: WorkflowSpec) -> Result<Value, RpcError> {
    let spec = checked(spec).map_err(|why| RpcError::new(ErrorCode::INVALID_PARAMS, why))?;
    let saved = call.shared.store.save_workflow(spec).await?;
    result(methods::WORKFLOW_SAVE, &saved)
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
/// Fails with `WORKFLOW_NOT_FOUND` when there's no workflow by that name.
pub async fn run(call: &Call, params: RunWorkflowParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    let workflow =
        store.workflow(&params.workflow).await?.ok_or_else(|| not_found(&params.workflow))?;
    let run = store.start_run(&workflow, &call.client, &params.input).await?;
    engine::start(&Arc::clone(&call.shared), run.id, workflow.steps, params.input);
    result(methods::WORKFLOW_RUN, &run)
}

fn not_found(name: &str) -> RpcError {
    RpcError::new(ErrorCode::WORKFLOW_NOT_FOUND, format!("No workflow is called {name}."))
}

/// `spec` with its names trimmed, or what's wrong with it.
fn checked(spec: WorkflowSpec) -> Result<WorkflowSpec, String> {
    let name = named(&spec.name, "The workflow")?;
    if spec.steps.is_empty() {
        return Err(format!("{name} needs at least one step."));
    }
    if spec.steps.len() > MAX_STEPS {
        return Err(format!("{name} has {} steps. The most is {MAX_STEPS}.", spec.steps.len()));
    }
    let steps = spec.steps.into_iter().map(checked_step).collect::<Result<_, _>>()?;
    Ok(WorkflowSpec { name, description: spec.description.trim().to_owned(), steps })
}

fn checked_step(step: StepSpec) -> Result<StepSpec, String> {
    let name = named(&step.name, "Every step")?;
    let model = step.model.map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
    if step.kind == StepKind::Approval && (model.is_some() || !step.instruction.trim().is_empty()) {
        return Err(format!("{name} is an approval, so it takes no model or instruction."));
    }
    Ok(StepSpec { name, kind: step.kind, model, instruction: step.instruction.trim().to_owned() })
}

/// `name` trimmed, when it is 1 to 64 characters with no control characters.
fn named(name: &str, what: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("{what} needs a name."));
    }
    if name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(format!("{name} can't be a name. Use up to {MAX_NAME} plain characters."));
    }
    Ok(name.to_owned())
}
