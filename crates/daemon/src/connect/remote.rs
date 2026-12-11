//! Calls from a paired browser. The daemon checks the method against the remote list, runs
//! it as a client named for the browser, and seals its result and the events it sends back to
//! that browser alone.

use std::sync::Arc;

use jiff::Timestamp;
use serde_json::{Map, Value, json};
use synevyr_protocol::methods::{self, REMOTE_CLIENT, REMOTE_METHODS};
use synevyr_protocol::{ErrorCode, RequestId, RpcError};
use tokio::sync::mpsc;

use super::ConnectError;
use super::envelope::{Kind, Opened, Outer, seal_envelope};
use crate::context::{Call, Shared, lock};
use crate::handlers;
use crate::state::PeerRow;

/// Runs a checked call from `peer` in the background. Turning remote connect off cancels it.
pub(super) fn call(shared: &Arc<Shared>, peer: PeerRow, opened: Opened) {
    let Some(stop) = lock(&shared.connect.live).stop.clone() else {
        return;
    };
    let shared = Arc::clone(shared);
    let tracker = shared.background.clone();
    tracker.spawn(async move {
        let Ok(Some(me)) = shared.store.connect_row().await else {
            return;
        };
        let reply =
            Reply { shared: &shared, app_id: &me.app_id, peer: &peer, call: &opened.outer.id };
        let method = opened.body.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = opened.body.get("params").cloned().unwrap_or(Value::Null);
        let (out, mut notes) = mpsc::unbounded_channel();
        let call = Call {
            shared: Arc::clone(&shared),
            id: RequestId::Text(opened.outer.id.clone()),
            client: format!("{REMOTE_CLIENT}{}", peer.name),
            out,
            cancel: stop.child_token(),
        };
        let answering = async {
            allowed(method, &params)?;
            handlers::dispatch(&call, method, params).await
        };
        tokio::pin!(answering);
        let outcome = loop {
            tokio::select! {
                outcome = &mut answering => break outcome,
                Some(line) = notes.recv() => reply.event(&line),
            }
        };
        while let Ok(line) = notes.try_recv() {
            reply.event(&line);
        }
        reply.result(outcome);
    });
}

/// Refuses a method a browser may not call, and an approval meant to stand for later calls.
///
/// # Errors
///
/// `METHOD_NOT_FOUND` for a method off the remote list, `INVALID_PARAMS` for a standing
/// approval.
pub(super) fn allowed(method: &str, params: &Value) -> Result<(), RpcError> {
    if !REMOTE_METHODS.contains(&method) {
        let why = format!("A paired browser can't call {method}.");
        return Err(RpcError::new(ErrorCode::METHOD_NOT_FOUND, why));
    }
    let deciding = method == methods::RUN_APPROVE || method == methods::TOOL_DECIDE;
    if deciding && params.get("standing").and_then(Value::as_bool) == Some(true) {
        let why = "A paired browser decides one step at a time. Approvals that stand for later \
                   calls are made on this computer.";
        return Err(RpcError::new(ErrorCode::INVALID_PARAMS, why));
    }
    Ok(())
}

/// Where a call's result and events go: back to the browser that sent it.
struct Reply<'a> {
    shared: &'a Shared,
    app_id: &'a str,
    peer: &'a PeerRow,
    call: &'a str,
}

impl Reply<'_> {
    /// Seals a notification line the call sent as an `event` envelope.
    fn event(&self, line: &str) {
        let Ok(Value::Object(note)) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let mut body = Map::new();
        body.insert("call".to_owned(), json!(self.call));
        body.insert("method".to_owned(), note.get("method").cloned().unwrap_or(Value::Null));
        body.insert("params".to_owned(), note.get("params").cloned().unwrap_or(Value::Null));
        if let Err(error) = self.send(Kind::Event, body) {
            tracing::info!(%error, "An event for a paired browser couldn't be sealed");
        }
    }

    /// Seals the call's outcome as a `result` envelope. An answer too large for the relay
    /// goes back as an error saying so.
    fn result(&self, outcome: Result<Value, RpcError>) {
        let body = |outcome: Result<Value, RpcError>| {
            let mut body = Map::new();
            body.insert("call".to_owned(), json!(self.call));
            match outcome {
                Ok(result) => body.insert("result".to_owned(), result),
                Err(error) => body.insert("error".to_owned(), json!(error)),
            };
            body
        };
        let sent = match self.send(Kind::Result, body(outcome)) {
            Err(ConnectError::TooLarge) => {
                let why = "The answer is too large to send through Carpathian.";
                self.send(Kind::Result, body(Err(RpcError::new(ErrorCode::INTERNAL, why))))
            }
            sent => sent,
        };
        if let Err(error) = sent {
            tracing::info!(%error, "A result for a paired browser couldn't be sealed");
        }
    }

    /// Seals `body` to the browser and queues it for the relay.
    fn send(&self, kind: Kind, body: Map<String, Value>) -> Result<(), ConnectError> {
        let keys = self.shared.connect.keys().ok_or(ConnectError::Crypto)?;
        let outer = Outer::new(self.app_id, &self.peer.peer_id, kind, Timestamp::now())?;
        let frame = seal_envelope(&keys, &self.peer.box_key, &outer, body)?;
        self.shared.connect.to_relay(frame);
        Ok(())
    }
}
