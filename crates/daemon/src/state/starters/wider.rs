//! More starter skills for everyday work, on top of the ones `everyday` seeds, filed under
//! Writing, Research, Studying, Data, Coding, Planning and Business, which no level gates. Each
//! says what good output looks like and when the work is finished. The migration also adds a
//! closing line to the older starter skills that lacked one, only where a skill's text is still
//! the one Synevyr shipped, and includes some of the new skills in the starter playbooks that
//! plainly use them. One file per group lists the skills, and `fuller` lists the closing lines.
//! Some of these skills first told a model to ask the person before starting, and `unattended`
//! rewrites those, so the lists here stay as Synevyr shipped them.

/// The new skills each starter playbook includes, after the skills it holds.
macro_rules! links {
    () => {
        "
    INSERT INTO new_links VALUES
    ('Writer', 0, 'Tone change'),
    ('Writer', 1, 'Cutting to length'),
    ('Writer', 2, 'Headlines and titles'),
    ('Technical writer', 0, 'FAQ writing'),
    ('Technical writer', 1, 'Glossary'),
    ('Technical writer', 2, 'Code documentation'),
    ('Summarizer', 0, 'Key findings'),
    ('Summarizer', 1, 'Cutting to length'),
    ('Report writer', 0, 'Report structure'),
    ('Report writer', 1, 'Key findings'),
    ('Executive summary writer', 0, 'Cutting to length'),
    ('Researcher', 0, 'Research question'),
    ('Researcher', 1, 'Search strategy'),
    ('Researcher', 2, 'Reading notes'),
    ('Researcher', 3, 'Source synthesis'),
    ('Fact checker', 0, 'Search strategy'),
    ('Comparison analyst', 0, 'Competitor scan'),
    ('Data analyst', 0, 'Chart choice'),
    ('Data analyst', 1, 'Trend reading'),
    ('Data analyst', 2, 'Percent change'),
    ('Query writer', 0, 'Data dictionary'),
    ('Spreadsheet helper', 0, 'Pivot table'),
    ('Spreadsheet helper', 1, 'Formula fixing'),
    ('Spreadsheet helper', 2, 'Sheet layout');
"
    };
}

pub(super) mod data;
pub(super) mod fuller;
pub(super) mod research;
#[cfg(test)]
mod tests;
pub(super) mod work;
pub(super) mod writing;

/// The migration. It first adds each closing line `fuller` lists to its skill, only while the
/// skill is flagged as a starter and its text is still the one `everyday` or `general` seeded,
/// since a person's edit is theirs. It then seeds the new skills, each only where its name is
/// free and each flagged as a starter, as `everyday` does. A new skill is included in a
/// playbook only while both are flagged as starters and the playbook doesn't include it yet,
/// after the skills it holds, as `plays` includes the everyday ones.
pub(in crate::state) const MIGRATION: &str = concat!(
    listing_tables!(),
    super::everyday::listing!(),
    super::general::listing!(),
    fuller::listing!(),
    "
    UPDATE skills
    SET text = text || ' ' || (SELECT line FROM fuller WHERE fuller.name = skills.name),
        updated_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE starter = 1
      AND name IN (SELECT name FROM fuller)
      AND (name, text) IN (SELECT name, text FROM new_skills);
    DROP TABLE fuller;
",
    listing_dropped!(),
    listing_tables!(),
    writing::listing!(),
    research::listing!(),
    data::listing!(),
    work::listing!(),
    links!(),
    "
    INSERT INTO skills (name, category, description, text, updated_at, starter)
        SELECT name, category, description, text, CAST(strftime('%s', 'now') AS INTEGER), 1
        FROM new_skills WHERE name NOT IN (SELECT name FROM skills);
    INSERT INTO playbook_skills (playbook, position, skill)
        SELECT playbook,
               (SELECT COALESCE(MAX(held.position) + 1, 0) FROM playbook_skills AS held
                WHERE held.playbook = new_links.playbook)
               + ROW_NUMBER() OVER (PARTITION BY playbook ORDER BY position) - 1,
               skill
        FROM new_links
        WHERE playbook IN (SELECT name FROM playbooks WHERE starter = 1)
          AND skill IN (SELECT name FROM skills WHERE starter = 1)
          AND skill NOT IN
              (SELECT held.skill FROM playbook_skills AS held
               WHERE held.playbook = new_links.playbook);
",
    listing_dropped!()
);
