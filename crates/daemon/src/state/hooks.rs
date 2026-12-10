//! Hooks: what a workflow's runs set off when one finishes, fails or waits on a person, and
//! which hook started each run a hook started. A run started this way is recorded like any
//! other: every step pending, with no approval carried over from the run that fired the hook.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use synevyr_protocol::methods::{HookEvent, HookInfo, HookSpec, HookStart, RunSummary};

use super::columns::{action_of, action_text, event_of, event_text, key, now, unsigned};
use super::runs::{RunPlan, insert_run};
use super::workflows::workflow_info;
use super::{StateError, Store};

/// The hooks, and which hook started each run a hook started.
pub(super) const MIGRATION: &str = "
    -- A hook goes with either workflow it names. A rename moves it, as `follow_rename` does.
    CREATE TABLE hooks (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        workflow   TEXT NOT NULL REFERENCES workflows(name) ON DELETE CASCADE,
        event      TEXT NOT NULL CHECK (event IN ('finished', 'failed', 'waiting')),
        action     TEXT NOT NULL CHECK (action IN ('notify', 'run')),
        starts     TEXT REFERENCES workflows(name) ON DELETE CASCADE,
        updated_at INTEGER NOT NULL,
        CHECK ((action = 'run') = (starts IS NOT NULL))
    ) STRICT;
    CREATE INDEX hooks_by_workflow ON hooks (workflow, event);
    CREATE INDEX hooks_by_start ON hooks (starts);
    -- A run a hook started keeps the hook's number and the run that fired it, not references,
    -- so deleting the hook keeps the run's history, as a run keeps its workflow's name.
    ALTER TABLE runs ADD COLUMN hook INTEGER;
    ALTER TABLE runs ADD COLUMN hook_run INTEGER CHECK ((hook IS NULL) = (hook_run IS NULL));
";

/// What saving a hook did. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookSave {
    /// It's saved, as the store now holds it.
    Saved(HookInfo),
    /// The hook names this workflow, which isn't saved.
    NoWorkflow(String),
    /// No hook has the id the save edits.
    NotFound,
}

/// What a change to a run sets off: the hooks on it, and what a run they start begins with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firing {
    /// The run's workflow.
    pub workflow: String,
    /// Why the run failed, for a failed run.
    pub error: Option<String>,
    /// What a run a hook starts takes as its input: the last output a step of the run
    /// produced, or else why it failed, or else its own input.
    pub hand_on: String,
    /// How many hooks deep the run is: 0 for a run a person started.
    pub depth: u32,
    /// The hooks to fire, in the order they were made.
    pub hooks: Vec<HookInfo>,
}

impl Store {
    /// Every hook on `workflow`, or on every workflow, by workflow and then in the order they
    /// were made. Returns `None` when `workflow` names no workflow.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn hooks(
        &self,
        workflow: Option<String>,
    ) -> Result<Option<Vec<HookInfo>>, StateError> {
        self.run(move |connection| {
            if let Some(name) = &workflow
                && !saved(connection, name)?
            {
                return Ok(None);
            }
            let hooks = connection
                .prepare(
                    "SELECT id, workflow, event, action, starts, updated_at FROM hooks
                     WHERE ?1 IS NULL OR workflow = ?1 ORDER BY workflow, id",
                )?
                .query_map([workflow], hook_row)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(hooks.into_iter().flatten().collect()))
        })
        .await
    }

    /// Saves `hook` over the hook `id` names, or as a new hook when `id` is `None`. Each
    /// workflow it names is checked in the same transaction.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn save_hook(&self, hook: HookSpec, id: Option<u64>) -> Result<HookSave, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            for name in std::iter::once(&hook.workflow).chain(&hook.starts) {
                if !saved(&transaction, name)? {
                    return Ok(HookSave::NoWorkflow(name.clone()));
                }
            }
            let Some(id) = write_hook(&transaction, &hook, id)? else {
                return Ok(HookSave::NotFound);
            };
            let info = hook_of(&transaction, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
            transaction.commit()?;
            Ok(HookSave::Saved(info))
        })
        .await
    }

    /// Deletes hook `id`. Returns `false` when there was none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove_hook(&self, id: u64) -> Result<bool, StateError> {
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM hooks WHERE id = ?1", [key(id)])? > 0)
        })
        .await
    }

    /// What `event` on run `run` sets off, or `None` when no hook is on it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn firing(&self, run: u64, event: HookEvent) -> Result<Option<Firing>, StateError> {
        self.run(move |connection| {
            let hooks = connection
                .prepare(
                    "SELECT h.id, h.workflow, h.event, h.action, h.starts, h.updated_at
                     FROM hooks h JOIN runs r ON r.workflow = h.workflow
                     WHERE r.id = ?1 AND h.event = ?2 ORDER BY h.id",
                )?
                .query_map(params![key(run), event_text(event)], hook_row)?
                .collect::<Result<Vec<_>, _>>()?;
            let hooks: Vec<HookInfo> = hooks.into_iter().flatten().collect();
            if hooks.is_empty() {
                return Ok(None);
            }
            firing_of(connection, key(run), hooks)
        })
        .await
    }

    /// Records a new run of the workflow saved as `workflow`, started by `start`, with
    /// `input`, and returns it with the plan to drive it. It has the controller and turns of
    /// the run that fired the hook. Returns `None` when no workflow has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn start_hooked_run(
        &self,
        start: HookStart,
        workflow: String,
        input: String,
    ) -> Result<Option<(RunSummary, RunPlan)>, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let Some(workflow) = workflow_info(&transaction, &workflow)? else {
                return Ok(None);
            };
            let (controller, max_turns): (String, Option<u32>) = transaction.query_row(
                "SELECT controller, max_turns FROM runs WHERE id = ?1",
                [key(start.run)],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let mut summary = insert_run(&transaction, &workflow, &controller, &input, max_turns)?;
            transaction.execute(
                "UPDATE runs SET hook = ?2, hook_run = ?3 WHERE id = ?1",
                params![key(summary.id), key(start.hook), key(start.run)],
            )?;
            transaction.commit()?;
            summary.started_by = Some(start);
            let (id, steps) = (summary.id, workflow.steps);
            let plan = RunPlan { id, controller, steps, from: 0, input, max_turns };
            Ok(Some((summary, plan)))
        })
        .await
    }
}

