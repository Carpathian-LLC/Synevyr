//! Deleting finished runs: one at a time, every one in a workspace, or a workspace's own when
//! the workspace goes. A run still going or waiting for an approval always stays, so this also
//! finds a workspace's runs still going, for `workspace.remove` to stop first.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension};

use crate::state::columns::{key, unsigned};
use crate::state::{StateError, Store};

/// How deleting one run went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deleted {
    /// The run and everything it recorded are gone.
    Gone,
    /// There's no run with that number.
    NotFound,
    /// The run is still going or waiting for an approval, so it stays.
    StillGoing,
}

/// The finished runs, in `runs`' terms.
const FINISHED: &str = "status NOT IN ('running', 'waiting')";

/// Each column that names a run without owning it, as `(table, column)`. Deleting the run
/// clears it, so a skill a run made, the step that started a run, a suggestion a run made, or
/// a helper a run started stays.
const POINTERS: [(&str, &str); 4] = [
    ("skills", "made_in_run"),
    ("run_steps", "started_run"),
    ("suggestions", "run"),
    ("runs", "helper_of"),
];

impl Store {
    /// Deletes run `id` and everything it recorded, when it has finished.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn delete_run(&self, id: u64) -> Result<Deleted, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let status: Option<String> = transaction
                .query_row("SELECT status FROM runs WHERE id = ?1", [key(id)], |row| row.get(0))
                .optional()?;
            let deleted = match status.as_deref() {
                None => Deleted::NotFound,
                Some("running" | "waiting") => Deleted::StillGoing,
                Some(_) => {
                    forget_runs(&transaction, "id = ?1", key(id))?;
                    Deleted::Gone
                }
            };
            transaction.commit()?;
            Ok(deleted)
        })
        .await
    }

    /// The id of every run in workspace `workspace` still going or waiting for an approval,
    /// however old, for `workspace.remove` to stop before the workspace goes.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn going_runs(&self, workspace: u64) -> Result<Vec<u64>, StateError> {
        self.run(move |connection| {
            let sql = format!("SELECT id FROM runs WHERE workspace = ?1 AND NOT ({FINISHED})");
            connection
                .prepare(&sql)?
                .query_map([key(workspace)], |row| row.get(0).map(unsigned))?
                .collect()
        })
        .await
    }

    /// Deletes every finished run in workspace `workspace`, with everything each recorded.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn clear_runs(&self, workspace: u64) -> Result<(), StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            forget_runs(&transaction, "workspace = ?1", key(workspace))?;
            transaction.commit()?;
            Ok(())
        })
        .await
    }
}

/// What [`forget_runs_without_workspace`] reads a missing workspace as. Workspace ids start at 1,
/// so no workspace has it.
const NO_WORKSPACE: i64 = 0;

/// Deletes every finished run with no workspace: one from before every run needed a workspace,
/// or one still going when its workspace was deleted. The app lists runs by workspace, so no
/// list would show it.
///
/// # Errors
///
/// Fails when the store can't be written.
pub(in crate::state) fn forget_runs_without_workspace(
    connection: &mut Connection,
) -> Result<(), rusqlite::Error> {
    let transaction = connection.transaction()?;
    forget_runs(&transaction, "IFNULL(workspace, ?1) = ?1", NO_WORKSPACE)?;
    transaction.commit()
}

/// Deletes the finished runs where `filter` holds for `value`, with their steps and all they
/// recorded, and clears each column in [`POINTERS`] that named one of them.
pub(in crate::state) fn forget_runs(
    connection: &Connection,
    filter: &str,
    value: i64,
) -> Result<(), rusqlite::Error> {
    let chosen = format!("SELECT id FROM runs WHERE {filter} AND {FINISHED}");
    for (table, column) in POINTERS {
        let sql = format!("UPDATE {table} SET {column} = NULL WHERE {column} IN ({chosen})");
        connection.execute(&sql, [value])?;
    }
    connection.execute(&format!("DELETE FROM runs WHERE {filter} AND {FINISHED}"), [value])?;
    Ok(())
}
