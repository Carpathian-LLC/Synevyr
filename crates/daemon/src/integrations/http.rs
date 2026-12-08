//! Remote servers, over MCP's Streamable HTTP transport. Each request is one POST, answered
//! with JSON or with a stream of server-sent events that ends in the answer. Either may hold a
//! batch of messages. A stream the server closes before the answer, after naming an event id,
//! is resumed with a GET from that id, as MCP 2025-11-25 allows.
//!
//! The key goes only in a header marked sensitive, and a server's words pass through
//! [`Scrubber::excerpt`] before an error repeats them, so neither the key nor the parts of the
//! URL that can hold a token reach a log or an error. Servers from before 2026-07-28 keep a
//! session, named by the `Mcp-Session-Id` header, which every request repeats and which
//! closing ends. When the server ends it, answering `404`, the client starts a new one and
//! sends the request again.

mod reply;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde_json::{Value, json};
use synevyr_protocol::message::{JSONRPC, Outcome};
use synevyr_protocol::{Message, RequestId, RpcError};
use tokio::runtime::Handle;
use tokio::time::timeout;

use super::error::shown_rpc;
use super::handshake::{INITIALIZE, INITIALIZED, LATEST};
use super::link::Outgoing;
use super::peer::{CANCEL_REASON, CANCELLED};
use super::{CLOSE_GRACE, McpError, Naming, Scrubber};
use crate::context::lock;
use crate::error::http_cause;
use crate::providers::http_client;
use crate::secrets::Secret;

/// What a client accepts in reply to a POST.
const ACCEPTS: &str = "application/json, text/event-stream";
const JSON: &str = "application/json";
const EVENT_STREAM: &str = "text/event-stream";
/// The most characters of a reply's media type a reason repeats: RFC 6838 section 4.2 allows
/// 127 for each of the type and subtype names, with the slash between them. The reason keeps
/// only the start of what a server sent, so a longer type would push out the rest of it.
const TYPE_SHOWN: usize = 255;
/// Names the session an older server keeps.
const SESSION: &str = "mcp-session-id";
/// Names the protocol version on every request after the first.
const PROTOCOL_VERSION: &str = "mcp-protocol-version";
/// Names the JSON-RPC method, for servers from 2026-07-28.
const METHOD: &str = "mcp-method";
/// What comes before the key in the `Authorization` header.
const BEARER: &str = "Bearer ";

/// A remote server's endpoint. Cloning shares the session.
#[derive(Clone)]
pub(super) struct Link {
    inner: Arc<Inner>,
}

struct Inner {
    client: reqwest::Client,
    url: Url,
    authorization: Option<HeaderValue>,
    /// Blanks the key and the URL's parts out of whatever the server says.
    scrubber: Arc<Scrubber>,
    session: Mutex<Option<String>>,
    /// The params of the `initialize` that started the session, to start a new one with when
    /// the server ends it.
    initialize: Mutex<Option<Value>>,
    /// Held while a new session starts, so requests that find the same session ended start
    /// one between them.
    renewing: tokio::sync::Mutex<()>,
    label: String,
    max: usize,
    next_id: AtomicU64,
}

/// What one try at a request came to.
enum Exchange {
    /// The server answered.
    Answered(Outcome),
    /// The server answered `404` to a request that named `session`, which means it ended the
    /// session. `refusal` is what the request returns if no new one can start.
    Ended { session: String, refusal: Result<RpcError, McpError> },
}

