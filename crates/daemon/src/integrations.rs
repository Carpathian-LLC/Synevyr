//! Integrations: the MCP servers a user connects so their own tools can join Synevyr's.
//!
//! [`McpClient::connect`] starts a local server as a child process, or reaches a remote one
//! over HTTP, and agrees on a protocol version with it. The client then lists the server's
//! tools and calls them. Everything a server says about itself, its tool descriptions and
//! annotations included, is untrusted input: it's kept for display and never used to decide
//! what a tool is allowed to do. A [`Scrubber`] built from the server blanks its URL, key and
//! environment values out of every error and log line before anything is cut short.

mod batch;
mod error;
#[cfg(test)]
mod fixtures;
mod handshake;
mod headers;
mod http;
mod link;
mod mcp;
mod peer;
mod scrubber;
mod stdio;
#[cfg(test)]
mod tests;
mod tools;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub use error::McpError;
pub use handshake::ServerInfo;
pub use mcp::McpClient;
pub use scrubber::Scrubber;
pub use tools::{Content, Tool, ToolAnnotations, ToolResult, check_tool, log_left_out};

use crate::secrets::Secret;

/// How long connecting may take, start to finish. For a local server the clock starts when
/// its program starts, so this is also how long it may take to give its first answer: a
/// launcher such as `npx` or `uvx` may download the server on its first run before it says
/// anything. Silence within it is never taken for an older server.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long one request may wait for its answer before Synevyr cancels it.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(120);

/// The largest single message a server may send, the same bound the daemon's own socket uses.
pub const MAX_MESSAGE: usize = synevyr_protocol::message::MAX_LINE;

/// The most tools one server may list. A server past it is refused rather than cut short.
pub const MAX_TOOLS: usize = 1_000;

/// How long closing waits for a server to finish on its own: a local server to exit once its
/// input closes, or a remote one to answer the request that ends its session.
pub const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// Where an MCP server runs and how to reach it. Its `Debug` output shows no argument,
/// environment value, URL or key, since any of them may hold a secret.
#[derive(Clone, PartialEq, Eq)]
pub enum McpServer {
    /// A program on this machine, spoken to over its stdin and stdout.
    Local {
        /// The absolute path of the program to start.
        program: PathBuf,
        /// Its arguments.
        args: Vec<String>,
        /// Variables added to the environment it inherits.
        env: Vec<(String, String)>,
        /// The folder it starts in, or the daemon's own when `None`.
        working_dir: Option<PathBuf>,
    },
    /// A server reached over HTTP.
    Remote {
        /// Its MCP endpoint, such as `https://example.com/mcp`.
        url: String,
        /// The key sent as `Authorization: Bearer`, when the server needs one.
        bearer: Option<Secret>,
    },
}

impl McpServer {
    /// The short name errors and logs use for this server: the program's file name, or the
    /// URL's host. Never the arguments, the environment or the key, which may hold secrets.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Local { program, .. } => file_name(program),
            Self::Remote { url, .. } => reqwest::Url::parse(url)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_else(|| "the remote server".to_owned()),
        }
    }
}

impl fmt::Debug for McpServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local { program, args, env, working_dir } => {
                let names: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
                f.debug_struct("Local")
                    .field("program", program)
                    .field("args", &format_args!("[{} hidden]", args.len()))
                    .field("env", &names)
                    .field("working_dir", working_dir)
                    .finish()
            }
            Self::Remote { bearer, .. } => f
                .debug_struct("Remote")
                .field("host", &self.label())
                .field("bearer", bearer)
                .finish_non_exhaustive(),
        }
    }
}

/// How a connection's errors and log lines name its server: by its label, with the server's
/// secrets blanked out of anything they repeat of what it said.
#[derive(Clone)]
struct Naming {
    /// The server's label, from [`McpServer::label`].
    label: String,
    /// Blanks the server's secrets.
    scrubber: Arc<Scrubber>,
}

impl Naming {
    /// How the engine names `server`.
    fn of(server: &McpServer) -> Self {
        Self { label: server.label(), scrubber: Arc::new(Scrubber::new(server)) }
    }
}

/// The name a local server goes by wherever it's shown: its program's file name, such as
/// `files-server`, or the whole path when it has none.
#[must_use]
pub fn file_name(program: &Path) -> String {
    program
        .file_name()
        .map_or_else(|| program.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// The bounds one connection works within.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How long connecting may take.
    pub handshake: Duration,
    /// How long one request may wait for its answer.
    pub call: Duration,
    /// The largest single message the server may send, in bytes.
    pub max_message: usize,
    /// The most tools the server may list.
    pub max_tools: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshake: HANDSHAKE_TIMEOUT,
            call: CALL_TIMEOUT,
            max_message: MAX_MESSAGE,
            max_tools: MAX_TOOLS,
        }
    }
}
