//! Playbook suggestions waiting for a person: what a model proposed to change in a playbook's
//! description, instructions, skills or Plays' instructions, and the playbook as the model saw
//! it. Nothing here
//! touches a playbook's tools, pre-authorizations or model, and nothing changes a playbook
//! until a person keeps a suggestion.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use synevyr_protocol::methods::{
    PlayKind, PlayText, PlaybookChange, PlaybookInfo, PlaybookText, SuggestionInfo,
};

use super::columns::{key, now, unsigned};
use super::playbooks::playbook_info;
use super::{StateError, Store};

/// The suggestions and the skills on either side of each.
pub(super) const MIGRATION: &str = "
    -- A change a model suggested to a playbook. It keeps the playbook's text and save time as
    -- the model saw them, so keeping it can tell whether the playbook changed since. A part left
    -- NULL, or skills with new_skills 0, stays as it is.
    CREATE TABLE suggestions (
        id               INTEGER PRIMARY KEY AUTOINCREMENT,
        playbook         TEXT NOT NULL
                         REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        run              INTEGER,
        reason           TEXT NOT NULL,
        was_description  TEXT NOT NULL,
        was_instructions TEXT NOT NULL,
        was_saved_at     INTEGER NOT NULL,
        new_description  TEXT,
        new_instructions TEXT,
        new_skills       INTEGER NOT NULL CHECK (new_skills IN (0, 1)),
        created_at       INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX suggestions_by_playbook ON suggestions (playbook, id);
    -- The skills the playbook included ('was'), and the ones it would include ('new').
    CREATE TABLE suggestion_skills (
        suggestion INTEGER NOT NULL REFERENCES suggestions(id) ON DELETE CASCADE,
        side       TEXT NOT NULL CHECK (side IN ('was', 'new')),
        position   INTEGER NOT NULL CHECK (position >= 0),
        skill      TEXT NOT NULL,
        PRIMARY KEY (suggestion, side, position)
    ) STRICT;
";

/// The Plays on either side of each suggestion: the model and review Plays' instructions as
/// the model saw them, and the new instructions it suggests for some of them. A suggestion made
/// before this takes its playbook's Plays as it stands now, since a save since would have made it
/// stale anyway.
pub(super) const PLAYS_MIGRATION: &str = "
    -- A Play's instructions as the model saw them ('was'), or as it suggests them ('new').
    CREATE TABLE suggestion_plays (
        suggestion   INTEGER NOT NULL REFERENCES suggestions(id) ON DELETE CASCADE,
        side         TEXT NOT NULL CHECK (side IN ('was', 'new')),
        position     INTEGER NOT NULL CHECK (position >= 0),
        play         TEXT NOT NULL,
        instructions TEXT NOT NULL,
        PRIMARY KEY (suggestion, side, position)
    ) STRICT;
    INSERT INTO suggestion_plays (suggestion, side, position, play, instructions)
        SELECT s.id, 'was', p.position, p.name, p.instructions
        FROM suggestions s JOIN plays p ON p.playbook = s.playbook
        WHERE p.kind <> 'approval';
";

/// A suggestion a model made, before the store numbers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionDraft {
    /// The playbook it would change.
    pub playbook: String,
    /// The run the model reviewed with it, if any.
    pub run: Option<u64>,
    /// Why the model suggests it.
    pub reason: String,
    /// The playbook's parts as the model saw them.
    pub was: PlaybookText,
    /// When the playbook the model saw was saved, in seconds since the Unix epoch.
    pub saved_at: u64,
    /// What it would change.
    pub change: PlaybookChange,
}

/// What keeping a suggestion did. A refused keep changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keep {
    /// The playbook as the store now holds it, with the change applied.
    Kept(Box<PlaybookInfo>),
    /// No suggestion has that id.
    NotFound,
    /// The playbook was saved since the model saw it, so the change might undo that save.
    Stale,
    /// The suggestion includes this skill, which isn't saved any more.
    NoSkill(String),
}

