//! An AI provider on loopback that speaks any supported wire format.

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use synevyr_protocol::methods::Wire;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::http::{self, Incoming};

/// What a provider answers to a key it doesn't accept.
const REJECTED_STATUS: u16 = 401;
const REJECTED_BODY: &str = "invalid api key";

/// How the fake answers a completion request.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Stream these pieces, then end the reply.
    Text(Vec<String>),
    /// Answer completions with this HTTP status and body; model listings still succeed.
    Status(u16, String),
    /// Answer every request, model listings included, with `401`, as for a rejected key.
    RejectKey,
    /// Stream these pieces, then hold the connection open until the client hangs up.
    Hold(Vec<String>),
    /// Stream these pieces, then close without the wire's end marker, as a dropped stream does.
    CutOff(Vec<String>),
}

/// One request the fake received.
#[derive(Debug, Clone)]
pub struct Recorded {
    /// The HTTP method.
    pub method: String,
    /// The path and query.
    pub path: String,
    /// Every header, names lowercased.
    pub headers: HashMap<String, String>,
    /// The model a completion asked for.
    pub model: Option<String>,
    /// The request body as JSON, or `Null` when it had none or wasn't JSON.
    pub body: Value,
}

struct Script {
    wire: Wire,
    models: Vec<String>,
    reply: Reply,
    recorded: Mutex<Vec<Recorded>>,
    hung_up: Notify,
    holds_listings: AtomicBool,
    listing_held: Notify,
}

/// A running fake provider. It stops when dropped.
pub struct FakeProvider {
    address: String,
    wire: Wire,
    script: Arc<Script>,
    task: JoinHandle<()>,
}

impl FakeProvider {
    /// Starts a fake speaking `wire` that lists `models` and answers completions with `reply`.
    ///
    /// # Errors
    ///
    /// Fails when no loopback port can be bound.
    pub async fn start(wire: Wire, models: &[&str], reply: Reply) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let script = Arc::new(Script {
            wire,
            models: models.iter().map(|m| (*m).to_owned()).collect(),
            reply,
            recorded: Mutex::default(),
            hung_up: Notify::new(),
            holds_listings: AtomicBool::new(false),
            listing_held: Notify::new(),
        });
        let serving = Arc::clone(&script);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, Arc::clone(&serving)));
            }
        });
        Ok(Self { address, wire, script, task })
    }

    /// An address where nothing listens, for testing an unreachable provider.
    ///
    /// # Errors
    ///
    /// Fails when no loopback port can be bound to find a free one.
    pub async fn closed_address() -> io::Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}/v1", listener.local_addr()?);
        drop(listener);
        Ok(address)
    }

    /// The address to give `provider.add`, shaped the way each platform's base URL is.
    #[must_use]
    pub fn base_url(&self) -> String {
        match self.wire {
            Wire::OpenAi | Wire::AzureOpenAi => format!("{}/v1", self.address),
            Wire::Anthropic | Wire::Gemini => self.address.clone(),
        }
    }

    /// Every request received so far, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<Recorded> {
        self.script.recorded.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Waits until a client hangs up on a held reply: the proof a cancellation reached the
    /// provider.
    pub async fn hung_up(&self) {
        self.script.hung_up.notified().await;
    }

    /// From now on, holds every model listing open without answering until the client hangs
    /// up, as a provider that stops responding does.
    pub fn hold_model_listings(&self) {
        self.script.holds_listings.store(true, Ordering::SeqCst);
    }

    /// Waits until a model listing is being held open.
    pub async fn listing_held(&self) {
        self.script.listing_held.notified().await;
    }
}

