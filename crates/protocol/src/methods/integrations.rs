//! Integrations: MCP servers a person connects so models can call their tools.
//!
//! A server runs on this machine, started from a command and spoken to over its standard input
//! and output, or runs elsewhere and is reached at a URL. Its tools join the tool list named
//! `<integration>.<tool>`, such as `files.read`, and start at G3, so every call waits for a
//! person until someone lowers the grade or puts the tool on Auto.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec, ToolInfo};
use crate::{ErrorCode, RequestId};

/// Lists every integration with its tools.
pub const INTEGRATION_LIST: &str = "integration.list";
/// Connects an MCP server, lists its tools, and saves it only when both work.
pub const INTEGRATION_ADD: &str = "integration.add";
/// Notification: how far an `integration.add` or `integration.refresh` has got.
pub const INTEGRATION_PROGRESS: &str = "integration.progress";
/// Connects to an integration afresh and takes the tools it offers now.
pub const INTEGRATION_REFRESH: &str = "integration.refresh";
/// Disconnects an integration and deletes its tools and secrets.
pub const INTEGRATION_REMOVE: &str = "integration.remove";

/// What a hidden value reads as when a server's settings are logged.
const REDACTED: &str = "<redacted>";

/// How the daemon talks to an integration's server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IntegrationKind {
    /// A program on this machine, spoken to over its standard input and output.
    Stdio,
    /// A server elsewhere, reached at a URL over MCP's Streamable HTTP.
    Http,
}

/// The server an integration connects to, as `integration.add` takes it. The daemon keeps
/// the URL, the key and every environment value in the OS keychain, never in its state file,
/// and its `Debug` form hides them, along with the arguments.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ServerSpec {
    /// A program on this machine.
    Stdio {
        /// The program's absolute path, such as `/usr/local/bin/files-server`.
        command: String,
        /// What the program is started with, in order.
        #[serde(default)]
        args: Vec<String>,
        /// Environment variables the program is started with, by name, such as a token it
        /// reads. Only the names are shown again.
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
    /// A server elsewhere.
    Http {
        /// The server's MCP address, such as `https://mcp.example.com/mcp`. Only its host is
        /// shown again.
        url: String,
        /// A key the server takes as a bearer token, or `None` for one that needs none.
        #[serde(default)]
        key: Option<String>,
    },
}

impl fmt::Debug for ServerSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stdio { command, args, env } => {
                let env: BTreeMap<&str, &str> =
                    env.keys().map(|name| (name.as_str(), REDACTED)).collect();
                f.debug_struct("Stdio")
                    .field("command", command)
                    .field("args", &vec![REDACTED; args.len()])
                    .field("env", &env)
                    .finish()
            }
            Self::Http { url: _, key } => f
                .debug_struct("Http")
                .field("url", &REDACTED)
                .field("key", &key.as_ref().map(|_| REDACTED))
                .finish(),
        }
    }
}

/// Parameters of `integration.add`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddIntegrationParams {
    /// Its name, up to 32 lowercase letters, digits and dashes starting with a letter, such as
    /// `files`. Its tools are named after it.
    pub name: String,
    /// The server it connects to.
    pub server: ServerSpec,
}

/// The JSON Pointer to the variable `name` in `integration.add`'s params, such as
/// `/server/env/TOKEN`, for an error about that variable alone. `name` is escaped as RFC 6901
/// says, `~` as `~0` and then `/` as `~1`, so a name holding either still points at itself.
#[must_use]
pub fn variable_field(name: &str) -> String {
    format!("/server/env/{}", name.replace('~', "~0").replace('/', "~1"))
}

/// Whether `name` can name an environment variable on every platform: ASCII letters, digits
/// and underscores, not starting with a digit. `integration.add` refuses any other name at
/// [`variable_field`], and a client checks it first, so a name given alone is refused for
/// what it is before the client looks it up.
#[must_use]
pub fn is_variable(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Why `name`, one [`is_variable`] refuses, can't name a variable, as the daemon and each
/// client say it.
#[must_use]
pub fn not_a_variable(name: &str) -> String {
    format!(
        "\"{name}\" can't name an environment variable. Use letters, digits and underscores, \
         starting with a letter or an underscore."
    )
}

/// How two variables' names are told apart. `integration.add` refuses two that name one
/// variable on the daemon's platform at [`variable_field`] of the later, and a client checks it
/// first, with the same rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableNames {
    /// Exactly, as macOS and Linux tell them apart.
    Exact,
    /// Ignoring case, as Windows does. Names are compared only once [`is_variable`] has taken
    /// them, and it takes only ASCII letters, digits and underscores, so ignoring ASCII case
    /// matches Windows for every name compared.
    IgnoringCase,
}

