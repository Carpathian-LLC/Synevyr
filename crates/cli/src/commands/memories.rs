//! `synevyr memory`: facts later answers read. A workspace memory belongs to one workspace, and a
//! platform memory reaches every answer. A model can only suggest one, and it reaches no model
//! until you keep it.

use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    KeepMemoryParams, ListMemoriesParams, MemoryInfo, MemoryState, WriteMemoryParams,
};

use super::connect;
use crate::output;

/// `synevyr memory list`: newest first, each memory's text on one line.
pub async fn memories(home: &Home, params: &ListMemoriesParams) -> anyhow::Result<()> {
    let memories = connect(home).await?.memories(params).await?.memories;
    if memories.is_empty() {
        output::line(
            "No memories to list. Write one with `synevyr memory write`, or keep one a model \
             suggests.",
        );
        return Ok(());
    }
    let mut rows = vec![vec!["ID".into(), "FOR".into(), "STATE".into(), "TEXT".into()]];
    rows.extend(memories.into_iter().map(|memory| {
        let text = memory.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let kept_for = memory.workspace.map_or_else(|| "platform".into(), workspace_of);
        vec![memory.id.to_string(), kept_for, state_of(memory.state).to_owned(), text]
    }));
    output::columns(&rows);
    Ok(())
}

/// `synevyr memory keep`: keeps a suggested memory, or edits a kept one's text.
pub async fn keep_memory(home: &Home, params: &KeepMemoryParams) -> anyhow::Result<()> {
    let kept = connect(home).await?.keep_memory(params).await?;
    output::line(&kept_line(&kept));
    Ok(())
}

/// `synevyr memory write`: a memory you write is kept as soon as it's saved.
pub async fn write_memory(home: &Home, params: &WriteMemoryParams) -> anyhow::Result<()> {
    let written = connect(home).await?.write_memory(params).await?;
    output::line(&kept_line(&written));
    Ok(())
}

/// `synevyr memory promote`: a workspace memory becomes a platform memory.
pub async fn promote_memory(home: &Home, id: u64) -> anyhow::Result<()> {
    let promoted = connect(home).await?.promote_memory(id).await?;
    output::line(&format!("Memory {} is now a platform memory.", promoted.id));
    Ok(())
}

/// `synevyr memory remove`.
pub async fn remove_memory(home: &Home, id: u64) -> anyhow::Result<()> {
    connect(home).await?.remove_memory(id).await?;
    output::line(&format!("Removed memory {id}."));
    Ok(())
}

/// How `memory list` names `state`.
const fn state_of(state: MemoryState) -> &'static str {
    match state {
        MemoryState::Suggested => "suggested",
        MemoryState::Kept => "kept",
    }
}

/// How the CLI names the workspace with the id `id`, such as `workspace 1`.
fn workspace_of(id: u64) -> String {
    format!("workspace {id}")
}

/// What `keep` and `write` print once `memory` is kept.
fn kept_line(memory: &MemoryInfo) -> String {
    memory.workspace.map_or_else(
        || format!("Kept platform memory {}.", memory.id),
        |workspace| format!("Kept memory {} for {}.", memory.id, workspace_of(workspace)),
    )
}
