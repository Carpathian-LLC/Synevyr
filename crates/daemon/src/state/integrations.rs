//! Connected integrations: each one's server, apart from its secrets, and the tools it offered
//! when it last connected. A server's URL, key and environment values live in the OS keychain,
//! never here.

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;

use super::columns::key;
use super::{Removal, StateError, Store};
use crate::tools::Builtin;

/// The integration tables.
pub(super) const MIGRATION: &str = "
    -- Only what isn't secret: a stdio server's command and arguments and the names of its
    -- environment variables, and a remote server's host. The OS keychain holds the rest.
    CREATE TABLE integrations (
        name       TEXT PRIMARY KEY NOT NULL,
        kind       TEXT NOT NULL CHECK (kind IN ('stdio', 'http')),
        command    TEXT,
        host       TEXT,
        last_error TEXT,
        CHECK ((kind = 'stdio') = (command IS NOT NULL)),
        CHECK ((kind = 'http') = (host IS NOT NULL))
    ) STRICT;
    CREATE TABLE integration_args (
        integration TEXT NOT NULL REFERENCES integrations(name) ON DELETE CASCADE,
        position    INTEGER NOT NULL CHECK (position >= 0),
        arg         TEXT NOT NULL,
        PRIMARY KEY (integration, position)
    ) STRICT;
    CREATE TABLE integration_env (
        integration TEXT NOT NULL REFERENCES integrations(name) ON DELETE CASCADE,
        variable    TEXT NOT NULL,
        PRIMARY KEY (integration, variable)
    ) STRICT;
    -- A tool clients call <integration>.<name>. Its tool_grades row holds the grade a person
    -- chose for it; a tool without one runs at G3, not at its floor.
    CREATE TABLE integration_tools (
        integration  TEXT NOT NULL REFERENCES integrations(name) ON DELETE CASCADE,
        name         TEXT NOT NULL,
        description  TEXT NOT NULL,
        input_schema TEXT NOT NULL,
        PRIMARY KEY (integration, name)
    ) STRICT;
";

/// An integration as the store keeps it: everything but its secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationRow {
    /// Its name, unique among integrations.
    pub name: String,
    /// The server it connects to.
    pub server: ServerRow,
    /// The tools its server offered when it last connected, by name.
    pub tools: Vec<ToolRow>,
    /// Why its server last failed, or `None` when it last worked.
    pub last_error: Option<String>,
}

/// The part of an integration's server that isn't secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerRow {
    /// A program on this machine.
    Stdio {
        /// The program's absolute path.
        command: String,
        /// What it's started with, in order.
        args: Vec<String>,
        /// The names of the environment variables it's started with, sorted. Their values
        /// are in the keychain.
        env: Vec<String>,
    },
    /// A server elsewhere, whose URL is in the keychain.
    Http {
        /// The URL's host, to show.
        host: String,
    },
}

/// One tool an integration's server offers, under the name the server gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    /// Its name on the server, such as `read`.
    pub name: String,
    /// What the server says it does.
    pub description: String,
    /// The JSON Schema its arguments follow.
    pub input_schema: Value,
}

