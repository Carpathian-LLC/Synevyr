//! Each playbook's Plays, in order, and the run a playbook or one of its Plays starts. A run
//! takes its steps from the Plays when it starts, so an edit made since never changes a run
//! that's going.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, Transaction, params};
use synevyr_protocol::methods::{PlayKind, PlaySpec, RunPlaybookParams, RunSummary, StepKind};

use super::runs::{RunOf, RunSetup, StepSpec, insert_run};
use super::{StateError, Store};

/// The most Plays a playbook holds.
pub const MAX_PLAYS: usize = 50;

/// The Plays table, and the columns that say what a run ran when it isn't a workflow.
pub(super) const MIGRATION: &str = "
    -- A Play that runs another playbook follows its rename, and holds it back from being
    -- deleted.
    CREATE TABLE plays (
        playbook     TEXT NOT NULL
                     REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        position     INTEGER NOT NULL CHECK (position >= 0),
        name         TEXT NOT NULL,
        kind         TEXT NOT NULL CHECK (kind IN ('model', 'approval', 'playbook')),
        instructions TEXT NOT NULL,
        runs         TEXT REFERENCES playbooks(name) ON UPDATE CASCADE,
        PRIMARY KEY (playbook, position),
        UNIQUE (playbook, name),
        CHECK ((kind = 'playbook') = (runs IS NOT NULL))
    ) STRICT;
    CREATE INDEX plays_by_target ON plays (runs);
    ALTER TABLE runs ADD COLUMN source TEXT NOT NULL DEFAULT 'workflow'
        CHECK (source IN ('workflow', 'playbook'));
    ALTER TABLE runs ADD COLUMN play TEXT;
";

/// Lets a Play and a run's step be a review. Only the kind checks loosen, so both tables are
/// edited in place, the way SQLite's ALTER TABLE page describes for a CHECK change that every
/// row still meets. A rebuild of `run_steps` would cascade its deletes into the tables that
/// point at it.
pub(super) const REVIEW_MIGRATION: &str = "
    PRAGMA writable_schema = ON;
    UPDATE sqlite_schema
    SET sql = replace(sql, 'CHECK (kind IN (''model'', ''approval''))',
                      'CHECK (kind IN (''model'', ''approval'', ''review''))')
    WHERE type = 'table' AND name IN ('plays', 'run_steps');
    PRAGMA writable_schema = RESET;
";

/// Plays that run automatically, and the end of the Play that ran another playbook, since
/// workflows chain playbooks now. Each such Play becomes a model Play, in its place and under
/// its name, told to do what the other playbook's model Plays do, in order.
pub(super) const AUTOMATIC_MIGRATION: &str = "
    CREATE TABLE plays_kept (
        playbook     TEXT NOT NULL
                     REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        position     INTEGER NOT NULL CHECK (position >= 0),
        name         TEXT NOT NULL,
        kind         TEXT NOT NULL CHECK (kind IN ('model', 'approval')),
        instructions TEXT NOT NULL,
        -- 1 when every run goes through the Play without stopping.
        automatic    INTEGER NOT NULL DEFAULT 0 CHECK (automatic IN (0, 1)),
        PRIMARY KEY (playbook, position),
        UNIQUE (playbook, name)
    ) STRICT;
    INSERT INTO plays_kept (playbook, position, name, kind, instructions)
        SELECT playbook, position, name, kind, instructions FROM plays
        WHERE kind <> 'playbook';
    INSERT INTO plays_kept (playbook, position, name, kind, instructions)
        SELECT p.playbook, p.position, p.name, 'model',
            'Do what the ' || p.runs || ' playbook does' || COALESCE(', in order:' || char(10)
                || (SELECT group_concat('- ' || t.instructions, char(10) ORDER BY t.position)
                    FROM plays t WHERE t.playbook = p.runs AND t.kind = 'model'), '.')
        FROM plays p WHERE p.kind = 'playbook';
    DROP TABLE plays;
    ALTER TABLE plays_kept RENAME TO plays;
    -- 1 when the step went without stopping: an approval passed on its own, or a model step
    -- ran every tool call without asking.
    ALTER TABLE run_steps ADD COLUMN automatic INTEGER NOT NULL DEFAULT 0
        CHECK (automatic IN (0, 1));
    -- 1 when the call ran because its step runs automatically. A call has at most one grant.
    ALTER TABLE step_calls ADD COLUMN grant_automatic INTEGER NOT NULL DEFAULT 0
        CHECK (grant_automatic = 0 OR (grant_automatic = 1 AND grant_playbook IS NULL
            AND grant_call IS NULL AND grant_auto = 0));
";

