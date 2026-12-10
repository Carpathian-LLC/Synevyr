//! An MCP server over HTTP on loopback, for testing the remote transport without the network.

mod holds;
mod listing;
mod quirks;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::http::{self, Incoming};
use crate::wait::wait_for;

/// The version a modern fake speaks.
const MODERN_VERSION: &str = "2026-07-28";
/// The version a legacy fake speaks.
const LEGACY_VERSION: &str = "2025-06-18";
/// A version no client speaks, which an outdated fake offers.
const ANCIENT_VERSION: &str = "2024-10-07";
/// The first session a legacy fake hands out. Each `initialize` after it hands out the next,
/// `session-2` and on.
pub const SESSION_ID: &str = "session-1";
/// What a legacy fake answers, with `404 Not Found`, to a request naming a session it ended.
const SESSION_NOT_FOUND: i64 = -32_001;
/// The id of the request a legacy fake sends the client in the middle of a call.
const ASK_ID: &str = "ask-1";

const HEADER_MISMATCH: i64 = -32_020;
const METHOD_NOT_FOUND: i64 = -32_601;
const INVALID_PARAMS: i64 = -32_602;

/// Which server the fake is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpEra {
    /// Speaks 2026-07-28. It answers `server/discover` and offers `region`, whose `region`
    /// parameter must also arrive in the `Mcp-Param-Region` header, and `broken`, whose header
    /// mark is invalid, unless [`FakeMcpHttp::offer_tools`] offers others. A `region` call
    /// streams a progress notification, then the answer.
    ///
    /// It also answers calls to tools it doesn't list, each a corner of the transport:
    /// `batched` streams a batch holding a `ping` and the answer, `batched-json` replies with
    /// a batch holding a progress notification and the answer, `long` streams an answer over
    /// 100,000 bytes, `polled` closes its stream after an event id and answers the `GET` that
    /// resumes from it, and `echo` answers with an error that repeats the `Authorization`
    /// header, padded past what an error shows.
    Modern,
    /// Speaks 2025-06-18. It refuses `server/discover`, hands out a session on `initialize`
    /// and refuses requests without it, and offers `ask`, whose call stops to send the client
    /// a sampling request and reports the error code the client answered with. Once
    /// [`FakeMcpHttp::end_session`] ends the session, a request naming it gets `404`.
    ///
    /// A call to `polled`, which it doesn't list, ends the session as it starts its stream,
    /// as a server that restarts partway through a call does, so the `GET` that resumes the
    /// stream gets `404`.
    Legacy,
    /// Answers every request with this HTTP status, in a body that repeats the path and the
    /// `Authorization` header it was sent, as some servers do.
    Refusing(u16),
    /// Refuses `server/discover` and answers `initialize` with an error offering only a
    /// version no client speaks.
    Outdated,
    /// Behaves as [`HttpEra::Legacy`], except that it refuses an `initialize` asking for any
    /// version but 2025-06-18, with `400 Bad Request` and the error the MCP specification
    /// shows, listing 2025-06-18 and a version no client speaks.
    Strict,
}

/// One HTTP request the fake received.
#[derive(Debug, Clone)]
pub struct McpVisit {
    /// The HTTP method, such as `POST`.
    pub method: String,
    /// Every header, names lowercased.
    pub headers: HashMap<String, String>,
    /// The JSON body, or `null` when there was none.
    pub body: Value,
}

impl McpVisit {
    /// The JSON-RPC method the body names, or an empty string.
    #[must_use]
    pub fn rpc_method(&self) -> &str {
        self.body.get("method").and_then(Value::as_str).unwrap_or_default()
    }
}

