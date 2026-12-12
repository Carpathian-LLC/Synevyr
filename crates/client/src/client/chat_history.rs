//! Saved chats: listing a workspace's, opening one and deleting one. `session.complete`
//! saves a chat each time it answers one that names its conversation.

use serde_json::Value;
use synevyr_protocol::methods::{self, ChatParams, ChatsResult, ListChatsParams, SavedChat};

use super::Client;
use crate::ClientError;

impl Client {
    /// The chats saved in workspace `workspace`, newest first.
    ///
    /// # Errors
    ///
    /// Fails when there's no such workspace, or the connection breaks.
    pub async fn chats(&mut self, workspace: u64) -> Result<ChatsResult, ClientError> {
        self.call(methods::CHAT_LIST, &ListChatsParams { workspace }).await
    }

    /// Saved chat `id` with every message in it.
    ///
    /// # Errors
    ///
    /// Fails when there's no such chat, or the connection breaks.
    pub async fn chat(&mut self, id: &str) -> Result<SavedChat, ClientError> {
        self.call(methods::CHAT_GET, &ChatParams { id: id.to_owned() }).await
    }

    /// Deletes saved chat `id`.
    ///
    /// # Errors
    ///
    /// Fails when there's no such chat, or the connection breaks.
    pub async fn delete_chat(&mut self, id: &str) -> Result<(), ClientError> {
        let params = ChatParams { id: id.to_owned() };
        self.call::<_, Value>(methods::CHAT_DELETE, &params).await.map(drop)
    }
}
