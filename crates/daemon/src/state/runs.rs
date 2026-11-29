//! The record of every run: where it stands, and what each step did with which model.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, params};
use synevyr_protocol::methods::{
    RunInfo, RunStatus, RunStepInfo, RunSummary, StepStatus, WorkflowInfo,
};

use super::columns::{
    key, kind_of, kind_text, now, run_of, run_text, step_of_text, step_text, unsigned,
};
use super::{StateError, Store};

/// How many runs `run.list` returns.
const RUN_LIST_LIMIT: u32 = 100;

/// Why a run that was going when the daemon stopped is marked failed.
pub const INTERRUPTED: &str = "Synevyr stopped while this run was going.";

/// How one step ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepResult {
    /// `Done` or `Failed`.
    pub status: StepStatus,
    /// The provider that answered, for a model step.
    pub provider: Option<String>,
    /// The model that answered, for a model step.
    pub model: Option<String>,
    /// What the step produced.
    pub output: String,
    /// Why it failed.
    pub error: Option<String>,
}

/// Selects a run's summary; callers add the WHERE clause.
pub(super) const SUMMARY: &str =
    "SELECT id, workflow, controller, status, error, started_at, finished_at,
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id AND s.status = 'done'),
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id)
    FROM runs";

impl Store {
    /// Records a new run of `workflow` with every step pending, and returns it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn start_run(
        &self,
        workflow: &WorkflowInfo,
        controller: &str,
        input: &str,
    ) -> Result<RunSummary, StateError> {
        let (workflow, controller, input) =
            (workflow.clone(), controller.to_owned(), input.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO runs (workflow, controller, input, status, started_at)
                 VALUES (?1, ?2, ?3, 'running', ?4)",
                params![workflow.name, controller, input, now()],
            )?;
            let id = transaction.last_insert_rowid();
            for (position, step) in (0_i64..).zip(&workflow.steps) {
                transaction.execute(
                    "INSERT INTO run_steps (run, position, name, kind, requested_model, status,
                     output) VALUES (?1, ?2, ?3, ?4, ?5, 'pending', '')",
                    params![id, position, step.name, kind_text(step.kind), step.model],
                )?;
            }
            let summary = summary_of(&transaction, id)?;
            transaction.commit()?;
            summary.ok_or(rusqlite::Error::QueryReturnedNoRows)
        })
        .await
    }

    /// Marks step `position` of run `id` as started, `Running` or `Waiting`, and the run with
    /// it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn begin_step(
        &self,
        id: u64,
        position: usize,
        status: StepStatus,
    ) -> Result<(), StateError> {
        let run_status = if status == StepStatus::Waiting { "waiting" } else { "running" };
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE run_steps SET status = ?3, started_at = ?4 WHERE run = ?1 AND position = ?2",
                params![key(id), key(position), step_text(status), now()],
            )?;
            transaction.execute(
                "UPDATE runs SET status = ?2 WHERE id = ?1",
                params![key(id), run_status],
            )?;
            transaction.commit()
        })
        .await
    }

    /// Records how step `position` of run `id` ended. A step that finished sets a waiting run
    /// back to running; a failed one leaves the run for [`Self::finish_run`] to end.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn end_step(
        &self,
        id: u64,
        position: usize,
        result: StepResult,
    ) -> Result<(), StateError> {
        let resumes = result.status == StepStatus::Done;
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE run_steps SET status = ?3, provider = ?4, model = ?5, output = ?6,
                 error = ?7, finished_at = ?8 WHERE run = ?1 AND position = ?2",
                params![
                    key(id),
                    key(position),
                    step_text(result.status),
                    result.provider,
                    result.model,
                    result.output,
                    result.error,
                    now()
                ],
            )?;
            if resumes {
                transaction.execute(
                    "UPDATE runs SET status = 'running' WHERE id = ?1 AND status = 'waiting'",
                    [key(id)],
                )?;
            }
            transaction.commit()
        })
        .await
    }

    /// Ends run `id` with `status`, and skips every step it never reached.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn finish_run(
        &self,
        id: u64,
        status: RunStatus,
        error: Option<String>,
    ) -> Result<(), StateError> {
        self.run(move |connection| finish(connection, key(id), status, error.as_deref())).await
    }

    /// One run with every step, or `None` when there is no run with that number.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn run_info(&self, id: u64) -> Result<Option<RunInfo>, StateError> {
        self.run(move |connection| {
            let Some(summary) = summary_of(connection, key(id))? else {
                return Ok(None);
            };
            let input =
                connection.query_row("SELECT input FROM runs WHERE id = ?1", [key(id)], |row| {
                    row.get(0)
                })?;
            let steps = connection
                .prepare(
                    "SELECT name, kind, requested_model, status, provider, model, output, error,
                     started_at, finished_at FROM run_steps WHERE run = ?1 ORDER BY position",
                )?
                .query_map([key(id)], step_of)?
                .collect::<Result<_, _>>()?;
            Ok(Some(RunInfo { summary, input, steps }))
        })
        .await
    }

    /// The most recent runs, newest first, of `workflow` or of every workflow.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn runs(&self, workflow: Option<String>) -> Result<Vec<RunSummary>, StateError> {
        self.run(move |connection| {
            let sql = format!(
                "{SUMMARY} WHERE ?1 IS NULL OR workflow = ?1 ORDER BY id DESC LIMIT {RUN_LIST_LIMIT}"
            );
            connection.prepare(&sql)?.query_map([workflow], summary_row)?.collect()
        })
        .await
    }
}

