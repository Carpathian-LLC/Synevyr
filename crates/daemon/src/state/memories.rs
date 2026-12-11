//! Memories: facts carried into later answers. A workspace memory belongs to one workspace and
//! reaches its chats and runs; a platform memory reaches every answer. A memory is suggested by
//! a model or kept by a person, and only a kept one reaches a model. Its text is stored as
//! written and is only ever read back as text.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, Row, Transaction, params};
use synevyr_protocol::methods::{ListMemoriesParams, MemoryInfo, MemoryState};

use super::columns::{key, memory_of, memory_text, now, unsigned};
use super::{StateError, Store};

/// The memories table, as each playbook's facts. [`PROJECT_MIGRATION`] replaces it.
pub(super) const MIGRATION: &str = "
    CREATE TABLE memories (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        playbook   TEXT NOT NULL
                   REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        text       TEXT NOT NULL,
        state      TEXT NOT NULL CHECK (state IN ('suggested', 'kept')),
        updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX memories_by_playbook ON memories (playbook, state);
";

/// Makes memories belong to a workspace, or to the whole platform when `workspace` is NULL,
/// in place of a playbook. Every memory saved before stays, under its id, as a platform memory,
/// and the highest id given so far carries over, so no id is given twice. Removing a workspace
/// forgets its workspace memories, since they mean nothing without it.
pub(super) const PROJECT_MIGRATION: &str = "
    CREATE TABLE memories_kept (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace  INTEGER REFERENCES workspaces(id) ON DELETE CASCADE,
        text       TEXT NOT NULL,
        state      TEXT NOT NULL CHECK (state IN ('suggested', 'kept')),
        updated_at INTEGER NOT NULL
    ) STRICT;
    INSERT INTO memories_kept (id, workspace, text, state, updated_at)
        SELECT id, NULL, text, state, updated_at FROM memories;
    DELETE FROM sqlite_sequence WHERE name = 'memories_kept';
    INSERT INTO sqlite_sequence (name, seq)
        SELECT 'memories_kept', seq FROM sqlite_sequence WHERE name = 'memories';
    DROP TABLE memories;
    ALTER TABLE memories_kept RENAME TO memories;
    CREATE INDEX memories_by_workspace ON memories (workspace, state);
";

/// The columns every memory query reads, in the order [`memory_info`] takes them.
const COLUMNS: &str = "id, workspace, text, state, updated_at";

/// What suggesting a memory did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    /// It's saved, waiting for a person.
    Saved(MemoryInfo),
    /// It isn't saved, since its workspace, or the platform, already has the most suggestions
    /// waiting.
    Full,
    /// It isn't saved, since no workspace has that id.
    NoWorkspace,
}