impl Store {
    /// Records `draft` as a suggestion waiting for a person. Returns `None` when its playbook
    /// was deleted meanwhile.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn record_suggestion(
        &self,
        draft: SuggestionDraft,
    ) -> Result<Option<SuggestionInfo>, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if playbook_info(&transaction, &draft.playbook)?.is_none() {
                return Ok(None);
            }
            let id = insert_suggestion(&transaction, &draft)?;
            let info = suggestion_of(&transaction, id)?;
            transaction.commit()?;
            Ok(info.map(|(info, _)| info))
        })
        .await
    }

    /// The suggestions waiting for a person, newest first, for `playbook` or every playbook.
    /// Returns `None` when `playbook` names no playbook.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn suggestions(
        &self,
        playbook: Option<String>,
    ) -> Result<Option<Vec<SuggestionInfo>>, StateError> {
        self.run(move |connection| {
            if let Some(name) = &playbook
                && playbook_info(connection, name)?.is_none()
            {
                return Ok(None);
            }
            let ids: Vec<i64> = connection
                .prepare(
                    "SELECT id FROM suggestions WHERE ?1 IS NULL OR playbook = ?1
                     ORDER BY id DESC",
                )?
                .query_map([playbook], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            let found = ids.into_iter().map(|id| suggestion_of(connection, id));
            let found: Vec<_> = found.collect::<Result<_, _>>()?;
            Ok(Some(found.into_iter().flatten().map(|(info, _)| info).collect()))
        })
        .await
    }

    /// Applies suggestion `id` to its playbook and deletes it, unless the playbook was saved
    /// since the model saw it or a skill it includes isn't saved any more. Each is checked in
    /// the same transaction as the change.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn keep_suggestion(&self, id: u64) -> Result<Keep, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let Some((suggestion, saved_at)) = suggestion_of(&transaction, key(id))? else {
                return Ok(Keep::NotFound);
            };
            let Some(current) = playbook_info(&transaction, &suggestion.playbook)? else {
                return Ok(Keep::NotFound);
            };
            if current.updated_at != saved_at || editable_text(&current) != suggestion.was {
                return Ok(Keep::Stale);
            }
            let skills = suggestion.change.skills.as_deref();
            if let Some(skill) = super::skills::unsaved(&transaction, skills.unwrap_or_default())? {
                return Ok(Keep::NoSkill(skill));
            }
            let kept = apply(&transaction, &suggestion)?;
            transaction.execute("DELETE FROM suggestions WHERE id = ?1", [key(id)])?;
            transaction.commit()?;
            Ok(Keep::Kept(Box::new(kept)))
        })
        .await
    }

    /// Deletes suggestion `id`. Returns `false` when there was none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn discard_suggestion(&self, id: u64) -> Result<bool, StateError> {
        self.run(move |connection| {
            Ok(connection.execute("DELETE FROM suggestions WHERE id = ?1", [key(id)])? > 0)
        })
        .await
    }
}

/// The parts of `playbook` a suggestion may change.
#[must_use]
pub fn editable_text(playbook: &PlaybookInfo) -> PlaybookText {
    let spec = &playbook.playbook;
    let plays = spec.plays.iter().filter(|play| play.kind != PlayKind::Approval);
    PlaybookText {
        description: spec.description.clone(),
        instructions: spec.instructions.clone(),
        skills: spec.skills.clone(),
        plays: plays
            .map(|play| PlayText {
                name: play.name.clone(),
                instructions: play.instructions.clone(),
            })
            .collect(),
    }
}

fn insert_suggestion(
    transaction: &Transaction<'_>,
    draft: &SuggestionDraft,
) -> Result<i64, rusqlite::Error> {
    let change = &draft.change;
    transaction.execute(
        "INSERT INTO suggestions (playbook, run, reason, was_description, was_instructions,
         was_saved_at, new_description, new_instructions, new_skills, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            draft.playbook,
            draft.run.map(key),
            draft.reason,
            draft.was.description,
            draft.was.instructions,
            key(draft.saved_at),
            change.description,
            change.instructions,
            change.skills.is_some(),
            now()
        ],
    )?;
    let id = transaction.last_insert_rowid();
    write_skills(transaction, id, "was", &draft.was.skills)?;
    write_skills(transaction, id, "new", change.skills.as_deref().unwrap_or_default())?;
    write_plays(transaction, id, "was", &draft.was.plays)?;
    write_plays(transaction, id, "new", &change.plays)?;
    Ok(id)
}

