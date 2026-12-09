//! The starter playbooks and skills, filed by category. The first three of each came with their
//! tables. These migrations give every playbook and skill a category, file those three, then
//! seed the rest once, so a starter a person edits or deletes stays that way. Each seeding
//! migration lists its starters in temporary tables, and `seeding!` copies them in.

#[cfg(test)]
mod tests;

/// One seeding migration: `$starters`, which fills the temporary tables `new_playbooks`,
/// `new_skills`, `new_tools` and `new_links`, between the SQL that makes those tables and the
/// SQL that copies them in and drops them.
///
/// A playbook or skill already saved under a starter's name is the person's own, so it's kept as
/// it is, and that playbook isn't given the starter's tools or skills. No request is served until
/// every migration has run, so a skill with no category is one a person saved before categories
/// existed, and no starter includes it.
macro_rules! seeding {
    ($starters:literal) => {
        concat!(
            "
    CREATE TEMP TABLE new_playbooks
        (name TEXT, category TEXT, description TEXT, instructions TEXT);
    CREATE TEMP TABLE new_skills (name TEXT, category TEXT, description TEXT, text TEXT);
    CREATE TEMP TABLE new_tools
        (playbook TEXT, position INTEGER, tool TEXT, preauthorized INTEGER);
    CREATE TEMP TABLE new_links (playbook TEXT, position INTEGER, skill TEXT);
",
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
    DROP TABLE new_playbooks;
    DROP TABLE new_skills;
    DROP TABLE new_tools;
    DROP TABLE new_links;
    DROP TABLE own_playbooks;
"
        )
    };
}

pub(super) mod general;
pub(super) mod recon;
pub(super) mod review;
pub(super) mod web;

/// A category for every playbook and skill, empty for the ones a person saved, and the first
/// starters filed by name: Writer and Plain language under Writing, Researcher and Source
/// checking under Research, and Blue team and Phishing triage under Defense.
pub(super) const CATEGORY_MIGRATION: &str = "
    ALTER TABLE playbooks ADD COLUMN category TEXT NOT NULL DEFAULT '';
    ALTER TABLE skills ADD COLUMN category TEXT NOT NULL DEFAULT '';
    UPDATE playbooks SET category = CASE name
        WHEN 'Writer' THEN 'Writing'
        WHEN 'Researcher' THEN 'Research'
        ELSE 'Defense' END
    WHERE name IN ('Writer', 'Researcher', 'Blue team');
    UPDATE skills SET category = CASE name
        WHEN 'Plain language' THEN 'Writing'
        WHEN 'Source checking' THEN 'Research'
        ELSE 'Defense' END
    WHERE name IN ('Plain language', 'Source checking', 'Phishing triage');
";