/// The hook that started a run, from its `hook` and `hook_run` columns, both set or neither.
pub(super) fn started_by(hook: Option<i64>, run: Option<i64>) -> Option<HookStart> {
    Some(HookStart { hook: unsigned(hook?), run: unsigned(run?) })
}

/// Moves every hook on, or starting, the workflow `old` to `new`, before `old` is deleted.
pub(super) fn follow_rename(
    transaction: &Transaction<'_>,
    old: &str,
    new: &str,
) -> Result<(), rusqlite::Error> {
    transaction.execute("UPDATE hooks SET workflow = ?2 WHERE workflow = ?1", [old, new])?;
    transaction.execute("UPDATE hooks SET starts = ?2 WHERE starts = ?1", [old, new])?;
    Ok(())
}

fn saved(connection: &Connection, workflow: &str) -> Result<bool, rusqlite::Error> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM workflows WHERE name = ?1)",
        [workflow],
        |row| row.get(0),
    )
}

/// Writes `hook` over hook `id`, or as a new one, and returns its id, or `None` when no hook
/// has `id`.
fn write_hook(
    transaction: &Transaction<'_>,
    hook: &HookSpec,
    id: Option<u64>,
) -> Result<Option<i64>, rusqlite::Error> {
    let (event, action) = (event_text(hook.event), action_text(hook.action));
    let Some(id) = id.map(key) else {
        transaction.execute(
            "INSERT INTO hooks (workflow, event, action, starts, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![hook.workflow, event, action, hook.starts, now()],
        )?;
        return Ok(Some(transaction.last_insert_rowid()));
    };
    let changed = transaction.execute(
        "UPDATE hooks SET workflow = ?1, event = ?2, action = ?3, starts = ?4, updated_at = ?5
         WHERE id = ?6",
        params![hook.workflow, event, action, hook.starts, now(), id],
    )?;
    Ok((changed > 0).then_some(id))
}

fn hook_of(connection: &Connection, id: i64) -> Result<Option<HookInfo>, rusqlite::Error> {
    let found = connection
        .query_row(
            "SELECT id, workflow, event, action, starts, updated_at FROM hooks WHERE id = ?1",
            [id],
            hook_row,
        )
        .optional()?;
    Ok(found.flatten())
}

/// A hook from a row of `id, workflow, event, action, starts, updated_at`, or `None` when its
/// event is one this build doesn't know.
fn hook_row(row: &Row<'_>) -> Result<Option<HookInfo>, rusqlite::Error> {
    let Some(event) = event_of(&row.get::<_, String>(2)?) else {
        return Ok(None);
    };
    let hook = HookSpec {
        workflow: row.get(1)?,
        event,
        action: action_of(&row.get::<_, String>(3)?),
        starts: row.get(4)?,
    };
    Ok(Some(HookInfo { id: unsigned(row.get(0)?), hook, updated_at: unsigned(row.get(5)?) }))
}

/// What run `run` hands on to the `hooks` it fires, and how deep in a chain of hooks it is.
fn firing_of(
    connection: &Connection,
    run: i64,
    hooks: Vec<HookInfo>,
) -> Result<Option<Firing>, rusqlite::Error> {
    let Some((workflow, error, input)) = connection
        .query_row("SELECT workflow, error, input FROM runs WHERE id = ?1", [run], |row| {
            Ok((row.get(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, String>(2)?))
        })
        .optional()?
    else {
        return Ok(None);
    };
    let output: Option<String> = connection
        .query_row(
            "SELECT output FROM run_steps WHERE run = ?1 AND status = 'done' AND output != ''
             ORDER BY position DESC LIMIT 1",
            [run],
            |row| row.get(0),
        )
        .optional()?;
    let hand_on = output.or_else(|| error.clone()).unwrap_or(input);
    // Each run a hook started names an earlier run, so the chain always ends.
    let depth: i64 = connection.query_row(
        "WITH RECURSIVE chain (id, depth) AS (
             SELECT ?1, 0
             UNION ALL
             SELECT r.hook_run, c.depth + 1 FROM runs r JOIN chain c ON r.id = c.id
             WHERE r.hook_run IS NOT NULL AND r.hook_run < r.id
         )
         SELECT MAX(depth) FROM chain",
        [run],
        |row| row.get(0),
    )?;
    let depth = u32::try_from(depth).unwrap_or(u32::MAX);
    Ok(Some(Firing { workflow, error, hand_on, depth, hooks }))
}
