//! The tools models call, the grade each one runs at, and the calls that wait for a person.
//!
//! A model calls a tool by name while it answers, and the daemon runs it. Each tool has a
//! grade from G0 to G3 that says how much a call can change. A call at G2 or G3 waits for a
//! person to approve it, unless the call is at G2 and the chat's or step's playbook
//! pre-authorizes that tool, or a person gave the chat's answer or the run standing approval
//! for it. Nothing else lets a call at G3 skip the wait, except Auto: a person can set a tool
//! to Auto from the app or the command line, and then its calls never wait, at any grade.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Direction, MethodSpec, TOOL_AUTO, TOOL_DECIDE, TOOL_GRADE, TOOL_LIST};
use crate::{ErrorCode, RequestId};

/// The clients a person drives by hand, by the name each gives before the `/` in
/// `protocol.version`'s `client`: the desktop app and the command line. Only they may set a
/// tool to Auto or take it off.
pub const PERSON_CLIENTS: [&str; 2] = ["synevyr-app", "synevyr-cli"];

/// Whether `client`, the name a connection gave in `protocol.version`, is one of
/// [`PERSON_CLIENTS`] at any version. A client names itself, so this tells an agent's harness
/// from the app only while the harness gives its own name.
#[must_use]
pub fn is_person_client(client: &str) -> bool {
    let name = client.split_once('/').map_or(client, |(name, _)| name);
    PERSON_CLIENTS.contains(&name)
}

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
    /// pre-authorizes it and its tool isn't on Auto: G2 and G3.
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
    /// `true` when a person set it to Auto, so its calls run without asking at any grade
    /// (protocol 1.6). Its grade still says how much a call can change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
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

/// Parameters of `tool.auto` (protocol 1.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoToolParams {
    /// The tool to change.
    pub tool: String,
    /// `true` sets it to Auto, so its calls run without asking at any grade; `false` takes it
    /// off, so they wait again as its grade says.
    pub auto: bool,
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
    /// What let a call at G2 or G3 run without asking a person, or `None` when it asked or
    /// didn't need to (protocol 1.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<CallGrant>,
}

/// What let a call at G2 or G3 run without asking a person (protocol 1.6). Only `Auto` and
/// `Automatic` let a G3 call run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallGrant {
    /// A person set the tool to Auto.
    Auto,
    /// A person set the run's Play to run automatically, saved on the Play or chosen for the
    /// run (protocol 2.5).
    Automatic,
    /// The playbook the chat or step takes on pre-authorizes the tool.
    Playbook {
        /// The playbook's name when the call ran.
        playbook: String,
    },
    /// A person approved an earlier call of the same tool in the chat answer or run with
    /// `standing` set.
    Standing {
        /// The approved call's id.
        call: String,
    },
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
    /// `true` with `approve` also lets the later G2 calls of the same tool in the same chat
    /// answer or run go without asking, up to the same bound as a playbook's
    /// pre-authorization (protocol 1.6). Each call it lets run names the approved call in its
    /// `grant`. It lapses when the chat's answer or the run ends, or the daemon stops. A G3
    /// call can't be approved this way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standing: bool,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: TOOL_LIST,
    direction: Direction::Request,
    summary: "Lists every tool models can call, with the grade each runs at.",
    params: "none",
    result: "ToolsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const GRADE: MethodSpec = MethodSpec {
    name: TOOL_GRADE,
    direction: Direction::Request,
    summary: "Changes the grade a tool's calls run at, never below its floor.",
    params: "GradeToolParams",
    result: "ToolInfo",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::TOOL_NOT_FOUND, ErrorCode::GRADE_BELOW_FLOOR],
};

pub(super) const AUTO: MethodSpec = MethodSpec {
    name: TOOL_AUTO,
    direction: Direction::Request,
    summary: "Sets a tool to Auto, so its calls run without asking at any grade, or takes it \
              off. Only the app and the command line may send it.",
    params: "AutoToolParams",
    result: "ToolInfo",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::INVALID_PARAMS, ErrorCode::TOOL_NOT_FOUND],
};

pub(super) const DECIDE: MethodSpec = MethodSpec {
    name: TOOL_DECIDE,
    direction: Direction::Request,
    summary: "Approves or declines a tool call waiting for a person, then reports it. With \
              standing, the approval also lets the same tool's later G2 calls in that chat \
              answer or run go without asking.",
    params: "DecideCallParams",
    result: "ToolCallInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::CALL_NOT_WAITING,
        ErrorCode::CANCELLED,
    ],
};
