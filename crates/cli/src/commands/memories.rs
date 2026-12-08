//! `synevyr memory`: facts a playbook carries into later answers. A model can only suggest
//! one, and it reaches no model until you keep it.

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
    let mut rows = vec![vec!["ID".into(), "PLAYBOOK".into(), "STATE".into(), "TEXT".into()]];
    rows.extend(memories.into_iter().map(|memory| {
        let text = memory.text.split_whitespace().collect::<Vec<_>>().join(" ");
        vec![memory.id.to_string(), memory.playbook, state_of(memory.state).to_owned(), text]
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

/// What `keep` and `write` print once `memory` is kept.
fn kept_line(memory: &MemoryInfo) -> String {
    format!("Kept memory {} for {}.", memory.id, memory.playbook)
}