/// Marks every run left running or waiting by a daemon that stopped as failed, since nothing
/// is driving it any more.
///
/// # Errors
///
/// Fails when the store can't be written.
pub(super) fn end_interrupted_runs(connection: &Connection) -> Result<(), rusqlite::Error> {
    let ids: Vec<i64> = connection
        .prepare("SELECT id FROM runs WHERE status IN ('running', 'waiting')")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for id in ids {
        finish(connection, id, RunStatus::Failed, Some(INTERRUPTED))?;
    }
    Ok(())
}

fn finish(
    connection: &Connection,
    id: i64,
    status: RunStatus,
    error: Option<&str>,
) -> Result<(), rusqlite::Error> {
    let now = now();
    connection.execute(
        "UPDATE run_steps SET status = 'failed', error = COALESCE(error, ?2), finished_at = ?3
         WHERE run = ?1 AND status IN ('running', 'waiting')",
        params![id, error, now],
    )?;
    connection.execute(
        "UPDATE run_steps SET status = 'skipped' WHERE run = ?1 AND status = 'pending'",
        [id],
    )?;
    connection.execute(
        "UPDATE runs SET status = ?2, error = ?3, finished_at = ?4 WHERE id = ?1",
        params![id, run_text(status), error, now],
    )?;
    Ok(())
}

fn summary_of(connection: &Connection, id: i64) -> Result<Option<RunSummary>, rusqlite::Error> {
    connection.query_row(&format!("{SUMMARY} WHERE id = ?1"), [id], summary_row).optional()
}

pub(super) fn summary_row(row: &Row<'_>) -> Result<RunSummary, rusqlite::Error> {
    Ok(RunSummary {
        id: unsigned(row.get(0)?),
        workflow: row.get(1)?,
        controller: row.get(2)?,
        status: run_of(&row.get::<_, String>(3)?),
        error: row.get(4)?,
        started_at: unsigned(row.get(5)?),
        finished_at: row.get::<_, Option<i64>>(6)?.map(unsigned),
        steps_done: u32::try_from(row.get::<_, i64>(7)?).unwrap_or(u32::MAX),
        steps_total: u32::try_from(row.get::<_, i64>(8)?).unwrap_or(u32::MAX),
    })
}

fn step_of(row: &Row<'_>) -> Result<RunStepInfo, rusqlite::Error> {
    Ok(RunStepInfo {
        name: row.get(0)?,
        kind: kind_of(&row.get::<_, String>(1)?),
        requested_model: row.get(2)?,
        status: step_of_text(&row.get::<_, String>(3)?),
        provider: row.get(4)?,
        model: row.get(5)?,
        output: row.get(6)?,
        error: row.get(7)?,
        started_at: row.get::<_, Option<i64>>(8)?.map(unsigned),
        finished_at: row.get::<_, Option<i64>>(9)?.map(unsigned),
    })
}
