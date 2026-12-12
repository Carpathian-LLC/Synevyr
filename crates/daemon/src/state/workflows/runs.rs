//! A workflow's run as the store records it: started with no steps, then given a step for
//! each box it reaches and each path a person is asked about, and the run each playbook's box
//! starts.

use rusqlite::params;
use synevyr_protocol::methods::{RunSummary, WorkflowSpec};

use super::workflow_info;
use crate::state::columns::{key, position_of};
use crate::state::runs::{RunOf, RunSetup, StepSpec, insert_run, insert_step};
use crate::state::{StateError, Store};

impl Store {
    /// Records a run of the workflow called `name` in the workspace `setup` names, with no
    /// steps yet, and returns its summary with the workflow as saved now, so an edit made
    /// since never changes the run. `None` when the workspace holds no such workflow.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn start_workflow_run(
        &self,
        name: &str,
        controller: &str,
        input: &str,
        setup: RunSetup,
    ) -> Result<Option<(RunSummary, WorkflowSpec)>, StateError> {
        let (name, controller, input) = (name.to_owned(), controller.to_owned(), input.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let Some(workspace) = setup.workspace else {
                return Ok(None);
            };
            let Some(info) = workflow_info(&transaction, key(workspace), &name)? else {
                return Ok(None);
            };
            let what = RunOf { name: "", play: None, workflow: Some(&name), steps: &[] };
            let summary = insert_run(&transaction, &what, &controller, &input, setup)?;
            transaction.commit()?;
            Ok(Some((summary, info.workflow)))
        })
        .await
    }

    /// Adds `step` to the end of run `id`, pending, as a step of the workflow's box `at`, and
    /// returns its position.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn add_step(&self, id: u64, at: u32, step: StepSpec) -> Result<usize, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let position: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM run_steps WHERE run = ?1",
                [key(id)],
                |row| row.get(0),
            )?;
            insert_step(&transaction, key(id), position, &step)?;
            transaction.execute(
                "UPDATE run_steps SET box = ?3 WHERE run = ?1 AND position = ?2",
                params![key(id), position, at],
            )?;
            transaction.commit()?;
            Ok(position_of(position))
        })
        .await
    }

    /// Records that step `position` of run `id` started the run `started` for its playbook.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_started_run(
        &self,
        id: u64,
        position: usize,
        started: u64,
    ) -> Result<(), StateError> {
        self.run(move |connection| {
            connection
                .execute(
                    "UPDATE run_steps SET started_run = ?3 WHERE run = ?1 AND position = ?2",
                    params![key(id), key(position), key(started)],
                )
                .map(drop)
        })
        .await
    }
}
