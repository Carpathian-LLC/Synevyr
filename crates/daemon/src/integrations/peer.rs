//! One JSON-RPC conversation over a pair of byte streams: a local server's stdout and stdin, or
//! an in-memory pipe in tests. It matches each answer to its request, answers the server's own
//! requests, and tells the server when Synevyr stops waiting on one.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use futures_util::StreamExt;
use serde_json::{Value, json};
use synevyr_protocol::message::{JSONRPC, Outcome};
use synevyr_protocol::{ErrorCode, Message, Request, RequestId, Response, RpcError};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio_util::codec::{FramedRead, LinesCodec, LinesCodecError};
use tokio_util::sync::CancellationToken;

use super::{McpError, Naming, Scrubber, batch};
use crate::context::lock;

/// The notification that tells a server Synevyr stopped waiting on a request.
pub(super) const CANCELLED: &str = "notifications/cancelled";

/// The one server request Synevyr answers: a check that the client is still there.
const PING: &str = "ping";

/// What a cancellation tells the server.
pub(super) const CANCEL_REASON: &str = "Synevyr stopped waiting for the answer";

/// The client's side of one conversation.
pub(super) struct Peer {
    shared: Arc<Shared>,
    next_id: AtomicU64,
    ended: watch::Receiver<Option<McpError>>,
}

struct Shared {
    naming: Naming,
    outgoing: mpsc::UnboundedSender<String>,
    pending: Mutex<Pending>,
}

/// The requests still waiting for an answer. Once the server's output ends, `closed` is set
/// and no request waits again. A reader the transport stops never sets it; a request then
/// returns once the transport records why the conversation ended.
#[derive(Default)]
struct Pending {
    closed: bool,
    waiting: HashMap<RequestId, oneshot::Sender<Outcome>>,
}

/// What decides how a conversation ended, for the transport that owns it.
pub(super) struct Ending {
    /// The task reading the server's output. It finishes when the output ends, with an error
    /// when the output broke the protocol.
    pub(super) reader: JoinHandle<Option<McpError>>,
    /// Where the transport records why the conversation ended. Every request still waiting,
    /// and every one sent later, returns that error.
    pub(super) ended: watch::Sender<Option<McpError>>,
}

/// Starts a conversation that reads lines of at most `max` bytes from `reader` and writes to
/// `writer` until `stop` is cancelled. Stopping drops `writer`, which closes the server's input.
/// Errors and log lines name the server as `naming` does.
pub(super) fn start<R, W>(
    reader: R,
    writer: W,
    naming: Naming,
    max: usize,
    stop: CancellationToken,
) -> (Peer, Ending)
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (outgoing, queue) = mpsc::unbounded_channel();
    let shared = Arc::new(Shared { naming, outgoing, pending: Mutex::default() });
    tokio::spawn(write(writer, queue, stop));
    let reader = tokio::spawn(read(reader, Arc::clone(&shared), max));
    let (ended_tx, ended) = watch::channel(None);
    (Peer { shared, next_id: AtomicU64::new(1), ended }, Ending { reader, ended: ended_tx })
}

impl Peer {
    /// Sends `method` and waits for its answer. Dropping the future before the answer comes
    /// tells the server to stop working on it, unless `probe` is set: a probe goes to a server
    /// that may not know the method, so it gets no cancellation.
    pub(super) async fn request(
        &self,
        method: &str,
        params: Value,
        probe: bool,
    ) -> Result<Outcome, McpError> {
        let number = self.next_id.fetch_add(1, Ordering::Relaxed);
        let id = RequestId::Number(number);
        let (answer, answered) = oneshot::channel();
        let open = {
            let mut pending = lock(&self.shared.pending);
            if !pending.closed {
                pending.waiting.insert(id.clone(), answer);
            }
            !pending.closed
        };
        if !open {
            return Err(self.end().await);
        }
        let _waiting = Waiting { shared: Arc::clone(&self.shared), id, cancel: !probe };
        self.shared.send(&json!({
            "jsonrpc": JSONRPC, "id": number, "method": method, "params": params
        }));
        // The transport can stop the reader before the output ends, so the answer is never
        // sent or dropped; waiting on the end as well returns why.
        tokio::select! {
            biased;
            Ok(outcome) = answered => Ok(outcome),
            ended = self.end() => Err(ended),
        }
    }

    /// Sends a notification, which has no answer.
    pub(super) fn notify(&self, method: &str, params: &Value) {
        self.shared.send(&json!({ "jsonrpc": JSONRPC, "method": method, "params": params }));
    }