impl Drop for FakeProvider {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(mut stream: TcpStream, script: Arc<Script>) {
    let Ok(Some(request)) = http::read_request(&mut stream).await else {
        return;
    };
    let model = model_of(script.wire, &request);
    script.recorded.lock().unwrap_or_else(PoisonError::into_inner).push(Recorded {
        method: request.method.clone(),
        path: request.path.clone(),
        headers: request.headers.clone(),
        model,
        body: serde_json::from_slice(&request.body).unwrap_or(Value::Null),
    });
    // A failed write means the client left, which tests observe through `hung_up`.
    let _ = if matches!(script.reply, Reply::RejectKey) {
        http::respond(&mut stream, REJECTED_STATUS, "text/plain", REJECTED_BODY).await
    } else if request.method == "GET" && script.holds_listings.load(Ordering::SeqCst) {
        script.listing_held.notify_one();
        wait_for_hang_up(&mut stream, &script).await;
        Ok(())
    } else if request.method == "GET" {
        http::respond(&mut stream, 200, "application/json", &models_body(&script)).await
    } else {
        stream_reply(&mut stream, &script).await
    };
}

async fn stream_reply(stream: &mut TcpStream, script: &Script) -> io::Result<()> {
    let (pieces, ending) = match &script.reply {
        Reply::Status(status, body) => {
            return http::respond(stream, *status, "text/plain", body).await;
        }
        Reply::RejectKey => {
            return http::respond(stream, REJECTED_STATUS, "text/plain", REJECTED_BODY).await;
        }
        Reply::Text(pieces) => (pieces, Ending::Marker),
        Reply::Hold(pieces) => (pieces, Ending::Hold),
        Reply::CutOff(pieces) => (pieces, Ending::Drop),
    };
    http::start_stream(stream).await?;
    let mut events: Vec<String> = opening(script.wire).into_iter().collect();
    events.extend(pieces.iter().map(|piece| delta(script.wire, piece)));
    for event in events {
        stream.write_all(event.as_bytes()).await?;
        stream.flush().await?;
    }
    match ending {
        Ending::Hold => {
            wait_for_hang_up(stream, script).await;
            return Ok(());
        }
        Ending::Marker => stream.write_all(closing(script.wire).as_bytes()).await?,
        Ending::Drop => {}
    }
    stream.shutdown().await
}

/// How a streamed reply ends.
enum Ending {
    /// With the wire's end marker.
    Marker,
    /// Never: the fake waits for the client to hang up.
    Hold,
    /// With the connection closing and no marker.
    Drop,
}

async fn wait_for_hang_up(stream: &mut TcpStream, script: &Script) {
    let mut byte = [0_u8; 1];
    // The client sends nothing more, so a read ends only when it hangs up.
    let _ = stream.read(&mut byte).await;
    script.hung_up.notify_one();
}

fn models_body(script: &Script) -> String {
    let body = match script.wire {
        Wire::OpenAi | Wire::AzureOpenAi | Wire::Anthropic => {
            json!({ "data": script.models.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>() })
        }
        Wire::Gemini => json!({ "models": script.models.iter().map(|id| json!({
            "name": format!("models/{id}"),
            "supportedGenerationMethods": ["generateContent"],
        })).collect::<Vec<_>>() }),
    };
    body.to_string()
}

fn opening(wire: Wire) -> Option<String> {
    (wire == Wire::Anthropic)
        .then(|| "event: message_start\ndata: {\"type\":\"message_start\"}\n\n".to_owned())
}

fn delta(wire: Wire, text: &str) -> String {
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => {
            format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": text } }] }))
        }
        Wire::Anthropic => format!(
            "event: content_block_delta\ndata: {}\n\n",
            json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": text } })
        ),
        Wire::Gemini => format!(
            "data: {}\n\n",
            json!({ "candidates": [{ "content": { "role": "model", "parts": [{ "text": text }] } }] })
        ),
    }
}

fn closing(wire: Wire) -> String {
    match wire {
        Wire::OpenAi | Wire::AzureOpenAi => "data: [DONE]\n\n".to_owned(),
        Wire::Anthropic => "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n".to_owned(),
        Wire::Gemini => format!(
            "data: {}\n\n",
            json!({ "candidates": [{ "content": { "role": "model", "parts": [] }, "finishReason": "STOP" }] })
        ),
    }
}

fn model_of(wire: Wire, request: &Incoming) -> Option<String> {
    match wire {
        Wire::Gemini => request
            .path
            .split("/models/")
            .nth(1)
            .and_then(|rest| rest.split(':').next())
            .map(str::to_owned),
        Wire::OpenAi | Wire::AzureOpenAi | Wire::Anthropic => {
            serde_json::from_slice::<Value>(&request.body)
                .ok()
                .and_then(|body| body.get("model").and_then(Value::as_str).map(str::to_owned))
        }
    }
}
