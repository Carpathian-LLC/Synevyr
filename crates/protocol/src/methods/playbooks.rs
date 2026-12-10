//! Playbooks: roles such as Writer or Blue team. A playbook holds what a model is told first,
//! the tools it may call, which of those run without waiting for a person, and the model it
//! uses when nothing else names one. A chat or a workflow's model step takes one on by name.

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec, PLAYBOOK_LIST, PLAYBOOK_REMOVE, PLAYBOOK_SAVE};
use crate::ErrorCode;

/// A playbook, as `playbook.save` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookSpec {
    /// Its name, unique among playbooks, such as `Blue team`.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// The group it's listed under, such as `Defense` (protocol 1.6). Empty leaves it
    /// uncategorized, and a client from before categories sends none.
    #[serde(default)]
    pub category: String,
    /// What the model is told first, before the conversation and before a step's instruction.
    #[serde(default)]
    pub instructions: String,
    /// The skills it includes, by name, such as `Phishing triage`. Each one's text reaches the
    /// model after the instructions, in this order. Empty includes none.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The only tools the model is offered, by name, such as `web.fetch`. Empty offers none.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The tools in `tools` whose calls run without waiting for a person. A call at G3 waits
    /// all the same.
    #[serde(default)]
    pub preauthorized: Vec<String>,
    /// The model to ask when the chat or step names none, as its id or `provider/id`.
    #[serde(default)]
    pub model: Option<String>,
}

/// Parameters of `playbook.save`: the whole playbook, and which saved playbook it edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavePlaybookParams {
    /// The playbook as it should be saved.
    #[serde(flatten)]
    pub playbook: PlaybookSpec,
    /// The name the edited playbook is saved under, or `None` for a new playbook. When it
    /// differs from the playbook's name, the save renames that playbook, and every workflow
    /// step that uses it follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

/// A saved playbook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookInfo {
    /// The playbook, with each tool named the way clients name it.
    #[serde(flatten)]
    pub playbook: PlaybookSpec,
    /// When it was last saved, in seconds since the Unix epoch.
    pub updated_at: u64,
    /// The access level Carpathian sent it for, by id, when it came from Carpathian. Such a
    /// playbook can be used but not changed or deleted. `None` for one saved on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carpathian_level: Option<String>,
}

/// Result of `playbook.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybooksResult {
    /// Every playbook, by name.
    pub playbooks: Vec<PlaybookInfo>,
}

/// Parameters of `playbook.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovePlaybookParams {
    /// The playbook to delete.
    pub name: String,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: PLAYBOOK_LIST,
    direction: Direction::Request,
    summary: "Lists every playbook the person may use. One whose access level they don't hold \
              is left out.",
    params: "none",
    result: "PlaybooksResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const SAVE: MethodSpec = MethodSpec {
    name: PLAYBOOK_SAVE,
    direction: Direction::Request,
    summary: "Saves a new or edited playbook, never over another one, and never over one from \
              Carpathian.",
    params: "SavePlaybookParams",
    result: "PlaybookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::PLAYBOOK_EXISTS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::TOOL_NOT_FOUND,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::READ_ONLY,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: PLAYBOOK_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a playbook no saved workflow uses, with its memories. One from Carpathian \
              can't be deleted.",
    params: "RemovePlaybookParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::PLAYBOOK_IN_USE,
        ErrorCode::READ_ONLY,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};
