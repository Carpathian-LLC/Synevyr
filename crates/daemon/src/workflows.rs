//! `workflow.list`, `workflow.get`, `workflow.save`, `workflow.remove` and `workflow.run`: the
//! workflows each workspace keeps, the rules a saved one is held to, and the run the engine
//! drives through one.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, Arrow, ArrowRule, BoxWork, ListWorkflowsParams, MAX_BOXES, RunWorkflowParams,
    SaveWorkflowParams, WorkflowParams, WorkflowSpec, WorkflowsResult,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::engine::{WorkflowPlan, start_workflow};
use crate::plays::run_setup;
use crate::state::WorkflowSave;
use crate::workspace_admin::known;

/// Every workflow in the workspace, by name.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id.
pub async fn list(call: &Call, params: ListWorkflowsParams) -> Result<Value, RpcError> {
    known(&call.shared.store, params.workspace).await?;
    let workflows = call.shared.store.workflows(params.workspace).await?;
    result(methods::WORKFLOW_LIST, &WorkflowsResult { workflows })
}

/// One workflow of the workspace, with its boxes and arrows.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` or `WORKFLOW_NOT_FOUND`.
pub async fn get(call: &Call, params: WorkflowParams) -> Result<Value, RpcError> {
    known(&call.shared.store, params.workspace).await?;
    let found = call.shared.store.workflow(params.workspace, &params.name).await?;
    let info = found.ok_or_else(|| not_found("/name", &params.name))?;
    result(methods::WORKFLOW_GET, &info)
}

/// Checks the workflow and saves it in its workspace: as an edit of the workflow saved as
/// `replaces`, renaming that one when the names differ, or as a new workflow.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND`, with `INVALID_PARAMS` at the first thing wrong with the
/// workflow, with `PLAYBOOK_NOT_FOUND` at a box whose playbook the person may not use, the
/// same error as for one that isn't saved, with `WORKFLOW_NOT_FOUND` at `/replaces`, or with
/// `WORKFLOW_EXISTS` at `/name` when another workflow in the workspace holds the name. A
/// refused save changes nothing.
pub async fn save(call: &Call, params: SaveWorkflowParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    known(&shared.store, params.workspace).await?;
    let replaces = crate::names::replaced(params.replaces, "The workflow being edited")?;
    let spec = checked(params.workflow)?;
    for (at, workflow_box) in spec.boxes.iter().enumerate() {
        if let BoxWork::Playbook { playbook } = &workflow_box.work {
            crate::playbooks::usable(shared, &format!("/boxes/{at}/playbook"), playbook).await?;
        }
    }
    let name = spec.name.clone();
    let boxes = spec.boxes.clone();
    match shared.store.save_workflow(params.workspace, spec, replaces.clone()).await? {
        WorkflowSave::Saved(info) => result(methods::WORKFLOW_SAVE, &info),
        WorkflowSave::NameTaken => {
            let why = format!("This workspace already has a workflow called {name}.");
            Err(RpcError::with_field(ErrorCode::WORKFLOW_EXISTS, "/name", why))
        }
        WorkflowSave::NotFound => Err(not_found("/replaces", &replaces.unwrap_or(name))),
        WorkflowSave::NoPlaybook(at) => {
            let playbook = match boxes.get(at).map(|at| &at.work) {
                Some(BoxWork::Playbook { playbook }) => playbook.as_str(),
                Some(BoxWork::Wait) | None => "",
            };
            Err(crate::playbooks::not_found(&format!("/boxes/{at}/playbook"), playbook))
        }
    }
}

/// Deletes a workflow from its workspace. Its runs stay in the history.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND`, or `WORKFLOW_NOT_FOUND` at `/name`.
pub async fn remove(call: &Call, params: WorkflowParams) -> Result<Value, RpcError> {
    known(&call.shared.store, params.workspace).await?;
    if !call.shared.store.remove_workflow(params.workspace, &params.name).await? {
        return Err(not_found("/name", &params.name));
    }
    result(methods::WORKFLOW_REMOVE, &Value::Null)
}

