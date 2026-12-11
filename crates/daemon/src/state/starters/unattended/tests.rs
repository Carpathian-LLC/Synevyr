use std::collections::BTreeMap;

use super::MIGRATION;
use crate::state::Store;
use crate::state::tests::migrated_before;

/// How many starter skills and playbooks the migration rewrites.
const SKILLS: usize = 35;
const PLAYBOOKS: usize = 7;

/// Texts by the name of the skill or playbook that holds each.
type Texts = BTreeMap<String, String>;

/// Each name `sql` returns, with the text beside it.
fn rows(connection: &rusqlite::Connection, sql: &str) -> Texts {
    let mut statement = connection.prepare(sql).unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

/// Every rewrite by name: the skills' texts, then the playbooks' instructions.
fn rewrites() -> (Texts, Texts) {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let listing = concat!(
        listing_tables!(),
        rewrite_tables!(),
        super::older::rewrites!(),
        super::newer::rewrites!()
    );
    connection.execute_batch(listing).unwrap();
    let skills = rows(&connection, "SELECT name, text FROM rewritten_skills");
    (skills, rows(&connection, "SELECT name, instructions FROM rewritten_playbooks"))
}

/// The text of every starter skill and the instructions of every starter playbook the store at
/// `connection` holds, by name.
fn starters(connection: &rusqlite::Connection) -> (Texts, Texts) {
    let skills = rows(connection, "SELECT name, text FROM skills WHERE starter = 1");
    (skills, rows(connection, "SELECT name, instructions FROM playbooks WHERE starter = 1"))
}

/// The names in `rewritten` whose text `held` holds already, or doesn't hold at all.
fn unchanged(rewritten: &Texts, held: &Texts) -> Vec<String> {
    let same = |(name, text): &(&String, &String)| held.get(*name).is_none_or(|was| was == *text);
    rewritten.iter().filter(same).map(|(name, _)| name.clone()).collect()
}

#[tokio::test]
async fn a_new_store_holds_every_rewrite_word_for_word() {
    let (skills, playbooks) = rewrites();
    assert_eq!((skills.len(), playbooks.len()), (SKILLS, PLAYBOOKS));
    let store = Store::in_memory().unwrap();
    let (held_skills, held_playbooks) = starters(&store.connection.lock().unwrap());
    for (name, text) in &skills {
        assert_eq!(held_skills.get(name), Some(text), "{name}");
    }
    for (name, instructions) in &playbooks {
        assert_eq!(held_playbooks.get(name), Some(instructions), "{name}");
    }
}

#[test]
fn every_rewrite_changes_a_starter_the_store_held_before_the_migration() {
    let folder = tempfile::tempdir().unwrap();
    let old = migrated_before(&folder.path().join("state.sqlite3"), MIGRATION);
    let (held_skills, held_playbooks) = starters(&old);
    let (skills, playbooks) = rewrites();
    assert_eq!(unchanged(&skills, &held_skills), Vec::<String>::new());
    assert_eq!(unchanged(&playbooks, &held_playbooks), Vec::<String>::new());
}

/// A starter a person edited keeps the edit, whatever it says, and an untouched one beside it
/// gets its rewrite.
#[tokio::test]
async fn migration_keeps_a_starter_skill_and_playbook_a_person_edited() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, MIGRATION)
        .execute_batch(
            "UPDATE skills SET text = 'Ask me which shell first.' WHERE name = 'Shell commands';
             UPDATE playbooks SET instructions = 'Ask me who reads it.' WHERE name = 'Writer';",
        )
        .unwrap();
    let store = Store::open(&path).unwrap();
    let (skills, playbooks) = starters(&store.connection.lock().unwrap());
    assert_eq!(skills["Shell commands"], "Ask me which shell first.");
    assert_eq!(playbooks["Writer"], "Ask me who reads it.");
    let (rewritten, _) = rewrites();
    assert_eq!(skills["Regular expressions"], rewritten["Regular expressions"]);
}
