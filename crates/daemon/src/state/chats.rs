//! Saved chats (migration 44): each workspace's chats, kept so a person can open one again
//! after Synevyr restarts. A chat goes with its workspace.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, Row, params};
use synevyr_protocol::methods::{ChatMessage, ChatSummary, SavedChat};

use super::columns::{key, now, unsigned};
use super::{StateError, Store};

/// The chats table (migration 44). `messages` holds the conversation as JSON, oldest first.
pub(super) const MIGRATION: &str = "
    CREATE TABLE chats (
        id         TEXT PRIMARY KEY,
        workspace  INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        title      TEXT NOT NULL,
        model      TEXT NOT NULL,
        playbook   TEXT,
        messages   TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX chats_by_workspace ON chats (workspace, updated_at);
";

/// The most characters of the first message a chat's title keeps.
const TITLE_CHARS: usize = 80;

/// One chat to save, as `session.complete` answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord<'a> {
    /// The conversation id its client sent.
    pub id: &'a str,
    /// The workspace it works in.
    pub workspace: u64,
    /// The model that answered, as `provider/model`.
    pub model: &'a str,
    /// The playbook it used, if any.
    pub playbook: Option<&'a str>,
    /// Every message, the answer included, oldest first.
    pub messages: &'a [ChatMessage],
}

/// A chat's first line, cut to [`TITLE_CHARS`] characters.
fn chat_title(messages: &[ChatMessage]) -> String {
    let first = messages.first().map_or("", |message| message.content.trim());
    let line = first.lines().next().unwrap_or_default();
    line.chars().take(TITLE_CHARS).collect()
}

/// A [`ChatSummary`] from a row of `id, title, model, playbook, updated_at`.
fn chat_summary(row: &Row<'_>) -> rusqlite::Result<ChatSummary> {
    Ok(ChatSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        model: row.get(2)?,
        playbook: row.get(3)?,
        updated_at: unsigned(row.get(4)?),
    })
}

impl Store {
    /// Saves `chat` over any earlier copy of it. Its title stays the one it was first saved
    /// with.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written, or the workspace is gone.
    pub async fn save_chat(&self, chat: ChatRecord<'_>) -> Result<(), StateError> {
        let messages = serde_json::to_string(chat.messages).unwrap_or_default();
        let title = chat_title(chat.messages);
        let (id, model) = (chat.id.to_owned(), chat.model.to_owned());
        let (workspace, playbook) = (key(chat.workspace), chat.playbook.map(str::to_owned));
        self.run(move |connection| {
            connection.execute(
                "INSERT INTO chats (id, workspace, title, model, playbook, messages, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (id) DO UPDATE SET model = excluded.model,
                     playbook = excluded.playbook, messages = excluded.messages,
                     updated_at = excluded.updated_at",
                params![id, workspace, title, model, playbook, messages, now()],
            )?;
            Ok(())
        })
        .await
    }

    /// Workspace `workspace`'s chats, newest first.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn chats(&self, workspace: u64) -> Result<Vec<ChatSummary>, StateError> {
        self.run(move |connection| {
            connection
                .prepare(
                    "SELECT id, title, model, playbook, updated_at FROM chats
                     WHERE workspace = ?1 ORDER BY updated_at DESC, rowid DESC",
                )?
                .query_map([key(workspace)], chat_summary)?
                .collect()
        })
        .await
    }

    /// The chat with id `id` and every message in it, if there is one.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn chat(&self, id: &str) -> Result<Option<SavedChat>, StateError> {
        let id = id.to_owned();
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT id, title, model, playbook, updated_at, messages FROM chats
                     WHERE id = ?1",
                    [id],
                    |row| {
                        let messages: String = row.get(5)?;
                        let messages = serde_json::from_str(&messages).unwrap_or_default();
                        Ok(SavedChat { summary: chat_summary(row)?, messages })
                    },
                )
                .optional()
        })
        .await
    }

    /// Deletes the chat with id `id`, saying whether there was one.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn delete_chat(&self, id: &str) -> Result<bool, StateError> {
        let id = id.to_owned();
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM chats WHERE id = ?1", [id])? > 0)
        })
        .await
    }
}
