//! One client connection: read requests line by line, run each as its own task so a
//! cancellation can reach it, and write responses and notifications back in order.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use synevyr_protocol::message::{MAX_LINE, encode};
use synevyr_protocol::methods::{self, CancelParams};
use synevyr_protocol::{ErrorCode, Message, Notification, Request, RequestId, Response, RpcError};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio_util::codec::{FramedRead, FramedWrite, LinesCodec};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::context::{Call, Shared, lock, params};
use crate::handlers;

type InFlight = Arc<Mutex<HashMap<RequestId, CancellationToken>>>;

/// Serves one connection until the client disconnects or `shutdown` fires. Every request still
/// running when the connection ends is cancelled, so a vanished client stops its upstream work.
pub async fn serve<S>(stream: S, shared: Arc<Shared>, shutdown: CancellationToken)
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (read, write) = tokio::io::split(stream);
    let (out, lines_out) = mpsc::unbounded_channel();
    let writer = tokio::spawn(write_lines(write, lines_out, shutdown.clone()));
    let mut session = Session {
        shared,
        out,
        in_flight: InFlight::default(),
        tasks: TaskTracker::new(),
        client: None,
        shutdown,
    };
    let mut lines = FramedRead::new(read, LinesCodec::new_with_max_length(MAX_LINE));
    loop {
        let next = tokio::select! {
            () = session.shutdown.cancelled() => break,
            next = lines.next() => next,
        };
        match next {
            Some(Ok(line)) => session.receive(&line),
            Some(Err(error)) => {
                session.reply(&Response::err(
                    None,
                    RpcError::new(ErrorCode::INVALID_REQUEST, error.to_string()),
                ));
                break;
            }
            None => break,
        }
    }
    session.finish().await;
    // The writer ends once every sender is dropped; a write error there has no reader to tell.
    let _ = writer.await;
}

/// Writes each line in order. Once the daemon is stopping, a write the client isn't reading is
/// abandoned, so one stalled client can't hold up the daemon's exit.
async fn write_lines<W: AsyncWrite + Send + Unpin>(
    write: W,
    mut lines: UnboundedReceiver<String>,
    shutdown: CancellationToken,
) {
    let mut sink = FramedWrite::new(write, LinesCodec::new());
    while let Some(line) = lines.recv().await {
        // Biased toward the write, so a client that is reading still gets every line.
        let written = tokio::select! {
            biased;
            sent = sink.send(line.trim_end_matches('\n')) => sent.is_ok(),
            () = shutdown.cancelled() => false,
        };
        if !written {
            break;
        }
    }
}

struct Session {
    shared: Arc<Shared>,
    out: UnboundedSender<String>,
    in_flight: InFlight,
    tasks: TaskTracker,
    /// The client's name once it has negotiated a version.
    client: Option<String>,
    shutdown: CancellationToken,
}

impl Session {
    fn receive(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        match Message::parse(line) {
            Ok(Message::Request(request)) => self.request(request),
            Ok(Message::Notification(note)) => self.notification(&note),
            Ok(Message::Response(_)) => {}
            Err(error) => {
                let code = if serde_json::from_str::<Value>(line).is_ok() {
                    ErrorCode::INVALID_REQUEST
                } else {
                    ErrorCode::PARSE_ERROR
                };
                self.reply(&Response::err(None, RpcError::new(code, error.to_string())));
            }
        }
    }

    fn request(&mut self, request: Request) {
        let Request { id, method, params, .. } = request;
        if method == methods::PROTOCOL_VERSION {
            let outcome = handlers::negotiate(params).map(|(agreed, client)| {
                self.client = Some(client);
                agreed
            });
            self.reply(&response(id, outcome));
            return;
        }
        let Some(client) = self.client.clone() else {
            let error = RpcError::new(
                ErrorCode::NOT_NEGOTIATED,
                format!("Call {} before {method}.", methods::PROTOCOL_VERSION),
            );
            self.reply(&Response::err(Some(id), error));
            return;
        };
        let cancel = self.shutdown.child_token();
        {
            let mut in_flight = lock(&self.in_flight);
            if in_flight.contains_key(&id) {
                drop(in_flight);
                let error =
                    RpcError::new(ErrorCode::INVALID_REQUEST, "That id is already in flight.");
                self.reply(&Response::err(Some(id), error));
                return;
            }
            in_flight.insert(id.clone(), cancel.clone());
        }
        let shared = Arc::clone(&self.shared);
        let call = Call { shared, id, client, out: self.out.clone(), cancel };
        let in_flight = Arc::clone(&self.in_flight);
        self.tasks.spawn(async move {
            let outcome = handlers::dispatch(&call, &method, params).await;
            lock(&in_flight).remove(&call.id);
            send(&call.out, &response(call.id.clone(), outcome));
        });
    }

    fn notification(&self, note: &Notification) {
        if note.method != methods::CANCEL {
            return;
        }
        if let Ok(cancel) = params::<CancelParams>(methods::CANCEL, note.params.clone())
            && let Some(token) = lock(&self.in_flight).get(&cancel.id)
        {
            token.cancel();
        }
    }

    fn reply(&self, response: &Response) {
        send(&self.out, response);
    }

    async fn finish(self) {
        for token in lock(&self.in_flight).values() {
            token.cancel();
        }
        self.tasks.close();
        self.tasks.wait().await;
    }
}

fn response(id: RequestId, outcome: Result<Value, RpcError>) -> Response {
    match outcome {
        Ok(value) => Response::ok(id, value),
        Err(error) => Response::err(Some(id), error),
    }
}

fn send(out: &UnboundedSender<String>, response: &Response) {
    if let Ok(line) = encode(response) {
        // The connection closing drops the receiver; its client is gone, so nothing is lost.
        let _ = out.send(line);
    }
}
