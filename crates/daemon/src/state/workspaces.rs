//! Which folder holds each playbook's workspace. A playbook's name can hold characters no file
//! system takes, and two names can differ only in case, so each workspace's folder is named by
//! a number instead. The number follows a rename, and a number is never given twice, so a
//! playbook made with a removed one's name never finds the old one's files.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension};

use super::columns::unsigned;
use super::{StateError, Store};

/// The workspaces table. Removing a playbook drops its number, and the daemon deletes the
/// folder of a number no playbook holds.
pub(super) const MIGRATION: &str = "
    CREATE TABLE playbook_workspaces (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        playbook TEXT NOT NULL UNIQUE
                 REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE
    ) STRICT;
";

/// Gives the playbook `?1` names a number when it has none, and does nothing when no playbook
/// has that name. A playbook that holds a number is left out of the insert rather than met
/// with `ON CONFLICT DO NOTHING`, since SQLite spends a number on each insert a conflict
/// skips.
const NUMBER: &str = "
    INSERT INTO playbook_workspaces (playbook) SELECT name FROM playbooks WHERE name = ?1
    AND name NOT IN (SELECT playbook FROM playbook_workspaces)
";

/// [`NUMBER`] for every playbook that has none, in name order.
const NUMBER_EVERY: &str = "
    INSERT INTO playbook_workspaces (playbook) SELECT name FROM playbooks
    WHERE name NOT IN (SELECT playbook FROM playbook_workspaces) ORDER BY name
";

impl Store {
    /// The number of `playbook`'s workspace folder, given the first time it's asked for, or
    /// `None` when no playbook has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn playbook_workspace(&self, playbook: &str) -> Result<Option<u64>, StateError> {
        let playbook = playbook.to_owned();
        self.run(move |connection| {
            connection.execute(NUMBER, [&playbook])?;
            number_of(connection, &playbook)
        })
        .await
    }

    /// Every playbook, by name, with its workspace folder's number, giving one to each playbook
    /// that has none yet.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn playbook_workspaces(&self) -> Result<Numbered, StateError> {
        self.run(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(NUMBER_EVERY, [])?;
            let playbooks = transaction
                .prepare(
                    "SELECT playbook, id FROM playbook_workspaces
                     JOIN playbooks ON playbooks.name = playbook_workspaces.playbook
                     ORDER BY playbook",
                )?
                .query_map([], |row| Ok((row.get(0)?, unsigned(row.get(1)?))))?
                .collect::<Result<Vec<_>, _>>()?;
            let highest = transaction
                .query_row(
                    "SELECT seq FROM sqlite_sequence WHERE name = 'playbook_workspaces'",
                    [],
                    |row| row.get(0).map(unsigned),
                )
                .optional()?
                .unwrap_or(0);
            transaction.commit()?;
            Ok(Numbered { playbooks, highest })
        })
        .await
    }
}

/// Every playbook's workspace number, as [`Store::playbook_workspaces`] found them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbered {
    /// Each playbook, by name, with its number.
    pub playbooks: Vec<(String, u64)>,
    /// The highest number given so far, removed playbooks' included. A number given later is
    /// higher, so a folder with a number above this one belongs to a playbook made since.
    pub highest: u64,
}

/// The number `playbook` holds, if it holds one.
fn number_of(connection: &Connection, playbook: &str) -> Result<Option<u64>, rusqlite::Error> {
    connection
        .query_row("SELECT id FROM playbook_workspaces WHERE playbook = ?1", [playbook], |row| {
            row.get(0).map(unsigned)
        })
        .optional()
}
