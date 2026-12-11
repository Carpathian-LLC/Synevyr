//! What the store keeps about tools: grades a person set for them, the models that take
//! no tools, and every call a run's model step made, so a run waiting on one picks its
//! conversation back up after a restart.

mod call_at;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, Row, params};
use serde_json::Value;
use synevyr_protocol::methods::{CallGrant, CallStatus, Grade, ToolCallInfo};

use super::columns::{
    call_status_of, call_status_text, grade_of, grant_of, grant_texts, key, position_of, unsigned,
};
use super::echoes::{echoes_of, record_echo};
use super::{StateError, Store};
use crate::providers::Echo;

pub use call_at::CallAt;

/// Selects a call with where it sits; callers add the WHERE and ORDER BY clauses.
const CALLS: &str = "SELECT run, position, round, seq, provider_id, called, tool, arguments, grade,
    status, result, grant_playbook, grant_call, grant_auto, grant_automatic FROM step_calls";

/// The table of the tools each model step's answer offers.
pub(super) const STEP_TOOLS_MIGRATION: &str = "
    -- The tools a model step's answer started with, by the names clients use, so a step picked
    -- back up after a restart offers its model the same tools, whatever its playbook offers now.
    CREATE TABLE step_tools (
        run      INTEGER NOT NULL,
        position INTEGER NOT NULL,
        tool     TEXT NOT NULL,
        PRIMARY KEY (run, position, tool),
        FOREIGN KEY (run, position) REFERENCES run_steps(run, position) ON DELETE CASCADE
    ) STRICT;
";

/// The note the model read before each round.
pub(super) const ROUND_NOTE_MIGRATION: &str = "
    -- What the model was told before it was asked for the round: the turns it had used and had
    -- left, and how long it had worked. A step picked back up after a restart sends each note
    -- back as it was first sent. Empty for a first round and for rounds recorded before notes.
    ALTER TABLE step_rounds ADD COLUMN note TEXT NOT NULL DEFAULT '';
";

/// One call a run's model step made, as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCall {
    /// The id the provider gave the call, which its result answers to.
    pub provider_id: String,
    /// The tool's name as the model called it.
    pub called: String,
    /// The call as clients see it.
    pub info: ToolCallInfo,
}

/// One round of a model step that called tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRound {
    /// The provider that answered the round.
    pub provider: String,
    /// The model there that answered it, the only one its echo goes back to.
    pub model: String,
    /// The text the model wrote around its calls.
    pub text: String,
    /// The calls, in the order the model made them.
    pub calls: Vec<StoredCall>,
    /// The content the provider sent for the round, when it needs it back.
    pub echo: Option<Echo>,
    /// The note the model read just before the round, or empty for none.
    pub note: String,
}

