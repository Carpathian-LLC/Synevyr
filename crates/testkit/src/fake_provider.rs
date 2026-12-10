//! An AI provider on loopback that speaks any supported wire format.

mod events;
mod reply;
#[cfg(test)]
mod tests;

pub use reply::{Reply, call};

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_protocol::methods::{AddProviderParams, Wire};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::http::{self, Incoming};
use crate::wait::wait_for;

/// The catalog preset [`FakeProvider::add_to`] adds a fake through. Ollama takes any base URL
/// and needs no key.
pub(crate) const PRESET: &str = "ollama";
/// What a provider answers to a key it doesn't accept.
const REJECTED_STATUS: u16 = 401;
const REJECTED_BODY: &str = "invalid api key";
/// What Ollama answers a request that offers tools to a model that takes none.
const NO_TOOLS_STATUS: u16 = 400;

/// The prompt tokens the fake reports for every finished reply, in its wire format's own
/// field. Distinct from [`OUTPUT_TOKENS`], so a test can tell the two apart.
pub const INPUT_TOKENS: u64 = 11;
/// The reply tokens the fake reports for every finished reply.
pub const OUTPUT_TOKENS: u64 = 5;

/// What Ollama answers when a request offers tools to a model that takes none.
const NO_TOOLS_BODY: &str = r#"{"error":{"message":"registry.ollama.ai/library/gemma:2b does not support tools","type":"api_error"}}"#;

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
    refuses_listings: Mutex<Option<(u16, String)>>,
    refuses_tools: AtomicBool,
    thought: Mutex<Option<String>>,
    without_tools: Mutex<Option<Reply>>,
    reply_held: Notify,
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
            refuses_listings: Mutex::default(),
            refuses_tools: AtomicBool::new(false),
            thought: Mutex::default(),
            without_tools: Mutex::default(),
            reply_held: Notify::new(),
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

    /// The body of every completion received so far, oldest first. Model listings are left
    /// out, since a completion is the only request sent with `POST`.
    #[must_use]
    pub fn completions(&self) -> Vec<Value> {
        let requests = self.requests().into_iter();
        requests.filter(|request| request.method == "POST").map(|request| request.body).collect()
    }

    /// Adds this fake as a provider to the daemon `client` talks to, through the `ollama`
    /// preset, with no name and no key.
    ///
    /// # Errors
    ///
    /// Fails when the daemon refuses the provider or can't be reached.
    pub async fn add_to(&self, client: &mut Client) -> Result<(), ClientError> {
        self.add_through(client, PRESET, None, None).await
    }

    /// Adds this fake as a provider to the daemon `client` talks to, through the catalog
    /// preset `catalog`, under `name` and with `key`. The preset's own name stands in when
    /// `name` is `None`.
    ///
    /// # Errors
    ///
    /// Fails when the daemon refuses the provider or can't be reached.
    pub async fn add_through(
        &self,
        client: &mut Client,
        catalog: &str,
        name: Option<&str>,
        key: Option<&str>,
    ) -> Result<(), ClientError> {
        let params = AddProviderParams {
            catalog: catalog.to_owned(),
            name: name.map(str::to_owned),
            base_url: Some(self.base_url()),
            api_key: key.map(str::to_owned),
        };
        client.add_provider(&params).await.map(drop)
    }

    /// Waits until a client hangs up on a held reply or model listing: the proof a
    /// cancellation reached the provider.
    ///
    /// # Panics
    ///
    /// When no client hangs up in time, as when the daemon never called the fake or kept its
    /// call open after a cancel, so the test fails instead of hanging.
    pub async fn hung_up(&self) {
        let missing = "no client hung up on the fake provider";
        let why = "the daemon never called it, or kept its call open after the cancel";
        wait_for(&self.script.hung_up, missing, why).await;
    }

    /// Waits until a [`Reply::Hold`] reply has streamed its pieces and is being held open.
    ///
    /// # Panics
    ///
    /// When no reply is held in time, so the test fails instead of hanging.
    pub async fn reply_held(&self) {
        let missing = "the fake provider held no reply";
        let why = "the daemon never sent it the request that holds";
        wait_for(&self.script.reply_held, missing, why).await;
    }

    /// From now on, holds every model listing open without answering until the client hangs
    /// up, as a provider that stops responding does.
    pub fn hold_model_listings(&self) {
        self.script.holds_listings.store(true, Ordering::SeqCst);
    }

    /// Waits until a model listing is being held open.
    ///
    /// # Panics
    ///
    /// When no listing arrives in time, as when the daemon never asked the fake for its
    /// models, so the test fails instead of hanging.
    pub async fn listing_held(&self) {
        let missing = "the fake provider held no model listing";
        let why = "the daemon never asked it for its models";
        wait_for(&self.script.listing_held, missing, why).await;
    }

    /// From now on, answers every model listing with `status` and `body`, as a provider that
    /// stops accepting the key it was given does.
    pub fn refuse_model_listings(&self, status: u16, body: &str) {
        let refusal = Some((status, body.to_owned()));
        *self.script.refuses_listings.lock().unwrap_or_else(PoisonError::into_inner) = refusal;
    }

    /// From now on, refuses every completion that offers tools with `400`, as Ollama refuses
    /// tools for a model without tool support, whatever the reply says.
    pub fn refuse_tools(&self) {
        self.script.refuses_tools.store(true, Ordering::SeqCst);
    }

    /// From now on, streams `thought` before every reply, the way its wire format streams a
    /// model's thinking: OpenAI's `reasoning_content`, as DeepSeek sends it, an Anthropic
    /// thinking block signed `sig_thought`, or a Gemini part marked `thought`.
    pub fn thinks(&self, thought: &str) {
        let thought = Some(thought.to_owned());
        *self.script.thought.lock().unwrap_or_else(PoisonError::into_inner) = thought;
    }

    /// From now on, answers every completion that offers no tools with `reply`, as a model
    /// asked once for a verdict or a review answers, while completions that offer tools keep
    /// the reply the fake started with.
    pub fn without_tools(&self, reply: Reply) {
        *self.script.without_tools.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply);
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
    let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
    script.recorded.lock().unwrap_or_else(PoisonError::into_inner).push(Recorded {
        method: request.method.clone(),
        path: request.path.clone(),
        headers: request.headers.clone(),
        model,
        body: body.clone(),
    });
    // A failed write means the client left, which tests observe through `hung_up`.
    let refusal = script.refuses_listings.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let _ = if matches!(script.reply, Reply::RejectKey) {
        http::respond(&mut stream, REJECTED_STATUS, "text/plain", REJECTED_BODY).await
    } else if request.method == "GET"
        && let Some((status, body)) = refusal
    {
        http::respond(&mut stream, status, "text/plain", &body).await
    } else if request.method == "GET" && script.holds_listings.load(Ordering::SeqCst) {
        script.listing_held.notify_one();
        wait_for_hang_up(&mut stream, &script).await;
        Ok(())
    } else if request.method == "GET" {
        http::respond(&mut stream, 200, "application/json", &models_body(&script)).await
    } else {
        stream_reply(&mut stream, &script, &body).await
    };
}

