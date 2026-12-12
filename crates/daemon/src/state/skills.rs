//! Saved skills, each with its category, and the skills each playbook includes, in order. The
//! migration that makes the tables also seeds a starter skill for each first starter playbook
//! once, so a skill or playbook a person edits or deletes stays that way; `starters` files them
//! by category and seeds the rest.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, Transaction, params};
use synevyr_protocol::methods::{MadeIn, SkillInfo, SkillSpec};

use super::columns::{key, now, unsigned};
use super::{StateError, Store};

/// The skill tables, and the starters Plain language for Writer and Source checking for
/// Researcher, each included only where that playbook is still saved. A third, Phishing
/// triage, now comes from Carpathian, and `starters::retired` takes it out of a store that
/// has it.
pub(super) const MIGRATION: &str = "
    CREATE TABLE skills (
        name        TEXT PRIMARY KEY NOT NULL,
        description TEXT NOT NULL,
        text        TEXT NOT NULL,
        updated_at  INTEGER NOT NULL
    ) STRICT;
    -- A rename of the skill or the playbook moves the row, and a skill a playbook includes
    -- can't be deleted.
    CREATE TABLE playbook_skills (
        playbook TEXT NOT NULL
                 REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        position INTEGER NOT NULL CHECK (position >= 0),
        skill    TEXT NOT NULL REFERENCES skills(name) ON UPDATE CASCADE,
        PRIMARY KEY (playbook, position),
        UNIQUE (playbook, skill)
    ) STRICT;
    CREATE INDEX playbook_skills_by_skill ON playbook_skills (skill);
    INSERT INTO skills (name, description, text, updated_at) VALUES
    ('Plain language', 'Writes so a busy reader gets the point on the first read.',
     'Put the point in the first sentence, and the detail the reader needs after it. Write '
     || 'for one reader you can picture, and use the words they use. Keep sentences short, and '
     || 'vary their length so the text doesn''t drone. Prefer the active voice: say who does '
     || 'what. Swap a long word for a short one that means the same, and cut words that add '
     || 'nothing, such as very, really and in order to. Define a term the reader may not know '
     || 'the first time you use it. Use a list for steps or for three or more parallel items, '
     || 'and prose for everything else. Read the result as the reader would, and cut whatever '
     || 'they''d skip.',
     CAST(strftime('%s', 'now') AS INTEGER)),
    ('Source checking', 'Weighs how far to trust a source before citing it.',
     'Before you cite a source, check who wrote it, when, and why. Prefer the primary '
     || 'source, such as the study, the standard or the vendor''s own advisory, over a story '
     || 'about it. Check the date, and say so when the answer may have changed since. Confirm '
     || 'a claim that matters in a second source that doesn''t copy the first. Treat a page '
     || 'with no author, no date or a reason to sell you something as weak, and say so when '
     || 'it''s all you found. When sources disagree, give each side with its source, and say '
     || 'which is stronger and why.',
     CAST(strftime('%s', 'now') AS INTEGER));
    INSERT INTO playbook_skills (playbook, position, skill)
    SELECT name, 0, CASE name WHEN 'Writer' THEN 'Plain language' ELSE 'Source checking' END
    FROM playbooks WHERE name IN ('Writer', 'Researcher');
";

/// Where a model was working when it made a skill: `made_in` is `run` or `chat`, with the run's
/// number or the chat's conversation id beside it. All three stay empty for a skill a person
/// saved. A person's edit or rename leaves them as they were.
pub(super) const MADE_IN_MIGRATION: &str = "
    ALTER TABLE skills ADD COLUMN made_in TEXT CHECK (made_in IN ('run', 'chat'));
    ALTER TABLE skills ADD COLUMN made_in_run INTEGER REFERENCES runs(id)
        CHECK (made_in_run IS NULL OR made_in = 'run');
    ALTER TABLE skills ADD COLUMN made_in_chat TEXT
        CHECK (made_in_chat IS NULL OR made_in = 'chat');
";

