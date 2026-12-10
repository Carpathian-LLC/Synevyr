//! Why talking to an MCP server failed, in words that say what to try next.

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Duration;

use synevyr_protocol::RpcError;

use super::{Scrubber, handshake};
use crate::secrets::blank_value;

/// A failure while connecting to, or talking with, an MCP server. `server` is the label from
/// [`super::McpServer::label`].
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum McpError {
    /// The program path is relative, so where it points would depend on the daemon's folder.
    #[error(
        "{} isn't an absolute path. Give the full path to the server's program, such as \
         /usr/local/bin/my-server.",
        .program.display()
    )]
    NotAbsolute {
        /// The path as given.
        program: PathBuf,
    },
    /// Nothing exists at the program path.
    #[error(
        "Couldn't start {}: no program is at that path. Check the path, or install the \
         server first.",
        .program.display()
    )]
    ProgramNotFound {
        /// The path as given.
        program: PathBuf,
    },
    /// The program exists but couldn't be started.
    #[error("Couldn't start {}: {reason}. Check that it's a program you can run.", .program.display())]
    Spawn {
        /// The path as given.
        program: PathBuf,
        /// What the operating system reported.
        reason: String,
    },
    /// A local server stopped while Synevyr was waiting on it.
    #[error("{server} stopped ({status}) before it answered. {}", stderr_hint(.stderr))]
    Exited {
        /// The server's label.
        server: String,
        /// How it ended, such as `exit status: 3`.
        status: String,
        /// The last lines it wrote to its error output, oldest first.
        stderr: Vec<String>,
    },
    /// Connecting took longer than the handshake limit.
    #[error(
        "{server} didn't answer in time: connecting took more than {} seconds. Check that it's \
         an MCP server and that it starts without asking for input.",
        .after.as_secs()
    )]
    HandshakeTimedOut {
        /// The server's label.
        server: String,
        /// The limit that passed.
        after: Duration,
    },
    /// One request took longer than the call limit, so Synevyr cancelled it.
    #[error(
        "{server} didn't answer {method} within {} seconds, so Synevyr cancelled it. Try again, \
         or raise the call limit if the tool is slow.",
        .after.as_secs()
    )]
    TimedOut {
        /// The server's label.
        server: String,
        /// The request that went unanswered.
        method: String,
        /// The limit that passed.
        after: Duration,
    },
    /// The server and Synevyr share no protocol version.
    #[error(
        "{server} speaks MCP {}, and Synevyr speaks {}. Update the server or Synevyr so they \
         share a version.",
        listed(.offered),
        listed(&handshake::supported())
    )]
    UnsupportedVersion {
        /// The server's label.
        server: String,
        /// The versions the server offered.
        offered: Vec<String>,
    },
    /// A remote server answered with an HTTP error and no MCP error in the body.
    #[error("{server} answered HTTP {status}: {body}. {}", http_hint(*.status))]
    Http {
        /// The server's label.
        server: String,
        /// The HTTP status code.
        status: u16,
        /// The start of the body it sent.
        body: String,
    },
    /// A remote server couldn't be reached.
    #[error("Couldn't reach {server}: {reason}. Check the address and your connection.")]
    Unreachable {
        /// The server's label.
        server: String,
        /// What went wrong on the way.
        reason: String,
    },
    /// The key for a remote server can't be sent in a header.
    #[error(
        "The key for {server} has characters an HTTP header can't carry. Copy the key again, \
         without spaces or line breaks."
    )]
    InvalidKey {
        /// The server's label.
        server: String,
    },
    /// The URL of a remote server isn't one Synevyr can use. The error never repeats the URL,
    /// which may carry a token in its query.
    #[error(
        "The address for {server} isn't one Synevyr can use: {reason}. Give an http or https URL."
    )]
    InvalidUrl {
        /// The server's label.
        server: String,
        /// What's wrong with it.
        reason: String,
    },
    /// The server sent something that isn't valid MCP.
    #[error(
        "{server} sent something that isn't valid MCP: {reason}. Check for an update to the server."
    )]
    Malformed {
        /// The server's label.
        server: String,
        /// What was wrong with it.
        reason: String,
    },
    /// The server answered a request with an error.
    #[error("{server} refused {method}: {error}.")]
    Rpc {
        /// The server's label.
        server: String,
        /// The request it refused.
        method: String,
        /// The error it sent.
        error: RpcError,
    },
    /// The server needs input, such as a form for the user, that Synevyr can't give yet.
    #[error(
        "{server} asked for more input ({}) to finish {method}, and Synevyr can't provide that \
         yet. Use a tool that doesn't ask.",
        .asks.join(", ")
    )]
    InputRequired {
        /// The server's label.
        server: String,
        /// The request that stopped to ask.
        method: String,
        /// What it asked for, such as `elicitation/create`.
        asks: Vec<String>,
    },
    /// The server lists more tools than the limit allows.
    #[error(
        "{server} lists more than {limit} tools, so Synevyr stopped reading them. Turn off the \
         tools you don't need on the server."
    )]
    TooManyTools {
        /// The server's label.
        server: String,
        /// The limit it passed.
        limit: usize,
    },
    /// The caller cancelled the request.
    #[error("{method} on {server} was cancelled.")]
    Cancelled {
        /// The server's label.
        server: String,
        /// The request that was cancelled.
        method: String,
    },
    /// The connection was closed, so no more requests can go through it.
    #[error("The connection to {server} is closed. Connect again to keep using it.")]
    Closed {
        /// The server's label.
        server: String,
    },
    /// After closing, a process the server started still holds its output open.
    #[error(
        "{server} was stopped, but a process it started is still running. Find it in your \
         process list and end it."
    )]
    Lingering {
        /// The server's label.
        server: String,
    },
}

