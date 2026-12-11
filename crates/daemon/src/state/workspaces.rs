//! The workspaces a person makes. A name can hold characters no file system takes, so each
//! workspace's folder is named by its id instead, and an id is never given twice, so a
//! workspace made with a removed one's name never finds the old one's files.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, params};

use super::columns::{key, now, unsigned};
use super::runs::forget_runs;
use super::{StateError, Store};

/// The table that numbered each playbook's workspace (migration 17). Migration 27 drops it,
/// since workspaces now belong to the person rather than to a playbook.
pub(super) const MIGRATION: &str = "
    CREATE TABLE playbook_workspaces (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        playbook TEXT NOT NULL UNIQUE
                 REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE
    ) STRICT;
";

/// The workspaces table (migration 27), and the workspace each run works in. Removing a
/// workspace leaves its runs with none. No folder existed for a playbook's workspace before
/// this, so nothing on disk moves.
pub(super) const CREATED_MIGRATION: &str = "
    DROP TABLE playbook_workspaces;
    CREATE TABLE workspaces (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        name        TEXT NOT NULL UNIQUE,
        description TEXT NOT NULL,
        created_at  INTEGER NOT NULL
    ) STRICT;
    ALTER TABLE runs ADD COLUMN workspace INTEGER REFERENCES workspaces(id) ON DELETE SET NULL;
";

/// A workspace as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRow {
    /// Its id, which also names its folder.
    pub id: u64,
    /// Its name, unique among workspaces.
    pub name: String,
    /// What the person said it's for, or empty.
    pub description: String,
}

/// What [`Store::rename_workspace`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceRename {
    /// The workspace has its new name. `old` is the name it had.
    Renamed {
        /// The name it had before.
        old: String,
    },
    /// No workspace has that id.
    NotFound,
    /// Another workspace already has the new name.
    NameTaken,
}

/// Every workspace, as [`Store::workspaces`] found them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbered {
    /// Each workspace, by name.
    pub workspaces: Vec<WorkspaceRow>,
    /// The highest id given so far, removed workspaces' included. An id given later is
    /// higher, so a folder numbered above this one belongs to a workspace made since.
    pub highest: u64,
}

impl Store {
    /// Saves a workspace named `name`, or returns `None` when another one has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn create_workspace(
        &self,
        name: &str,
        description: &str,
    ) -> Result<Option<WorkspaceRow>, StateError> {
        let (name, description) = (name.to_owned(), description.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if id_named(&transaction, &name)?.is_some() {
                return Ok(None);
            }
            transaction.execute(
                "INSERT INTO workspaces (name, description, created_at) VALUES (?1, ?2, ?3)",
                params![name, description, now()],
            )?;
            let id = unsigned(transaction.last_insert_rowid());
            transaction.commit()?;
            Ok(Some(WorkspaceRow { id, name, description }))
        })
        .await
    }

    /// The workspace with id `id`, if there is one.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workspace(&self, id: u64) -> Result<Option<WorkspaceRow>, StateError> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT id, name, description FROM workspaces WHERE id = ?1",
                    [key(id)],
                    row_of,
                )
                .optional()
        })
        .await
    }

    /// Every workspace by name, with the highest id given so far.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workspaces(&self) -> Result<Numbered, StateError> {
        self.run(|connection| {
            let workspaces = connection
                .prepare("SELECT id, name, description FROM workspaces ORDER BY name, id")?
                .query_map([], row_of)?
                .collect::<Result<Vec<_>, _>>()?;
            let highest = connection
                .query_row("SELECT seq FROM sqlite_sequence WHERE name = 'workspaces'", [], |row| {
                    row.get(0).map(unsigned)
                })
                .optional()?
                .unwrap_or(0);
            Ok(Numbered { workspaces, highest })
        })
        .await
    }

    /// Gives the workspace with id `id` the name `name`.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn rename_workspace(
        &self,
        id: u64,
        name: &str,
    ) -> Result<WorkspaceRename, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let old: Option<String> = transaction
                .query_row("SELECT name FROM workspaces WHERE id = ?1", [key(id)], |row| row.get(0))
                .optional()?;
            let Some(old) = old else {
                return Ok(WorkspaceRename::NotFound);
            };
            if id_named(&transaction, &name)?.is_some_and(|other| other != id) {
                return Ok(WorkspaceRename::NameTaken);
            }
            transaction
                .execute("UPDATE workspaces SET name = ?1 WHERE id = ?2", params![name, key(id)])?;
            transaction.commit()?;
            Ok(WorkspaceRename::Renamed { old })
        })
        .await
    }

    /// Deletes the workspace with id `id`, with its playbooks, workflows, workspace memories and
    /// finished runs, leaving a run still going with no workspace until the store next opens.
    /// `workspace.remove` stops them first, so none is left. One of its playbooks that
    /// another workspace's workflow runs moves to the Playbook Library instead, so that workflow
    /// keeps working. Returns whether there was one.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_workspace(&self, id: u64) -> Result<bool, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE playbooks SET workspace = NULL WHERE workspace = ?1 AND name IN
                 (SELECT playbook FROM workflow_boxes WHERE workspace <> ?1)",
                [key(id)],
            )?;
            forget_runs(&transaction, "workspace = ?1", key(id))?;
            let removed = transaction.execute("DELETE FROM workspaces WHERE id = ?1", [key(id)])?;
            transaction.commit()?;
            Ok(removed > 0)
        })
        .await
    }
}

/// The id of the workspace named `name`, if one has that name.
fn id_named(connection: &Connection, name: &str) -> Result<Option<u64>, rusqlite::Error> {
    connection
        .query_row("SELECT id FROM workspaces WHERE name = ?1", [name], |row| {
            row.get(0).map(unsigned)
        })
        .optional()
}

/// A [`WorkspaceRow`] from a row of `id, name, description`.
fn row_of(row: &rusqlite::Row<'_>) -> Result<WorkspaceRow, rusqlite::Error> {
    Ok(WorkspaceRow { id: unsigned(row.get(0)?), name: row.get(1)?, description: row.get(2)? })
}
