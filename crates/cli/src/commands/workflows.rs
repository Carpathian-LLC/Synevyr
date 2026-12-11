//! `synevyr workflow`: the chains of playbooks a workspace keeps, joined by arrows whose rules
//! choose the path a run takes.

use std::io::Read;

use anyhow::Context;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    RunWorkflowParams, SaveWorkflowParams, WorkflowInfo, WorkflowParams, WorkflowSpec,
};

use super::connect;
use crate::output;

/// `synevyr workflow list`: each workflow in the workspace, by name.
pub async fn workflows(home: &Home, workspace: u64) -> anyhow::Result<()> {
    let workflows = connect(home).await?.workflows(workspace).await?.workflows;
    if workflows.is_empty() {
        output::line(
            "No workflows in this workspace yet. Save one with `synevyr workflow save`, or on \
             the Workflows page.",
        );
        return Ok(());
    }
    let mut rows = vec![["NAME", "BOXES", "ARROWS", "DESCRIPTION"].map(str::to_owned).to_vec()];
    rows.extend(workflows.into_iter().map(row));
    output::columns(&rows);
    Ok(())
}

/// One workflow's line in `synevyr workflow list`.
fn row(info: WorkflowInfo) -> Vec<String> {
    let flow = info.workflow;
    vec![flow.name, flow.boxes.len().to_string(), flow.arrows.len().to_string(), flow.description]
}

/// `synevyr workflow show`: the workflow as the JSON `synevyr workflow save` reads.
pub async fn show_workflow(home: &Home, params: &WorkflowParams) -> anyhow::Result<()> {
    let info = connect(home).await?.workflow(params).await?;
    let json = serde_json::to_string_pretty(&info.workflow)?;
    json.lines().for_each(output::line);
    Ok(())
}

/// `synevyr workflow save`: saves the workflow read as JSON from standard input in the
/// workspace `workspace`, editing the saved one `replaces` names.
///
/// # Errors
///
/// Fails when standard input isn't a workflow as `synevyr workflow show` prints one, or the
/// daemon refuses the save.
pub async fn save_workflow(
    home: &Home,
    workspace: u64,
    replaces: Option<String>,
) -> anyhow::Result<()> {
    let mut text = String::new();
    std::io::stdin().lock().read_to_string(&mut text).context("could not read the workflow")?;
    let workflow: WorkflowSpec = serde_json::from_str(&text)
        .context("the workflow isn't in the form `synevyr workflow show` prints")?;
    let params = SaveWorkflowParams { workspace, workflow, replaces };
    let saved = connect(home).await?.save_workflow(&params).await?;
    output::line(&format!("Saved {}.", saved.workflow.name));
    Ok(())
}

/// `synevyr workflow run`: starts the run and says where to follow it.
pub async fn run_workflow(home: &Home, params: &RunWorkflowParams) -> anyhow::Result<()> {
    let run = connect(home).await?.run_workflow(params).await?;
    output::line(&format!(
        "Started run {} of {}. Follow it, and give your OK when it asks, on the Runs page.",
        run.id, params.workflow
    ));
    Ok(())
}

/// `synevyr workflow remove`.
pub async fn remove_workflow(home: &Home, params: &WorkflowParams) -> anyhow::Result<()> {
    connect(home).await?.remove_workflow(params).await?;
    output::line(&format!("Removed {}.", params.name));
    Ok(())
}
