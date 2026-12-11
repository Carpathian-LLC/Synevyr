//! The Playbook Library: the playbooks that belong to no workspace. A person copies one into a
//! workspace to change it there, and the copy shows when the Library playbook changes later. A
//! workspace playbook copied into the Library follows its new Library copy the same way.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Copies a playbook into a workspace or into the Playbook Library, under a new name.
pub const PLAYBOOK_COPY: &str = "playbook.copy";
/// Brings a workspace playbook up to date with the Playbook Library playbook it's a copy of.
pub const PLAYBOOK_UPDATE: &str = "playbook.update";

/// Parameters of `playbook.copy`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyPlaybookParams {
    /// The playbook to copy.
    pub name: String,
    /// The workspace the copy goes in, by id, or `None` for the Playbook Library.
    #[serde(default)]
    pub workspace: Option<u64>,
    /// The copy's name, which no other playbook may hold.
    #[serde(rename = "as")]
    pub copy: String,
}

/// Parameters of `playbook.update`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePlaybookParams {
    /// The workspace playbook to bring up to date.
    pub name: String,
}

pub(super) const COPY: MethodSpec = MethodSpec {
    name: PLAYBOOK_COPY,
    direction: Direction::Request,
    summary: "Copies a playbook into a workspace or into the Playbook Library under a new name. \
              A workspace copy of a Library playbook can take the Library playbook's later \
              changes.",
    params: "CopyPlaybookParams",
    result: "PlaybookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::PLAYBOOK_EXISTS,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::TOOL_NOT_FOUND,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const UPDATE: MethodSpec = MethodSpec {
    name: PLAYBOOK_UPDATE,
    direction: Direction::Request,
    summary: "Replaces a workspace playbook's content with the Playbook Library playbook it's a \
              copy of, keeping its name and workspace.",
    params: "UpdatePlaybookParams",
    result: "PlaybookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::TOOL_NOT_FOUND,
        ErrorCode::SKILL_NOT_FOUND,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};
