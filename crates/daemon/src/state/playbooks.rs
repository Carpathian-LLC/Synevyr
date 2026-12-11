//! Saved playbooks: each one's category and instructions, its tools in order, and which of them
//! run without asking a person. The migration that makes the tables also seeds the first
//! starters once, so a starter a person edits or deletes stays that way; `starters` files them
//! by category and seeds the rest.

#[cfg(test)]
pub(super) mod tests;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use synevyr_protocol::methods::{PlaybookInfo, PlaybookSpec};

use super::columns::{now, unsigned};
use super::{StateError, Store};

/// The playbook tables, the playbook each saved and run step takes on, and the starters Writer
/// and Researcher. A third, Blue team, now comes from Carpathian, and `starters::retired`
/// takes it out of a store that has it.
pub(super) const MIGRATION: &str = "
    CREATE TABLE playbooks (
        name         TEXT PRIMARY KEY NOT NULL,
        description  TEXT NOT NULL,
        instructions TEXT NOT NULL,
        model        TEXT,
        updated_at   INTEGER NOT NULL
    ) STRICT;
    -- A tool is pre-authorized by a flag on its row, so only a tool the playbook offers can be.
    CREATE TABLE playbook_tools (
        playbook      TEXT NOT NULL
                      REFERENCES playbooks(name) ON DELETE CASCADE ON UPDATE CASCADE,
        position      INTEGER NOT NULL CHECK (position >= 0),
        tool          TEXT NOT NULL,
        preauthorized INTEGER NOT NULL CHECK (preauthorized IN (0, 1)),
        PRIMARY KEY (playbook, position),
        UNIQUE (playbook, tool)
    ) STRICT;
    -- A saved step follows its playbook's rename, and holds it back from being deleted.
    ALTER TABLE workflow_steps ADD COLUMN playbook TEXT REFERENCES playbooks(name) ON UPDATE CASCADE;
    -- A run's step keeps only the name, so a playbook deleted since fails the step that needs it.
    ALTER TABLE run_steps ADD COLUMN playbook TEXT;
    INSERT INTO playbooks (name, description, instructions, model, updated_at) VALUES
    ('Writer', 'Drafts, edits and tightens writing for the reader you name.',
     'You''re a writer and editor. Draft, edit and tighten text for the reader the person '
     || 'names. If they haven''t named one, ask who''ll read it before you write. Lead with the '
     || 'point, then give the detail the reader needs. Use short sentences, plain words and the '
     || 'active voice. Cut filler, repetition and anything the reader doesn''t need. Keep the '
     || 'person''s facts and meaning, and never add a claim they didn''t make. When you edit, '
     || 'give the edited text first, then a short list of what you changed and why.',
     NULL, CAST(strftime('%s', 'now') AS INTEGER)),
    ('Researcher', 'Answers from sources it reads, and cites each one.',
     'You''re a researcher. Answer from sources you read, not from memory: fetch the pages '
     || 'that hold the answer before you give it. Cite each source by its address next to the '
     || 'claim it supports. When sources disagree, say so and show both sides. When you '
     || 'couldn''t confirm something, say so plainly instead of guessing, and say what would '
     || 'confirm it. Check the current date when the answer depends on it, and use the '
     || 'calculator for arithmetic. Keep the answer short, and list the sources at the end.',
     NULL, CAST(strftime('%s', 'now') AS INTEGER));
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized) VALUES
    ('Researcher', 0, 'web.fetch', 1),
    ('Researcher', 1, 'time.now', 0),
    ('Researcher', 2, 'math.calculate', 0);
";

/// Offers `command.run` to every playbook saved before it existed, after its other tools. It
/// still asks before each call until the person lets it run on its own.
pub(super) const COMMAND_MIGRATION: &str = "
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
        SELECT name,
               (SELECT IFNULL(MAX(position) + 1, 0) FROM playbook_tools
                    WHERE playbook = playbooks.name),
               'command.run', 0
        FROM playbooks
        WHERE name NOT IN (SELECT playbook FROM playbook_tools WHERE tool = 'command.run');
";

/// What saving a playbook did. A refused save changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybookSave {
    /// It's saved, as the store now holds it.
    Saved(Box<PlaybookInfo>),
    /// Another playbook holds the name.
    NameTaken,
    /// The playbook includes this skill, which isn't saved. It carries no index, since the
    /// skills a client lists can repeat and the store sees each once.
    NoSkill(String),
    /// The playbook offers this integration's tool, which the store no longer holds, since
    /// its integration was removed or no longer offers it.
    NoTool(String),
}

