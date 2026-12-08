//! Memories: facts a playbook carries into later answers, such as which log source a team
//! trusts. A memory belongs to one playbook. A model can only suggest one, and nothing reaches
//! a model until a person keeps it.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Lists memories, newest first, for one playbook or every one.
pub const MEMORY_LIST: &str = "memory.list";
/// Keeps a suggested memory, or edits a kept one's text.
pub const MEMORY_KEEP: &str = "memory.keep";
/// Writes a kept memory for a playbook.
pub const MEMORY_WRITE: &str = "memory.write";
/// Discards a suggested memory or forgets a kept one.
pub const MEMORY_REMOVE: &str = "memory.remove";

/// The most characters a memory's text can have, whoever wrote it.
pub const MAX_MEMORY_CHARS: usize = 500;

/// Whether a person has kept a memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryState {
    /// A model drafted it and it waits for a person. No model reads it.
    Suggested,
    /// A person kept or wrote it, so models working in its playbook read it.
    Kept,
}

/// A memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryInfo {
    /// Its id, which never names another memory.
    pub id: u64,
    /// The playbook it belongs to.
    pub playbook: String,
    /// The fact, as written.
    pub text: String,
    /// Whether a person has kept it.
    pub state: MemoryState,
    /// When it was last suggested, written or kept, in seconds since the Unix epoch.
    pub updated_at: u64,
}

/// Parameters of `memory.list`. Each one left out lists more.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListMemoriesParams {
    /// Only this playbook's memories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
    /// Only memories in this state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<MemoryState>,
}

/// Result of `memory.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoriesResult {
    /// The memories, newest first.
    pub memories: Vec<MemoryInfo>,
}

/// Parameters of `memory.keep`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepMemoryParams {
    /// The memory to keep.
    pub id: u64,
    /// The text to keep in place of its own, or `None` to keep it as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Parameters of `memory.write`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteMemoryParams {
    /// The playbook it belongs to.
    pub playbook: String,
    /// The fact.
    pub text: String,
}

/// Parameters of `memory.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveMemoryParams {
    /// The memory to discard or forget.
    pub id: u64,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: MEMORY_LIST,
    direction: Direction::Request,
    summary: "Lists memories, newest first, for one playbook or every one, suggested, kept or \
              both.",
    params: "ListMemoriesParams",
    result: "MemoriesResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PLAYBOOK_NOT_FOUND],
};

pub(super) const KEEP: MethodSpec = MethodSpec {
    name: MEMORY_KEEP,
    direction: Direction::Request,
    summary: "Keeps a suggested memory, or edits a kept one's text, so models in its playbook \
              read it.",
    params: "KeepMemoryParams",
    result: "MemoryInfo",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::MEMORY_NOT_FOUND],
};

pub(super) const WRITE: MethodSpec = MethodSpec {
    name: MEMORY_WRITE,
    direction: Direction::Request,
    summary: "Writes a kept memory for a playbook.",
    params: "WriteMemoryParams",
    result: "MemoryInfo",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PLAYBOOK_NOT_FOUND],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: MEMORY_REMOVE,
    direction: Direction::Request,
    summary: "Discards a suggested memory or forgets a kept one.",
    params: "RemoveMemoryParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::MEMORY_NOT_FOUND],
};