/// Starts a run of the workflow in its workspace, with the calling client as its controller,
/// and answers at once. With `automatic`, every box goes without stopping.
///
/// # Errors
///
/// Fails as `playbook.run` does for the input, turn limit and workspace, with
/// `WORKFLOW_NOT_FOUND` at `/workflow`, or with `INVALID_PARAMS` at `/workflow` when it has no
/// boxes.
pub async fn run(call: &Call, params: RunWorkflowParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    let name = &params.workflow;
    let setup = run_setup(call, &params.input, params.max_turns, Some(params.workspace)).await?;
    let saved = store.workflow(params.workspace, name).await?;
    let saved = saved.ok_or_else(|| not_found("/workflow", name))?;
    if saved.workflow.boxes.is_empty() {
        let why = format!("{name} has no boxes to run. Add a playbook to it first.");
        return Err(RpcError::invalid_field("/workflow", why));
    }
    let started = store.start_workflow_run(name, &call.client, &params.input, setup).await?;
    let (run, workflow) = started.ok_or_else(|| not_found("/workflow", name))?;
    let (controller, input, automatic) = (call.client.clone(), params.input, params.automatic);
    let plan = WorkflowPlan { id: run.id, controller, workflow, input, setup, automatic };
    start_workflow(&Arc::clone(&call.shared), plan);
    result(methods::WORKFLOW_RUN, &run)
}

/// `WORKFLOW_NOT_FOUND` for `name`, which the param at `field` holds.
fn not_found(field: &str, name: &str) -> RpcError {
    let why = format!("No workflow in this workspace is called {name}.");
    RpcError::with_field(ErrorCode::WORKFLOW_NOT_FOUND, field, why)
}

/// `spec` trimmed, or an error at the first thing wrong with it: its name or description,
/// more than [`MAX_BOXES`] boxes, two boxes with one id, an arrow to or from no box, or a rule
/// missing what it checks for.
fn checked(spec: WorkflowSpec) -> Result<WorkflowSpec, RpcError> {
    let name = crate::names::named(&spec.name, "The workflow")
        .map_err(|why| RpcError::invalid_field("/name", why))?;
    let description = crate::playbooks::described(&spec.description)?;
    if spec.boxes.len() > MAX_BOXES {
        let why = format!("{name} has {} boxes. The most is {MAX_BOXES}.", spec.boxes.len());
        return Err(RpcError::invalid_field("/boxes", why));
    }
    let mut ids = HashSet::new();
    for (at, workflow_box) in spec.boxes.iter().enumerate() {
        if !ids.insert(workflow_box.id) {
            let why = format!("Two boxes have the id {}. Give each its own.", workflow_box.id);
            return Err(RpcError::invalid_field(&format!("/boxes/{at}/id"), why));
        }
    }
    let arrows = spec
        .arrows
        .into_iter()
        .enumerate()
        .map(|(at, arrow)| checked_arrow(at, arrow, &ids))
        .collect::<Result<_, _>>()?;
    Ok(WorkflowSpec { name, description, boxes: spec.boxes, arrows })
}

/// The arrow at index `at`, its rules trimmed, or an error pointing at its field under
/// `/arrows/{at}`. `ids` are the workflow's box ids.
fn checked_arrow(at: usize, arrow: Arrow, ids: &HashSet<u32>) -> Result<Arrow, RpcError> {
    for (field, id) in [("from", arrow.from), ("to", arrow.to)] {
        if !ids.contains(&id) {
            let why = format!("No box has the id {id}.");
            return Err(RpcError::invalid_field(&format!("/arrows/{at}/{field}"), why));
        }
    }
    let mut rules = Vec::with_capacity(arrow.rules.len());
    for (index, rule) in arrow.rules.into_iter().enumerate() {
        let field = |key: &str| format!("/arrows/{at}/rules/{index}/{key}");
        rules.push(match rule {
            ArrowRule::ModelDecides { purpose } => {
                let purpose = filled(&purpose, &field("purpose"), "Say what this path is for.")?;
                ArrowRule::ModelDecides { purpose }
            }
            ArrowRule::AnswerMentions { words } => {
                let words = filled(&words, &field("words"), "Type the words to look for.")?;
                ArrowRule::AnswerMentions { words }
            }
            ArrowRule::FileExists { file } => {
                let file = filled(&file, &field("file"), "Type the file's name.")?;
                ArrowRule::FileExists { file }
            }
            same @ (ArrowRule::Always | ArrowRule::YouDecide | ArrowRule::Otherwise) => same,
        });
    }
    Ok(Arrow { from: arrow.from, to: arrow.to, rules })
}

/// `text` trimmed, or an error at `field` saying `why` when nothing is left of it.
fn filled(text: &str, field: &str, why: &str) -> Result<String, RpcError> {
    let text = text.trim();
    if text.is_empty() { Err(RpcError::invalid_field(field, why)) } else { Ok(text.to_owned()) }
}