fn write_plays(
    transaction: &Transaction<'_>,
    id: i64,
    side: &str,
    plays: &[PlayText],
) -> Result<(), rusqlite::Error> {
    for (position, play) in (0_i64..).zip(plays) {
        transaction.execute(
            "INSERT INTO suggestion_plays (suggestion, side, position, play, instructions)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, side, position, play.name, play.instructions],
        )?;
    }
    Ok(())
}

fn write_skills(
    transaction: &Transaction<'_>,
    id: i64,
    side: &str,
    skills: &[String],
) -> Result<(), rusqlite::Error> {
    for (position, skill) in (0_i64..).zip(skills) {
        transaction.execute(
            "INSERT INTO suggestion_skills (suggestion, side, position, skill)
             VALUES (?1, ?2, ?3, ?4)",
            params![id, side, position, skill],
        )?;
    }
    Ok(())
}

/// Applies `suggestion`'s change to its playbook and returns the playbook as stored.
fn apply(
    transaction: &Transaction<'_>,
    suggestion: &SuggestionInfo,
) -> Result<PlaybookInfo, rusqlite::Error> {
    let change = &suggestion.change;
    transaction.execute(
        "UPDATE playbooks SET description = COALESCE(?2, description),
         instructions = COALESCE(?3, instructions), updated_at = ?4 WHERE name = ?1",
        params![suggestion.playbook, change.description, change.instructions, now()],
    )?;
    if let Some(skills) = &change.skills {
        super::skills::include(transaction, &suggestion.playbook, skills)?;
    }
    for play in &change.plays {
        transaction.execute(
            "UPDATE plays SET instructions = ?3 WHERE playbook = ?1 AND name = ?2",
            params![suggestion.playbook, play.name, play.instructions],
        )?;
    }
    playbook_info(transaction, &suggestion.playbook)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// Suggestion `id` with when the playbook it saw was saved, or `None` when there's none.
fn suggestion_of(
    connection: &Connection,
    id: i64,
) -> Result<Option<(SuggestionInfo, u64)>, rusqlite::Error> {
    let found = connection
        .query_row(
            "SELECT playbook, run, reason, was_description, was_instructions, was_saved_at,
             new_description, new_instructions, new_skills, created_at
             FROM suggestions WHERE id = ?1",
            [id],
            |row| suggestion_row(id, row),
        )
        .optional()?;
    let Some((mut info, saved_at, new_skills)) = found else {
        return Ok(None);
    };
    info.was.skills = skills_of(connection, id, "was")?;
    if new_skills {
        info.change.skills = Some(skills_of(connection, id, "new")?);
    }
    info.was.plays = plays_of(connection, id, "was")?;
    info.change.plays = plays_of(connection, id, "new")?;
    Ok(Some((info, saved_at)))
}

/// A suggestion's row, without its skills, with when the playbook it saw was saved and whether
/// it changes the skills.
fn suggestion_row(id: i64, row: &Row<'_>) -> Result<(SuggestionInfo, u64, bool), rusqlite::Error> {
    let info = SuggestionInfo {
        id: unsigned(id),
        playbook: row.get(0)?,
        run: row.get::<_, Option<i64>>(1)?.map(unsigned),
        reason: row.get(2)?,
        was: PlaybookText {
            description: row.get(3)?,
            instructions: row.get(4)?,
            skills: Vec::new(),
            plays: Vec::new(),
        },
        change: PlaybookChange {
            description: row.get(6)?,
            instructions: row.get(7)?,
            skills: None,
            plays: Vec::new(),
        },
        created_at: unsigned(row.get(9)?),
    };
    Ok((info, unsigned(row.get(5)?), row.get(8)?))
}

fn skills_of(connection: &Connection, id: i64, side: &str) -> Result<Vec<String>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT skill FROM suggestion_skills WHERE suggestion = ?1 AND side = ?2
             ORDER BY position",
        )?
        .query_map(params![id, side], |row| row.get(0))?
        .collect()
}

fn plays_of(
    connection: &Connection,
    id: i64,
    side: &str,
) -> Result<Vec<PlayText>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT play, instructions FROM suggestion_plays WHERE suggestion = ?1 AND side = ?2
             ORDER BY position",
        )?
        .query_map(params![id, side], |row| {
            Ok(PlayText { name: row.get(0)?, instructions: row.get(1)? })
        })?
        .collect()
}