impl Store {
    /// Every integration, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn integrations(&self) -> Result<Vec<IntegrationRow>, StateError> {
        self.run(|connection| {
            let names: Vec<String> = connection
                .prepare("SELECT name FROM integrations ORDER BY name")?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            names.iter().filter_map(|name| integration_row(connection, name).transpose()).collect()
        })
        .await
    }

    /// The integration called `name`, or `None` when there's none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn integration(&self, name: &str) -> Result<Option<IntegrationRow>, StateError> {
        let name = name.to_owned();
        self.run(move |connection| integration_row(connection, &name)).await
    }

    /// Adds `row` with its tools. Returns `false`, having changed nothing, when an
    /// integration with that name exists.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn insert_integration(&self, row: IntegrationRow) -> Result<bool, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let (kind, command, host) = match &row.server {
                ServerRow::Stdio { command, .. } => ("stdio", Some(command.as_str()), None),
                ServerRow::Http { host } => ("http", None, Some(host.as_str())),
            };
            let added = transaction.execute(
                "INSERT INTO integrations (name, kind, command, host, last_error)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (name) DO NOTHING",
                params![row.name, kind, command, host, row.last_error],
            )?;
            if added == 0 {
                return Ok(false);
            }
            if let ServerRow::Stdio { args, env, .. } = &row.server {
                for (position, arg) in args.iter().enumerate() {
                    transaction.execute(
                        "INSERT INTO integration_args (integration, position, arg)
                         VALUES (?1, ?2, ?3)",
                        params![row.name, key(position), arg],
                    )?;
                }
                for variable in env {
                    transaction.execute(
                        "INSERT INTO integration_env (integration, variable) VALUES (?1, ?2)",
                        params![row.name, variable],
                    )?;
                }
            }
            write_tools(&transaction, &row.name, &row.tools)?;
            transaction.commit()?;
            Ok(true)
        })
        .await
    }

    /// Replaces `name`'s tools with `tools` and clears its last error. A tool it no longer
    /// offers loses its grade, so one that comes back starts at G3 again, except one named like
    /// a built-in tool, whose grade is the built-in's. Returns `false` when there's no
    /// integration with that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn replace_integration_tools(
        &self,
        name: &str,
        tools: Vec<ToolRow>,
    ) -> Result<bool, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let changed = transaction
                .execute("UPDATE integrations SET last_error = NULL WHERE name = ?1", [&name])?;
            if changed == 0 {
                return Ok(false);
            }
            let offered: HashSet<String> =
                tools.iter().map(|tool| format!("{name}.{}", tool.name)).collect();
            for old in own_tools(&transaction, &name)? {
                if !offered.contains(&old) {
                    transaction.execute("DELETE FROM tool_grades WHERE tool = ?1", [&old])?;
                }
            }
            transaction.execute("DELETE FROM integration_tools WHERE integration = ?1", [&name])?;
            write_tools(&transaction, &name, &tools)?;
            transaction.commit()?;
            Ok(true)
        })
        .await
    }

    /// Records why `name`'s server last failed, or clears it with `None`.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn set_integration_error(
        &self,
        name: &str,
        error: Option<String>,
    ) -> Result<(), StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            connection.execute(
                "UPDATE integrations SET last_error = ?2 WHERE name = ?1",
                params![name, error],
            )?;
            Ok(())
        })
        .await
    }

    /// Deletes the integration called `name`, its tools and their grades, unless a saved
    /// playbook offers one of the tools it offers now. A tool name a playbook kept after the
    /// server stopped offering that tool doesn't count, and neither does a tool named like a
    /// built-in one, whose grade and playbooks are the built-in's and stay.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_integration(&self, name: &str) -> Result<Removal, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let mut users = BTreeSet::new();
            for tool in own_tools(&transaction, &name)? {
                let sql = "SELECT playbook FROM playbook_tools WHERE tool = ?1";
                users.extend(strings(&transaction, sql, &tool)?);
            }
            if !users.is_empty() {
                return Ok(Removal::InUse(users.into_iter().collect()));
            }
            let removed = delete_integration(&transaction, &name)?;
            transaction.commit()?;
            Ok(if removed { Removal::Removed } else { Removal::NotFound })
        })
        .await
    }

    /// Deletes the integration called `name`, its tools and their grades, whatever offers
    /// them, to take back one just inserted.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn forget_integration(&self, name: &str) -> Result<(), StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            delete_integration(&transaction, &name)?;
            transaction.commit()?;
            Ok(())
        })
        .await
    }
}

