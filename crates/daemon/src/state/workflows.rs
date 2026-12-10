//! Saved workflows: each one's steps, in order, and its most recent run.

#[cfg(test)]
pub(super) mod tests;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use synevyr_protocol::methods::{StepSpec, WorkflowInfo, WorkflowSpec};

use super::columns::{kind_of, kind_text, now, unsigned};
use super::runs::{SUMMARY, summary_row};
use super::{StateError, Store};

/// What saving a workflow did. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowSave {
    /// It's saved, as the store now holds it.
    Saved(WorkflowInfo),
    /// Another workflow holds the name.
    NameTaken,
    /// The step at this index, counting from 0, names this playbook, which isn't saved.
    NoPlaybook(usize, String),
}

impl Store {
    /// Saves `spec` as an edit of the workflow saved as `replaces`, renaming it when the names
    /// differ, or as a new workflow when `replaces` is `None`. Each step's playbook is checked
    /// in the same transaction, so a playbook removed or renamed meanwhile refuses the save.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn save_workflow_over(
        &self,
        spec: WorkflowSpec,
        replaces: Option<String>,
    ) -> Result<WorkflowSave, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if let Some((at, playbook)) = unsaved_playbook(&transaction, &spec.steps)? {
                return Ok(WorkflowSave::NoPlaybook(at, playbook));
            }
            if replaces.as_deref() != Some(spec.name.as_str()) {
                let taken = transaction.query_row(
                    "SELECT EXISTS (SELECT 1 FROM workflows WHERE name = ?1)",
                    [&spec.name],
                    |row| row.get::<_, bool>(0),
                )?;
                if taken {
                    return Ok(WorkflowSave::NameTaken);
                }
            }
            let info = write_workflow(&transaction, &spec)?;
            // A rename writes the new name first, so the old one's hooks have somewhere to go.
            if let Some(old) = replaces.filter(|old| *old != spec.name) {
                super::hooks::follow_rename(&transaction, &old, &spec.name)?;
                transaction.execute("DELETE FROM workflows WHERE name = ?1", [&old])?;
            }
            transaction.commit()?;
            Ok(WorkflowSave::Saved(info))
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

/// The first of `steps` that names a playbook that isn't saved, by its index, with that name.
fn unsaved_playbook(
    transaction: &Transaction<'_>,
    steps: &[StepSpec],
) -> Result<Option<(usize, String)>, rusqlite::Error> {
    for (at, step) in steps.iter().enumerate() {
        let Some(playbook) = &step.playbook else {
            continue;
        };
        let saved = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM playbooks WHERE name = ?1)",
            [playbook],
            |row| row.get::<_, bool>(0),
        )?;
        if !saved {
            return Ok(Some((at, playbook.clone())));
        }
    }
    Ok(None)
}

/// Writes `spec` under its name, replacing whatever that name held, and returns it as stored.
fn write_workflow(
    transaction: &Transaction<'_>,
    spec: &WorkflowSpec,
) -> Result<WorkflowInfo, rusqlite::Error> {
    transaction.execute(
        "INSERT INTO workflows (name, description, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (name) DO UPDATE SET description = ?2, updated_at = ?3",
        params![spec.name, spec.description, now()],
    )?;
    transaction.execute("DELETE FROM workflow_steps WHERE workflow = ?1", [&spec.name])?;
    for (position, step) in (0_i64..).zip(&spec.steps) {
        transaction.execute(
            "INSERT INTO workflow_steps
             (workflow, position, name, kind, model, instruction, playbook)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                spec.name,
                position,
                step.name,
                kind_text(step.kind),
                step.model,
                step.instruction,
                step.playbook
            ],
        )?;
    }
    workflow_info(transaction, &spec.name)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// The workflow saved as `name`, or `None` when no workflow has that name.
pub(super) fn workflow_info(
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
            "SELECT name, kind, model, instruction, playbook FROM workflow_steps
             WHERE workflow = ?1 ORDER BY position",
        )?
        .query_map([name], spec_row)?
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

/// A step read as its name, kind, model, instruction and playbook, in that order.
pub(super) fn spec_row(row: &Row<'_>) -> Result<StepSpec, rusqlite::Error> {
    Ok(StepSpec {
        name: row.get(0)?,
        kind: kind_of(&row.get::<_, String>(1)?),
        model: row.get(2)?,
        instruction: row.get(3)?,
        playbook: row.get(4)?,
    })
}
