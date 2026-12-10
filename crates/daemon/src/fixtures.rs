//! What the daemon's unit tests share: its shared state over a store in memory.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::account::Account;
use crate::carpathian::{Carpathian, Issuer};
use crate::context::Shared;
use crate::engine::Engine;
use crate::model_log::ModelLog;
use crate::session::Chats;
use crate::state::Store;
use crate::tools::{Gate, Registry};
use crate::{DaemonError, MemoryStore, SecretStore};

/// A port on this machine where nothing listens, so a unit test that reaches for Carpathian
/// is refused at once and never touches the network. Port 1 is reserved.
pub(crate) const NOWHERE: u16 = 1;

/// Shared state over a store in memory, writing its model log into `folder`.
///
/// # Errors
///
/// Fails when the store can't be opened or the HTTP client can't be built.
pub(crate) fn shared_in(folder: &Path) -> Result<Arc<Shared>, DaemonError> {
    let background = TaskTracker::new();
    let secrets: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let http = crate::providers::http_client().map_err(DaemonError::Http)?;
    let carpathian = Carpathian::new(http.clone(), Issuer::on_this_machine(NOWHERE));
    Ok(Arc::new(Shared {
        store: Store::in_memory()?,
        account: Account::new(carpathian, Arc::clone(&secrets)),
        secrets,
        http,
        model_log: ModelLog::new(folder.join("model-calls.jsonl"), background.clone()),
        started: Instant::now(),
        engine: Engine::default(),
        tools: Registry::default(),
        gate: Gate::default(),
        chats: Chats::default(),
        stopping: CancellationToken::new(),
        background,
    }))
}
