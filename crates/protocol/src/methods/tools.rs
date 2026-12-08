//! The tools models call, the grade each one runs at, and the calls that wait for a person.
//!
//! A model calls a tool by name while it answers, and the daemon runs it. Each tool has a
//! grade from G0 to G3 that says how much a call can change. A call at G2 or G3 waits for a
//! person to approve it, unless the call is at G2 and the chat's or step's playbook
//! pre-authorizes that tool. A call at G3 always waits.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::RequestId;

/// How much a tool call can change, as `action-classification.md` section 1 defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    /// No effect outside the answer, such as reading the clock.
    G0,
    /// Reversible and local to this machine.
    G1,
    /// Seen outside this machine or costly, such as fetching a web page.
    G2,
    /// Irreversible, or done for someone in another system.
    G3,
}

impl Grade {
    /// Every grade, lowest first.
    pub const ALL: [Self; 4] = [Self::G0, Self::G1, Self::G2, Self::G3];

    /// Whether a call at this grade waits for a person's approval when nothing
    /// pre-authorizes it: G2 and G3.
    #[must_use]
    pub fn needs_approval(self) -> bool {
        self >= Self::G2
    }

    /// The grade as the wire and the command line write it, such as `G2`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::G0 => "G0",
            Self::G1 => "G1",
            Self::G2 => "G2",
            Self::G3 => "G3",
        }
    }
}

impl fmt::Display for Grade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A tool models can call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInfo {
    /// Its name, such as `web.fetch`. A model calls it by this name with `_` for `.`, such as
    /// `web_fetch`.
    pub name: String,
    /// What it does, in the words the model reads.
    pub description: String,
    /// The grade its calls run at now.
    pub grade: Grade,
    /// The lowest grade it can be set to. A tool Synevyr ships starts at its floor; an
    /// integration's tool starts at G3.
    pub floor: Grade,
    /// The JSON Schema its arguments follow.
    pub input_schema: Value,
    /// The integration whose server offers it, or `None` for a tool Synevyr ships.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration: Option<String>,
}

/// Result of `tool.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolsResult {
    /// Every tool, by name.
    pub tools: Vec<ToolInfo>,
}

/// Parameters of `tool.grade`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeToolParams {
    /// The tool to change.
    pub tool: String,
    /// The grade its calls run at from now on, at or above its floor. The grade the tool
    /// starts at puts it back where it started: its floor for a tool Synevyr ships, and G3 for
    /// an integration's tool, whose floor is G1.
    pub grade: Grade,
}

/// Where one tool call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallStatus {
    /// Not started: an earlier call in the same round runs or waits first.
    Pending,
    /// Waiting for a person to approve or decline it.
    Waiting,
    /// Running now.
    Running,
    /// Finished, and its result went back to the model.
    Done,
    /// Ran and failed, or named a tool or arguments that don't exist. The error went back to
    /// the model.
    Failed,
    /// A person declined it. The model was told and went on.
    Declined,
    /// Never finished, because the chat or run stopped first.
    Stopped,
}

/// One tool call a model made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallInfo {
    /// Its id, unique on this machine, which `tool.decide` names.
    pub id: String,
    /// The tool it calls.
    pub tool: String,
    /// The grade it runs at: the tool's grade when the model called it.
    pub grade: Grade,
    /// The arguments the model gave, an object when it followed the tool's schema.
    pub arguments: Value,
    /// Where it stands.
    pub status: CallStatus,
    /// What went back to the model: the tool's output, or why it failed or didn't run. `None`
    /// until it finishes.
    pub result: Option<String>,
}

/// Parameters of `session.tool`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallParams {
    /// The `session.complete` request this belongs to.
    pub request: RequestId,
    /// The call as it stands now.
    pub call: ToolCallInfo,
}

/// Parameters of `tool.decide`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecideCallParams {
    /// The waiting call's id.
    pub call: String,
    /// `true` runs it; `false` declines it, and the model is told a person declined.
    pub approve: bool,
}
