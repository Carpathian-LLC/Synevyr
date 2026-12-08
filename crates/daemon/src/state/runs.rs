//! The record of every run: where it stands, and what each step did with which model.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, params};
use synevyr_protocol::methods::{
    RunInfo, RunStatus, RunStepInfo, RunSummary, StepSpec, StepStatus, WorkflowInfo,
};

use super::columns::{
    key, kind_of, kind_text, now, position_of, run_of, run_text, step_of_text, step_text, unsigned,
};
use super::tools::{calls_of_run, stop_calls};
use super::workflows::{spec_row, workflow_info};
use super::{StateError, Store};

/// How many of the newest runs `run.list` returns. Every run waiting for approval comes too,
/// however old, so none drops out of sight.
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

/// A run for the engine to drive, from one step on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunPlan {
    /// The run's number.
    pub id: u64,
    /// The client that started it.
    pub controller: String,
    /// Every step of the run, in order.
    pub steps: Vec<StepSpec>,
    /// The position of the step to start at.
    pub from: usize,
    /// That step's input.
    pub input: String,
}

/// Selects a run's summary; callers add the WHERE clause.
pub(super) const SUMMARY: &str =
    "SELECT id, workflow, controller, status, error, started_at, finished_at,
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id AND s.status = 'done'),
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id)
    FROM runs";

impl Store {
    /// Records a new run of the workflow saved as `workflow`, with every step pending, and
    /// returns the run and its steps. Reads the workflow in the same transaction, so a rename
    /// or a removal since the caller last read it can't start a run of steps no workflow holds.
    /// Returns `None` when no workflow has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn start_run_of(
        &self,
        workflow: &str,
        controller: &str,
        input: &str,
    ) -> Result<Option<(RunSummary, Vec<StepSpec>)>, StateError> {
        let (workflow, controller, input) =
            (workflow.to_owned(), controller.to_owned(), input.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let Some(workflow) = workflow_info(&transaction, &workflow)? else {
                return Ok(None);
            };
            let summary = insert_run(&transaction, &workflow, &controller, &input)?;
            transaction.commit()?;
            Ok(Some((summary, workflow.steps)))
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

    /// The playbook step `position` of run `id` takes on, or `None` for none. A playbook
    /// renamed since the run started is named by its new name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or has no such step.
    pub async fn step_playbook(
        &self,
        id: u64,
        position: usize,
    ) -> Result<Option<String>, StateError> {
        self.run(move |connection| {
            connection.query_row(
                "SELECT playbook FROM run_steps WHERE run = ?1 AND position = ?2",
                params![key(id), key(position)],
                |row| row.get(0),
            )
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
            let mut steps: Vec<RunStepInfo> = connection
                .prepare(
                    "SELECT name, kind, requested_model, status, provider, model, output, error,
                     started_at, finished_at, playbook FROM run_steps WHERE run = ?1
                     ORDER BY position",
                )?
                .query_map([key(id)], step_of)?
                .collect::<Result<_, _>>()?;
            let mut calls = calls_of_run(connection, key(id))?;
            for (position, step) in steps.iter_mut().enumerate() {
                step.calls = calls.remove(&position).unwrap_or_default();
            }
            Ok(Some(RunInfo { summary, input, steps }))
        })
        .await
    }

    /// The most recent runs, newest first, of `workflow` or of every workflow, with every
    /// older run of theirs still waiting for approval.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn runs(&self, workflow: Option<String>) -> Result<Vec<RunSummary>, StateError> {
        self.run(move |connection| {
            let sql = format!(
                "{SUMMARY} WHERE (?1 IS NULL OR workflow = ?1) AND (status = 'waiting' OR id IN
                 (SELECT id FROM runs WHERE ?1 IS NULL OR workflow = ?1
                  ORDER BY id DESC LIMIT {RUN_LIST_LIMIT}))
                 ORDER BY id DESC"
            );
            connection.prepare(&sql)?.query_map([workflow], summary_row)?.collect()
        })
        .await
    }

    /// Every run waiting for approval, oldest first, for the engine to pick back up when the
    /// daemon starts. Each starts at its waiting step, whose input is the text it waits on:
    /// what the step before it produced, or the run's input when the approval comes first.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn waiting_runs(&self) -> Result<Vec<RunPlan>, StateError> {
        self.run(|connection| {
            let waiting: Vec<(i64, String, i64, String)> = connection
                .prepare(
                    "SELECT r.id, r.controller, s.position, COALESCE((SELECT b.output
                     FROM run_steps b WHERE b.run = r.id AND b.position = s.position - 1), r.input)
                     FROM runs r JOIN run_steps s ON s.run = r.id AND s.status = 'waiting'
                     WHERE r.status = 'waiting' ORDER BY r.id",
                )?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
                .collect::<Result<_, _>>()?;
            waiting
                .into_iter()
                .map(|(id, controller, from, input)| {
                    let steps = specs_of(connection, id)?;
                    let from = position_of(from);
                    Ok(RunPlan { id: unsigned(id), controller, steps, from, input })
                })
                .collect()
        })
        .await
    }
}

/// Marks every run a stopped daemon left in the middle of a step as failed, since a reply
/// can't be picked back up. A run waiting for approval stays waiting for the engine to pick
/// back up, unless nothing in it waits any more: its approval was rejected as the daemon
/// stopped, before the run was ended.
///
/// # Errors
///
/// Fails when the store can't be written.
pub(super) fn end_interrupted_runs(connection: &Connection) -> Result<(), rusqlite::Error> {
    let ids: Vec<i64> = connection
        .prepare(
            "SELECT id FROM runs WHERE status = 'running' OR (status = 'waiting' AND NOT EXISTS
             (SELECT 1 FROM run_steps s WHERE s.run = runs.id AND s.status = 'waiting'))",
        )?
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
    stop_calls(connection, id)?;
    connection.execute(
        "UPDATE runs SET status = ?2, error = ?3, finished_at = ?4 WHERE id = ?1",
        params![id, run_text(status), error, now],
    )?;
    Ok(())
}

/// Records a run of `workflow` with every step pending, and returns its summary.
fn insert_run(
    connection: &Connection,
    workflow: &WorkflowInfo,
    controller: &str,
    input: &str,
) -> Result<RunSummary, rusqlite::Error> {
    connection.execute(
        "INSERT INTO runs (workflow, controller, input, status, started_at)
         VALUES (?1, ?2, ?3, 'running', ?4)",
        params![workflow.name, controller, input, now()],
    )?;
    let id = connection.last_insert_rowid();
    for (position, step) in (0_i64..).zip(&workflow.steps) {
        connection.execute(
            "INSERT INTO run_steps (run, position, name, kind, requested_model, instruction,
             playbook, status, output)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', '')",
            params![
                id,
                position,
                step.name,
                kind_text(step.kind),
                step.model,
                step.instruction,
                step.playbook
            ],
        )?;
    }
    summary_of(connection, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// The steps of run `id` as its workflow had them when the run started.
fn specs_of(connection: &Connection, id: i64) -> Result<Vec<StepSpec>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT name, kind, requested_model, instruction, playbook FROM run_steps
             WHERE run = ?1 ORDER BY position",
        )?
        .query_map([id], spec_row)?
        .collect()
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
        calls: Vec::new(),
        playbook: row.get(10)?,
    })
}