/// What starting a run of a playbook did. A run that doesn't start changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayStart {
    /// The run is recorded with every step pending: its summary, and its steps in order.
    Started(Box<RunSummary>, Vec<StepSpec>),
    /// No playbook has the name.
    NoPlaybook,
    /// The playbook has no Play by the name asked for.
    NoPlay,
    /// The playbook has no Play by the name at this index of the Plays asked to run
    /// automatically.
    NoAutomatic(usize),
    /// The Plays come to no step, since the playbook has none.
    NoPlays,
}

impl Store {
    /// Records a run of the playbook `params` names, or of its one Play `params` names, with
    /// every step pending. A step runs automatically when its Play is saved that way or
    /// `params` names it. Reads the Plays in the same transaction, so an edit since the caller
    /// last read them can't start a run of Plays no playbook holds. `setup` says how its model
    /// steps work.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn start_playbook_run(
        &self,
        params: &RunPlaybookParams,
        controller: &str,
        setup: RunSetup,
    ) -> Result<PlayStart, StateError> {
        let (params, controller) = (params.clone(), controller.to_owned());
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if !has_playbook(&transaction, &params.playbook)? {
                return Ok(PlayStart::NoPlaybook);
            }
            let mut plays = plays_of(&transaction, &params.playbook)?;
            let unknown = params
                .automatic
                .iter()
                .position(|name| !plays.iter().any(|play| &play.name == name));
            if let Some(at) = unknown {
                return Ok(PlayStart::NoAutomatic(at));
            }
            if let Some(name) = &params.play {
                plays.retain(|play| &play.name == name);
                if plays.is_empty() {
                    return Ok(PlayStart::NoPlay);
                }
            }
            if plays.is_empty() {
                return Ok(PlayStart::NoPlays);
            }
            let steps = steps_of(&params, &plays);
            let (name, play) = (params.playbook.as_str(), params.play.as_deref());
            let what = RunOf { name, play, workflow: None, steps: &steps };
            let summary = insert_run(&transaction, &what, &controller, &params.input, setup)?;
            transaction.commit()?;
            Ok(PlayStart::Started(Box::new(summary), steps))
        })
        .await
    }
}

/// Whether a playbook is called `name`.
fn has_playbook(connection: &Connection, name: &str) -> Result<bool, rusqlite::Error> {
    connection.query_row("SELECT EXISTS (SELECT 1 FROM playbooks WHERE name = ?1)", [name], |row| {
        row.get(0)
    })
}

/// The Plays of the playbook called `playbook`, in order.
pub(super) fn plays_of(
    connection: &Connection,
    playbook: &str,
) -> Result<Vec<PlaySpec>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT name, kind, instructions, automatic FROM plays WHERE playbook = ?1
             ORDER BY position",
        )?
        .query_map([playbook], |row| {
            let kind = match row.get::<_, String>(1)?.as_str() {
                "approval" => PlayKind::Approval,
                "review" => PlayKind::Review,
                _ => PlayKind::Model,
            };
            Ok(PlaySpec {
                name: row.get(0)?,
                kind,
                instructions: row.get(2)?,
                automatic: row.get(3)?,
            })
        })?
        .collect()
}

/// Puts `plays` in place of the Plays of the playbook called `playbook`.
pub(super) fn write_plays(
    transaction: &Transaction<'_>,
    playbook: &str,
    plays: &[PlaySpec],
) -> Result<(), rusqlite::Error> {
    transaction.execute("DELETE FROM plays WHERE playbook = ?1", [playbook])?;
    for (position, play) in (0_i64..).zip(plays) {
        let kind = match play.kind {
            PlayKind::Model => "model",
            PlayKind::Approval => "approval",
            PlayKind::Review => "review",
        };
        transaction.execute(
            "INSERT INTO plays (playbook, position, name, kind, instructions, automatic)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![playbook, position, play.name, kind, play.instructions, play.automatic],
        )?;
    }
    Ok(())
}

/// The step each of `plays`, Plays of the playbook `params` runs, takes in the run.
fn steps_of(params: &RunPlaybookParams, plays: &[PlaySpec]) -> Vec<StepSpec> {
    let owner = &params.playbook;
    plays
        .iter()
        .map(|play| {
            let (kind, playbook) = match play.kind {
                PlayKind::Approval => (StepKind::Approval, None),
                PlayKind::Model => (StepKind::Model, Some(owner.clone())),
                PlayKind::Review => (StepKind::Review, Some(owner.clone())),
            };
            StepSpec {
                name: play.name.clone(),
                kind,
                model: None,
                instruction: play.instructions.clone(),
                playbook,
                automatic: play.automatic || params.automatic.contains(&play.name),
            }
        })
        .collect()
}
