//! The record of every run: where it stands, and what each step did with which model.

mod forget;
pub(super) mod helpers;
mod rows;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, params};
use synevyr_protocol::methods::{
    RunInfo, RunStatus, RunStepInfo, RunSummary, StepKind, StepStatus,
};

use super::columns::{key, now, position_of, run_text, step_text, unsigned};
use super::tools::{calls_of_run, stop_calls};
use super::{StateError, Store};
pub use forget::Deleted;
pub(super) use forget::{forget_runs, forget_runs_without_workspace};
pub use helpers::HelperRun;
pub(super) use rows::{RunOf, SUMMARY, insert_run, insert_step, summary_of, summary_row};
use rows::{spec_row, step_of};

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

/// One step of a run, as a Play of the playbook run turned out when the run started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepSpec {
    /// The Play's name.
    pub name: String,
    /// A model step or a wait for approval.
    pub kind: StepKind,
    /// The model it asks for as `provider/model`, or `None` for the playbook's model or the
    /// only one configured.
    pub model: Option<String>,
    /// What the model is told to do. Empty for an approval.
    pub instruction: String,
    /// The playbook whose tools, skills and memories the step takes on.
    pub playbook: Option<String>,
    /// Whether it goes without stopping: an approval passes on its own, and a model step runs
    /// every tool call without asking.
    pub automatic: bool,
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
    /// How its model steps work.
    pub setup: RunSetup,
}

/// How a run's model steps work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunSetup {
    /// How many turns each model step may take toward its goal, or `None` to answer each step
    /// once.
    pub max_turns: Option<u32>,
    /// The workspace whose folder its model steps' file and code tools reach, or `None` for
    /// none.
    pub workspace: Option<u64>,
}

impl Store {
    /// Marks step `position` of run `id` as started, `Running` or `Waiting`, and the run with
    /// it: waiting while any of its steps waits, which a workflow's run going down two paths
    /// at once can do, and running otherwise.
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
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE run_steps SET status = ?3, started_at = ?4 WHERE run = ?1 AND position = ?2",
                params![key(id), key(position), step_text(status), now()],
            )?;
            transaction.execute(
                "UPDATE runs SET status = CASE WHEN EXISTS (SELECT 1 FROM run_steps
                 WHERE run = ?1 AND status = 'waiting') THEN 'waiting' ELSE 'running' END
                 WHERE id = ?1",
                [key(id)],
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
    /// back to running, once none of its steps waits; a failed one leaves the run for
    /// [`Self::finish_run`] to end.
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
                    "UPDATE runs SET status = 'running' WHERE id = ?1 AND status = 'waiting'
                     AND NOT EXISTS (SELECT 1 FROM run_steps WHERE run = ?1
                     AND status = 'waiting')",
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

    /// What run `id`'s first step worked on, or `None` when there is no run with that number.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn run_input(&self, id: u64) -> Result<Option<String>, StateError> {
        self.run(move |connection| input_of(connection, key(id)).optional()).await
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
            let input = input_of(connection, key(id))?;
            let mut steps: Vec<RunStepInfo> = connection
                .prepare(
                    "SELECT name, kind, requested_model, status, provider, model, output, error,
                     started_at, finished_at, playbook, goal_verdict, goal_reason, automatic,
                     started_run, box FROM run_steps WHERE run = ?1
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

    /// The most recent runs, newest first, of `playbook` or of every playbook, in `workspace`
    /// or in any, with every older run of theirs still waiting for approval.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn runs(
        &self,
        playbook: Option<String>,
        workspace: Option<u64>,
    ) -> Result<Vec<RunSummary>, StateError> {
        let workspace = workspace.map(key);
        self.run(move |connection| {
            let chosen = "(?1 IS NULL OR playbook = ?1) AND (?2 IS NULL OR workspace = ?2)";
            let sql = format!(
                "{SUMMARY} WHERE {chosen}
                 AND (status = 'waiting' OR id IN (SELECT id FROM runs WHERE {chosen}
                  ORDER BY id DESC LIMIT {RUN_LIST_LIMIT}))
                 ORDER BY id DESC"
            );
            connection
                .prepare(&sql)?
                .query_map(params![playbook, workspace], summary_row)?
                .collect()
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
            let waiting: Vec<(i64, String, i64, String, RunSetup)> = connection
                .prepare(
                    "SELECT r.id, r.controller, s.position, COALESCE((SELECT b.output
                     FROM run_steps b WHERE b.run = r.id AND b.position = s.position - 1), r.input),
                     r.max_turns, r.workspace
                     FROM runs r JOIN run_steps s ON s.run = r.id AND s.status = 'waiting'
                     WHERE r.status = 'waiting' ORDER BY r.id",
                )?
                .query_map([], |row| {
                    let setup = setup_at(row, 4)?;
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, setup))
                })?
                .collect::<Result<_, _>>()?;
            waiting
                .into_iter()
                .map(|(id, controller, from, input, setup)| {
                    let steps = specs_of(connection, id)?;
                    let from = position_of(from);
                    Ok(RunPlan { id: unsigned(id), controller, steps, from, input, setup })
                })
                .collect()
        })
        .await
    }
}

/// What run `id`'s first step worked on.
fn input_of(connection: &Connection, id: i64) -> Result<String, rusqlite::Error> {
    connection.query_row("SELECT input FROM runs WHERE id = ?1", [id], |row| row.get(0))
}

/// Tidies the runs as the store opens: ends those a stopped daemon interrupted, then deletes
/// those with no workspace.
///
/// # Errors
///
/// Fails when the store can't be written.
pub(super) fn tidy_runs(connection: &mut Connection) -> Result<(), rusqlite::Error> {
    end_interrupted_runs(connection)?;
    forget_runs_without_workspace(connection)
}

/// Marks every run a stopped daemon left in the middle of a step as failed, since a reply
/// can't be picked back up. A run waiting for approval stays waiting for the engine to pick
/// back up, unless one of these holds, and then it fails too:
/// - nothing in it waits any more, since its approval was rejected as the daemon stopped;
/// - it has no workspace, so no list shows it;
/// - it belongs to a workflow: a workflow's run, or a run one of its boxes started;
/// - it's a helper, since its parent was mid-step and failed, so no one reads its answer.
///
/// # Errors
///
/// Fails when the store can't be written.
fn end_interrupted_runs(connection: &Connection) -> Result<(), rusqlite::Error> {
    let ids: Vec<i64> = connection
        .prepare(
            "SELECT id FROM runs WHERE status = 'running' OR (status = 'waiting' AND (
             workspace IS NULL OR workflow IS NOT NULL OR helper_of IS NOT NULL
             OR id IN (SELECT started_run FROM run_steps WHERE started_run IS NOT NULL)
             OR NOT EXISTS (SELECT 1 FROM run_steps s WHERE s.run = runs.id
             AND s.status = 'waiting')))",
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

/// The [`RunSetup`] in a row's `max_turns` and `workspace` columns, from column `at` on.
pub(super) fn setup_at(row: &rusqlite::Row<'_>, at: usize) -> Result<RunSetup, rusqlite::Error> {
    let workspace: Option<i64> = row.get(at + 1)?;
    Ok(RunSetup { max_turns: row.get(at)?, workspace: workspace.map(unsigned) })
}

/// The steps of run `id` as its Plays had them when the run started.
fn specs_of(connection: &Connection, id: i64) -> Result<Vec<StepSpec>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT name, kind, requested_model, instruction, playbook, automatic FROM run_steps
             WHERE run = ?1 ORDER BY position",
        )?
        .query_map([id], spec_row)?
        .collect()
}