impl Store {
    /// The memories `filter` names, newest first: the workspace memories of its workspace, the
    /// platform memories when it asks for them, or every memory when it names neither, in its
    /// state or in either.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn memories(
        &self,
        filter: ListMemoriesParams,
    ) -> Result<Vec<MemoryInfo>, StateError> {
        let ListMemoriesParams { workspace, platform, state } = filter;
        let every = workspace.is_none() && !platform;
        self.run(move |connection| {
            connection
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM memories
                     WHERE (?1 OR workspace = ?2 OR (?3 AND workspace IS NULL))
                       AND (?4 IS NULL OR state = ?4)
                     ORDER BY updated_at DESC, id DESC"
                ))?
                .query_map(
                    params![every, workspace.map(key), platform, state.map(memory_text)],
                    memory_info,
                )?
                .collect()
        })
        .await
    }

    /// Saves `text` as a suggested memory of `workspace`, or of the platform when it's `None`,
    /// unless that one already has `most` suggestions waiting.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn suggest_memory(
        &self,
        workspace: Option<u64>,
        text: &str,
        most: usize,
    ) -> Result<Suggestion, StateError> {
        let text = text.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let waiting: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM memories WHERE workspace IS ?1 AND state = 'suggested'",
                [workspace.map(key)],
                |row| row.get(0),
            )?;
            if waiting >= key(most) {
                return Ok(Suggestion::Full);
            }
            let saved = insert(&transaction, workspace, &text, MemoryState::Suggested)?;
            transaction.commit()?;
            Ok(saved.map_or(Suggestion::NoWorkspace, Suggestion::Saved))
        })
        .await
    }

    /// Saves `text` as a kept memory of `workspace`, or of the platform when it's `None`.
    /// Returns `None`, having saved nothing, when no workspace has that id.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn write_memory(
        &self,
        workspace: Option<u64>,
        text: &str,
    ) -> Result<Option<MemoryInfo>, StateError> {
        let text = text.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let saved = insert(&transaction, workspace, &text, MemoryState::Kept)?;
            transaction.commit()?;
            Ok(saved)
        })
        .await
    }

    /// Keeps memory `id`, with `text` in place of its own when it's given. Returns `None` when
    /// no memory has that id.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn keep_memory(
        &self,
        id: u64,
        text: Option<String>,
    ) -> Result<Option<MemoryInfo>, StateError> {
        self.update_memory(id, move |transaction| {
            transaction.execute(
                "UPDATE memories SET state = 'kept', text = coalesce(?2, text), updated_at = ?3
                 WHERE id = ?1",
                params![key(id), text, now()],
            )
        })
        .await
    }

    /// Makes memory `id` a platform memory, in the state it's in. Returns `None` when no memory
    /// has that id.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn promote_memory(&self, id: u64) -> Result<Option<MemoryInfo>, StateError> {
        self.update_memory(id, move |transaction| {
            transaction.execute(
                "UPDATE memories SET workspace = NULL, updated_at = ?2 WHERE id = ?1",
                params![key(id), now()],
            )
        })
        .await
    }

    /// Discards or forgets memory `id`. Returns `false` when no memory has that id.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_memory(&self, id: u64) -> Result<bool, StateError> {
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM memories WHERE id = ?1", [key(id)])? > 0)
        })
        .await
    }

    /// Runs `update`, which changes memory `id`, and returns the memory as it then stands, or
    /// `None` when `update` changed no row, since no memory has that id.
    async fn update_memory<F>(&self, id: u64, update: F) -> Result<Option<MemoryInfo>, StateError>
    where
        F: FnOnce(&Transaction<'_>) -> Result<usize, rusqlite::Error> + Send + 'static,
    {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if update(&transaction)? == 0 {
                return Ok(None);
            }
            let info = memory_at(&transaction, key(id))?;
            transaction.commit()?;
            Ok(info)
        })
        .await
    }
}

/// Saves `text` for `workspace`, or for the platform when it's `None`, in `state`, and returns
/// it as stored, or `None` when no workspace has that id.
fn insert(
    transaction: &Transaction<'_>,
    workspace: Option<u64>,
    text: &str,
    state: MemoryState,
) -> Result<Option<MemoryInfo>, rusqlite::Error> {
    let added = transaction.execute(
        "INSERT INTO memories (workspace, text, state, updated_at)
         SELECT ?1, ?2, ?3, ?4
         WHERE ?1 IS NULL OR EXISTS (SELECT 1 FROM workspaces WHERE id = ?1)",
        params![workspace.map(key), text, memory_text(state), now()],
    )?;
    if added == 0 {
        return Ok(None);
    }
    memory_at(transaction, transaction.last_insert_rowid())
}

/// The memory with the stored id `id`, or `None` when there's none.
fn memory_at(
    transaction: &Transaction<'_>,
    id: i64,
) -> Result<Option<MemoryInfo>, rusqlite::Error> {
    transaction
        .query_row(&format!("SELECT {COLUMNS} FROM memories WHERE id = ?1"), [id], memory_info)
        .optional()
}

fn memory_info(row: &Row<'_>) -> Result<MemoryInfo, rusqlite::Error> {
    Ok(MemoryInfo {
        id: unsigned(row.get(0)?),
        workspace: row.get::<_, Option<i64>>(1)?.map(unsigned),
        text: row.get(2)?,
        state: memory_of(&row.get::<_, String>(3)?),
        updated_at: unsigned(row.get(4)?),
    })
}