/// The skills each workspace has turned off. A rename of the skill moves the row, and deleting
/// the skill or the workspace drops it.
pub(super) const OFF_MIGRATION: &str = "
    CREATE TABLE workspace_skills_off (
        workspace INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        skill     TEXT NOT NULL REFERENCES skills(name) ON DELETE CASCADE ON UPDATE CASCADE,
        PRIMARY KEY (workspace, skill)
    ) STRICT;
";

/// The columns `skill_info` reads, in its order.
macro_rules! skill_columns {
    () => {
        "name, description, category, text, updated_at, made_in, made_in_run, made_in_chat, \
         carpathian_level"
    };
}

impl Store {
    /// Every skill, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn skills(&self) -> Result<Vec<SkillInfo>, StateError> {
        self.run(|connection| {
            connection
                .prepare(concat!("SELECT ", skill_columns!(), " FROM skills ORDER BY name"))?
                .query_map([], skill_info)?
                .collect()
        })
        .await
    }

    /// Saves `spec` as a new skill a model made while working in `made_in`, in no playbook.
    /// Returns `None`, having changed nothing, when a skill already holds its name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written, or `made_in` names a run that wasn't recorded.
    pub async fn create_skill(
        &self,
        spec: SkillSpec,
        made_in: MadeIn,
    ) -> Result<Option<SkillInfo>, StateError> {
        let (place, run, chat) = match made_in {
            MadeIn::Run(run) => ("run", Some(key(run)), None),
            MadeIn::Chat(chat) => ("chat", None, chat),
        };
        self.run(move |connection| {
            let created = connection.execute(
                "INSERT INTO skills (name, description, category, text, updated_at, made_in,
                 made_in_run, made_in_chat) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (name) DO NOTHING",
                params![
                    spec.name,
                    spec.description,
                    spec.category,
                    spec.text,
                    now(),
                    place,
                    run,
                    chat
                ],
            )?;
            if created == 0 {
                return Ok(None);
            }
            let sql = concat!("SELECT ", skill_columns!(), " FROM skills WHERE name = ?1");
            connection.query_row(sql, [&spec.name], skill_info).map(Some)
        })
        .await
    }

    /// The skills the playbook `playbook` includes, in its order.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn included_skills(&self, playbook: &str) -> Result<Vec<SkillInfo>, StateError> {
        let playbook = playbook.to_owned();
        self.run(move |connection| {
            connection
                .prepare(concat!(
                    "SELECT ",
                    skill_columns!(),
                    " FROM playbook_skills JOIN skills ON skills.name = playbook_skills.skill
                     WHERE playbook_skills.playbook = ?1 ORDER BY playbook_skills.position",
                ))?
                .query_map([&playbook], skill_info)?
                .collect()
        })
        .await
    }

    /// Saves `spec` as an edit of the skill saved as `replaces`, renaming it when the names
    /// differ, or as a new skill when `replaces` is `None`. A rename moves every playbook that
    /// includes the skill to the new name. Returns `None`, having changed nothing, when a skill
    /// other than `replaces` already holds `spec`'s name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn save_skill_over(
        &self,
        spec: SkillSpec,
        replaces: Option<String>,
    ) -> Result<Option<SkillInfo>, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if replaces.as_deref() != Some(spec.name.as_str()) {
                let taken = transaction.query_row(
                    "SELECT EXISTS (SELECT 1 FROM skills WHERE name = ?1)",
                    [&spec.name],
                    |row| row.get::<_, bool>(0),
                )?;
                if taken {
                    return Ok(None);
                }
                if let Some(old) = &replaces {
                    transaction.execute(
                        "UPDATE skills SET name = ?2 WHERE name = ?1",
                        [old, &spec.name],
                    )?;
                }
            }
            transaction.execute(
                "INSERT INTO skills (name, description, category, text, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (name) DO UPDATE SET description = ?2, category = ?3, text = ?4,
                 updated_at = ?5",
                params![spec.name, spec.description, spec.category, spec.text, now()],
            )?;
            let info = transaction.query_row(
                concat!("SELECT ", skill_columns!(), " FROM skills WHERE name = ?1"),
                [&spec.name],
                skill_info,
            )?;
            transaction.commit()?;
            Ok(Some(info))
        })
        .await
    }

    /// The skills `workspace` has turned off, by name, in name order. None for no workspace.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn skills_off(&self, workspace: Option<u64>) -> Result<Vec<String>, StateError> {
        let Some(workspace) = workspace else {
            return Ok(Vec::new());
        };
        self.run(move |connection| {
            connection
                .prepare(
                    "SELECT skill FROM workspace_skills_off WHERE workspace = ?1 ORDER BY skill",
                )?
                .query_map([key(workspace)], |row| row.get(0))?
                .collect()
        })
        .await
    }

    /// Turns the skill `name` off in `workspace`, or back on when `on`. Either one twice
    /// changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written, or the skill or the workspace isn't saved.
    pub async fn switch_skill(
        &self,
        workspace: u64,
        name: &str,
        on: bool,
    ) -> Result<(), StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let sql = if on {
                "DELETE FROM workspace_skills_off WHERE workspace = ?1 AND skill = ?2"
            } else {
                "INSERT OR IGNORE INTO workspace_skills_off (workspace, skill) VALUES (?1, ?2)"
            };
            connection.execute(sql, params![key(workspace), name])?;
            Ok(())
        })
        .await
    }

    /// Deletes the skill called `name`, taking it out of every playbook that includes it.
    /// `false` when there's no skill by that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn remove_skill(&self, name: &str) -> Result<bool, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM playbook_skills WHERE skill = ?1", [&name])?;
            let removed = transaction.execute("DELETE FROM skills WHERE name = ?1", [&name])?;
            transaction.commit()?;
            Ok(removed > 0)
        })
        .await
    }
}