/// Streams the scripted reply to `request`, the completion request's body.
async fn stream_reply(stream: &mut TcpStream, script: &Script, request: &Value) -> io::Result<()> {
    let wire = script.wire;
    let thought = script.thought.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // Anthropic numbers a reply's blocks in the order they stream: a thinking block first, then
    // the text, then the calls.
    let first_block = usize::from(thought.is_some());
    let text = |pieces: &[String]| events::text(wire, pieces, first_block);
    let refuses_tools = script.refuses_tools.load(Ordering::SeqCst)
        || matches!(script.reply, Reply::RefusesTools(_));
    if refuses_tools && events::offers_tools(request) {
        return http::respond(stream, NO_TOOLS_STATUS, "application/json", NO_TOOLS_BODY).await;
    }
    let toolless = script.without_tools.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let reply = toolless.filter(|_| !events::offers_tools(request));
    let (body, ending, called) = match reply.as_ref().unwrap_or(&script.reply) {
        Reply::Status(status, body) => {
            return http::respond(stream, *status, "text/plain", body).await;
        }
        Reply::RejectKey => {
            return http::respond(stream, REJECTED_STATUS, "text/plain", REJECTED_BODY).await;
        }
        Reply::Hold(pieces) => (text(pieces), Ending::Hold, false),
        Reply::CutOff(pieces) => (text(pieces), Ending::Drop, false),
        Reply::Calls { answer, .. } if events::carries_results(wire, request) => {
            (text(answer), Ending::Marker, false)
        }
        Reply::Calls { said, calls, .. } => {
            // The text said first takes a block of its own when there is any.
            let first_call = first_block.saturating_add(usize::from(!said.is_empty()));
            let called = events::calls(wire, calls, first_call);
            (text(said).into_iter().chain(called).collect(), Ending::Marker, true)
        }
        Reply::CallsEveryTime(calls) => {
            (events::calls(wire, calls, first_block), Ending::Marker, true)
        }
        Reply::Text(pieces) | Reply::RefusesTools(pieces) => (text(pieces), Ending::Marker, false),
    };
    http::start_stream(stream).await?;
    let mut frames: Vec<String> = events::opening(wire).into_iter().collect();
    frames.extend(thought.map(|thought| events::thought(wire, &thought)).unwrap_or_default());
    frames.extend(body);
    for frame in frames {
        stream.write_all(frame.as_bytes()).await?;
        stream.flush().await?;
    }
    match ending {
        Ending::Hold => {
            script.reply_held.notify_one();
            wait_for_hang_up(stream, script).await;
            return Ok(());
        }
        Ending::Marker => {
            stream.write_all(events::closing(wire, called, request).as_bytes()).await?;
        }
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
    http::until_hang_up(stream).await;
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
