//! What the store keeps for runs that work on their own: how many turns each model step may
//! take toward its goal, what let a call run without asking a person, and the instructions a
//! person sent a model while it worked, so a step picked back up after a restart sends them
//! again.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use rusqlite::params;

use super::columns::{key, position_of};
use super::{StateError, Store};

/// The turn limit on runs, the grant on calls, and the table of instructions a model read.
pub(super) const MIGRATION: &str = "
    -- How many turns each model step of the run may take toward its goal. NULL answers each
    -- step once.
    ALTER TABLE runs ADD COLUMN max_turns INTEGER CHECK (max_turns > 0);
    -- What let a G2 call run without asking a person: the playbook that pre-authorizes its
    -- tool, or the call a person gave standing approval. At most one of them.
    ALTER TABLE step_calls ADD COLUMN grant_playbook TEXT;
    ALTER TABLE step_calls ADD COLUMN grant_call TEXT
        CHECK (grant_call IS NULL OR grant_playbook IS NULL);
    -- The instructions a person sent a model step while it worked, by the round the model
    -- read them before.
    CREATE TABLE step_steers (
        run      INTEGER NOT NULL,
        position INTEGER NOT NULL,
        round    INTEGER NOT NULL CHECK (round >= 0),
        seq      INTEGER NOT NULL CHECK (seq >= 0),
        text     TEXT NOT NULL,
        PRIMARY KEY (run, position, round, seq),
        FOREIGN KEY (run, position) REFERENCES run_steps(run, position) ON DELETE CASCADE
    ) STRICT;
";

impl Store {
    /// Records `texts`, the instructions a person sent, as read by step `position` of run
    /// `run` before round `round`, in order.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_steers(
        &self,
        run: u64,
        position: usize,
        round: usize,
        texts: Vec<String>,
    ) -> Result<(), StateError> {
        let (run, position, round) = (key(run), key(position), key(round));
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            for (seq, text) in (0_i64..).zip(&texts) {
                transaction.execute(
                    "INSERT INTO step_steers (run, position, round, seq, text)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![run, position, round, seq, text],
                )?;
            }
            transaction.commit()
        })
        .await
    }

    /// The instructions step `position` of run `run` read, by the round it read them before,
    /// each round's in the order they were sent.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn step_steers(
        &self,
        run: u64,
        position: usize,
    ) -> Result<HashMap<usize, Vec<String>>, StateError> {
        let (run, position) = (key(run), key(position));
        self.run(move |connection| {
            let mut steers: HashMap<usize, Vec<String>> = HashMap::new();
            let mut select = connection.prepare(
                "SELECT round, text FROM step_steers WHERE run = ?1 AND position = ?2
                 ORDER BY round, seq",
            )?;
            let rows = select.query_map(params![run, position], |row| {
                Ok((position_of(row.get(0)?), row.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (round, text) = row?;
                steers.entry(round).or_default().push(text);
            }
            Ok(steers)
        })
        .await
    }
}
