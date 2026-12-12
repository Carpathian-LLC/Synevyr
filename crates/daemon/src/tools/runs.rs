//! `runs.list`: how a model finds the runs of its workspace, newest first, to read one with
//! `runs.read_output`, such as to learn from a run that failed.

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::{Value, json};

use super::builtin::{Builtin, arguments_of};
use crate::state::Store;

/// The most runs one call lists, so a busy workspace can't fill the model's context.
pub(super) const MAX_LISTED: usize = 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    playbook: Option<String>,
}

/// `runs.list`, over the runs of the answer's `workspace`, only `playbook`'s when the call
/// names one: at most [`MAX_LISTED`], and whether there were more.
pub(super) async fn list(
    store: &Store,
    workspace: Option<u64>,
    arguments: &Value,
) -> Result<String, String> {
    let Listing { playbook } = arguments_of(Builtin::RunsList, arguments)?;
    let Some(workspace) = workspace else {
        return Err("This answer has no workspace, so it has no runs to list.".to_owned());
    };
    let playbook = playbook.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    let runs = store.runs(playbook, Some(workspace)).await.map_err(|e| e.to_string())?;
    let more = runs.len() > MAX_LISTED;
    let listed: Vec<Value> = runs
        .into_iter()
        .take(MAX_LISTED)
        .map(|run| {
            json!({
                "run": run.id,
                "playbook": run.playbook,
                "workflow": run.workflow,
                "status": run.status,
                "steps_done": run.steps_done,
                "steps_total": run.steps_total,
                "error": run.error,
                "started_at": run.started_at
            })
        })
        .collect();
    Ok(json!({ "runs": listed, "truncated": more }).to_string())
}
