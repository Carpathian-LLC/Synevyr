//! How a run and its steps are read out of their rows.

use rusqlite::{Connection, OptionalExtension, Row};
use synevyr_protocol::methods::{RunStepInfo, RunSummary};

use crate::state::columns::{kind_of, run_of, step_of_text, unsigned};
use crate::state::goal_checks::check_of;
use crate::state::hooks::started_by;

/// Selects a run's summary; callers add the WHERE clause.
pub(in crate::state) const SUMMARY: &str =
    "SELECT id, workflow, controller, status, error, started_at, finished_at,
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id AND s.status = 'done'),
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id),
        hook, hook_run
    FROM runs";

/// The summary of run `id`, or `None` when there's no such run.
pub(super) fn summary_of(
    connection: &Connection,
    id: i64,
) -> Result<Option<RunSummary>, rusqlite::Error> {
    connection.query_row(&format!("{SUMMARY} WHERE id = ?1"), [id], summary_row).optional()
}

/// A run's summary from a row [`SUMMARY`] selected.
pub(in crate::state) fn summary_row(row: &Row<'_>) -> Result<RunSummary, rusqlite::Error> {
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
        started_by: started_by(row.get(9)?, row.get(10)?),
    })
}

/// A step of a run, without its calls, from its row in `run_steps`.
pub(super) fn step_of(row: &Row<'_>) -> Result<RunStepInfo, rusqlite::Error> {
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
        goal_check: check_of(row.get(11)?, row.get(12)?),
    })
}
