//! What the daemon's unit tests share: its shared state over a store in memory.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::context::Shared;
use crate::engine::Engine;
use crate::model_log::ModelLog;
use crate::session::Chats;
use crate::state::Store;
use crate::tools::{Gate, Registry};
use crate::{DaemonError, MemoryStore};

/// Shared state over a store in memory, writing its model log into `folder`.
///
/// # Errors
///
/// Fails when the store can't be opened or the HTTP client can't be built.
pub(crate) fn shared_in(folder: &Path) -> Result<Arc<Shared>, DaemonError> {
    let background = TaskTracker::new();
    Ok(Arc::new(Shared {
        store: Store::in_memory()?,
        secrets: Arc::new(MemoryStore::default()),
        http: crate::providers::http_client().map_err(DaemonError::Http)?,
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
