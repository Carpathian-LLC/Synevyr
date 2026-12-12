//! Saved chats: the history list in Chat, opening one and deleting one.

use synevyr_protocol::methods::{ChatSummary, SavedChat};

use super::Backend;
use crate::error::CommandError;

impl Backend {
    /// The chats saved in the workspace with id `workspace`, newest first.
    pub async fn chats(&self, workspace: u64) -> Result<Vec<ChatSummary>, CommandError> {
        Ok(self.client().await?.chats(workspace).await?.chats)
    }

    /// Saved chat `id` with every message in it.
    pub async fn chat(&self, id: &str) -> Result<SavedChat, CommandError> {
        Ok(self.client().await?.chat(id).await?)
    }

    /// Deletes saved chat `id`.
    pub async fn delete_chat(&self, id: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.delete_chat(id).await?)
    }
}
