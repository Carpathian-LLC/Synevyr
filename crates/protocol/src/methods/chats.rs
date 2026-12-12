//! Chat history (protocol 2.8): the daemon keeps each workspace's chats, so a person can come
//! back to one after Synevyr restarts. `session.complete` saves a chat each time it answers one
//! that names a conversation; these methods list, open and delete them.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{ChatMessage, Direction, MethodSpec};
use crate::ErrorCode;

/// Lists one workspace's saved chats, newest first.
pub const CHAT_LIST: &str = "chat.list";
/// Opens one saved chat with every message in it.
pub const CHAT_GET: &str = "chat.get";
/// Deletes one saved chat.
pub const CHAT_DELETE: &str = "chat.delete";

/// Params for `chat.list`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListChatsParams {
    /// The workspace whose chats to list.
    pub workspace: u64,
}

/// Params for `chat.get` and `chat.delete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatParams {
    /// The chat, by the conversation id its client sent with `session.complete`.
    pub id: String,
}

/// A saved chat without its messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSummary {
    /// The conversation id its client sent.
    pub id: String,
    /// Its first message, cut to a line.
    pub title: String,
    /// The model that last answered, as `provider/model`.
    pub model: String,
    /// The playbook it last used, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
    /// When it last changed, in seconds since 1970.
    pub updated_at: u64,
}

/// Result of `chat.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatsResult {
    /// The workspace's chats, newest first.
    pub chats: Vec<ChatSummary>,
}

/// Result of `chat.get`: a saved chat and every message in it, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedChat {
    /// What the history lists for it.
    #[serde(flatten)]
    pub summary: ChatSummary,
    /// Every message, the person's and the model's in turn, each with its `echo` to send back.
    pub messages: Vec<ChatMessage>,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: CHAT_LIST,
    direction: Direction::Request,
    summary: "Lists one workspace's saved chats, newest first.",
    params: "ListChatsParams",
    result: "ChatsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKSPACE_NOT_FOUND],
};

pub(super) const GET: MethodSpec = MethodSpec {
    name: CHAT_GET,
    direction: Direction::Request,
    summary: "Opens one saved chat with every message in it.",
    params: "ChatParams",
    result: "SavedChat",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CHAT_NOT_FOUND],
};

pub(super) const DELETE: MethodSpec = MethodSpec {
    name: CHAT_DELETE,
    direction: Direction::Request,
    summary: "Deletes one saved chat.",
    params: "ChatParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CHAT_NOT_FOUND],
};
