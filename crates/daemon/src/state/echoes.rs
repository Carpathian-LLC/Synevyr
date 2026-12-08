//! The content a provider sent for each recorded round, kept so a model step picked back up
//! after a restart sends it back as the provider needs: Gemini 3 refuses a turn of calls
//! without the thought signatures it gave them, Anthropic wants its thinking blocks back
//! unchanged, and DeepSeek its reasoning. Each part is the provider's JSON, which Synevyr
//! never reads into: it's stored as written and only ever sent back.

use std::collections::HashMap;

use rusqlite::{Connection, Transaction, params};
use serde_json::Value;

use super::columns::{position_of, wire_of, wire_text};
use crate::providers::Echo;

/// The echo tables: the wire format a round's content came in, and its parts in order. A
/// round recorded without one has no row, and removing the round removes its echo.
pub(super) const MIGRATION: &str = "
    CREATE TABLE step_round_echoes (
        run      INTEGER NOT NULL,
        position INTEGER NOT NULL,
        round    INTEGER NOT NULL,
        wire     TEXT NOT NULL CHECK (wire IN ('openai', 'azure-openai', 'anthropic', 'gemini')),
        PRIMARY KEY (run, position, round),
        FOREIGN KEY (run, position, round) REFERENCES step_rounds(run, position, round)
            ON DELETE CASCADE
    ) STRICT;
    CREATE TABLE step_echo_parts (
        run      INTEGER NOT NULL,
        position INTEGER NOT NULL,
        round    INTEGER NOT NULL,
        seq      INTEGER NOT NULL CHECK (seq >= 0),
        content  TEXT NOT NULL,
        PRIMARY KEY (run, position, round, seq),
        FOREIGN KEY (run, position, round) REFERENCES step_round_echoes(run, position, round)
            ON DELETE CASCADE
    ) STRICT;
";

/// Records `echo` with round `round` of step `position` of run `run`, in `transaction`.
pub(super) fn record_echo(
    transaction: &Transaction<'_>,
    run: i64,
    position: i64,
    round: i64,
    echo: &Echo,
) -> Result<(), rusqlite::Error> {
    transaction.execute(
        "INSERT INTO step_round_echoes (run, position, round, wire) VALUES (?1, ?2, ?3, ?4)",
        params![run, position, round, wire_text(echo.wire)],
    )?;
    let mut insert = transaction.prepare(
        "INSERT INTO step_echo_parts (run, position, round, seq, content)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (seq, part) in (0_i64..).zip(&echo.content) {
        insert.execute(params![run, position, round, seq, part.to_string()])?;
    }
    Ok(())
}

/// The echo of each round of step `position` of run `run` that was recorded with one, by
/// round.
pub(super) fn echoes_of(
    connection: &Connection,
    run: i64,
    position: i64,
) -> Result<HashMap<usize, Echo>, rusqlite::Error> {
    let mut echoes = HashMap::new();
    let mut wires = connection
        .prepare("SELECT round, wire FROM step_round_echoes WHERE run = ?1 AND position = ?2")?;
    let rows = wires.query_map(params![run, position], |row| {
        Ok((position_of(row.get(0)?), row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (round, wire) = row?;
        if let Some(wire) = wire_of(&wire) {
            echoes.insert(round, Echo { wire, content: Vec::new() });
        }
    }
    let mut parts = connection.prepare(
        "SELECT round, content FROM step_echo_parts WHERE run = ?1 AND position = ?2
         ORDER BY round, seq",
    )?;
    let rows = parts.query_map(params![run, position], |row| {
        Ok((position_of(row.get(0)?), row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (round, content) = row?;
        if let Some(echo) = echoes.get_mut(&round) {
            // Written from a JSON value, so it parses; text that somehow doesn't is kept as text.
            echo.content.push(serde_json::from_str(&content).unwrap_or(Value::String(content)));
        }
    }
    Ok(echoes)
}
