//! Chat history: `chat.list`, `chat.get` and `chat.delete`, and saving a chat each time
//! `session.complete` answers one that names its conversation. Chats live in the store, in the
//! app's data folder, and go with their workspace.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ChatMessage, ChatParams, ChatsResult, CompleteParams, CompleteResult, ListChatsParams,
    Role,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};
use crate::state::ChatRecord;

/// Lists one workspace's saved chats, newest first.
///
/// # Errors
///
/// Fails when no workspace has that id, or the store can't be read.
pub async fn list(call: &Call, params: ListChatsParams) -> Result<Value, RpcError> {
    crate::workspace_admin::known(&call.shared.store, params.workspace).await?;
    let chats = call.shared.store.chats(params.workspace).await?;
    result(methods::CHAT_LIST, &ChatsResult { chats })
}

/// Opens one saved chat with every message in it.
///
/// # Errors
///
/// Fails when no chat has that id, or the store can't be read.
pub async fn get(call: &Call, params: ChatParams) -> Result<Value, RpcError> {
    let chat = call.shared.store.chat(&params.id).await?.ok_or_else(not_found)?;
    result(methods::CHAT_GET, &chat)
}

/// Deletes one saved chat.
///
/// # Errors
///
/// Fails when no chat has that id, or the store can't be written.
pub async fn delete(call: &Call, params: ChatParams) -> Result<Value, RpcError> {
    if !call.shared.store.delete_chat(&params.id).await? {
        return Err(not_found());
    }
    result(methods::CHAT_DELETE, &Value::Null)
}

/// Saves the chat `request` asked in, when it names its conversation, with `answer` as its
/// newest message. A chat that answered still answers when the store can't keep it, so a
/// failure here is logged rather than returned.
pub async fn remember(
    call: &Call,
    request: &CompleteParams,
    workspace: u64,
    answer: &CompleteResult,
) {
    let Some(id) = request.conversation.as_deref() else { return };
    let reply = ChatMessage {
        role: Role::Assistant,
        content: answer.text.clone(),
        echo: answer.echo.clone(),
    };
    let said = request.messages.iter().filter(|message| message.role != Role::System);
    let messages: Vec<ChatMessage> = said.cloned().chain([reply]).collect();
    let model = format!("{}/{}", answer.provider, answer.model);
    let playbook = request.playbook.as_deref();
    let record = ChatRecord { id, workspace, model: &model, playbook, messages: &messages };
    if let Err(error) = call.shared.store.save_chat(record).await {
        tracing::warn!(%error, "couldn't save the chat");
    }
}

/// The error for a chat id no saved chat has.
fn not_found() -> RpcError {
    RpcError::new(ErrorCode::CHAT_NOT_FOUND, "That chat isn't saved anymore.")
}