/// The skills `playbook` includes, by name, in its order.
pub(super) fn included(
    connection: &Connection,
    playbook: &str,
) -> Result<Vec<String>, rusqlite::Error> {
    connection
        .prepare("SELECT skill FROM playbook_skills WHERE playbook = ?1 ORDER BY position")?
        .query_map([playbook], |row| row.get(0))?
        .collect()
}

/// The first of `skills` that no saved skill is called, or `None` when each is saved.
pub(super) fn unsaved(
    transaction: &Transaction<'_>,
    skills: &[String],
) -> Result<Option<String>, rusqlite::Error> {
    for skill in skills {
        let saved = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM skills WHERE name = ?1)",
            [skill],
            |row| row.get::<_, bool>(0),
        )?;
        if !saved {
            return Ok(Some(skill.clone()));
        }
    }
    Ok(None)
}

/// Makes `playbook` include `skills`, in order, in place of the ones it included.
pub(super) fn include(
    transaction: &Transaction<'_>,
    playbook: &str,
    skills: &[String],
) -> Result<(), rusqlite::Error> {
    transaction.execute("DELETE FROM playbook_skills WHERE playbook = ?1", [playbook])?;
    for (position, skill) in (0_i64..).zip(skills) {
        transaction.execute(
            "INSERT INTO playbook_skills (playbook, position, skill) VALUES (?1, ?2, ?3)",
            params![playbook, position, skill],
        )?;
    }
    Ok(())
}

/// The skill a row of the columns `skill_columns!` lists holds.
fn skill_info(row: &rusqlite::Row<'_>) -> Result<SkillInfo, rusqlite::Error> {
    let skill = SkillSpec {
        name: row.get(0)?,
        description: row.get(1)?,
        category: row.get(2)?,
        text: row.get(3)?,
    };
    let made_in = match row.get::<_, Option<String>>(5)?.as_deref() {
        Some("run") => row.get::<_, Option<i64>>(6)?.map(|run| MadeIn::Run(unsigned(run))),
        Some("chat") => Some(MadeIn::Chat(row.get(7)?)),
        // The table's CHECK constraint allows only the two, and none for a person's skill.
        Some(_) | None => None,
    };
    let updated_at = unsigned(row.get(4)?);
    Ok(SkillInfo { skill, updated_at, made_in, carpathian_level: row.get(8)? })
}
