//! The starter playbooks and skills, filed by category. The first three of each came with their
//! tables. These migrations give every playbook and skill a category, file those three, then
//! seed the rest once, so a starter a person edits or deletes stays that way. Each seeding
//! migration lists its starters in temporary tables, and `seeding!` copies them in. Another
//! flags every starter, so a later migration tells one from a person's own by its flag. The
//! seeding migrations keep the ten categories they ran with, since a store that ran them before
//! the flag migration is matched on those names; `MERGE_MIGRATION` then folds the ten into the
//! five used now: Research, Writing, Data, Defense and Security Testing. The Defense and Security
//! Testing starters now come from Carpathian, so none is seeded here, and `retired` takes them
//! out of a store that has them. `everyday` seeds more everyday skills after the flag, flagging
//! each as it goes, and `plays` gives each starter playbook that holds no Plays its Plays.
//! `wider` seeds more everyday skills the same way, adds a closing line to the older ones a
//! person hasn't edited, and includes some of the new ones in the starter playbooks.
//! `unattended` rewrites the starters that told a model to stop and ask the person, so each
//! works on with no one there to answer, again only where a person hasn't edited it.
//! `helpers` seeds a skill on handing side tasks to helpers, and `improver` the
//! Self-improvement playbook, which fixes its workspace's playbooks, skills and memories from
//! what the workspace's runs show.

#[cfg(test)]
mod tests;

/// The SQL that makes the temporary tables a list of starters fills: `new_playbooks`,
/// `new_skills`, `new_tools` and `new_links`.
macro_rules! listing_tables {
    () => {
        "
    CREATE TEMP TABLE new_playbooks
        (name TEXT, category TEXT, description TEXT, instructions TEXT);
    CREATE TEMP TABLE new_skills (name TEXT, category TEXT, description TEXT, text TEXT);
    CREATE TEMP TABLE new_tools
        (playbook TEXT, position INTEGER, tool TEXT, preauthorized INTEGER);
    CREATE TEMP TABLE new_links (playbook TEXT, position INTEGER, skill TEXT);
"
    };
}

/// The SQL that drops the tables `listing_tables!` makes.
macro_rules! listing_dropped {
    () => {
        "
    DROP TABLE new_playbooks;
    DROP TABLE new_skills;
    DROP TABLE new_tools;
    DROP TABLE new_links;
"
    };
}

/// The first three starter playbooks and skills, which came with their tables, listed by name
/// and category: Writer and Plain language under Writing, Researcher and Source checking under
/// Research, and Blue team and Phishing triage under Defense.
macro_rules! first_starters {
    () => {
        "
    INSERT INTO new_playbooks (name, category) VALUES
        ('Writer', 'Writing'), ('Researcher', 'Research'), ('Blue team', 'Defense');
    INSERT INTO new_skills (name, category) VALUES
        ('Plain language', 'Writing'), ('Source checking', 'Research'),
        ('Phishing triage', 'Defense');
"
    };
}

/// One seeding migration: `$starters`, which fills the temporary tables `listing_tables!`
/// makes, between that SQL and the SQL that copies them in and drops them.
///
/// A playbook or skill already saved under a starter's name is the person's own, so it's kept as
/// it is, and that playbook isn't given the starter's tools or skills. No request is served until
/// every migration has run, so a skill with no category is one a person saved before categories
/// existed, and no starter includes it. These migrations ran before starters had a flag; a
/// seeding migration after `FLAG_MIGRATION` links only skills flagged as starters.
macro_rules! seeding {
    ($starters:expr) => {
        concat!(
            listing_tables!(),
            $starters,
            "
    CREATE TEMP TABLE own_playbooks AS
        SELECT name FROM playbooks WHERE name IN (SELECT name FROM new_playbooks);
    INSERT INTO playbooks (name, category, description, instructions, model, updated_at)
        SELECT name, category, description, instructions, NULL,
               CAST(strftime('%s', 'now') AS INTEGER)
        FROM new_playbooks WHERE name NOT IN (SELECT name FROM own_playbooks);
    INSERT INTO skills (name, category, description, text, updated_at)
        SELECT name, category, description, text, CAST(strftime('%s', 'now') AS INTEGER)
        FROM new_skills WHERE name NOT IN (SELECT name FROM skills);
    INSERT INTO playbook_tools (playbook, position, tool, preauthorized)
        SELECT playbook, position, tool, preauthorized FROM new_tools
        WHERE playbook NOT IN (SELECT name FROM own_playbooks);
    -- Positions count from 0 again, past any skill left out.
    INSERT INTO playbook_skills (playbook, position, skill)
        SELECT playbook, ROW_NUMBER() OVER (PARTITION BY playbook ORDER BY position) - 1, skill
        FROM new_links
        WHERE playbook NOT IN (SELECT name FROM own_playbooks)
          AND skill IN (SELECT name FROM skills WHERE category <> '');
    DROP TABLE own_playbooks;
",
            listing_dropped!()
        )
    };
}

