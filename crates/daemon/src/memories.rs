//! `memory.list`, `memory.keep`, `memory.write` and `memory.remove`: how a person reads, keeps,
//! writes and forgets the memories each playbook carries into later answers.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, KeepMemoryParams, ListMemoriesParams, MAX_MEMORY_CHARS, MemoriesResult,
    RemoveMemoryParams, WriteMemoryParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};

/// The memories of one playbook or of all of them, suggested, kept or both, newest first.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has the name given, or when
/// the store can't be read.
pub async fn list(call: &Call, params: ListMemoriesParams) -> Result<Value, RpcError> {
    let store = &call.shared.store;
    if let Some(playbook) = &params.playbook
        && store.playbook(playbook).await?.is_none()
    {
        return Err(crate::playbooks::not_found("/playbook", playbook));
    }
    let memories = store.memories(params.playbook, params.state).await?;
    result(methods::MEMORY_LIST, &MemoriesResult { memories })
}

/// Keeps a memory, as it's written or with the text given, so the playbook's later answers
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

/// Saves a kept memory a person wrote for a playbook.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/text` when the text is blank or too long, with
/// `INVALID_PARAMS` at `/playbook` when the playbook named can't be a playbook's name, such as
/// a blank one, or with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has that name.
pub async fn write(call: &Call, params: WriteMemoryParams) -> Result<Value, RpcError> {
    let text = remembered(&params.text)?;
    let playbook = crate::workflows::named(&params.playbook, "The memory's playbook")
        .map_err(|why| RpcError::invalid_field("/playbook", why))?;
    let store = &call.shared.store;
    let Some(written) = store.write_memory(&playbook, &text).await? else {
        return Err(crate::playbooks::not_found("/playbook", &playbook));
    };
    result(methods::MEMORY_WRITE, &written)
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
        let why = "The memory needs text: one fact the playbook keeps for later answers.";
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