/// The first of `tools`, each an integration's tool by its full name, that no integration the
/// store holds offers, or `None` when they all still are.
pub(super) fn unheld(
    transaction: &Transaction<'_>,
    tools: &[String],
) -> Result<Option<String>, rusqlite::Error> {
    for tool in tools {
        let held = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM integration_tools
             WHERE integration || '.' || name = ?1)",
            [tool],
            |row| row.get::<_, bool>(0),
        )?;
        if !held {
            return Ok(Some(tool.clone()));
        }
    }
    Ok(None)
}

/// Deletes the integration `name`, its tools and their grades. Returns `false` when there's
/// none.
fn delete_integration(transaction: &Transaction<'_>, name: &str) -> Result<bool, rusqlite::Error> {
    for tool in own_tools(transaction, name)? {
        transaction.execute("DELETE FROM tool_grades WHERE tool = ?1", [&tool])?;
    }
    Ok(transaction.execute("DELETE FROM integrations WHERE name = ?1", [name])? > 0)
}

/// The integration called `name`, or `None` when there's none.
fn integration_row(
    connection: &Connection,
    name: &str,
) -> Result<Option<IntegrationRow>, rusqlite::Error> {
    let found = connection
        .query_row(
            "SELECT kind, command, host, last_error FROM integrations WHERE name = ?1",
            [name],
            |row| {
                let found: (String, Option<String>, Option<String>, Option<String>) =
                    (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
                Ok(found)
            },
        )
        .optional()?;
    let Some((kind, command, host, last_error)) = found else {
        return Ok(None);
    };
    let server = if kind == "http" {
        ServerRow::Http { host: host.unwrap_or_default() }
    } else {
        ServerRow::Stdio {
            command: command.unwrap_or_default(),
            args: strings(
                connection,
                "SELECT arg FROM integration_args WHERE integration = ?1 ORDER BY position",
                name,
            )?,
            env: strings(
                connection,
                "SELECT variable FROM integration_env WHERE integration = ?1 ORDER BY variable",
                name,
            )?,
        }
    };
    let tools = connection
        .prepare(
            "SELECT name, description, input_schema FROM integration_tools
             WHERE integration = ?1 ORDER BY name",
        )?
        .query_map([name], |row| {
            let schema: String = row.get(2)?;
            Ok(ToolRow {
                name: row.get(0)?,
                description: row.get(1)?,
                input_schema: serde_json::from_str(&schema).unwrap_or(Value::Null),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Some(IntegrationRow { name: name.to_owned(), server, tools, last_error }))
}

/// The one text column `sql` selects for the integration `name`, in its order.
fn strings(connection: &Connection, sql: &str, name: &str) -> Result<Vec<String>, rusqlite::Error> {
    connection.prepare(sql)?.query_map([name], |row| row.get(0))?.collect()
}

/// The full names, `<name>.<tool>`, of the tools the integration `name` holds now that are its
/// own: every one but a name a built-in tool answers to. Such a tool was kept from before the
/// built-in existed, and its name, its grade and a playbook offering it are the built-in's, as
/// the registry finds the built-in first and installs none of the integration's tools.
fn own_tools(transaction: &Transaction<'_>, name: &str) -> Result<Vec<String>, rusqlite::Error> {
    let tools =
        strings(transaction, "SELECT name FROM integration_tools WHERE integration = ?1", name)?;
    let full = tools.into_iter().map(|tool| format!("{name}.{tool}"));
    Ok(full.filter(|tool| Builtin::called(tool).is_none()).collect())
}

/// Writes `tools` as `integration`'s.
fn write_tools(
    transaction: &Transaction<'_>,
    integration: &str,
    tools: &[ToolRow],
) -> Result<(), rusqlite::Error> {
    for tool in tools {
        transaction.execute(
            "INSERT INTO integration_tools (integration, name, description, input_schema)
             VALUES (?1, ?2, ?3, ?4)",
            params![integration, tool.name, tool.description, tool.input_schema.to_string()],
        )?;
    }
    Ok(())
}
