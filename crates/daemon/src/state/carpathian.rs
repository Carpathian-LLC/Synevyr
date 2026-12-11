//! Migration 26 and the playbooks and skills Carpathian sends for the levels a person holds,
//! kept beside the person's own with the level each came for. A person can use them but
//! never change or delete them; only the next download does.

use rusqlite::{OptionalExtension, Transaction, params};
use synevyr_protocol::methods::{PlaybookSpec, SkillSpec};

use super::columns::now;
use super::{StateError, Store};

/// The level, by id, Carpathian sent each playbook and skill for, or NULL for one saved on this
/// computer.
pub(super) const MIGRATION: &str = "
    ALTER TABLE playbooks ADD COLUMN carpathian_level TEXT;
    ALTER TABLE skills ADD COLUMN carpathian_level TEXT;
";

/// A playbook or skill Carpathian sent, with the id of the level it came for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent<T> {
    /// The level it came for.
    pub level: String,
    /// The playbook or skill.
    pub item: T,
}

/// How many playbooks and skills from Carpathian the store holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// The playbooks from Carpathian.
    pub playbooks: u32,
    /// The skills from Carpathian.
    pub skills: u32,
}

impl Store {
    /// How many playbooks and skills from Carpathian the store holds, whatever level each came
    /// for.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn carpathian_held(&self) -> Result<Held, StateError> {
        self.run(|connection| {
            connection.query_row(
                "SELECT (SELECT COUNT(*) FROM playbooks WHERE carpathian_level IS NOT NULL),
                        (SELECT COUNT(*) FROM skills WHERE carpathian_level IS NOT NULL)",
                [],
                |row| Ok(Held { playbooks: row.get(0)?, skills: row.get(1)? }),
            )
        })
        .await
    }

    /// Keeps `playbooks` and `skills`, everything Carpathian sends now, in place of what it
    /// sent before. One whose name the person's own playbook or skill holds is left out, so
    /// Carpathian never overwrites the person's work, and a playbook includes only the skills
    /// the store holds. One Carpathian no longer sends is deleted, unless a workflow's box
    /// runs the playbook or a playbook includes the skill; it then stays, hidden whenever its
    /// level isn't held.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written, and then changes nothing.
    pub async fn keep_carpathian(
        &self,
        playbooks: Vec<Sent<PlaybookSpec>>,
        skills: Vec<Sent<SkillSpec>>,
    ) -> Result<(), StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            for sent in &skills {
                keep_skill(&transaction, sent)?;
            }
            for sent in &playbooks {
                keep_playbook(&transaction, sent)?;
            }
            let playbooks: Vec<String> = playbooks.into_iter().map(|sent| sent.item.name).collect();
            drop_unsent(&transaction, Kind::Playbook, &playbooks)?;
            let skills: Vec<String> = skills.into_iter().map(|sent| sent.item.name).collect();
            drop_unsent(&transaction, Kind::Skill, &skills)?;
            transaction.commit()
        })
        .await
    }
}

/// Writes the skill `sent` holds, unless the person's own skill holds its name.
fn keep_skill(transaction: &Transaction<'_>, sent: &Sent<SkillSpec>) -> rusqlite::Result<()> {
    let spec = &sent.item;
    transaction.execute(
        "INSERT INTO skills (name, description, category, text, updated_at, carpathian_level)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (name) DO UPDATE SET description = ?2, category = ?3, text = ?4,
         updated_at = ?5, carpathian_level = ?6 WHERE carpathian_level IS NOT NULL",
        params![spec.name, spec.description, spec.category, spec.text, now(), sent.level],
    )?;
    Ok(())
}

/// Writes the playbook `sent` holds, with only the skills the store holds, unless the
/// person's own playbook holds its name.
fn keep_playbook(transaction: &Transaction<'_>, sent: &Sent<PlaybookSpec>) -> rusqlite::Result<()> {
    let name = &sent.item.name;
    let level: Option<Option<String>> = transaction
        .query_row("SELECT carpathian_level FROM playbooks WHERE name = ?1", [name], |row| {
            row.get(0)
        })
        .optional()?;
    if level == Some(None) {
        return Ok(());
    }
    let mut skills = Vec::new();
    for skill in &sent.item.skills {
        if super::skills::unsaved(transaction, std::slice::from_ref(skill))?.is_none() {
            skills.push(skill.clone());
        }
    }
    let spec = PlaybookSpec { skills, ..sent.item.clone() };
    super::playbooks::write_playbook(transaction, &spec)?;
    transaction.execute(
        "UPDATE playbooks SET carpathian_level = ?2 WHERE name = ?1",
        [name, &sent.level],
    )?;
    Ok(())
}

/// Which table [`drop_unsent`] works on.
#[derive(Clone, Copy)]
enum Kind {
    Playbook,
    Skill,
}

/// Deletes each playbook or skill from Carpathian that `sent` doesn't name, unless a
/// workflow's box runs the playbook or a playbook includes the skill.
fn drop_unsent(transaction: &Transaction<'_>, kind: Kind, sent: &[String]) -> rusqlite::Result<()> {
    let (listed, delete) = match kind {
        Kind::Playbook => (
            "SELECT name FROM playbooks WHERE carpathian_level IS NOT NULL",
            "DELETE FROM playbooks WHERE name = ?1
             AND NOT EXISTS (SELECT 1 FROM workflow_boxes WHERE playbook = ?1)",
        ),
        Kind::Skill => (
            "SELECT name FROM skills WHERE carpathian_level IS NOT NULL",
            "DELETE FROM skills WHERE name = ?1
             AND NOT EXISTS (SELECT 1 FROM playbook_skills WHERE skill = ?1)",
        ),
    };
    let kept: Vec<String> =
        transaction.prepare(listed)?.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    for name in kept.iter().filter(|name| !sent.contains(name)) {
        transaction.execute(delete, [name])?;
    }
    Ok(())
}