struct State {
    era: HttpEra,
    visits: Mutex<Vec<McpVisit>>,
    answers: watch::Sender<Option<Value>>,
    holds_listings: AtomicBool,
    listing_held: Notify,
    listing_released: Notify,
    /// The session a legacy fake keeps now, if any.
    session: Mutex<Option<String>>,
    /// How many sessions a legacy fake has handed out.
    sessions: AtomicU32,
    /// The id of a `polled` call whose answer waits for the `GET` that resumes it.
    polled: Mutex<Option<Value>>,
    /// Whether a modern fake holds its tool calls open.
    calls: holds::CallHold,
    /// The tools a modern fake lists in place of `region` and `broken`, once a test offers them.
    offered: Mutex<Option<Value>>,
}

/// A running fake MCP server. It stops when dropped.
pub struct FakeMcpHttp {
    address: String,
    state: Arc<State>,
    task: JoinHandle<()>,
}

impl FakeMcpHttp {
    /// Starts a fake that behaves as `era`.
    ///
    /// # Errors
    ///
    /// Fails when no loopback port can be bound.
    pub async fn start(era: HttpEra) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let (answers, _) = watch::channel(None);
        let state = Arc::new(State {
            era,
            visits: Mutex::default(),
            answers,
            holds_listings: AtomicBool::new(false),
            listing_held: Notify::new(),
            listing_released: Notify::new(),
            session: Mutex::default(),
            sessions: AtomicU32::new(0),
            polled: Mutex::default(),
            calls: holds::CallHold::default(),
            offered: Mutex::default(),
        });
        let serving = Arc::clone(&state);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, Arc::clone(&serving)));
            }
        });
        Ok(Self { address, state, task })
    }

    /// The server's MCP endpoint.
    #[must_use]
    pub fn url(&self) -> String {
        format!("{}/mcp", self.address)
    }

    /// Every request received so far, oldest first.
    #[must_use]
    pub fn visits(&self) -> Vec<McpVisit> {
        self.state.visits.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// From now on, a modern fake holds every `tools/list` open without answering, as a
    /// server that stops responding does, until [`Self::release_tool_listings`].
    pub fn hold_tool_listings(&self) {
        self.state.holds_listings.store(true, Ordering::SeqCst);
    }

    /// Waits until a `tools/list` is being held open.
    ///
    /// # Panics
    ///
    /// When no listing arrives in time, as when the daemon never asked the fake for its
    /// tools, so the test fails instead of hanging.
    pub async fn listing_held(&self) {
        let missing = "the fake MCP server held no tool listing";
        let why = "the daemon never asked it for its tools";
        wait_for(&self.state.listing_held, missing, why).await;
    }

    /// Answers one `tools/list` held open, as a slow server that answers at last does, and
    /// holds none that comes after. A second listing held open at the same time stays held,
    /// so a test that holds one listing at a time is the one this releases.
    pub fn release_tool_listings(&self) {
        self.state.holds_listings.store(false, Ordering::SeqCst);
        self.state.listing_released.notify_one();
    }

    /// Ends a legacy fake's session, as a server that restarted does. From now on a request
    /// naming it gets `404 Not Found`, until an `initialize` starts a new one.
    pub fn end_session(&self) {
        self.state.end_session();
    }
}