    /// Why the conversation ended, once the transport has said.
    async fn end(&self) -> McpError {
        let closed = || McpError::Closed { server: self.shared.naming.label.clone() };
        let mut ended = self.ended.clone();
        match ended.wait_for(Option::is_some).await {
            Ok(reason) => (*reason).clone().unwrap_or_else(closed),
            Err(_) => closed(),
        }
    }
}

/// One request in flight. Dropped while the request still waits, it sends the cancellation.
struct Waiting {
    shared: Arc<Shared>,
    id: RequestId,
    cancel: bool,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let still_waiting = lock(&self.shared.pending).waiting.remove(&self.id).is_some();
        if still_waiting && self.cancel {
            self.shared.send(&json!({
                "jsonrpc": JSONRPC,
                "method": CANCELLED,
                "params": { "requestId": self.id, "reason": CANCEL_REASON },
            }));
        }
    }
}

impl Shared {
    fn send(&self, message: &Value) {
        // Once the writer stops nothing reads the queue, and the server is gone or going, so a
        // message that can't be queued has no one to reach.
        let _ = self.outgoing.send(format!("{message}\n"));
    }

    /// Handles one line: a message, a batch of them, or output that isn't MCP. Each request
    /// in a batch gets its own answer. A log line repeats the server's words only with its
    /// secrets blanked out.
    fn dispatch(&self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        let Naming { label, scrubber } = &self.naming;
        for message in batch::messages(line) {
            match message {
                Ok(Message::Response(response)) => self.deliver(response),
                Ok(Message::Request(request)) => self.send(&answer(&request, scrubber)),
                Ok(Message::Notification(note)) => {
                    let method = scrubber.excerpt(&note.method);
                    tracing::debug!(server = %label, method = %method, "MCP notification");
                }
                Err(_) => {
                    let line = scrubber.excerpt(line);
                    tracing::debug!(server = %label, line = %line, "skipped non-MCP output");
                }
            }
        }
    }

    fn deliver(&self, response: Response) {
        let waiting = response.id.as_ref().and_then(|id| lock(&self.pending).waiting.remove(id));
        if let Some(answer) = waiting {
            // The receiver is gone only if the request was dropped as this answer came in.
            drop(answer.send(response.outcome));
        } else {
            tracing::debug!(server = %self.naming.label, "ignored an answer no request waits on");
        }
    }
}

/// Synevyr's reply to a request from the server. It answers `ping`, and refuses sampling,
/// roots, elicitation and everything else with method-not-found, since it offers none of them.
/// The log line names the method with `scrubber`'s secrets blanked out of it.
pub(super) fn answer(request: &Request, scrubber: &Scrubber) -> Value {
    let method = scrubber.excerpt(&request.method);
    tracing::debug!(method = %method, "an MCP server sent a request");
    if request.method == PING {
        return json!({ "jsonrpc": JSONRPC, "id": request.id, "result": {} });
    }
    let error = RpcError::new(
        ErrorCode::METHOD_NOT_FOUND,
        format!("Synevyr doesn't support {}", request.method),
    );
    json!({ "jsonrpc": JSONRPC, "id": request.id, "error": error })
}

async fn read<R>(reader: R, shared: Arc<Shared>, max: usize) -> Option<McpError>
where
    R: AsyncRead + Unpin,
{
    let mut lines = FramedRead::new(reader, LinesCodec::new_with_max_length(max));
    let broken = loop {
        match lines.next().await {
            Some(Ok(line)) => shared.dispatch(&line),
            None => break None,
            Some(Err(LinesCodecError::MaxLineLengthExceeded)) => {
                break Some(format!("a message longer than {max} bytes"));
            }
            Some(Err(LinesCodecError::Io(e))) => break Some(e.to_string()),
        }
    };
    let mut pending = lock(&shared.pending);
    pending.closed = true;
    pending.waiting.clear();
    drop(pending);
    broken.map(|reason| McpError::Malformed { server: shared.naming.label.clone(), reason })
}

async fn write<W>(
    mut writer: W,
    mut queue: mpsc::UnboundedReceiver<String>,
    stop: CancellationToken,
) where
    W: AsyncWrite + Unpin,
{
    loop {
        let line = tokio::select! {
            biased;
            () = stop.cancelled() => break,
            line = queue.recv() => line,
        };
        let Some(line) = line else { break };
        // A server that stops reading fills the pipe, so the write itself must yield to stop.
        let wrote = tokio::select! {
            biased;
            () = stop.cancelled() => break,
            wrote = write_line(&mut writer, &line) => wrote,
        };
        if let Err(e) = wrote {
            tracing::debug!("stopped writing to an MCP server: {e}");
            break;
        }
    }
}

async fn write_line<W>(writer: &mut W, line: &str) -> std::io::Result<()>
where
    W: AsyncWrite + Unpin,
{
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await
}