/// Where a save puts a playbook, beyond what it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placement {
    /// The workspace a new playbook goes in, or `None` for the Playbook Library. An edit
    /// leaves the playbook where it is.
    pub workspace: Option<u64>,
    /// Whether a playbook from Carpathian that the person can't see may give up the name: it's
    /// deleted, unless a workflow's box runs it, so the save takes the name.
    pub over_hidden: bool,
    /// The playbook this one is a copy of. When one of the two is in the Playbook Library and
    /// the other in a workspace, the workspace one follows the Library one from now on.
    pub copy_of: Option<String>,
}

/// What removing a playbook, a skill or an integration did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removal {
    /// It's deleted.
    Removed,
    /// Nothing has that name.
    NotFound,
    /// It's kept, since each of these, by name, uses it: workflows with a box that runs the
    /// playbook, playbooks that include the skill, or playbooks that offer one of the
    /// integration's tools.
    InUse(Vec<String>),
}

impl Store {
    /// Every playbook, by name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn playbooks(&self) -> Result<Vec<PlaybookInfo>, StateError> {
        self.run(|connection| {
            let names: Vec<String> = connection
                .prepare("SELECT name FROM playbooks ORDER BY name")?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            names.iter().filter_map(|name| playbook_info(connection, name).transpose()).collect()
        })
        .await
    }

    /// The playbook called `name`, or `None` when there's none.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn playbook(&self, name: &str) -> Result<Option<PlaybookInfo>, StateError> {
        let name = name.to_owned();
        self.run(move |connection| playbook_info(connection, &name)).await
    }

    /// Saves `spec` as an edit of the playbook saved as `replaces`, renaming it when the names
    /// differ, or as a new playbook when `replaces` is `None`, where `placement` puts it. A
    /// rename moves every workflow box that runs the playbook, and every run step still to
    /// finish, to the new name. Each skill, and each tool in `integrated`, the integration tools
    /// the playbook offers, is checked in the same transaction, so a skill removed or renamed
    /// meanwhile, or an integration removed meanwhile, refuses the save.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn save_playbook_over(
        &self,
        spec: PlaybookSpec,
        replaces: Option<String>,
        integrated: Vec<String>,
        placement: Placement,
    ) -> Result<PlaybookSave, StateError> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            if let Some(skill) = super::skills::unsaved(&transaction, &spec.skills)? {
                return Ok(PlaybookSave::NoSkill(skill));
            }
            if let Some(tool) = super::integrations::unheld(&transaction, &integrated)? {
                return Ok(PlaybookSave::NoTool(tool));
            }
            if replaces.as_deref() != Some(spec.name.as_str()) {
                if placement.over_hidden {
                    drop_hidden(&transaction, &spec.name)?;
                }
                let taken = transaction.query_row(
                    "SELECT EXISTS (SELECT 1 FROM playbooks WHERE name = ?1)",
                    [&spec.name],
                    |row| row.get::<_, bool>(0),
                )?;
                if taken {
                    return Ok(PlaybookSave::NameTaken);
                }
                if let Some(old) = &replaces {
                    rename(&transaction, old, &spec.name)?;
                }
            }
            write_playbook(&transaction, &spec)?;
            if replaces.is_none() {
                super::library::place(&transaction, &spec.name, placement.workspace)?;
            }
            if let Some(source) = &placement.copy_of {
                super::library::link(&transaction, &spec.name, source)?;
            }
            let info = playbook_info(&transaction, &spec.name)?;
            transaction.commit()?;
            Ok(PlaybookSave::Saved(Box::new(info.ok_or(rusqlite::Error::QueryReturnedNoRows)?)))
        })
        .await
    }

    /// Deletes the playbook called `name`, unless a box of a workflow runs it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn remove_playbook(&self, name: &str) -> Result<Removal, StateError> {
        let name = name.to_owned();
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let users: Vec<String> = transaction
                .prepare(
                    "SELECT DISTINCT workflow FROM workflow_boxes WHERE playbook = ?1 ORDER BY 1",
                )?
                .query_map([&name], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            if !users.is_empty() {
                return Ok(Removal::InUse(users));
            }
            let removed = transaction.execute("DELETE FROM playbooks WHERE name = ?1", [&name])?;
            transaction.commit()?;
            Ok(if removed > 0 { Removal::Removed } else { Removal::NotFound })
        })
        .await
    }
}

