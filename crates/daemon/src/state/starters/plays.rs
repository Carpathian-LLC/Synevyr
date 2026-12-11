//! Migration 32: Plays for the starter playbooks, so each one runs as a set of steps from the
//! start. Every starter's first Play reads what the person sent and writes a plan, listing its
//! assumptions instead of asking, since a run can't stop to ask. An approval Play follows, where
//! the person checks the plan or sends the model a note. The model Plays after it do the work.
//! A Play sees only the answer before it, so each one carries forward what the next one needs,
//! such as the person's own text under a heading. Every starter Play is a model or approval
//! Play. The migration also includes, in the starters it gives Plays, the few skills from
//! `everyday` that plainly help them. One file per group lists the Plays.

mod data;
mod reports;
mod research;
#[cfg(test)]
mod tests;
mod writing;

/// The SQL that makes `new_plays`, the temporary table each group lists its Plays into,
/// numbered from 0 in each playbook. An approval Play's instructions are empty.
macro_rules! plays_table {
    () => {
        "
    CREATE TEMP TABLE new_plays
        (playbook TEXT, position INTEGER, name TEXT, kind TEXT, instructions TEXT);
"
    };
}

/// The everyday skills the starters given Plays include, after their own.
macro_rules! links {
    () => {
        "
    INSERT INTO new_links VALUES
    ('Researcher', 0, 'Source citing'),
    ('Data analyst', 0, 'Dataset overview'),
    ('Data analyst', 1, 'Outlier spotting'),
    ('Remediation planner', 0, 'Patch priority');
"
    };
}

/// The migration that gives each starter its Plays. A playbook gets them only while it's
/// flagged as a starter and holds no Plays, since Plays a person built are theirs, and a
/// playbook under a starter's name that isn't flagged is the person's own. A skill is included
/// only in a playbook given Plays here, after the skills it holds, and only while the skill is
/// flagged as a starter and the playbook doesn't include it yet.
pub(in crate::state) const MIGRATION: &str = concat!(
    listing_tables!(),
    plays_table!(),
    research::listing!(),
    writing::listing!(),
    reports::listing!(),
    data::listing!(),
    links!(),
    "
    CREATE TEMP TABLE given AS
        SELECT name FROM playbooks
        WHERE starter = 1
          AND name IN (SELECT playbook FROM new_plays)
          AND name NOT IN (SELECT playbook FROM plays);
    INSERT INTO plays (playbook, position, name, kind, instructions, runs)
        SELECT playbook, position, name, kind, instructions, NULL FROM new_plays
        WHERE playbook IN (SELECT name FROM given);
    INSERT INTO playbook_skills (playbook, position, skill)
        SELECT playbook,
               (SELECT COALESCE(MAX(held.position) + 1, 0) FROM playbook_skills AS held
                WHERE held.playbook = new_links.playbook)
               + ROW_NUMBER() OVER (PARTITION BY playbook ORDER BY position) - 1,
               skill
        FROM new_links
        WHERE playbook IN (SELECT name FROM given)
          AND skill IN (SELECT name FROM skills WHERE starter = 1)
          AND skill NOT IN
              (SELECT held.skill FROM playbook_skills AS held
               WHERE held.playbook = new_links.playbook);
    DROP TABLE given;
    DROP TABLE new_plays;
",
    listing_dropped!()
);
