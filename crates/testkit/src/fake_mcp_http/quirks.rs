//! The modern fake's tools that each behave as one corner of the transport does: a batch, an
//! event past a small message limit, a stream closed for the client to poll, and an error that
//! repeats the key it was sent. The legacy fake's `polled` closes its stream the same way.

use std::io;
use std::sync::PoisonError;

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::{State, error, event, region_call, reply, result, text_result};
use crate::http::{self, Incoming};

/// The id of the `ping` a `batched` call sends the client.
const PING_ID: &str = "ping-1";
/// The event id a `polled` call's stream stops at, for the client to resume from.
const POLL_ID: &str = "poll-1";
/// The event id of the resumed stream's answer.
const RESUMED_ID: &str = "poll-2";
/// How long a `polled` call asks the client to wait before resuming, in milliseconds.
const POLL_RETRY_MS: u64 = 50;
/// How long the `long` tool's text is: past a message limit a test sets small, and far under
/// the default one.
const LONG_TEXT: usize = 100_000;
/// How much an `echo` error pads after the key it repeats, past the 300 characters an error
/// shows.
const PADDING: usize = 400;
/// The JSON-RPC code an `echo` error carries, from the range left to servers.
const SERVER_ERROR: i64 = -32_000;

/// Answers a modern `tools/call`, by the tool's name.
pub(super) async fn call(
    stream: &mut TcpStream,
    request: &Incoming,
    body: &Value,
    id: &Value,
    state: &State,
) -> io::Result<()> {
    match body.pointer("/params/name").and_then(Value::as_str).unwrap_or_default() {
        "batched" => batched(stream, id).await,
        "batched-json" => {
            let progress = json!({ "progressToken": 1, "progress": 1 });
            let note =
                json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": progress });
            reply(stream, 200, &json!([note, result(id, &text_result("batched json"))]), &[]).await
        }
        "long" => {
            http::start_stream(stream).await?;
            event(stream, &result(id, &text_result(&"x".repeat(LONG_TEXT)))).await?;
            stream.shutdown().await
        }
        "polled" => polled(stream, id, state).await,
        "echo" => {
            let sent = request.headers.get("authorization").map_or("no key", String::as_str);
            let message = format!("refused {sent}{}", "x".repeat(PADDING));
            reply(stream, 200, &error(id, SERVER_ERROR, &message, &Value::Null), &[]).await
        }
        _ => region_call(stream, request, body, id).await,
    }
}

/// Streams one event holding a batch: a `ping` the client must answer, then the answer.
async fn batched(stream: &mut TcpStream, id: &Value) -> io::Result<()> {
    http::start_stream(stream).await?;
    let ping = json!({ "jsonrpc": "2.0", "id": PING_ID, "method": "ping" });
    event(stream, &json!([ping, result(id, &text_result("batched"))])).await?;
    stream.shutdown().await
}

/// Starts a stream with only an event id and a wait, then closes it, as a server that wants
/// the client to poll for the answer does.
pub(super) async fn polled(stream: &mut TcpStream, id: &Value, state: &State) -> io::Result<()> {
    *state.polled.lock().unwrap_or_else(PoisonError::into_inner) = Some(id.clone());
    http::start_stream(stream).await?;
    let priming = format!("id: {POLL_ID}\nretry: {POLL_RETRY_MS}\ndata:\n\n");
    stream.write_all(priming.as_bytes()).await?;
    stream.shutdown().await
}

/// Answers a `GET` that resumes a `polled` call's stream from its event id.
pub(super) async fn resumed(
    stream: &mut TcpStream,
    request: &Incoming,
    state: &State,
) -> io::Result<()> {
    let resumes = request.headers.get("last-event-id").map(String::as_str) == Some(POLL_ID);
    let polled = state.polled.lock().unwrap_or_else(PoisonError::into_inner).take();
    let Some(id) = polled.filter(|_| resumes) else {
        return http::respond(stream, 405, "text/plain", "nothing to resume").await;
    };
    http::start_stream(stream).await?;
    let answer = result(&id, &text_result("polled"));
    stream.write_all(format!("id: {RESUMED_ID}\ndata: {answer}\n\n").as_bytes()).await?;
    stream.shutdown().await
}