pub(super) mod everyday;
pub(super) mod general;
pub(super) mod helpers;
pub(super) mod improver;
pub(super) mod plays;
pub(super) mod recon;
pub(super) mod retired;
pub(super) mod review;
pub(super) mod unattended;
pub(super) mod web;
pub(super) mod wider;

/// A category for every playbook and skill, empty for the ones a person saved, and the first
/// starters filed by name, as `first_starters!` lists them.
pub(super) const CATEGORY_MIGRATION: &str = concat!(
    "
    ALTER TABLE playbooks ADD COLUMN category TEXT NOT NULL DEFAULT '';
    ALTER TABLE skills ADD COLUMN category TEXT NOT NULL DEFAULT '';
",
    listing_tables!(),
    first_starters!(),
    "
    UPDATE playbooks SET category =
        (SELECT category FROM new_playbooks WHERE new_playbooks.name = playbooks.name)
    WHERE name IN (SELECT name FROM new_playbooks);
    UPDATE skills SET category =
        (SELECT category FROM new_skills WHERE new_skills.name = skills.name)
    WHERE name IN (SELECT name FROM new_skills);
",
    listing_dropped!()
);

/// Migration 18: a `starter` flag on every playbook and skill, set on each starter still filed
/// where its migration filed it. The starters were seeded only under free names, so a person's
/// own playbook or skill under a starter's name kept its own category and stays unflagged, as
/// does a starter a person filed elsewhere. Every starter is listed again to find them, those
/// that later left by `retired::seeded!`, and every playbook or skill a person saves from now on
/// starts unflagged.
pub(super) const FLAG_MIGRATION: &str = concat!(
    "
    ALTER TABLE playbooks ADD COLUMN starter INTEGER NOT NULL DEFAULT 0 CHECK (starter IN (0, 1));
    ALTER TABLE skills ADD COLUMN starter INTEGER NOT NULL DEFAULT 0 CHECK (starter IN (0, 1));
",
    listing_tables!(),
    first_starters!(),
    general::listing!(),
    recon::listing!(),
    web::listing!(),
    review::listing!(),
    retired::seeded!(),
    "
    UPDATE playbooks SET starter = 1
    WHERE (name, category) IN (SELECT name, category FROM new_playbooks);
    UPDATE skills SET starter = 1 WHERE (name, category) IN (SELECT name, category FROM new_skills);
",
    listing_dropped!()
);

/// Migration 23: the ten categories the starters were seeded under, folded into five. Reporting
/// joins Writing, Configuration Review and Reconnaissance join Defense, and Network Assessment,
/// Web Application Testing and API Testing become Security Testing. Every playbook and skill
/// under one of them moves, a person's own included, matched trimmed and without case as a
/// level's categories are, so a playbook gated before keeps its gate. A starter keeps its flag.
pub(super) const MERGE_MIGRATION: &str = "
    CREATE TEMP TABLE merged (old TEXT PRIMARY KEY, new TEXT NOT NULL);
    INSERT INTO merged VALUES
        ('reporting', 'Writing'),
        ('configuration review', 'Defense'),
        ('reconnaissance', 'Defense'),
        ('network assessment', 'Security Testing'),
        ('web application testing', 'Security Testing'),
        ('api testing', 'Security Testing');
    UPDATE playbooks SET category =
        (SELECT new FROM merged WHERE old = lower(trim(playbooks.category)))
    WHERE lower(trim(category)) IN (SELECT old FROM merged);
    UPDATE skills SET category =
        (SELECT new FROM merged WHERE old = lower(trim(skills.category)))
    WHERE lower(trim(category)) IN (SELECT old FROM merged);
    DROP TABLE merged;
";
