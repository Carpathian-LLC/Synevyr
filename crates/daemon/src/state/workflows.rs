//! Saved workflows: each one's steps, in order, and its most recent run.

#[cfg(test)]
pub(super) mod tests;

use rusqlite::{Connection, OptionalExtension, params};
use synevyr_protocol::methods::{StepSpec, WorkflowInfo, WorkflowSpec};

use super::columns::{kind_of, kind_text, now, unsigned};
use super::runs::{SUMMARY, summary_row};
use super::{StateError, Store};

impl Store {
    /// Saves `spec`, replacing the workflow of the same name, and returns it as stored.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn save_workflow(&self, spec: WorkflowSpec) -> Result<WorkflowInfo, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let now = now();
            transaction.execute(
                "INSERT INTO workflows (name, description, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (name) DO UPDATE SET description = ?2, updated_at = ?3",
                params![spec.name, spec.description, now],
            )?;
            transaction.execute("DELETE FROM workflow_steps WHERE workflow = ?1", [&spec.name])?;
            for (position, step) in (0_i64..).zip(&spec.steps) {
                transaction.execute(
                    "INSERT INTO workflow_steps (workflow, position, name, kind, model, instruction)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        spec.name,
                        position,
                        step.name,
                        kind_text(step.kind),
                        step.model,
                        step.instruction
                    ],
                )?;
            }
            let info = workflow_info(&transaction, &spec.name)?;
            transaction.commit()?;
            info.ok_or(rusqlite::Error::QueryReturnedNoRows)
        })
        .await
    }

    /// Every workflow, by name, with its most recent run.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workflows(&self) -> Result<Vec<WorkflowInfo>, StateError> {
        self.run(|connection| {
            let names: Vec<String> = connection
                .prepare("SELECT name FROM workflows ORDER BY name")?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            names.iter().filter_map(|name| workflow_info(connection, name).transpose()).collect()
        })
        .await
    }

    /// One workflow's steps, or `None` when no workflow has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn workflow(&self, name: &str) -> Result<Option<WorkflowInfo>, StateError> {
        let name = name.to_owned();
        self.run(move |connection| workflow_info(connection, &name)).await
    }

    /// Deletes a workflow, keeping its runs. Returns `false` when there was none by that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_workflow(&self, name: &str) -> Result<bool, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM workflows WHERE name = ?1", [&name])? > 0)
        })
        .await
    }
}

fn workflow_info(
    connection: &Connection,
    name: &str,
) -> Result<Option<WorkflowInfo>, rusqlite::Error> {
    let Some((description, updated_at)) = connection
        .query_row("SELECT description, updated_at FROM workflows WHERE name = ?1", [name], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .optional()?
    else {
        return Ok(None);
    };
    let steps = connection
        .prepare(
            "SELECT name, kind, model, instruction FROM workflow_steps WHERE workflow = ?1
             ORDER BY position",
        )?
        .query_map([name], |row| {
            Ok(StepSpec {
                name: row.get(0)?,
                kind: kind_of(&row.get::<_, String>(1)?),
                model: row.get(2)?,
                instruction: row.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let last_run = connection
        .query_row(
            &format!("{SUMMARY} WHERE workflow = ?1 ORDER BY id DESC LIMIT 1"),
            [name],
            summary_row,
        )
        .optional()?;
    Ok(Some(WorkflowInfo {
        name: name.to_owned(),
        description,
        steps,
        updated_at: unsigned(updated_at),
        last_run,
    }))
}
