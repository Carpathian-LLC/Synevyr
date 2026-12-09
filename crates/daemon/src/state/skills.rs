//! Saved skills, each with its category, and the skills each playbook includes, in order. The
//! migration that makes the tables also seeds a starter skill for each first starter playbook
//! once, so a skill or playbook a person edits or deletes stays that way; `starters` files them
//! by category and seeds the rest.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, Transaction, params};
use synevyr_protocol::methods::{SkillInfo, SkillSpec};

use super::columns::{now, unsigned};
use super::{Removal, StateError, Store};

/// The skill tables, and the starters: Plain language for Writer, Source checking for
/// Researcher and Phishing triage for Blue team, each included only where that playbook is
/// still saved.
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
     CAST(strftime('%s', 'now') AS INTEGER)),
    ('Phishing triage', 'Works out whether an email is phishing, and what the team does next.',
     'Ask for the full headers and the message as received, not a screenshot. Check the '
     || 'sender: does the From domain match the Return-Path and the Reply-To, and do SPF, DKIM '
     || 'and DMARC pass in the Authentication-Results header? Check each link''s target '
     || 'against its text, and look for lookalike domains, URL shorteners and newly registered '
     || 'domains. Treat attachments as hostile: name their type and hash, and never open them. '
     || 'Note pressure in the wording, such as urgency, secrecy or a request for credentials '
     || 'or payment. Give a verdict of phishing, suspicious or legitimate, with how sure you '
     || 'are and the evidence for it. For phishing, recommend the next steps: report it, block '
     || 'the sender and the link domains, search every mailbox for the same message and pull '
     || 'it, and reset credentials and check sign-ins for anyone who clicked or replied. Map '
     || 'what you find to MITRE ATT&CK, such as T1566.002 Spearphishing Link.',
     CAST(strftime('%s', 'now') AS INTEGER));
    INSERT INTO playbook_skills (playbook, position, skill)
    SELECT name, 0, CASE name
        WHEN 'Writer' THEN 'Plain language'
        WHEN 'Researcher' THEN 'Source checking'
        ELSE 'Phishing triage' END
    FROM playbooks WHERE name IN ('Writer', 'Researcher', 'Blue team');
";

impl Store {
    /// Every skill, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn skills(&self) -> Result<Vec<SkillInfo>, StateError> {
        self.run(|connection| {
            connection
                .prepare(
                    "SELECT name, description, category, text, updated_at FROM skills
                     ORDER BY name",
                )?
                .query_map([], skill_info)?
                .collect()
        })
        .await
    }

    /// The skills the playbook `playbook` includes, in its order.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn included_skills(&self, playbook: &str) -> Result<Vec<SkillSpec>, StateError> {
        let playbook = playbook.to_owned();
        self.run(move |connection| {
            connection
                .prepare(
                    "SELECT skills.name, skills.description, skills.category, skills.text,
                     skills.updated_at
                     FROM playbook_skills JOIN skills ON skills.name = playbook_skills.skill
                     WHERE playbook_skills.playbook = ?1 ORDER BY playbook_skills.position",
                )?
                .query_map([&playbook], |row| skill_info(row).map(|info| info.skill))?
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
                "SELECT name, description, category, text, updated_at FROM skills WHERE name = ?1",
                [&spec.name],
                skill_info,
            )?;
            transaction.commit()?;
            Ok(Some(info))
        })
        .await
    }

    /// Deletes the skill called `name`, unless a playbook includes it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn remove_skill(&self, name: &str) -> Result<Removal, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let users: Vec<String> = transaction
                .prepare("SELECT playbook FROM playbook_skills WHERE skill = ?1 ORDER BY playbook")?
                .query_map([&name], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            if !users.is_empty() {
                return Ok(Removal::InUse(users));
            }
            let removed = transaction.execute("DELETE FROM skills WHERE name = ?1", [&name])?;
            transaction.commit()?;
            Ok(if removed > 0 { Removal::Removed } else { Removal::NotFound })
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

/// The skill a row of `name, description, category, text, updated_at` holds.
fn skill_info(row: &rusqlite::Row<'_>) -> Result<SkillInfo, rusqlite::Error> {
    let skill = SkillSpec {
        name: row.get(0)?,
        description: row.get(1)?,
        category: row.get(2)?,
        text: row.get(3)?,
    };
    Ok(SkillInfo { skill, updated_at: unsigned(row.get(4)?) })
}
