//! `memory.search`, `memory.suggest`, `memory.save` and `memory.edit`: how a model reads the
//! memories a person kept for its workspace and for the whole platform, suggests new ones,
//! saves one to its workspace when the person asks, and changes one of its workspace's. A
//! suggestion is stored as the model wrote it, only ever read back as text, and reaches no
//! model until a person keeps it.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use serde::Deserialize;
use serde_json::json;
use synevyr_protocol::hidden::{Hidden, hidden};
use synevyr_protocol::methods::{ListMemoriesParams, MAX_MEMORY_CHARS, MemoryInfo, MemoryState};

use super::builtin::{Builtin, arguments_of};
use crate::state::{Store, Suggestion};

/// The most suggestions a workspace, or the platform, can have waiting for a person, so a
/// model can't bury the ones worth keeping.
pub(super) const MAX_SUGGESTIONS: usize = 50;

/// The most memories one search returns.
pub(super) const MAX_FOUND: usize = 10;

/// What goes back to the model when its suggestion is saved.
const SUGGESTED: &str = "Suggested. A person decides whether to keep it.";

/// What goes back to the model when its memory is saved.
const SAVED: &str = "Saved as a memory of this workspace.";

/// What goes back to the model when it changed a memory.
const CHANGED: &str = "Changed. Later answers in this workspace see the new text.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    query: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revision {
    old: String,
    text: String,
}

/// `memory.search`, over the platform memories a person kept and the workspace memories they
/// kept for the answer's `workspace`.
pub(super) async fn search(
    store: &Store,
    workspace: Option<u64>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let Query { query } = arguments_of(Builtin::MemorySearch, arguments)?;
    if query.trim().is_empty() {
        return Err("Give the words to search for.".to_owned());
    }
    let kept = store.memories(kept_for(workspace)).await.map_err(|e| e.to_string())?;
    let (found, more) = matching(&kept, &query);
    let memories: Vec<&str> = found.iter().map(|memory| memory.text.as_str()).collect();
    Ok(json!({ "memories": memories, "truncated": more }).to_string())
}

/// The kept memories a model working in `workspace`, or in none, reads: the platform's and
/// that workspace's.
pub(crate) const fn kept_for(workspace: Option<u64>) -> ListMemoriesParams {
    ListMemoriesParams { workspace, platform: true, state: Some(MemoryState::Kept) }
}

