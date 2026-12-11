//! `memory.list`, `memory.keep`, `memory.write`, `memory.promote` and `memory.remove`: how a
//! person reads, keeps, writes, promotes and forgets memories. A workspace memory belongs to one
//! workspace and a platform memory to every answer.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, KeepMemoryParams, ListMemoriesParams, MAX_MEMORY_CHARS, MemoriesResult,
    PromoteMemoryParams, RemoveMemoryParams, WriteMemoryParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::workspace_admin::known;

/// The workspace memories of one workspace, the platform memories, both, or every memory,
/// suggested, kept or both, newest first.
///
/// # Errors
///
/// Fails with `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id given, or
/// when the store can't be read.
pub async fn list(call: &Call, params: ListMemoriesParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    if let Some(workspace) = params.workspace {
        known(store, workspace).await?;
    }
    let memories = store.memories(params).await?;
    result(methods::MEMORY_LIST, &MemoriesResult { memories })
}

/// Keeps a memory, as it's written or with the text given, so later answers where it applies
/// carry it. Keeping a kept memory with new text edits it.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/text` when the text given is blank or too long, or with
/// `MEMORY_NOT_FOUND` at `/id` when no memory has that id.
pub async fn keep(call: &Call, params: KeepMemoryParams) -> Result<Value, RpcError> {
    let text = params.text.as_deref().map(remembered).transpose()?;
    let Some(kept) = call.shared.store.keep_memory(params.id, text).await? else {
        return Err(not_found(params.id));
    };
    result(methods::MEMORY_KEEP, &kept)
}

/// Saves a kept memory a person wrote, for a workspace or for the whole platform.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/text` when the text is blank or too long, or with
/// `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id given.
pub async fn write(call: &Call, params: WriteMemoryParams) -> Result<Value, RpcError> {
    let text = remembered(&params.text)?;
    let Some(written) = call.shared.store.write_memory(params.workspace, &text).await? else {
        let missing = params.workspace.unwrap_or_default();
        return Err(crate::workspace_admin::not_found(missing));
    };
    result(methods::MEMORY_WRITE, &written)
}

/// Makes a workspace memory a platform memory, so every answer reads it once it's kept. A
/// platform memory stays as it is.
///
/// # Errors
///
/// Fails with `MEMORY_NOT_FOUND` at `/id` when no memory has that id.
pub async fn promote(call: &Call, params: PromoteMemoryParams) -> Result<Value, RpcError> {
    let Some(promoted) = call.shared.store.promote_memory(params.id).await? else {
        return Err(not_found(params.id));
    };
    result(methods::MEMORY_PROMOTE, &promoted)
}

/// Discards a suggested memory or forgets a kept one.
///
/// # Errors
///
/// Fails with `MEMORY_NOT_FOUND` at `/id` when no memory has that id.
pub async fn remove(call: &Call, params: RemoveMemoryParams) -> Result<Value, RpcError> {
    if !call.shared.store.remove_memory(params.id).await? {
        return Err(not_found(params.id));
    }
    result(methods::MEMORY_REMOVE, &Value::Null)
}

/// `MEMORY_NOT_FOUND` for memory `id`.
fn not_found(id: u64) -> RpcError {
    let why = format!("No memory has the id {id}. Pick one from the memory list.");
    RpcError::with_field(ErrorCode::MEMORY_NOT_FOUND, "/id", why)
}

/// `text` trimmed, as a person's memory is saved, or an error at `/text` when it's blank or
/// longer than [`MAX_MEMORY_CHARS`].
fn remembered(text: &str) -> Result<String, RpcError> {
    let text = text.trim();
    if text.is_empty() {
        let why = "The memory needs text: one fact to keep for later answers.";
        return Err(RpcError::invalid_field("/text", why));
    }
    if text.chars().count() > MAX_MEMORY_CHARS {
        let why = format!(
            "The memory is longer than {MAX_MEMORY_CHARS} characters. Keep one short fact."
        );
        return Err(RpcError::invalid_field("/text", why));
    }
    Ok(text.to_owned())
}
