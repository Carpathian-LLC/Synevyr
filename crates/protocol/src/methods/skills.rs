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

/// A skill, as `skill.save` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSpec {
    /// Its name, unique among skills, such as `Phishing triage`.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// The group it's listed under, such as `Reconnaissance` (protocol 1.6). Empty leaves it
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

pub(super) const LIST: MethodSpec = MethodSpec {
    name: SKILL_LIST,
    direction: Direction::Request,
    summary: "Lists every skill.",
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
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::SKILL_EXISTS],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: SKILL_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a skill no playbook includes.",
    params: "RemoveSkillParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::SKILL_NOT_FOUND, ErrorCode::SKILL_IN_USE],
};
