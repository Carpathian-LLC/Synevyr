//! Rewrites the starter skills and playbook instructions that told a model to stop and ask the
//! person something before it started, so each works on with no one there to answer. A rewrite
//! takes what it needs from the request and the workspace, and when something is missing, it
//! picks the likeliest choice and says so in the answer. Only a starter whose text is still the
//! one Synevyr shipped changes, since a person's edit is theirs. `older` lists the rewrites of
//! the first starters, `general` and `everyday`, and `newer` those of `wider`.

/// The SQL that makes the temporary tables the rewrites fill.
macro_rules! rewrite_tables {
    () => {
        "
    CREATE TEMP TABLE rewritten_skills (name TEXT PRIMARY KEY, text TEXT);
    CREATE TEMP TABLE rewritten_playbooks (name TEXT PRIMARY KEY, instructions TEXT);
"
    };
}

mod newer;
mod older;
#[cfg(test)]
mod tests;

/// The migration. It lists every starter as Synevyr shipped it, with the closing lines `wider`
/// added, then gives a skill or playbook its rewrite only while it's flagged as a starter and
/// its text is still the shipped one, as `wider` adds its closing lines.
pub(in crate::state) const MIGRATION: &str = concat!(
    listing_tables!(),
    super::general::listing!(),
    super::everyday::listing!(),
    super::wider::writing::listing!(),
    super::wider::research::listing!(),
    super::wider::data::listing!(),
    super::wider::work::listing!(),
    super::wider::fuller::listing!(),
    "
    UPDATE new_skills
    SET text = text || ' ' || (SELECT line FROM fuller WHERE fuller.name = new_skills.name)
    WHERE name IN (SELECT name FROM fuller);
    DROP TABLE fuller;
",
    rewrite_tables!(),
    older::rewrites!(),
    newer::rewrites!(),
    "
    UPDATE skills
    SET text = (SELECT text FROM rewritten_skills WHERE rewritten_skills.name = skills.name),
        updated_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE starter = 1
      AND name IN (SELECT name FROM rewritten_skills)
      AND (name, text) IN (SELECT name, text FROM new_skills);
    UPDATE playbooks
    SET instructions = (SELECT instructions FROM rewritten_playbooks
                        WHERE rewritten_playbooks.name = playbooks.name),
        updated_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE starter = 1
      AND name IN (SELECT name FROM rewritten_playbooks)
      AND (name, instructions) IN (SELECT name, instructions FROM new_playbooks);
    DROP TABLE rewritten_skills;
    DROP TABLE rewritten_playbooks;
",
    listing_dropped!()
);
