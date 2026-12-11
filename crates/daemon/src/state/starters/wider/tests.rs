use std::path::Path;

use super::MIGRATION;
use crate::state::Store;
use crate::state::tests::migrated_before;

/// How many skills the migration adds.
const NEW_SKILLS: usize = 53;

/// The older starter skills the migration gives a closing line.
const FULLER: [&str; 8] = [
    "Proofreading",
    "Pros and cons",
    "Plain-language rewrite",
    "Meeting minutes",
    "Email reply",
    "Status update",
    "Decision record",
    "Summary writing",
];

/// The words every new skill and closing line uses to say when the work is done.
const FINISHED: &str = "finished when";

/// A connection at the schema from before the migration, holding the new skills and links in
/// the temporary tables the migration fills.
fn listed(path: &Path) -> rusqlite::Connection {
    let connection = migrated_before(path, MIGRATION);
    let listing = concat!(
        listing_tables!(),
        super::writing::listing!(),
        super::research::listing!(),
        super::data::listing!(),
        super::work::listing!(),
        links!()
    );
    connection.execute_batch(listing).unwrap();
    connection
}

/// The first column of every row `sql` returns.
fn strings(connection: &rusqlite::Connection, sql: &str) -> Vec<String> {
    let mut statement = connection.prepare(sql).unwrap();
    statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
}

/// The text of the skill named `name` in `store`.
async fn text_of(store: &Store, name: &str) -> String {
    let skills = store.skills().await.unwrap();
    skills.into_iter().find(|info| info.skill.name == name).unwrap().skill.text
}

/// The skills the playbook named `name` includes, in order.
async fn skills_of(store: &Store, name: &str) -> Vec<String> {
    store.playbook(name).await.unwrap().unwrap().playbook.skills
}

#[test]
fn every_new_link_names_a_starter_playbook_and_a_new_skill_under_a_free_name() {
    let folder = tempfile::tempdir().unwrap();
    let connection = listed(&folder.path().join("state.sqlite3"));
    let lost = strings(
        &connection,
        "SELECT playbook || ': ' || skill FROM new_links
         WHERE skill NOT IN (SELECT name FROM new_skills)
            OR playbook NOT IN (SELECT name FROM playbooks WHERE starter = 1)
         UNION ALL SELECT playbook || ' twice at ' || position FROM new_links
         GROUP BY playbook, position HAVING count(*) > 1
         UNION ALL SELECT playbook || ' twice: ' || skill FROM new_links
         GROUP BY playbook, skill HAVING count(*) > 1
         UNION ALL SELECT name || ' is taken' FROM new_skills
         WHERE name IN (SELECT name FROM skills)
         UNION ALL SELECT name || ' twice' FROM new_skills GROUP BY name HAVING count(*) > 1",
    );
    assert!(lost.is_empty(), "{lost:?}");
    assert_eq!(strings(&connection, "SELECT name FROM new_skills").len(), NEW_SKILLS);
}

#[tokio::test]
async fn a_new_store_holds_every_new_skill_and_each_says_when_its_work_is_finished() {
    let folder = tempfile::tempdir().unwrap();
    let connection = listed(&folder.path().join("state.sqlite3"));
    let names = strings(&connection, "SELECT name FROM new_skills");
    let store = Store::in_memory().unwrap();
    for name in names.iter().map(String::as_str).chain(FULLER) {
        let text = text_of(&store, name).await;
        assert!(text.contains(FINISHED), "{name}: {text}");
    }
}

#[tokio::test]
async fn migration_adds_a_closing_line_only_to_a_starter_skill_still_as_shipped() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let old = migrated_before(&path, MIGRATION);
    let shipped: String = old
        .query_row("SELECT text FROM skills WHERE name = 'Meeting minutes'", [], |row| row.get(0))
        .unwrap();
    let edit = "UPDATE skills SET text = 'My own proofreading.' WHERE name = 'Proofreading';";
    old.execute_batch(edit).unwrap();
    drop(old);
    let store = Store::open(&path).unwrap();
    assert_eq!(text_of(&store, "Proofreading").await, "My own proofreading.");
    let fuller = text_of(&store, "Meeting minutes").await;
    assert!(!shipped.contains(FINISHED), "{shipped}");
    assert!(fuller.starts_with(&format!("{shipped} ")) && fuller.contains(FINISHED), "{fuller}");
}

/// A person's own skill holding a new starter's name is theirs, so the migration keeps it as it
/// was and unflagged, and no starter playbook is given it.
#[tokio::test]
async fn migration_keeps_a_persons_own_skill_holding_a_new_starters_name() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, MIGRATION)
        .execute_batch(
            "INSERT INTO skills (name, category, description, text, updated_at)
             VALUES ('Tone change', 'Mine', '', 'My own tone.', 1);",
        )
        .unwrap();
    let store = Store::open(&path).unwrap();
    assert_eq!(text_of(&store, "Tone change").await, "My own tone.");
    let flagged: i64 = {
        let connection = store.connection.lock().unwrap();
        let sql = "SELECT starter FROM skills WHERE name = 'Tone change'";
        connection.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    assert_eq!(flagged, 0);
    let writer = skills_of(&store, "Writer").await;
    assert!(!writer.iter().any(|skill| skill == "Tone change"), "{writer:?}");
    assert!(writer.iter().any(|skill| skill == "Cutting to length"), "{writer:?}");
}

/// A playbook that isn't flagged as a starter is the person's own, so it's left as it was, and a
/// starter gets the new skills after the ones it holds.
#[tokio::test]
async fn migration_includes_new_skills_only_in_starters_after_the_skills_they_hold() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let old = migrated_before(&path, MIGRATION);
    old.execute_batch("UPDATE playbooks SET starter = 0 WHERE name = 'Writer';").unwrap();
    let held = |playbook: &str| {
        let sql = format!(
            "SELECT skill FROM playbook_skills WHERE playbook = '{playbook}' ORDER BY position"
        );
        strings(&old, &sql)
    };
    let writer = held("Writer");
    let mut summarizer = held("Summarizer");
    drop(old);
    let store = Store::open(&path).unwrap();
    assert_eq!(skills_of(&store, "Writer").await, writer);
    summarizer.extend(["Key findings".to_owned(), "Cutting to length".to_owned()]);
    assert_eq!(skills_of(&store, "Summarizer").await, summarizer);
}