/// `memory.suggest`, as a workspace memory of the answer's `workspace`, or a platform memory
/// without one. The text is saved as written, never trimmed or cut, or refused whole.
pub(super) async fn suggest(
    store: &Store,
    workspace: Option<u64>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let text = drafted(Builtin::MemorySuggest, arguments, ("suggested", "Suggest"))?;
    match store.suggest_memory(workspace, &text, MAX_SUGGESTIONS).await {
        Ok(Suggestion::Saved(_)) => Ok(SUGGESTED.to_owned()),
        Ok(Suggestion::Full) => Err(format!(
            "{MAX_SUGGESTIONS} suggestions are already waiting for a person, so this one wasn't \
             saved. Don't suggest more in this answer."
        )),
        Ok(Suggestion::NoWorkspace) => {
            Err("This answer's workspace is gone, so nothing was suggested.".to_owned())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// `memory.save`, as a kept memory of the answer's `workspace`. The text is saved as written,
/// or refused whole, with the same checks a suggestion takes.
pub(super) async fn save(
    store: &Store,
    workspace: Option<u64>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let text = drafted(Builtin::MemorySave, arguments, ("saved", "Save"))?;
    if workspace.is_none() {
        return Err("This answer has no workspace, so the memory wasn't saved. Suggest it with \
                    memory_suggest instead."
            .to_owned());
    }
    match store.write_memory(workspace, &text).await {
        Ok(Some(_)) => Ok(SAVED.to_owned()),
        Ok(None) => Err("This answer's workspace is gone, so nothing was saved.".to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

/// `memory.edit`: the kept memory of the answer's `workspace` whose text is `old`, rewritten
/// as `text` with the checks a saved memory takes. A platform memory stays as the person wrote
/// it, as a Library playbook does under `playbook.edit`.
pub(super) async fn edit(
    store: &Store,
    workspace: Option<u64>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let Revision { old, text } = arguments_of(Builtin::MemoryEdit, arguments)?;
    let text = checked(text, ("changed", "Write"))?;
    let Some(workspace) = workspace else {
        return Err("This answer has no workspace, so it has no memories to change.".to_owned());
    };
    let kept = store.memories(kept_for(Some(workspace))).await.map_err(|e| e.to_string())?;
    let Some(found) = kept.iter().find(|memory| memory.text.trim() == old.trim()) else {
        return Err(
            "No kept memory has that text. Copy it as memory_search returned it.".to_owned()
        );
    };
    if found.workspace.is_none() {
        return Err("That's a platform memory, which the person changes in Platform. Save what's \
                    new as a memory of this workspace with memory_save."
            .to_owned());
    }
    match store.keep_memory(found.id, Some(text)).await {
        Ok(Some(_)) => Ok(CHANGED.to_owned()),
        Ok(None) => {
            Err("That memory was forgotten while you worked, so nothing changed.".to_owned())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// The text of a call of `tool`, or why it's refused, in `words`: how the refusal says what
/// didn't happen, then the verb to try again with.
fn drafted(
    tool: Builtin,
    arguments: &serde_json::Value,
    words: (&str, &str),
) -> Result<String, String> {
    let Draft { text } = arguments_of(tool, arguments)?;
    checked(text, words)
}

/// `text` when a memory may hold it, or why it's refused, in `words` as [`drafted`] takes them.
fn checked(text: String, (done, again): (&str, &str)) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("The memory needs text: one short fact.".to_owned());
    }
    if text.chars().count() > MAX_MEMORY_CHARS {
        return Err(format!(
            "The memory is longer than {MAX_MEMORY_CHARS} characters, so it wasn't {done}. \
             {again} one short fact."
        ));
    }
    // Hidden text could say one thing to the person who reads it and another to the models
    // that read it later. Line breaks and tabs hide nothing.
    if let Some(kind) = text.chars().filter(|c| !c.is_whitespace()).find_map(hidden) {
        return Err(format!(
            "The memory holds {}, so it wasn't {done}. {again} plain text.",
            hidden_kind(kind)
        ));
    }
    Ok(text)
}

/// How the model is told which kind of hidden character its memory held.
const fn hidden_kind(kind: Hidden) -> &'static str {
    match kind {
        Hidden::Control => "a control character, such as a terminal escape",
        Hidden::Direction => {
            "a bidi override or isolate, which shows the text in another order than it's read"
        }
        Hidden::Tag => "a tag character, which shows as nothing on screen",
    }
}

/// The memories in `kept`, newest first, that hold any word of `query`, ignoring case: the
/// ones holding the most words first, then the newest. At most [`MAX_FOUND`], and whether more
/// matched.
fn matching<'m>(kept: &'m [MemoryInfo], query: &str) -> (Vec<&'m MemoryInfo>, bool) {
    let mut words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    words.sort_unstable();
    words.dedup();
    let mut scored: Vec<(usize, &MemoryInfo)> = kept
        .iter()
        .map(|memory| {
            let text = memory.text.to_lowercase();
            (words.iter().filter(|word| text.contains(word.as_str())).count(), memory)
        })
        .filter(|(held, _)| *held > 0)
        .collect();
    // Stable, so memories holding as many words stay newest first.
    scored.sort_by_key(|(held, _)| Reverse(*held));
    let more = scored.len() > MAX_FOUND;
    (scored.into_iter().take(MAX_FOUND).map(|(_, memory)| memory).collect(), more)
}