impl State {
    /// Forgets a legacy fake's session, so a request naming it gets `404`.
    fn end_session(&self) {
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Drop for FakeMcpHttp {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(mut stream: TcpStream, state: Arc<State>) {
    let Ok(Some(request)) = http::read_request(&mut stream).await else {
        return;
    };
    let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
    let visit = McpVisit { method: request.method.clone(), headers: request.headers.clone(), body };
    state.visits.lock().unwrap_or_else(PoisonError::into_inner).push(visit.clone());
    // A failed write means the client left, which the test sees in what the client returned.
    let _ = match state.era {
        HttpEra::Modern => modern(&mut stream, &request, &visit.body, &state).await,
        HttpEra::Legacy | HttpEra::Strict => legacy(&mut stream, &visit, &state).await,
        HttpEra::Refusing(status) => {
            let sent = request.headers.get("authorization").map(String::as_str);
            let body = format!("refused {}: {}", request.path, sent.unwrap_or("no key"));
            http::respond(&mut stream, status, "text/plain", &body).await
        }
        HttpEra::Outdated => outdated(&mut stream, &visit.body).await,
    };
}

async fn modern(
    stream: &mut TcpStream,
    request: &Incoming,
    body: &Value,
    state: &State,
) -> io::Result<()> {
    if request.method == "GET" {
        return quirks::resumed(stream, request, state).await;
    }
    // A notification, or the client's answer to a request the fake sent.
    let (Some(id), Some(_)) = (body.get("id"), body.get("method")) else {
        return accepted(stream).await;
    };
    match body.get("method").and_then(Value::as_str).unwrap_or_default() {
        "server/discover" => {
            let info = json!({ "name": "fake-http", "version": "2.0.0" });
            let found = json!({
                "resultType": "complete",
                "supportedVersions": [MODERN_VERSION],
                "capabilities": { "tools": {} },
                "_meta": { "io.modelcontextprotocol/serverInfo": info },
            });
            reply(stream, 200, &result(id, &found), &[]).await
        }
        "tools/list" => {
            if state.holds_listings.load(Ordering::SeqCst) {
                state.listing_held.notify_one();
                state.listing_released.notified().await;
            }
            reply(stream, 200, &result(id, &listing::listing(state)), &[]).await
        }
        "tools/call" if state.calls.holds() => holds::hold(stream, state).await,
        "tools/call" => quirks::call(stream, request, body, id, state).await,
        _ => {
            reply(stream, 200, &error(id, METHOD_NOT_FOUND, "no such method", &Value::Null), &[])
                .await
        }
    }
}

/// Answers `region` with the weather there, once its header matches its argument.
async fn region_call(
    stream: &mut TcpStream,
    request: &Incoming,
    body: &Value,
    id: &Value,
) -> io::Result<()> {
    let region = body.pointer("/params/arguments/region").and_then(Value::as_str);
    if request.headers.get("mcp-param-region").map(String::as_str) != region {
        let refused = error(id, HEADER_MISMATCH, "Mcp-Param-Region doesn't match", &Value::Null);
        return reply(stream, 400, &refused, &[]).await;
    }
    http::start_stream(stream).await?;
    let progress = json!({ "progressToken": 1, "progress": 1 });
    event(
        stream,
        &json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": progress }),
    )
    .await?;
    let text = format!("sunny in {}", region.unwrap_or_default());
    event(stream, &result(id, &text_result(&text))).await?;
    stream.shutdown().await
}

async fn legacy(stream: &mut TcpStream, visit: &McpVisit, state: &State) -> io::Result<()> {
    if visit.method == "DELETE" {
        return http::respond(stream, 200, "text/plain", "").await;
    }
    let body = &visit.body;
    match visit.rpc_method() {
        "server/discover" => return http::respond(stream, 400, "text/plain", "unknown").await,
        "initialize" => return initialize(stream, body, state).await,
        _ => {}
    }
    let kept = state.session.lock().unwrap_or_else(PoisonError::into_inner).clone();
    match visit.headers.get("mcp-session-id") {
        None => return http::respond(stream, 400, "text/plain", "no session").await,
        Some(named) if Some(named) != kept.as_ref() => {
            let ended = error(&Value::Null, SESSION_NOT_FOUND, "Session not found", &Value::Null);
            return reply(stream, 404, &ended, &[]).await;
        }
        Some(_) => {}
    }
    let (Some(id), true) = (body.get("id"), body.get("method").is_some()) else {
        // A notification, or the client's answer to the request sent during `ask`.
        if body.get("method").is_none() {
            state.answers.send_replace(Some(body.clone()));
        }
        return accepted(stream).await;
    };
    match visit.rpc_method() {
        "tools/list" => {
            let tools =
                json!({ "tools": [{ "name": "ask", "inputSchema": { "type": "object" } }] });
            reply(stream, 200, &result(id, &tools), &[]).await
        }
        "tools/call" if body.pointer("/params/name") == Some(&json!("polled")) => {
            state.end_session();
            quirks::polled(stream, id, state).await
        }
        "tools/call" => ask(stream, id, state).await,
        _ => {
            reply(stream, 200, &error(id, METHOD_NOT_FOUND, "no such method", &Value::Null), &[])
                .await
        }
    }
}

async fn ask(stream: &mut TcpStream, id: &Value, state: &State) -> io::Result<()> {
    let mut answers = state.answers.subscribe();
    http::start_stream(stream).await?;
    let question = json!({ "messages": [], "maxTokens": 10 });
    let request = json!({
        "jsonrpc": "2.0", "id": ASK_ID, "method": "sampling/createMessage", "params": question
    });
    event(stream, &request).await?;
    let answer = answers.wait_for(Option::is_some).await.map(|answer| answer.clone());
    let code = answer.ok().flatten().and_then(|answer| answer.pointer("/error/code").cloned());
    let text = format!("the client answered {}", code.unwrap_or(Value::Null));
    event(stream, &result(id, &text_result(&text))).await?;
    stream.shutdown().await
}

/// Starts a session at [`LEGACY_VERSION`]. A strict fake first refuses a request for another
/// version.
async fn initialize(stream: &mut TcpStream, body: &Value, state: &State) -> io::Result<()> {
    let requested = body.pointer("/params/protocolVersion");
    if state.era == HttpEra::Strict && requested != Some(&json!(LEGACY_VERSION)) {
        return refuse_version(stream, body, &[LEGACY_VERSION, ANCIENT_VERSION], 400).await;
    }
    let info = json!({ "name": "fake-legacy", "version": "1.0.0" });
    let agreed =
        json!({ "protocolVersion": LEGACY_VERSION, "capabilities": {}, "serverInfo": info });
    let id = body.get("id").unwrap_or(&Value::Null);
    let started = state.sessions.fetch_add(1, Ordering::SeqCst).saturating_add(1);
    let session = format!("session-{started}");
    *state.session.lock().unwrap_or_else(PoisonError::into_inner) = Some(session.clone());
    reply(stream, 200, &result(id, &agreed), &[("mcp-session-id", &session)]).await
}

async fn outdated(stream: &mut TcpStream, body: &Value) -> io::Result<()> {
    match body.get("method").and_then(Value::as_str).unwrap_or_default() {
        "initialize" => refuse_version(stream, body, &[ANCIENT_VERSION], 200).await,
        _ => http::respond(stream, 400, "text/plain", "unknown").await,
    }
}

/// Refuses the `initialize` in `body` with HTTP `status` and the error the MCP specification
/// shows for a version the server doesn't speak, listing `supported`.
async fn refuse_version(
    stream: &mut TcpStream,
    body: &Value,
    supported: &[&str],
    status: u16,
) -> io::Result<()> {
    let id = body.get("id").unwrap_or(&Value::Null);
    let requested = body.pointer("/params/protocolVersion");
    let data = json!({ "supported": supported, "requested": requested });
    let refused = error(id, INVALID_PARAMS, "Unsupported protocol version", &data);
    reply(stream, status, &refused, &[]).await
}

fn result(id: &Value, result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// A tool result holding `text`.
fn text_result(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn error(id: &Value, code: i64, message: &str, data: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message, "data": data } })
}

async fn reply(
    stream: &mut TcpStream,
    status: u16,
    message: &Value,
    extra: &[(&str, &str)],
) -> io::Result<()> {
    let mut headers = vec![("content-type".to_owned(), "application/json".to_owned())];
    headers.extend(extra.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
    http::respond_with(stream, status, &headers, message.to_string().as_bytes()).await
}

async fn accepted(stream: &mut TcpStream) -> io::Result<()> {
    http::respond_with(stream, 202, &[], &[]).await
}

async fn event(stream: &mut TcpStream, message: &Value) -> io::Result<()> {
    stream.write_all(format!("data: {message}\n\n").as_bytes()).await?;
    stream.flush().await
}
