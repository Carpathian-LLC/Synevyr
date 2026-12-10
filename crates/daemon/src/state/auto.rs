//! Auto: the tools a person set to run without asking at any grade. The store keeps them
//! apart from the grades, which still say how much a call can change.

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use rusqlite::Connection;

use super::{StateError, Store};

/// The table of the tools on Auto, and the column that says Auto let a call run.
pub(super) const MIGRATION: &str = "
    -- A tool a person set to Auto, by the name clients use. Its calls run without asking at any
    -- grade; a tool with no row asks as its grade says.
    CREATE TABLE tool_auto (
        tool TEXT PRIMARY KEY NOT NULL
    ) STRICT;
    -- 1 when Auto let the call run without asking. A call has at most one grant.
    ALTER TABLE step_calls ADD COLUMN grant_auto INTEGER NOT NULL DEFAULT 0
        CHECK (grant_auto = 0 OR (grant_auto = 1 AND grant_playbook IS NULL
            AND grant_call IS NULL));
";

impl Store {
    /// Every tool a person set to Auto, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn auto_tools(&self) -> Result<HashSet<String>, StateError> {
        self.run(|connection| {
            connection
                .prepare("SELECT tool FROM tool_auto")?
                .query_map([], |row| row.get(0))?
                .collect()
        })
        .await
    }

    /// Sets `tool` to Auto, or with `false` takes it off. Its grade stays as it was.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn set_tool_auto(&self, tool: &str, auto: bool) -> Result<(), StateError> {
        let tool = tool.to_owned();
        self.run(move |connection| {
            if auto {
                connection.execute("INSERT OR IGNORE INTO tool_auto (tool) VALUES (?1)", [tool])?;
            } else {
                connection.execute("DELETE FROM tool_auto WHERE tool = ?1", [tool])?;
            }
            Ok(())
        })
        .await
    }
}

/// Forgets what a person set for `tool`, its grade and Auto, as its integration drops it, so
/// a tool of that name offered later starts where an integration's tool starts.
pub(super) fn forget_tool(connection: &Connection, tool: &str) -> Result<(), rusqlite::Error> {
    connection.execute("DELETE FROM tool_grades WHERE tool = ?1", [tool])?;
    connection.execute("DELETE FROM tool_auto WHERE tool = ?1", [tool])?;
    Ok(())
}