/// Checks `url` and prepares requests to it, with replies of at most `max` bytes. Errors and log
/// lines name the server as `naming` does, and never repeat the URL, which may carry a token.
pub(super) fn open(
    url: &str,
    bearer: Option<&Secret>,
    naming: &Naming,
    max: usize,
) -> Result<Link, McpError> {
    let label = naming.label.as_str();
    let invalid =
        |reason: &str| McpError::InvalidUrl { server: label.to_owned(), reason: reason.into() };
    let parsed = Url::parse(url).map_err(|e| invalid(&e.to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(invalid("it isn't an http or https address"));
    }
    let authorization = bearer
        .map(|key| {
            let mut value = HeaderValue::from_str(&format!("{BEARER}{}", key.expose()))
                .map_err(|_| McpError::InvalidKey { server: label.to_owned() })?;
            value.set_sensitive(true);
            Ok(value)
        })
        .transpose()?;
    let client = http_client()
        .map_err(|e| McpError::Unreachable { server: label.to_owned(), reason: http_cause(e) })?;
    let inner = Inner {
        client,
        url: parsed,
        authorization,
        scrubber: Arc::clone(&naming.scrubber),
        session: Mutex::default(),
        initialize: Mutex::default(),
        renewing: tokio::sync::Mutex::default(),
        label: label.to_owned(),
        max,
        next_id: AtomicU64::new(1),
    };
    Ok(Link { inner: Arc::new(inner) })
}

impl Link {
    /// Sends a request and waits for its answer. For a server from before 2026-07-28, dropping
    /// the future posts a cancellation; for a newer one, closing the stream is the
    /// cancellation. A request the server refuses because it ended the session goes again in
    /// a new one.
    pub(super) async fn request(&self, out: Outgoing<'_>) -> Result<Outcome, McpError> {
        if out.method == INITIALIZE {
            *lock(&self.inner.initialize) = Some(out.params.clone());
        }
        let (session, refusal) = match self.exchange(&out).await? {
            Exchange::Answered(outcome) => return Ok(outcome),
            Exchange::Ended { session, refusal } => (session, refusal),
        };
        if !self.renew(&session, out.version).await? {
            return refusal.map(Outcome::Error);
        }
        match self.exchange(&out).await? {
            Exchange::Answered(outcome) => Ok(outcome),
            Exchange::Ended { refusal, .. } => refusal.map(Outcome::Error),
        }
    }

    /// Sends a notification, which the server accepts with `202 Accepted`.
    pub(super) async fn notify(
        &self,
        method: &str,
        params: Value,
        version: Option<&str>,
    ) -> Result<(), McpError> {
        let body = json!({ "jsonrpc": JSONRPC, "method": method, "params": params });
        let (response, _) = self.post(&body, method, version, &[]).await?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(match self.refusal(response).await {
            Ok(error) => McpError::Rpc { server: self.label(), method: method.to_owned(), error },
            Err(error) => error,
        })
    }

    /// Ends the session, if the server keeps one. A server may refuse, and one that's gone has
    /// nothing to end, so nothing here fails.
    pub(super) async fn close(self, version: Option<&str>) {
        let Some(session) = self.session() else { return };
        let request = self.inner.client.delete(self.inner.url.clone());
        let request = self.authorize(request, version, Some(&session));
        if let Ok(Err(e)) = timeout(CLOSE_GRACE, request.send()).await {
            tracing::debug!(server = %self.inner.label, "couldn't end the MCP session: {}", e.without_url());
        }
    }

    fn label(&self) -> String {
        self.inner.label.clone()
    }

    fn session(&self) -> Option<String> {
        lock(&self.inner.session).clone()
    }

    /// One try at `out`: posts it and reads the reply.
    async fn exchange(&self, out: &Outgoing<'_>) -> Result<Exchange, McpError> {
        let number = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let body = json!({
            "jsonrpc": JSONRPC, "id": number, "method": out.method, "params": out.params
        });
        let legacy = out.version.filter(|version| *version != LATEST && !out.probe);
        let mut cancel = legacy.map(|version| Cancel::new(self, number, version));
        let (response, session) = self.post(&body, out.method, out.version, &out.headers).await?;
        let exchange = if response.status().is_success() {
            self.reply(response, &RequestId::Number(number), out.version).await
        } else {
            self.refused(response, session).await
        };
        if let Some(cancel) = cancel.as_mut() {
            cancel.disarm();
        }
        exchange
    }

    /// Starts a new session in place of `ended`, as a server's `404` asks: `initialize` again
    /// without a session, then `notifications/initialized`. `false` when no `initialize` came
    /// before, so there's nothing to start one with.
    async fn renew(&self, ended: &str, version: Option<&str>) -> Result<bool, McpError> {
        let Some(params) = lock(&self.inner.initialize).clone() else {
            return Ok(false);
        };
        let _renewing = self.inner.renewing.lock().await;
        {
            let mut session = lock(&self.inner.session);
            if session.as_deref() != Some(ended) {
                // Another request started the new session while this one waited.
                return Ok(true);
            }
            *session = None;
        }
        tracing::debug!(server = %self.inner.label, "the MCP server ended the session; starting a new one");
        let mut out = Outgoing::new(INITIALIZE, params, None);
        out.probe = true;
        match self.exchange(&out).await? {
            Exchange::Answered(Outcome::Result(_)) => {}
            Exchange::Answered(Outcome::Error(error)) => {
                return Err(McpError::Rpc {
                    server: self.label(),
                    method: INITIALIZE.to_owned(),
                    error,
                });
            }
            Exchange::Ended { refusal, .. } => return refusal.map(|_| false),
        }
        self.notify(INITIALIZED, json!({}), version).await?;
        Ok(true)
    }

    /// Posts `body` and returns the reply with the session the request named, if any.
    async fn post(
        &self,
        body: &Value,
        method: &str,
        version: Option<&str>,
        headers: &[(String, String)],
    ) -> Result<(Response, Option<String>), McpError> {
        let mut request = self.inner.client.post(self.inner.url.clone());
        request = request.header(ACCEPT, ACCEPTS).header(CONTENT_TYPE, JSON).body(body.to_string());
        if version == Some(LATEST) {
            request = request.header(METHOD, method);
        }
        for (name, value) in headers {
            request = request.header(name.as_str(), value.as_str());
        }
        let session = self.session();
        let request = self.authorize(request, version, session.as_deref());
        let response = request
            .send()
            .await
            .map_err(|e| McpError::Unreachable { server: self.label(), reason: http_cause(e) })?;
        let given = response.headers().get(SESSION).and_then(|value| value.to_str().ok());
        if let Some(given) = given {
            lock(&self.inner.session).get_or_insert_with(|| given.to_owned());
        }
        Ok((response, session))
    }

    /// `request` with the key, `session` and the version, whichever apply.
    fn authorize(
        &self,
        mut request: RequestBuilder,
        version: Option<&str>,
        session: Option<&str>,
    ) -> RequestBuilder {
        if let Some(authorization) = &self.inner.authorization {
            request = request.header(AUTHORIZATION, authorization.clone());
        }
        if let Some(session) = session {
            request = request.header(SESSION, session);
        }
        if let Some(version) = version {
            request = request.header(PROTOCOL_VERSION, version);
        }
        request
    }

    /// What a refused request comes to. A `404` to a request that named a session means the
    /// server ended it; anything else is the server's error.
    async fn refused(
        &self,
        response: Response,
        session: Option<String>,
    ) -> Result<Exchange, McpError> {
        let ended = response.status() == StatusCode::NOT_FOUND;
        let refusal = self.refusal(response).await;
        match session {
            Some(session) if ended => Ok(Exchange::Ended { session, refusal }),
            Some(_) | None => refusal.map(|error| Exchange::Answered(Outcome::Error(error))),
        }
    }

    /// The error inside a failed response: the server's own JSON-RPC error when the body holds
    /// one, otherwise the HTTP status. A refused key is always the HTTP status, for its hint.
    /// Either way the server's words pass through [`Scrubber::excerpt`] first.
    async fn refusal(&self, response: Response) -> Result<RpcError, McpError> {
        let status = response.status().as_u16();
        let body = self.read(response).await.unwrap_or_default();
        let text = String::from_utf8_lossy(&body);
        let scrubber = &self.inner.scrubber;
        if !matches!(status, 401 | 403)
            && let Ok(Message::Response(answer)) = Message::parse(text.trim())
            && let Outcome::Error(error) = answer.outcome
        {
            return Ok(shown_rpc(error, scrubber));
        }
        Err(McpError::Http { server: self.label(), status, body: scrubber.excerpt(text.trim()) })
    }

    /// The whole body, refused once it passes the message limit.
    async fn read(&self, response: Response) -> Result<Vec<u8>, McpError> {
        let mut body = Vec::new();
        let mut chunks = response.bytes_stream();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|e| McpError::Unreachable {
                server: self.label(),
                reason: http_cause(e),
            })?;
            if body.len().saturating_add(chunk.len()) > self.inner.max {
                return Err(McpError::malformed(
                    &self.inner.label,
                    format!("a reply longer than {} bytes", self.inner.max),
                ));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

/// A request to an older server, in flight. Dropped before it's disarmed, it posts the
/// cancellation that tells the server to stop.
struct Cancel {
    link: Link,
    id: u64,
    version: String,
    armed: bool,
}

impl Cancel {
    fn new(link: &Link, id: u64, version: &str) -> Self {
        Self { link: link.clone(), id, version: version.to_owned(), armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for Cancel {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(runtime) = Handle::try_current() else { return };
        let (link, version) = (self.link.clone(), std::mem::take(&mut self.version));
        let params = json!({ "requestId": self.id, "reason": CANCEL_REASON });
        runtime.spawn(async move {
            if let Err(e) = link.notify(CANCELLED, params, Some(&version)).await {
                tracing::debug!("couldn't cancel an MCP request: {e}");
            }
        });
    }
}
