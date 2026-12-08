//! `memory.search` and `memory.suggest`: how a model reads the memories a person kept for its
//! playbook, and suggests new ones. A suggestion is stored as the model wrote it, only ever
//! read back as text, and reaches no model until a person keeps it.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use serde::Deserialize;
use serde_json::json;
use synevyr_protocol::hidden::{Hidden, hidden};
use synevyr_protocol::methods::{MAX_MEMORY_CHARS, MemoryInfo, MemoryState};

use super::builtin::{Builtin, arguments_of};
use crate::state::{Store, Suggestion};

/// The most suggestions a playbook can have waiting for a person, so a model can't bury the
/// ones worth keeping.
pub(super) const MAX_SUGGESTIONS: usize = 50;

/// The most memories one search returns.
pub(super) const MAX_FOUND: usize = 10;

/// What goes back to the model when its suggestion is saved.
const SUGGESTED: &str = "Suggested. A person decides whether to keep it.";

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

/// `memory.search`, over the memories a person kept for the answer's `playbook`.
pub(super) async fn search(
    store: &Store,
    playbook: Option<&str>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let playbook = playbook_of(Builtin::MemorySearch, playbook)?;
    let Query { query } = arguments_of(Builtin::MemorySearch, arguments)?;
    if query.trim().is_empty() {
        return Err("Give the words to search for.".to_owned());
    }
    let kept = store.memories(Some(playbook.to_owned()), Some(MemoryState::Kept)).await;
    let kept = kept.map_err(|e| e.to_string())?;
    let (found, more) = matching(&kept, &query);
    let memories: Vec<&str> = found.iter().map(|memory| memory.text.as_str()).collect();
    Ok(json!({ "memories": memories, "truncated": more }).to_string())
}

/// `memory.suggest`, for the answer's `playbook`. The text is saved as written, never trimmed
/// or cut, or refused whole.
pub(super) async fn suggest(
    store: &Store,
    playbook: Option<&str>,
    arguments: &serde_json::Value,
) -> Result<String, String> {
    let playbook = playbook_of(Builtin::MemorySuggest, playbook)?;
    let Draft { text } = arguments_of(Builtin::MemorySuggest, arguments)?;
    if text.trim().is_empty() {
        return Err("The memory needs text: one short fact.".to_owned());
    }
    if text.chars().count() > MAX_MEMORY_CHARS {
        return Err(format!(
            "The memory is longer than {MAX_MEMORY_CHARS} characters, so it wasn't suggested. \
             Suggest one short fact."
        ));
    }
    // Hidden text could say one thing to the person who decides to keep it and another to the
    // models that read it later. Line breaks and tabs hide nothing.
    if let Some(kind) = text.chars().filter(|c| !c.is_whitespace()).find_map(hidden) {
        return Err(format!(
            "The memory holds {}, so it wasn't suggested. Suggest plain text.",
            hidden_kind(kind)
        ));
    }
    match store.suggest_memory(playbook, &text, MAX_SUGGESTIONS).await {
        Ok(Suggestion::Saved(_)) => Ok(SUGGESTED.to_owned()),
        Ok(Suggestion::Full) => Err(format!(
            "{playbook} already has {MAX_SUGGESTIONS} suggestions waiting for a person, so this \
             one wasn't saved. Don't suggest more in this answer."
        )),
        Ok(Suggestion::NoPlaybook) => {
            Err(format!("The {playbook} playbook is gone, so nothing was suggested."))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// How the model is told which kind of hidden character its suggestion held.
const fn hidden_kind(kind: Hidden) -> &'static str {
    match kind {
        Hidden::Control => "a control character, such as a terminal escape",
        Hidden::Direction => {
            "a bidi override or isolate, which shows the text in another order than it's read"
        }
        Hidden::Tag => "a tag character, which shows as nothing on screen",
    }
}

/// The playbook `tool` works for, or why it can't run without one.
fn playbook_of(tool: Builtin, playbook: Option<&str>) -> Result<&str, String> {
    playbook.ok_or_else(|| {
        format!("{} works only in an answer given with a playbook.", tool.model_name())
    })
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
