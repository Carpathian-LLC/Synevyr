//! Memories: facts each playbook carries into later answers. A memory is suggested by a model
//! or kept by a person, and only a kept one reaches a model. Its text is stored as written and
//! is only ever read back as text.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, Row, Transaction, params};
use synevyr_protocol::methods::{MemoryInfo, MemoryState};

use super::columns::{key, memory_of, memory_text, now, unsigned};
use super::{StateError, Store};

/// The memories table. A memory follows its playbook's rename, and removing the playbook
/// forgets its memories with it, since they mean nothing without it.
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

/// The columns every memory query reads, in the order [`memory_info`] takes them.
const COLUMNS: &str = "id, playbook, text, state, updated_at";

/// What suggesting a memory did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    /// It's saved, waiting for a person.
    Saved(MemoryInfo),
    /// It isn't saved, since the playbook already has the most suggestions waiting.
    Full,
    /// It isn't saved, since no playbook has that name.
    NoPlaybook,
}

impl Store {
    /// The memories of `playbook`, or of every playbook when it's `None`, in `state`, or in
    /// either when it's `None`. Newest first.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn memories(
        &self,
        playbook: Option<String>,
        state: Option<MemoryState>,
    ) -> Result<Vec<MemoryInfo>, StateError> {
        self.run(move |connection| {
            connection
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM memories
                     WHERE (?1 IS NULL OR playbook = ?1) AND (?2 IS NULL OR state = ?2)
                     ORDER BY updated_at DESC, id DESC"
                ))?
                .query_map(params![playbook, state.map(memory_text)], memory_info)?
                .collect()
        })
        .await
    }

    /// Saves `text` as a suggested memory of `playbook`, unless it already has `most`
    /// suggestions waiting.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn suggest_memory(
        &self,
        playbook: &str,
        text: &str,
        most: usize,
    ) -> Result<Suggestion, StateError> {
        let (playbook, text) = (playbook.to_owned(), text.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let waiting: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM memories WHERE playbook = ?1 AND state = 'suggested'",
                [&playbook],
                |row| row.get(0),
            )?;
            if waiting >= key(most) {
                return Ok(Suggestion::Full);
            }
            let saved = insert(&transaction, &playbook, &text, MemoryState::Suggested)?;
            transaction.commit()?;
            Ok(saved.map_or(Suggestion::NoPlaybook, Suggestion::Saved))
        })
        .await
    }

    /// Saves `text` as a kept memory of `playbook`. Returns `None`, having saved nothing, when
    /// no playbook has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn write_memory(
        &self,
        playbook: &str,
        text: &str,
    ) -> Result<Option<MemoryInfo>, StateError> {
        let (playbook, text) = (playbook.to_owned(), text.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let saved = insert(&transaction, &playbook, &text, MemoryState::Kept)?;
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
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let changed = transaction.execute(
                "UPDATE memories SET state = 'kept', text = coalesce(?2, text), updated_at = ?3
                 WHERE id = ?1",
                params![key(id), text, now()],
            )?;
            if changed == 0 {
                return Ok(None);
            }
            let info = memory_at(&transaction, key(id))?;
            transaction.commit()?;
            Ok(info)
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
}

/// Saves `text` for `playbook` in `state`, and returns it as stored, or `None` when no
/// playbook has that name.
fn insert(
    transaction: &Transaction<'_>,
    playbook: &str,
    text: &str,
    state: MemoryState,
) -> Result<Option<MemoryInfo>, rusqlite::Error> {
    let added = transaction.execute(
        "INSERT INTO memories (playbook, text, state, updated_at)
         SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM playbooks WHERE name = ?1)",
        params![playbook, text, memory_text(state), now()],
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
        playbook: row.get(1)?,
        text: row.get(2)?,
        state: memory_of(&row.get::<_, String>(3)?),
        updated_at: unsigned(row.get(4)?),
    })
}
