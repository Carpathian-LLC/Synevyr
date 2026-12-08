//! The client for one MCP server: connect, list its tools, call them, close.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::handshake::{self, Era, HEADER_MISMATCH, ServerInfo};
use super::headers::{self, ParamHeader};
use super::link::{Link, Outgoing, into_result};
use super::stdio::{self, Launch};
use super::tools::{self, Tool, ToolResult};
use super::{Limits, McpError, McpServer, Naming, Scrubber, http};
use crate::context::lock;

const TOOLS_LIST: &str = "tools/list";
const TOOLS_CALL: &str = "tools/call";
/// The header that names the tool a `tools/call` is for.
const NAME_HEADER: &str = "Mcp-Name";

/// A connection to one MCP server, with a protocol version agreed.
///
/// Dropping it without [`McpClient::close`] still stops a local server: its stdin closes, and
/// its process group or job is killed after [`super::CLOSE_GRACE`].
pub struct McpClient {
    link: Link,
    label: String,
    /// Blanks the server's secrets out of every error it returns and every line it logs.
    scrubber: Arc<Scrubber>,
    era: Era,
    info: ServerInfo,
    limits: Limits,
    /// The headers each tool mirrors parameters into, from the last tool list.
    param_headers: Mutex<HashMap<String, Vec<ParamHeader>>>,
}

impl McpClient {
    /// Starts or reaches `server` and agrees on a protocol version with it.
    ///
    /// # Errors
    ///
    /// Fails when a local program can't start or exits, a remote server can't be reached or
    /// refuses, the two share no version, or connecting takes longer than `limits.handshake`.
    pub async fn connect(server: &McpServer, limits: Limits) -> Result<Self, McpError> {
        let naming = Naming::of(server);
        let link = match server {
            McpServer::Local { program, args, env, working_dir } => {
                let launch = Launch { program, args, env, working_dir: working_dir.as_deref() };
                Link::Stdio(stdio::spawn(&launch, &naming, limits.max_message)?)
            }
            McpServer::Remote { url, bearer } => {
                Link::Http(http::open(url, bearer.as_ref(), &naming, limits.max_message)?)
            }
        };
        Self::start(link, naming, limits).await
    }

    /// Agrees on a version over `link`, and closes `link` again if that fails. Errors and log
    /// lines name the server as `naming` does.
    pub(super) async fn start(
        link: Link,
        naming: Naming,
        limits: Limits,
    ) -> Result<Self, McpError> {
        let Naming { label, scrubber } = naming;
        let agreed = timeout(limits.handshake, handshake::run(&link, &label)).await;
        let after = limits.handshake;
        match agreed
            .unwrap_or_else(|_| Err(McpError::HandshakeTimedOut { server: label.clone(), after }))
        {
            Ok((era, info)) => {
                let param_headers = Mutex::default();
                Ok(Self { link, label, scrubber, era, info, limits, param_headers })
            }
            Err(error) => {
                let error = error.scrubbed(&scrubber);
                // The handshake's error says what went wrong; a failed close adds nothing.
                let _ = link.close(None).await;
                Err(error)
            }
        }
    }

    /// What the server said about itself when the connection was made.
    #[must_use]
    pub fn server(&self) -> &ServerInfo {
        &self.info
    }

    /// Every tool the server offers, following its pages to the end. A tool whose schema
    /// is broken is left out and logged, so one bad tool doesn't hide the rest. Cancelling
    /// `cancel`, or dropping the future, stops waiting and tells the server to stop.
    ///
    /// # Errors
    ///
    /// Fails when the listing is cancelled, the server lists more than `limits.max_tools`
    /// tools, refuses, stops answering, or sends a page that isn't a tool list.
    pub async fn list_tools(&self, cancel: &CancellationToken) -> Result<Vec<Tool>, McpError> {
        self.list(cancel).await.map_err(|e| e.scrubbed(&self.scrubber))
    }

