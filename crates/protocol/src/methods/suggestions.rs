//! Playbook suggestions: changes a model proposes to a playbook's description, instructions,
//! skills or its Plays' instructions after reviewing it and, when a person picks one, a finished run that used it
//! (protocol 1.6). A suggestion never touches the playbook's tools, pre-authorizations or
//! model, and nothing changes until a person keeps it, as `agent-rbac.md` section 7 requires.

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Asks a model to review a playbook and suggest changes to it.
pub const PLAYBOOK_SUGGEST: &str = "playbook.suggest";
/// Lists the suggestions waiting for a person, newest first.
pub const SUGGESTION_LIST: &str = "suggestion.list";
/// Applies a suggestion to its playbook, unless the playbook changed since it was made.
pub const SUGGESTION_KEEP: &str = "suggestion.keep";
/// Discards a suggestion, leaving its playbook as it is.
pub const SUGGESTION_DISCARD: &str = "suggestion.discard";

/// Parameters of `playbook.suggest`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestParams {
    /// The playbook to review.
    pub playbook: String,
    /// A finished run whose steps used the playbook, for the model to learn from, or `None`
    /// to review the playbook alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<u64>,
    /// The model to ask, or `None` for the playbook's model, or else the only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// The parts of a playbook a suggestion may change, as they stood.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookText {
    /// The one-line description.
    pub description: String,
    /// The instructions.
    pub instructions: String,
    /// The skills it includes, in order.
    pub skills: Vec<String>,
    /// Its model and review Plays' instructions, in order (protocol 2.10). A client from
    /// before then sends none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plays: Vec<PlayText>,
}

/// One Play's instructions, by its name (protocol 2.10).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayText {
    /// The Play's name.
    pub name: String,
    /// What the model works toward, or for a review Play what it looks at.
    pub instructions: String,
}

/// What a suggestion would change. A part left `None` stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybookChange {
    /// A new description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New instructions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// A new list of skills, each a saved skill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<String>>,
    /// New instructions for some of its Plays, each named as it was (protocol 2.10). A Play
    /// not named here stays as it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plays: Vec<PlayText>,
}

/// A suggestion waiting for a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionInfo {
    /// Its id, which never names another suggestion.
    pub id: u64,
    /// The playbook it would change.
    pub playbook: String,
    /// The run the model reviewed with the playbook, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<u64>,
    /// Why the model suggests it, in the model's words.
    pub reason: String,
    /// The playbook's parts as they stood when the model reviewed it.
    pub was: PlaybookText,
    /// What it would change. Empty when the model suggests no change.
    pub change: PlaybookChange,
    /// When it was made, in seconds since the Unix epoch.
    pub created_at: u64,
}

/// Parameters of `suggestion.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSuggestionsParams {
    /// Only this playbook's suggestions, or every playbook's when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
}

/// The result of `suggestion.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionsResult {
    /// Newest first.
    pub suggestions: Vec<SuggestionInfo>,
}

/// Parameters of `suggestion.keep` and `suggestion.discard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionParams {
    /// The suggestion's id.
    pub id: u64,
}

pub(super) const SUGGEST: MethodSpec = MethodSpec {
    name: PLAYBOOK_SUGGEST,
    direction: Direction::Request,
    summary: "Asks a model to review a playbook, and a finished run that used it, and stores \
              the changes it suggests to the description, instructions, skills or Plays' \
              instructions for a person to keep or discard.",
    params: "SuggestParams",
    result: "SuggestionInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::RUN_NOT_FOUND,
        ErrorCode::NO_PROVIDER,
        ErrorCode::MODEL_NOT_FOUND,
        ErrorCode::MODEL_REQUIRED,
        ErrorCode::PROVIDER_FAILED,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const LIST: MethodSpec = MethodSpec {
    name: SUGGESTION_LIST,
    direction: Direction::Request,
    summary: "Lists the playbook suggestions waiting for a person, newest first, for one \
              playbook or every one.",
    params: "ListSuggestionsParams",
    result: "SuggestionsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PLAYBOOK_NOT_FOUND],
};

pub(super) const KEEP: MethodSpec = MethodSpec {
    name: SUGGESTION_KEEP,
    direction: Direction::Request,
    summary: "Applies a suggestion to its playbook and removes it, unless the playbook changed \
              since it was made.",
    params: "SuggestionParams",
    result: "PlaybookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::SUGGESTION_NOT_FOUND,
        ErrorCode::SUGGESTION_STALE,
        ErrorCode::SKILL_NOT_FOUND,
    ],
};

pub(super) const DISCARD: MethodSpec = MethodSpec {
    name: SUGGESTION_DISCARD,
    direction: Direction::Request,
    summary: "Discards a suggestion, leaving its playbook as it is.",
    params: "SuggestionParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::SUGGESTION_NOT_FOUND],
};