impl McpError {
    /// A [`McpError::Malformed`] from the server labeled `server`.
    pub(super) fn malformed(server: &str, reason: impl Into<String>) -> Self {
        Self::Malformed { server: server.to_owned(), reason: reason.into() }
    }

    /// This error with every text that holds the server's own words passed through
    /// [`Scrubber::excerpt`]: each of the server's secrets blanked out, then cut to a readable
    /// length. Some servers repeat the key, the address or a token they were given, and an
    /// error goes to the user, the logs and the model.
    #[must_use]
    pub(super) fn scrubbed(self, scrubber: &Scrubber) -> Self {
        let blank = |text: String| scrubber.excerpt(&text);
        match self {
            Self::Exited { server, status, stderr } => {
                Self::Exited { server, status, stderr: stderr.into_iter().map(blank).collect() }
            }
            Self::UnsupportedVersion { server, offered } => Self::UnsupportedVersion {
                server,
                offered: offered.into_iter().map(blank).collect(),
            },
            Self::Http { server, status, body } => Self::Http { server, status, body: blank(body) },
            Self::Unreachable { server, reason } => {
                Self::Unreachable { server, reason: blank(reason) }
            }
            Self::Malformed { server, reason } => Self::Malformed { server, reason: blank(reason) },
            Self::Rpc { server, method, error } => {
                Self::Rpc { server, method, error: shown_rpc(error, scrubber) }
            }
            Self::InputRequired { server, method, asks } => {
                Self::InputRequired { server, method, asks: asks.into_iter().map(blank).collect() }
            }
            other @ (Self::NotAbsolute { .. }
            | Self::ProgramNotFound { .. }
            | Self::Spawn { .. }
            | Self::HandshakeTimedOut { .. }
            | Self::TimedOut { .. }
            | Self::InvalidKey { .. }
            | Self::InvalidUrl { .. }
            | Self::TooManyTools { .. }
            | Self::Cancelled { .. }
            | Self::Closed { .. }
            | Self::Lingering { .. }) => other,
        }
    }
}

/// A server's JSON-RPC error, safe to show: its message, and every text in its data, passed
/// through [`Scrubber::excerpt`].
pub(super) fn shown_rpc(error: RpcError, scrubber: &Scrubber) -> RpcError {
    let RpcError { code, message, data } = error;
    let data = data.map(|data| blank_value(data, &|text| scrubber.excerpt(text)));
    RpcError { code, message: scrubber.excerpt(&message), data }
}

fn listed(items: &[String]) -> String {
    if items.is_empty() { "no version".to_owned() } else { items.join(", ") }
}

fn stderr_hint(lines: &[String]) -> String {
    if lines.is_empty() {
        return "It wrote nothing to its error output. Check its program, arguments and \
                variables in the integration's settings, then connect again."
            .to_owned();
    }
    format!(
        "Its last error output was: {}. Fix what it reports and connect again.",
        lines.join(" / ")
    )
}

fn http_hint(status: u16) -> &'static str {
    match status {
        300..=399 => {
            "The server sent Synevyr to another address, and Synevyr doesn't follow, so the key \
             never goes anywhere you didn't give. Check the address: some servers want a \
             trailing slash, such as /mcp/ for /mcp."
        }
        401 | 403 => "Check the key for this server.",
        404 | 405 => {
            "Check the URL. Servers on the old HTTP+SSE transport from 2024-11-05 aren't \
             supported."
        }
        _ => "Try again later, or check the server's status.",
    }
}
