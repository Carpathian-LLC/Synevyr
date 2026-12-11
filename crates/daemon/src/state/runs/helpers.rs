//! Helper runs: the run a model step starts when it hands a task to a helper. A helper runs
//! one model step under the playbook of the run that started it, and can't start helpers of
//! its own.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, params};
use synevyr_protocol::methods::RunSummary;

use super::rows::{RunOf, insert_run};
use super::{RunSetup, StepSpec};
use crate::state::columns::key;
use crate::state::{StateError, Store};

/// Marks each helper run with the run that started it.
pub(in crate::state) const MIGRATION: &str = "
    ALTER TABLE runs ADD COLUMN helper_of INTEGER REFERENCES runs(id);
";

/// A helper run, as a model step asks for one.
#[derive(Debug, Clone)]
pub struct HelperRun {
    /// The run whose step starts it.
    pub parent: u64,
    /// Its one step.
    pub step: StepSpec,
    /// The task, as what the step starts from.
    pub task: String,
    /// Who started the parent, for whom the helper runs too.
    pub controller: String,
    /// How its step works: the parent's turn limit and workspace.
    pub setup: RunSetup,
}

impl Store {
    /// Records `helper` as a run of its step alone, under the playbook of the run that starts
    /// it, and returns its summary, or `None` when that run is gone.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn start_helper_run(
        &self,
        helper: HelperRun,
    ) -> Result<Option<RunSummary>, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let parent = key(helper.parent);
            let playbook: Option<Option<String>> = transaction
                .query_row("SELECT playbook FROM runs WHERE id = ?1", [parent], |row| row.get(0))
                .optional()?;
            let Some(playbook) = playbook else {
                return Ok(None);
            };
            let name = playbook.unwrap_or_default();
            let steps = [helper.step];
            let play = steps.first().map(|step| step.name.as_str());
            let what = RunOf { name: &name, play, workflow: None, steps: &steps };
            let summary =
                insert_run(&transaction, &what, &helper.controller, &helper.task, helper.setup)?;
            transaction.execute(
                "UPDATE runs SET helper_of = ?1 WHERE id = ?2",
                params![parent, key(summary.id)],
            )?;
            transaction.commit()?;
            Ok(Some(summary))
        })
        .await
    }

    /// Whether run `id` is a helper another run's step started.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn is_helper(&self, id: u64) -> Result<bool, StateError> {
        self.run(move |connection| {
            let started_by: Option<Option<i64>> = connection
                .query_row("SELECT helper_of FROM runs WHERE id = ?1", [key(id)], |row| row.get(0))
                .optional()?;
            Ok(started_by.flatten().is_some())
        })
        .await
    }
}