impl Store {
    /// Every grade a person set away from the one its tool starts at, by tool name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn tool_grades(&self) -> Result<HashMap<String, Grade>, StateError> {
        self.run(|connection| {
            connection
                .prepare("SELECT tool, grade FROM tool_grades")?
                .query_map([], |row| Ok((row.get(0)?, grade_of(&row.get::<_, String>(1)?))))?
                .collect()
        })
        .await
    }

    /// Keeps `grade` for `tool`, or with `None` forgets it, so the tool runs at the grade it
    /// starts at.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn set_tool_grade(&self, tool: &str, grade: Option<Grade>) -> Result<(), StateError> {
        let tool = tool.to_owned();
        self.run(move |connection| {
            match grade {
                Some(grade) => connection.execute(
                    "INSERT INTO tool_grades (tool, grade) VALUES (?1, ?2)
                     ON CONFLICT (tool) DO UPDATE SET grade = excluded.grade",
                    params![tool, grade.as_str()],
                ),
                None => connection.execute("DELETE FROM tool_grades WHERE tool = ?1", [tool]),
            }?;
            Ok(())
        })
        .await
    }

    /// Records that `model` at `provider` refused the tools offered to it. A provider that no
    /// longer exists is left alone.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn mark_without_tools(&self, provider: &str, model: &str) -> Result<(), StateError> {
        let (provider, model) = (provider.to_owned(), model.to_owned());
        self.run(move |connection| {
            connection.execute(
                "INSERT OR IGNORE INTO models_without_tools (provider, model)
                 SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM providers WHERE name = ?1)",
                params![provider, model],
            )?;
            Ok(())
        })
        .await
    }

    /// Every model that refused tools, as its provider and its id there.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn models_without_tools(&self) -> Result<HashSet<(String, String)>, StateError> {
        self.run(|connection| {
            connection
                .prepare("SELECT provider, model FROM models_without_tools")?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .await
    }

    /// Records round `round` of step `position` of run `run`: the text around its calls, each
    /// call as it stands, and any content the provider needs back.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_round(
        &self,
        run: u64,
        position: usize,
        round: usize,
        stored: StoredRound,
    ) -> Result<(), StateError> {
        let (run, position, round) = (key(run), key(position), key(round));
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO step_rounds (run, position, round, provider, model, text, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    run,
                    position,
                    round,
                    stored.provider,
                    stored.model,
                    stored.text,
                    stored.note
                ],
            )?;
            if let Some(echo) = &stored.echo {
                record_echo(&transaction, run, position, round, echo)?;
            }
            let mut insert = transaction.prepare(
                "INSERT INTO step_calls (run, position, round, seq, provider_id, called, tool,
                 arguments, grade, status, result)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for (seq, call) in (0_i64..).zip(&stored.calls) {
                let info = &call.info;
                insert.execute(params![
                    run,
                    position,
                    round,
                    seq,
                    call.provider_id,
                    call.called,
                    info.tool,
                    info.arguments.to_string(),
                    info.grade.as_str(),
                    call_status_text(info.status),
                    info.result
                ])?;
            }
            drop(insert);
            transaction.commit()
        })
        .await
    }

    /// Records where call `at` stands now, what went back to the model once it finished, and
    /// what let it run without asking a person, if anything did. A call that starts waiting
    /// puts its step and run in waiting with it; any other change sets them back to running.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn update_call(
        &self,
        at: CallAt,
        status: CallStatus,
        result: Option<String>,
        grant: Option<CallGrant>,
    ) -> Result<(), StateError> {
        let resting = if status == CallStatus::Waiting { "waiting" } else { "running" };
        let (run, position) = (key(at.run), key(at.position));
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let (playbook, call, auto, automatic) = grant_texts(grant.as_ref());
            transaction.execute(
                "UPDATE step_calls SET status = ?5, result = ?6, grant_playbook = ?7,
                 grant_call = ?8, grant_auto = ?9, grant_automatic = ?10
                 WHERE run = ?1 AND position = ?2 AND round = ?3 AND seq = ?4",
                params![
                    run,
                    position,
                    key(at.round),
                    key(at.seq),
                    call_status_text(status),
                    result,
                    playbook,
                    call,
                    auto,
                    automatic
                ],
            )?;
            transaction.execute(
                "UPDATE run_steps SET status = ?3
                 WHERE run = ?1 AND position = ?2 AND status IN ('running', 'waiting')",
                params![run, position, resting],
            )?;
            transaction.execute(
                "UPDATE runs SET status = ?2 WHERE id = ?1 AND status IN ('running', 'waiting')",
                params![run, resting],
            )?;
            transaction.commit()
        })
        .await
    }

    /// Records `tools`, by the names clients use, as the tools step `position` of run `run`
    /// offers its model in every round of its answer.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_step_tools(
        &self,
        run: u64,
        position: usize,
        tools: Vec<String>,
    ) -> Result<(), StateError> {
        let (run, position) = (key(run), key(position));
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            for tool in &tools {
                transaction.execute(
                    "INSERT OR IGNORE INTO step_tools (run, position, tool) VALUES (?1, ?2, ?3)",
                    params![run, position, tool],
                )?;
            }
            transaction.commit()
        })
        .await
    }

    /// The tools step `position` of run `run` offers its model, by name, as
    /// [`Store::record_step_tools`] recorded them; none when it recorded none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn step_tools(&self, run: u64, position: usize) -> Result<Vec<String>, StateError> {
        let (run, position) = (key(run), key(position));
        self.run(move |connection| {
            connection
                .prepare(
                    "SELECT tool FROM step_tools WHERE run = ?1 AND position = ?2 ORDER BY tool",
                )?
                .query_map(params![run, position], |row| row.get(0))?
                .collect()
        })
        .await
    }

    /// Every round step `position` of run `run` recorded, in order, each with its calls and
    /// any content the provider needs back.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn step_rounds(
        &self,
        run: u64,
        position: usize,
    ) -> Result<Vec<StoredRound>, StateError> {
        let (run, position) = (key(run), key(position));
        self.run(move |connection| {
            let mut echoes = echoes_of(connection, run, position)?;
            let mut rounds: Vec<StoredRound> = connection
                .prepare(
                    "SELECT round, provider, model, text, note FROM step_rounds
                     WHERE run = ?1 AND position = ?2 ORDER BY round",
                )?
                .query_map(params![run, position], |row| {
                    let echo = echoes.remove(&position_of(row.get(0)?));
                    Ok(StoredRound {
                        provider: row.get(1)?,
                        model: row.get(2)?,
                        text: row.get(3)?,
                        calls: Vec::new(),
                        echo,
                        note: row.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let sql = format!("{CALLS} WHERE run = ?1 AND position = ?2 ORDER BY round, seq");
            for row in connection.prepare(&sql)?.query_map(params![run, position], call_row)? {
                let (at, call) = row?;
                // Rounds are recorded one after another from 0, so each round is at its number.
                if let Some(round) = rounds.get_mut(at.round) {
                    round.calls.push(call);
                }
            }
            Ok(rounds)
        })
        .await
    }
}

/// Every call run `run`'s steps made, by step position, in the order each step made them.
pub(super) fn calls_of_run(
    connection: &Connection,
    run: i64,
) -> Result<HashMap<usize, Vec<ToolCallInfo>>, rusqlite::Error> {
    let mut calls: HashMap<usize, Vec<ToolCallInfo>> = HashMap::new();
    let sql = format!("{CALLS} WHERE run = ?1 ORDER BY position, round, seq");
    for row in connection.prepare(&sql)?.query_map([run], call_row)? {
        let (at, call) = row?;
        calls.entry(at.position).or_default().push(call.info);
    }
    Ok(calls)
}

/// Marks every call of run `run` that never finished as stopped, as the run ends.
pub(super) fn stop_calls(connection: &Connection, run: i64) -> Result<(), rusqlite::Error> {
    connection.execute(
        "UPDATE step_calls SET status = 'stopped'
         WHERE run = ?1 AND status IN ('pending', 'waiting', 'running')",
        [run],
    )?;
    Ok(())
}

fn call_row(row: &Row<'_>) -> Result<(CallAt, StoredCall), rusqlite::Error> {
    let at = CallAt {
        run: unsigned(row.get(0)?),
        position: position_of(row.get(1)?),
        round: position_of(row.get(2)?),
        seq: position_of(row.get(3)?),
    };
    let arguments: String = row.get(7)?;
    let info = ToolCallInfo {
        id: at.id(),
        tool: row.get(6)?,
        grade: grade_of(&row.get::<_, String>(8)?),
        // Written from a JSON value, so it parses; text that somehow doesn't is kept as text.
        arguments: serde_json::from_str(&arguments).unwrap_or(Value::String(arguments)),
        status: call_status_of(&row.get::<_, String>(9)?),
        result: row.get(10)?,
        grant: grant_of(row.get(11)?, row.get(12)?, row.get(13)?, row.get(14)?),
    };
    Ok((at, StoredCall { provider_id: row.get(4)?, called: row.get(5)?, info }))
}