impl VariableNames {
    /// How this platform tells them apart.
    pub const OF_THIS_PLATFORM: Self = if cfg!(windows) { Self::IgnoringCase } else { Self::Exact };

    /// The first of `names` that names the same variable as one before it, as it was given.
    pub fn repeated<'a>(self, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
        let mut seen = HashSet::new();
        names.into_iter().find(|&name| !seen.insert(self.key(name)))
    }

    /// What `name` shares with every name that's the same variable.
    fn key(self, name: &str) -> Cow<'_, str> {
        match self {
            Self::Exact => Cow::Borrowed(name),
            Self::IgnoringCase => Cow::Owned(name.to_ascii_uppercase()),
        }
    }
}

/// Why `name`, one [`VariableNames::repeated`] finds, can't be given, as the daemon and each
/// client say it.
#[must_use]
pub fn given_twice(name: &str) -> String {
    format!("{name} is given more than once. Keep one.")
}

/// Parameters of `integration.refresh` and `integration.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationParams {
    /// The integration's name.
    pub name: String,
}

/// A connected integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationInfo {
    /// Its name, such as `files`.
    pub name: String,
    /// How the daemon talks to its server.
    pub kind: IntegrationKind,
    /// What it connects to, safe to show: the program's file name, such as `files-server`,
    /// or the server's host, such as `mcp.example.com`.
    pub display: String,
    /// The tools its server offered when it last connected, each named
    /// `<integration>.<tool>`.
    pub tools: Vec<ToolInfo>,
    /// Why its server last failed, or `None` when it last worked. A call that finds the
    /// server gone sets it, and the next connection that works clears it.
    pub last_error: Option<String>,
}

/// Result of `integration.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationsResult {
    /// Every integration, by name.
    pub integrations: Vec<IntegrationInfo>,
}

/// How far connecting to a server has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IntegrationStage {
    /// Starting the program or reaching the address, and agreeing on an MCP version.
    Connecting,
    /// Asking the server for its tools.
    Listing,
}

/// Parameters of `integration.progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationProgressParams {
    /// The `integration.add` or `integration.refresh` request this belongs to.
    pub request: RequestId,
    /// The integration being connected.
    pub integration: String,
    /// What the daemon is doing now.
    pub stage: IntegrationStage,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: INTEGRATION_LIST,
    direction: Direction::Request,
    summary: "Lists every integration with its tools. Secrets are never listed.",
    params: "none",
    result: "IntegrationsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const ADD: MethodSpec = MethodSpec {
    name: INTEGRATION_ADD,
    direction: Direction::Request,
    summary: "Connects an MCP server, lists its tools, and saves it only when both work.",
    params: "AddIntegrationParams",
    result: "IntegrationInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INTEGRATION_EXISTS,
        ErrorCode::INTEGRATION_FAILED,
        ErrorCode::TOOL_NAME_CONFLICT,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const PROGRESS: MethodSpec = MethodSpec {
    name: INTEGRATION_PROGRESS,
    direction: Direction::ToClient,
    summary: "How far an `integration.add` or `integration.refresh` has got.",
    params: "IntegrationProgressParams",
    result: "-",
    errors: &[],
};

pub(super) const REFRESH: MethodSpec = MethodSpec {
    name: INTEGRATION_REFRESH,
    direction: Direction::Request,
    summary: "Connects to an integration afresh and takes the tools it offers now. A failure \
              keeps the tools it had, and an integration removed before the refresh finishes \
              gets none of them back.",
    params: "IntegrationParams",
    result: "IntegrationInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INTEGRATION_NOT_FOUND,
        ErrorCode::INTEGRATION_FAILED,
        ErrorCode::TOOL_NAME_CONFLICT,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: INTEGRATION_REMOVE,
    direction: Direction::Request,
    summary: "Disconnects an integration no saved playbook offers a tool of, and deletes its \
              tools, their grades and its secrets.",
    params: "IntegrationParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INTEGRATION_NOT_FOUND,
        ErrorCode::INTEGRATION_IN_USE,
    ],
};
