//! What every request handler shares: the store, the keychain, the HTTP client, and the
//! request's own identity, output and cancellation.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use synevyr_protocol::message::{self, encode};
use synevyr_protocol::{ErrorCode, Notification, RequestId, RpcError};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::account::Account;
use crate::catalog;
use crate::connect::Connect;
use crate::content::Downloads;
use crate::engine::Engine;
use crate::model_log::ModelLog;
use crate::providers::Endpoint;
use crate::secrets::{SecretStore, provider_account};
use crate::session::Chats;
use crate::state::{ProviderRow, StateError, Store};
use crate::tools::{Gate, Registry};

/// State shared by every connection.
pub struct Shared {
    /// The state store.
    pub store: Store,
    /// Where provider keys live.
    pub secrets: Arc<dyn SecretStore>,
    /// The HTTP client for provider calls.
    pub http: reqwest::Client,
    /// Where every model call is recorded.
    pub model_log: ModelLog,
    /// When the daemon started.
    pub started: Instant,
    /// The runs in progress.
    pub engine: Engine,
    /// The tools models call.
    pub tools: Registry,
    /// The tool calls waiting for a person's decision.
    pub gate: Gate,
    /// The chats answering now, with the standing approvals a person gave each answer.
    pub chats: Chats,
    /// The person's Carpathian account, and the access levels that gate playbooks.
    pub account: Account,
    /// Where the download of the playbooks and skills Carpathian sends stands.
    pub downloads: Downloads,
    /// Carpathian remote connect, off until the person turns it on.
    pub connect: Connect,
    /// Fires when the daemon starts stopping.
    pub stopping: CancellationToken,
    /// Work that outlives the request that started it, such as a run. The daemon waits for it
    /// before it exits.
    pub background: TaskTracker,
}

/// One request being handled.
pub struct Call {
    /// Shared state.
    pub shared: Arc<Shared>,
    /// The request's id.
    pub id: RequestId,
    /// The client that sent it, as it named itself when it connected.
    pub client: String,
    /// Lines to write to this request's connection.
    pub out: UnboundedSender<String>,
    /// Fires when the client cancels the request or disconnects, or the daemon stops.
    pub cancel: CancellationToken,
}

/// Writes a notification to `out`, dropping it when the connection is gone.
pub fn send_notification<T: Serialize>(out: &UnboundedSender<String>, method: &str, params: &T) {
    let line = message::to_value(method, params)
        .and_then(|params| encode(&Notification::new(method, params)));
    if let Ok(line) = line {
        // A closed connection has no reader, so a dropped notification harms no one.
        let _ = out.send(line);
    }
}

impl Shared {
    /// The endpoint for a stored provider, with its key read from the keychain.
    ///
    /// # Errors
    ///
    /// Fails when the provider's catalog entry no longer exists or the keychain can't be read.
    pub async fn endpoint(&self, provider: &ProviderRow) -> Result<Endpoint, RpcError> {
        let preset = catalog::find(&provider.catalog).ok_or_else(|| {
            internal(format!("{} was added from an unknown catalog entry", provider.name))
        })?;
        let secrets = Arc::clone(&self.secrets);
        let account = provider_account(&provider.name);
        let key = tokio::task::spawn_blocking(move || secrets.get(&account))
            .await
            .map_err(|e| internal(e.to_string()))?
            .map_err(|e| internal(e.to_string()))?;
        Ok(Endpoint { wire: preset.wire, base_url: provider.base_url.clone(), key })
    }
}

/// Locks `mutex`. Every critical section in the daemon is one complete map or value update,
/// so a lock poisoned by a panic still guards consistent data.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads a method's parameters.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` when `value` doesn't match the method.
pub fn params<T: DeserializeOwned>(method: &str, value: Value) -> Result<T, RpcError> {
    message::decode(method, value)
        .map_err(|e| RpcError::new(ErrorCode::INVALID_PARAMS, e.to_string()))
}

/// Writes a method's result.
///
/// # Errors
///
/// Fails with `INTERNAL` only when the result can't be represented as JSON.
pub fn result<T: Serialize>(method: &str, value: &T) -> Result<Value, RpcError> {
    message::to_value(method, value).map_err(|e| internal(e.to_string()))
}

/// A failure the caller can't fix.
pub fn internal(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::INTERNAL, message)
}

/// The request was cancelled before it finished.
#[must_use]
pub fn cancelled() -> RpcError {
    RpcError::new(ErrorCode::CANCELLED, "Cancelled before it finished.")
}

/// A provider call failed, named for the platform.
#[must_use]
pub fn failed(label: &str, error: &crate::providers::ProviderError) -> RpcError {
    RpcError::new(ErrorCode::PROVIDER_FAILED, format!("{label}: {error}"))
}

impl From<StateError> for RpcError {
    fn from(error: StateError) -> Self {
        internal(error.to_string())
    }
}