    /// Calls the tool `name` with `arguments`. Cancelling `cancel`, or dropping the future,
    /// stops waiting and tells the server to stop.
    ///
    /// # Errors
    ///
    /// Fails when the call is cancelled or takes longer than `limits.call`, the server
    /// refuses it or stops, or the result isn't a tool result. A tool that ran and failed is
    /// not an error here: it returns a [`ToolResult`] with `is_error` set.
    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
        cancel: &CancellationToken,
    ) -> Result<ToolResult, McpError> {
        self.call(name, arguments, cancel).await.map_err(|e| e.scrubbed(&self.scrubber))
    }

    /// Ends the connection: closes a local server's stdin, waits [`super::CLOSE_GRACE`] for
    /// it to exit, then kills its process group or job; or ends a remote server's session.
    ///
    /// # Errors
    ///
    /// Fails with [`McpError::Lingering`] when a process a local server started is still
    /// running after the kill.
    pub async fn close(self) -> Result<(), McpError> {
        let Self { link, era, .. } = self;
        link.close(Some(era.version())).await
    }

    /// [`Self::list_tools`], with the server's words still as it sent them.
    async fn list(&self, cancel: &CancellationToken) -> Result<Vec<Tool>, McpError> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        // Every page but the last holds a tool, so a server past this many pages never ends.
        for _ in 0..=self.limits.max_tools {
            let params = cursor.map_or_else(|| json!({}), |cursor| json!({ "cursor": cursor }));
            let result = self.send(TOOLS_LIST, params, Vec::new(), cancel).await?;
            let (page, next) = tools::parse_page(&result)
                .map_err(|reason| McpError::malformed(&self.label, reason))?;
            for value in page {
                match tools::parse_tool(value) {
                    Ok(tool) => tools.push(tool),
                    Err(reason) => {
                        tools::log_left_out(&self.label, &self.scrubber.excerpt(&reason));
                    }
                }
            }
            if tools.len() > self.limits.max_tools {
                let limit = self.limits.max_tools;
                return Err(McpError::TooManyTools { server: self.label.clone(), limit });
            }
            match next {
                Some(next) => cursor = Some(next),
                None => return Ok(self.admit(tools)),
            }
        }
        Err(McpError::malformed(&self.label, "a tool list that never ends"))
    }

    /// [`Self::call_tool`], with the server's words still as it sent them.
    async fn call(
        &self,
        name: &str,
        arguments: Value,
        cancel: &CancellationToken,
    ) -> Result<ToolResult, McpError> {
        let headers = self.call_headers(name, &arguments);
        let params = json!({ "name": name, "arguments": arguments });
        let mut result = self.send(TOOLS_CALL, params.clone(), headers, cancel).await;
        // A server whose tool headers changed since the last list says so; list again and
        // retry once with the new ones.
        if matches!(&result, Err(McpError::Rpc { error, .. }) if error.code.0 == HEADER_MISMATCH)
            && self.uses_headers()
        {
            self.list(cancel).await?;
            let arguments = params.get("arguments").unwrap_or(&Value::Null);
            let headers = self.call_headers(name, arguments);
            result = self.send(TOOLS_CALL, params, headers, cancel).await;
        }
        tools::parse_result(result?).map_err(|reason| McpError::malformed(&self.label, reason))
    }

    async fn send(
        &self,
        method: &str,
        params: Value,
        headers: Vec<(String, String)>,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        let mut out = Outgoing::new(method, self.era.stamp(params), Some(self.era.version()));
        out.headers = headers;
        let answered = tokio::select! {
            biased;
            () = cancel.cancelled() => {
                return Err(McpError::Cancelled { server: self.label.clone(), method: method.to_owned() });
            }
            answered = timeout(self.limits.call, self.link.request(out)) => answered,
        };
        let after = self.limits.call;
        let outcome = answered.map_err(|_| McpError::TimedOut {
            server: self.label.clone(),
            method: method.to_owned(),
            after,
        })??;
        let result = into_result(outcome, &self.label, method)?;
        self.era.complete(result, &self.label, method)
    }

    /// Whether requests mirror parameters into headers: only over HTTP, from 2026-07-28.
    fn uses_headers(&self) -> bool {
        self.link.is_http() && self.era.is_modern()
    }

    /// Keeps the tools whose header marks are sound and remembers each one's headers. A
    /// server must not offer a tool with broken marks, so such a tool is left out and logged.
    fn admit(&self, tools: Vec<Tool>) -> Vec<Tool> {
        if !self.uses_headers() {
            return tools;
        }
        let mut known = lock(&self.param_headers);
        known.clear();
        tools
            .into_iter()
            .filter(|tool| match headers::param_headers(&tool.input_schema) {
                Ok(found) => {
                    known.insert(tool.name.clone(), found);
                    true
                }
                Err(reason) => {
                    let (tool, reason) =
                        (self.scrubber.excerpt(&tool.name), self.scrubber.excerpt(&reason));
                    tracing::warn!(server = %self.label, tool = %tool, "left out a tool: {reason}");
                    false
                }
            })
            .collect()
    }

    fn call_headers(&self, name: &str, arguments: &Value) -> Vec<(String, String)> {
        if !self.uses_headers() {
            return Vec::new();
        }
        let known = lock(&self.param_headers);
        let marked = known.get(name).map(Vec::as_slice).unwrap_or_default();
        let mut found = vec![(NAME_HEADER.to_owned(), headers::header_value(name))];
        found.extend(headers::param_values(marked, arguments));
        found
    }
}
