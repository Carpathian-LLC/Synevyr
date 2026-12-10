//! What a second model found when it checked a model step's report that its goal is met. Each
//! step keeps the last check, which replaces any before it.

use rusqlite::params;
use synevyr_protocol::methods::GoalCheck;

use super::columns::{key, verdict_of, verdict_text};
use super::{StateError, Store};

/// The last goal check on each model step: its verdict and reason, both set or neither.
pub(super) const MIGRATION: &str = "
    ALTER TABLE run_steps ADD COLUMN goal_verdict TEXT
        CHECK (goal_verdict IN ('met', 'not_met', 'unchecked'));
    ALTER TABLE run_steps ADD COLUMN goal_reason TEXT
        CHECK ((goal_reason IS NULL) = (goal_verdict IS NULL));
";

impl Store {
    /// Records `check` as the last goal check on step `position` of run `run`.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_goal_check(
        &self,
        run: u64,
        position: usize,
        check: GoalCheck,
    ) -> Result<(), StateError> {
        let (run, position) = (key(run), key(position));
        self.run(move |connection| {
            connection.execute(
                "UPDATE run_steps SET goal_verdict = ?3, goal_reason = ?4
                 WHERE run = ?1 AND position = ?2",
                params![run, position, verdict_text(check.verdict), check.reason],
            )?;
            Ok(())
        })
        .await
    }
}

/// The goal check a step's `goal_verdict` and `goal_reason` columns hold, or `None` for none.
pub(super) fn check_of(verdict: Option<String>, reason: Option<String>) -> Option<GoalCheck> {
    let verdict = verdict_of(&verdict?);
    Some(GoalCheck { verdict, reason: reason.unwrap_or_default() })
}
