//! Memories: facts carried into later answers. A workspace memory belongs to one workspace and a
//! platform memory to every answer. A model suggests them; only the ones a person keeps reach a
//! model.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, KeepMemoryParams, ListMemoriesParams, MemoriesResult, MemoryInfo, PromoteMemoryParams,
    RemoveMemoryParams, WriteMemoryParams,
};

use super::Client;
use crate::ClientError;

impl Client {
    /// The memories `params` picks: one workspace's workspace memories, the platform memories,
    /// both, or every memory, suggested, kept or both, newest first.
    ///
    /// # Errors
    ///
    /// Fails with `WORKSPACE_NOT_FOUND` when no workspace has the id given.
    pub async fn memories(
        &mut self,
        params: &ListMemoriesParams,
    ) -> Result<MemoriesResult, ClientError> {
        self.call(methods::MEMORY_LIST, params).await
    }

    /// Keeps a memory, as it's written or with `params.text` in its place. Keeping a kept
    /// memory with new text edits it.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` when the text is blank or too long, or `MEMORY_NOT_FOUND`
    /// when no memory has that id, with [`synevyr_protocol::RpcError::field`] pointing at the
    /// param to fix.
    pub async fn keep_memory(
        &mut self,
        params: &KeepMemoryParams,
    ) -> Result<MemoryInfo, ClientError> {
        self.call(methods::MEMORY_KEEP, params).await
    }

    /// Saves a kept memory for a workspace, or for the whole platform without one.
    ///
    /// # Errors
    ///
    /// Fails with `INVALID_PARAMS` when the text is blank or too long, or `WORKSPACE_NOT_FOUND`
    /// when no workspace has the id given.
    pub async fn write_memory(
        &mut self,
        params: &WriteMemoryParams,
    ) -> Result<MemoryInfo, ClientError> {
        self.call(methods::MEMORY_WRITE, params).await
    }

    /// Makes memory `id` a platform memory, so every answer reads it once it's kept.
    ///
    /// # Errors
    ///
    /// Fails with `MEMORY_NOT_FOUND` when no memory has that id.
    pub async fn promote_memory(&mut self, id: u64) -> Result<MemoryInfo, ClientError> {
        self.call(methods::MEMORY_PROMOTE, &PromoteMemoryParams { id }).await
    }

    /// Discards a suggested memory or forgets a kept one.
    ///
    /// # Errors
    ///
    /// Fails with `MEMORY_NOT_FOUND` when no memory has that id.
    pub async fn remove_memory(&mut self, id: u64) -> Result<(), ClientError> {
        let params = RemoveMemoryParams { id };
        self.call::<_, Value>(methods::MEMORY_REMOVE, &params).await.map(drop)
    }
}
