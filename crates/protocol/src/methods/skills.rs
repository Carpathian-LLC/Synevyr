//! Skills: reusable know-how a playbook includes, such as how to triage a phishing email. A
//! playbook lists its skills by name, and each one's text reaches the model after the
//! playbook's instructions, in the playbook's order.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Lists every skill.
pub const SKILL_LIST: &str = "skill.list";
/// Saves a new or edited skill, never over another one.
pub const SKILL_SAVE: &str = "skill.save";
/// Deletes a skill no playbook includes.
pub const SKILL_REMOVE: &str = "skill.remove";
/// Turns a skill off in one workspace, or back on.
pub const SKILL_SWITCH: &str = "skill.switch";

/// A skill, as `skill.save` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSpec {
    /// Its name, unique among skills, such as `Phishing triage`.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// The group it's listed under, such as `Defense` (protocol 1.6). Empty leaves it
    /// uncategorized, and a client from before categories sends none.
    #[serde(default)]
    pub category: String,
    /// The know-how itself, as the model reads it.
    #[serde(default)]
    pub text: String,
}

/// Parameters of `skill.save`: the whole skill, and which saved skill it edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSkillParams {
    /// The skill as it should be saved.
    #[serde(flatten)]
    pub skill: SkillSpec,
    /// The name the edited skill is saved under, or `None` for a new skill. When it differs
    /// from the skill's name, the save renames that skill, and every playbook that includes
    /// it follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

/// A saved skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInfo {
    /// The skill.
    #[serde(flatten)]
    pub skill: SkillSpec,
    /// When it was last saved, in seconds since the Unix epoch.
    pub updated_at: u64,
    /// Where a model was working when it made the skill with `skill.create`, or `None` for a
    /// skill a person saved or Synevyr ships (protocol 1.6). A person's edit keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_in: Option<MadeIn>,
    /// The access level Carpathian sent it for, by id, when it came from Carpathian
    /// (protocol 1.6). Such a skill can be used but not changed or deleted. `None` for one saved
    /// on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carpathian_level: Option<String>,
}

/// Where a model was working when it made a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MadeIn {
    /// A step of the run with this number.
    Run(u64),
    /// A chat, by the conversation id its client sent, or `None` when it sent none. The id
    /// tells one chat's skills from another's.
    Chat(Option<String>),
}

/// Result of `skill.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsResult {
    /// Every skill, by name.
    pub skills: Vec<SkillInfo>,
}

/// Parameters of `skill.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveSkillParams {
    /// The skill to delete.
    pub name: String,
}

/// Parameters of `skill.switch` (protocol 2.11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchSkillParams {
    /// The skill, by name.
    pub name: String,
    /// The workspace, by id.
    pub workspace: u64,
    /// `false` turns the skill off there, so a model working in that workspace neither sees it
    /// listed nor reads it. `true` turns it back on. Either one twice changes nothing.
    pub on: bool,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: SKILL_LIST,
    direction: Direction::Request,
    summary: "Lists every skill the person may use. One whose access level they don't hold is \
              left out.",
    params: "none",
    result: "SkillsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const SAVE: MethodSpec = MethodSpec {
    name: SKILL_SAVE,
    direction: Direction::Request,
    summary: "Saves a new or edited skill, never over another one. A rename moves every \
              playbook that includes it.",
    params: "SaveSkillParams",
    result: "SkillInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SKILL_EXISTS,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::READ_ONLY,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: SKILL_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a skill, taking it out of every playbook that includes it.",
    params: "RemoveSkillParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::READ_ONLY,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const SWITCH: MethodSpec = MethodSpec {
    name: SKILL_SWITCH,
    direction: Direction::Request,
    summary: "Turns a skill off in one workspace, or back on. A model working in the workspace \
              neither sees an off skill listed nor reads it. `workspace.list` names the skills \
              each workspace has off.",
    params: "SwitchSkillParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};
