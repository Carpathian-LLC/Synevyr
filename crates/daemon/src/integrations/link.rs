//! The transport under one connection: a local server's pipes or a remote server's endpoint.
//! Everything above it sends requests the same way whichever it is.

use serde_json::Value;
use synevyr_protocol::message::Outcome;

use super::{McpError, http, stdio};

/// How requests reach the server.
pub(super) enum Link {
    /// A local server over its stdin and stdout.
    Stdio(stdio::Link),
    /// A remote server over HTTP.
    Http(http::Link),
}

/// One request on its way out.
pub(super) struct Outgoing<'a> {
    /// The JSON-RPC method.
    pub(super) method: &'a str,
    /// Its params, already carrying what the era requires.
    pub(super) params: Value,
    /// The protocol version an HTTP request names in its header, or `None` before one is
    /// agreed.
    pub(super) version: Option<&'a str>,
    /// More headers for an HTTP request, such as `Mcp-Name`.
    pub(super) headers: Vec<(String, String)>,
    /// A request that stopping must not cancel: a probe the server may not know, or
    /// `initialize`, which MCP forbids cancelling.
    pub(super) probe: bool,
}

impl<'a> Outgoing<'a> {
    /// A plain request with no extra headers.
    pub(super) fn new(method: &'a str, params: Value, version: Option<&'a str>) -> Self {
        Self { method, params, version, headers: Vec::new(), probe: false }
    }
}

impl Link {
    /// Sends a request and waits for its answer. Dropping the future stops the request and,
    /// unless it's a probe, tells the server so.
    pub(super) async fn request(&self, out: Outgoing<'_>) -> Result<Outcome, McpError> {
        match self {
            Self::Stdio(link) => link.peer.request(out.method, out.params, out.probe).await,
            Self::Http(link) => link.request(out).await,
        }
    }

    /// Sends a notification, which has no answer.
    pub(super) async fn notify(
        &self,
        method: &str,
        params: Value,
        version: Option<&str>,
    ) -> Result<(), McpError> {
        match self {
            Self::Stdio(link) => {
                link.peer.notify(method, &params);
                Ok(())
            }
            Self::Http(link) => link.notify(method, params, version).await,
        }
    }

    /// Ends the connection: stops a local server, or ends a remote server's session.
    pub(super) async fn close(self, version: Option<&str>) -> Result<(), McpError> {
        match self {
            Self::Stdio(link) => link.close().await,
            Self::Http(link) => {
                link.close(version).await;
                Ok(())
            }
        }
    }

    /// Whether requests go over HTTP, where headers carry part of each request.
    pub(super) fn is_http(&self) -> bool {
        matches!(self, Self::Http(_))
    }
}

/// The result inside `outcome`, or the server's error as an [`McpError::Rpc`].
pub(super) fn into_result(outcome: Outcome, label: &str, method: &str) -> Result<Value, McpError> {
    match outcome {
        Outcome::Result(result) => Ok(result),
        Outcome::Error(error) => {
            Err(McpError::Rpc { server: label.to_owned(), method: method.to_owned(), error })
        }
    }
}
