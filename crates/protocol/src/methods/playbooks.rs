//! Playbooks: books on one topic, such as Port testing. A playbook holds what a model is told
//! first, the tools it may call, which of those run without waiting for a person, the model it
//! uses when nothing else names one, and its Plays: the parts a run goes through in order. A
//! chat takes one on by name, and `playbook.run` runs its Plays.

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec, PLAYBOOK_LIST, PLAYBOOK_REMOVE, PLAYBOOK_SAVE};
use crate::ErrorCode;

/// Runs a playbook's Plays, or one of them, as a run (protocol 1.6).
pub const PLAYBOOK_RUN: &str = "playbook.run";

/// What a Play does. A workflow, not a Play, chains one playbook to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayKind {
    /// The model works on the input in the playbook's role, toward the Play's instructions.
    Model,
    /// The run waits for a person's OK before it goes on.
    Approval,
    /// A model reads the run so far and suggests changes to the playbook, which wait for a
    /// person to keep or discard (protocol 2.7). Its instructions, when it has any, say what
    /// to look at. The input passes on unchanged.
    Review,
}

/// One Play of a playbook, such as `Read ports`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySpec {
    /// Its name, unique within the playbook.
    pub name: String,
    /// What it does.
    pub kind: PlayKind,
    /// What the model works toward, for a model Play. Empty for the other kinds.
    #[serde(default)]
    pub instructions: String,
    /// Whether every run goes through it without stopping (protocol 2.5): an approval Play
    /// passes on its own, and a model Play runs every tool call without asking, at any grade.
    /// Off by default. A run can turn it on for one run with [`RunPlaybookParams::automatic`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
}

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
    /// Its Plays, in the order a run of the playbook goes through them (protocol 1.6). Empty
    /// holds none, and a client from before Plays sends none.
    #[serde(default)]
    pub plays: Vec<PlaySpec>,
}

/// Parameters of `playbook.run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunPlaybookParams {
    /// The playbook to run.
    pub playbook: String,
    /// The one Play to run, by name. `None` runs every Play in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<String>,
    /// What the first Play works on.
    pub input: String,
    /// How many turns each model Play may take to reach its goal, from 1 to
    /// [`super::MAX_TURNS`]. With a limit, each model Play treats its instructions as a goal:
    /// it's offered [`super::GOAL_TOOL`], works until it calls it, and fails when it uses up
    /// its turns. `None`, the default, answers each Play once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<u32>,
    /// The workspace its model Plays work in, whose folder is the only one their file and code
    /// tools reach. Every run needs one: `None` is refused with `INVALID_PARAMS` at `/workspace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<u64>,
    /// The Plays to run automatically this run, by name, on top of those saved as automatic
    /// (protocol 2.5). Empty adds none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automatic: Vec<String>,
}

/// Parameters of `playbook.save`: the whole playbook, and which saved playbook it edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavePlaybookParams {
    /// The playbook as it should be saved.
    #[serde(flatten)]
    pub playbook: PlaybookSpec,
    /// The name the edited playbook is saved under, or `None` for a new playbook. When it
    /// differs from the playbook's name, the save renames that playbook, and every workflow
    /// box that runs it follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    /// The workspace a new playbook goes in, by id, or `None` for the Playbook Library. An
    /// edit leaves the playbook where it is, so this is read only when `replaces` is `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<u64>,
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
    /// The workspace it belongs to, by id, or `None` when it's in the Playbook Library.
    #[serde(default)]
    pub workspace: Option<u64>,
    /// The Playbook Library playbook this workspace playbook is a copy of, by name, or `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_from: Option<String>,
    /// Whether the Playbook Library playbook it's a copy of changed since it was copied or
    /// last updated, so `playbook.update` would bring a change.
    #[serde(default)]
    pub behind: bool,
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
    summary: "Saves a new or edited playbook, in a workspace or in the Playbook Library, never \
              over another one the person can see, and never over one from Carpathian.",
    params: "SavePlaybookParams",
    result: "PlaybookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::PLAYBOOK_EXISTS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::TOOL_NOT_FOUND,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::READ_ONLY,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const RUN: MethodSpec = MethodSpec {
    name: PLAYBOOK_RUN,
    direction: Direction::Request,
    summary: "Starts a run of a playbook's Plays, or of one Play, and answers at once with the \
              run.",
    params: "RunPlaybookParams",
    result: "RunSummary",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: PLAYBOOK_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a playbook no workflow uses, with its memories. One from Carpathian \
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
