//! How a run and its steps are written to their rows and read back out.

use rusqlite::{Connection, OptionalExtension, Row, params};
use synevyr_protocol::methods::{RunStepInfo, RunSummary};

use super::{RunSetup, StepSpec};
use crate::state::columns::{key, kind_of, kind_text, now, run_of, step_of_text, unsigned};
use crate::state::goal_checks::check_of;

/// What a new run runs: a whole playbook, one Play of a playbook, or a workflow.
pub(in crate::state) struct RunOf<'a> {
    /// The playbook's name, empty for a workflow.
    pub name: &'a str,
    /// The one Play it runs, when it runs one.
    pub play: Option<&'a str>,
    /// The workflow it runs, when it runs one.
    pub workflow: Option<&'a str>,
    /// Its steps, in order. A workflow's run adds each as it reaches it.
    pub steps: &'a [StepSpec],
}

/// Selects a run's summary; callers add the WHERE clause.
pub(in crate::state) const SUMMARY: &str =
    "SELECT id, playbook, controller, status, error, started_at, finished_at,
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id AND s.status = 'done'),
        (SELECT COUNT(*) FROM run_steps s WHERE s.run = runs.id),
        play, workflow
    FROM runs";

/// The summary of run `id`, or `None` when there's no such run.
pub(in crate::state) fn summary_of(
    connection: &Connection,
    id: i64,
) -> Result<Option<RunSummary>, rusqlite::Error> {
    connection.query_row(&format!("{SUMMARY} WHERE id = ?1"), [id], summary_row).optional()
}

/// A run's summary from a row [`SUMMARY`] selected.
pub(in crate::state) fn summary_row(row: &Row<'_>) -> Result<RunSummary, rusqlite::Error> {
    Ok(RunSummary {
        id: unsigned(row.get(0)?),
        playbook: row.get(1)?,
        workflow: row.get(10)?,
        play: row.get(9)?,
        controller: row.get(2)?,
        status: run_of(&row.get::<_, String>(3)?),
        error: row.get(4)?,
        started_at: unsigned(row.get(5)?),
        finished_at: row.get::<_, Option<i64>>(6)?.map(unsigned),
        steps_done: u32::try_from(row.get::<_, i64>(7)?).unwrap_or(u32::MAX),
        steps_total: u32::try_from(row.get::<_, i64>(8)?).unwrap_or(u32::MAX),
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
        automatic: row.get(13)?,
        run: row.get::<_, Option<i64>>(14)?.map(unsigned),
        workflow_box: row.get(15)?,
    })
}

/// A step read as its name, kind, model, instruction, playbook and whether it is automatic,
/// in that order.
pub(super) fn spec_row(row: &Row<'_>) -> Result<StepSpec, rusqlite::Error> {
    Ok(StepSpec {
        name: row.get(0)?,
        kind: kind_of(&row.get::<_, String>(1)?),
        model: row.get(2)?,
        instruction: row.get(3)?,
        playbook: row.get(4)?,
        automatic: row.get(5)?,
    })
}

/// Records a run of `what` with every step pending, and returns its summary.
pub(in crate::state) fn insert_run(
    connection: &Connection,
    what: &RunOf<'_>,
    controller: &str,
    input: &str,
    setup: RunSetup,
) -> Result<RunSummary, rusqlite::Error> {
    connection.execute(
        "INSERT INTO runs (playbook, controller, input, status, started_at, max_turns, workspace,
         play, workflow)
         VALUES (?1, ?2, ?3, 'running', ?4, ?5, ?6, ?7, ?8)",
        params![
            what.name,
            controller,
            input,
            now(),
            setup.max_turns,
            setup.workspace.map(key),
            what.play,
            what.workflow
        ],
    )?;
    let id = connection.last_insert_rowid();
    for (position, step) in (0_i64..).zip(what.steps) {
        insert_step(connection, id, position, step)?;
    }
    summary_of(connection, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// Records `step` as step `position` of run `id`, pending.
pub(in crate::state) fn insert_step(
    connection: &Connection,
    id: i64,
    position: i64,
    step: &StepSpec,
) -> Result<(), rusqlite::Error> {
    connection.execute(
        "INSERT INTO run_steps (run, position, name, kind, requested_model, instruction,
         playbook, automatic, status, output)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', '')",
        params![
            id,
            position,
            step.name,
            kind_text(step.kind),
            step.model,
            step.instruction,
            step.playbook,
            step.automatic
        ],
    )?;
    Ok(())
}