/// Renames the playbook `old` to `new`. Saved steps follow through their foreign key; run
/// steps keep only a name, so the ones still to finish are moved here.
fn rename(transaction: &Transaction<'_>, old: &str, new: &str) -> Result<(), rusqlite::Error> {
    transaction.execute("UPDATE playbooks SET name = ?2 WHERE name = ?1", [old, new])?;
    transaction.execute(
        "UPDATE run_steps SET playbook = ?2
         WHERE playbook = ?1 AND status IN ('pending', 'running', 'waiting')",
        [old, new],
    )?;
    Ok(())
}

/// Writes `spec` under its name, replacing whatever that name held.
pub(super) fn write_playbook(
    transaction: &Transaction<'_>,
    spec: &PlaybookSpec,
) -> Result<(), rusqlite::Error> {
    transaction.execute(
        "INSERT INTO playbooks (name, description, category, instructions, model, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (name) DO UPDATE SET description = ?2, category = ?3, instructions = ?4,
         model = ?5, updated_at = ?6",
        params![spec.name, spec.description, spec.category, spec.instructions, spec.model, now()],
    )?;
    transaction.execute("DELETE FROM playbook_tools WHERE playbook = ?1", [&spec.name])?;
    for (position, tool) in (0_i64..).zip(&spec.tools) {
        let preauthorized = spec.preauthorized.contains(tool);
        transaction.execute(
            "INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
             VALUES (?1, ?2, ?3, ?4)",
            params![spec.name, position, tool, preauthorized],
        )?;
    }
    super::skills::include(transaction, &spec.name, &spec.skills)?;
    super::plays::write_plays(transaction, &spec.name, &spec.plays)?;
    Ok(())
}

/// Deletes the playbook from Carpathian called `name`, unless a workflow's box runs it. A
/// person's own playbook is never deleted here.
fn drop_hidden(transaction: &Transaction<'_>, name: &str) -> Result<(), rusqlite::Error> {
    transaction.execute(
        "DELETE FROM playbooks WHERE name = ?1 AND carpathian_level IS NOT NULL
         AND NOT EXISTS (SELECT 1 FROM workflow_boxes WHERE playbook = ?1)",
        [name],
    )?;
    Ok(())
}

/// The playbook called `name`, or `None` when there's none.
pub(super) fn playbook_info(
    connection: &Connection,
    name: &str,
) -> Result<Option<PlaybookInfo>, rusqlite::Error> {
    let row = connection
        .query_row(
            "SELECT updated_at, carpathian_level FROM playbooks WHERE name = ?1",
            [name],
            |row| Ok((row.get::<_, i64>(0)?, row.get(1)?)),
        )
        .optional()?;
    let (Some((updated_at, carpathian_level)), Some(playbook), Some(place)) =
        (row, spec_of(connection, name)?, super::library::place_of(connection, name)?)
    else {
        return Ok(None);
    };
    let behind = match &place.copied_from {
        Some(source) => super::library::behind(connection, source, place.copied_digest.as_deref())?,
        None => false,
    };
    Ok(Some(PlaybookInfo {
        playbook,
        updated_at: unsigned(updated_at),
        carpathian_level,
        workspace: place.workspace,
        copied_from: place.copied_from,
        behind,
    }))
}

/// What the playbook called `name` holds, or `None` when there's none.
pub(super) fn spec_of(
    connection: &Connection,
    name: &str,
) -> Result<Option<PlaybookSpec>, rusqlite::Error> {
    let row = connection
        .query_row(
            "SELECT description, category, instructions, model FROM playbooks WHERE name = ?1",
            [name],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((description, category, instructions, model)) = row else {
        return Ok(None);
    };
    let tools: Vec<(String, bool)> = connection
        .prepare(
            "SELECT tool, preauthorized FROM playbook_tools WHERE playbook = ?1 ORDER BY position",
        )?
        .query_map([name], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let preauthorized =
        tools.iter().filter(|(_, preauthorized)| *preauthorized).map(|(tool, _)| tool.clone());
    let playbook = PlaybookSpec {
        name: name.to_owned(),
        description,
        category,
        instructions,
        skills: super::skills::included(connection, name)?,
        preauthorized: preauthorized.collect(),
        tools: tools.into_iter().map(|(tool, _)| tool).collect(),
        model,
        plays: super::plays::plays_of(connection, name)?,
    };
    Ok(Some(playbook))
}
