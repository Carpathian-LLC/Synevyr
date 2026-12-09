use std::collections::BTreeSet;

use synevyr_protocol::methods::{Grade, PlaybookInfo, SkillInfo};

use super::{CATEGORY_MIGRATION, general, recon, review, web};
use crate::state::{MIGRATIONS, Store};
use crate::tools::Builtin;

/// How many playbooks and skills a new store holds: the first three of each, and the ones
/// filed by category after them.
const STARTER_PLAYBOOKS: usize = 28;
const STARTER_SKILLS: usize = 32;

/// The fewest starter playbooks a category holds, so each category offers a choice.
const MIN_PLAYBOOKS_PER_CATEGORY: usize = 2;

/// Every category a starter is filed under.
const CATEGORIES: [&str; 10] = [
    "Research",
    "Writing",
    "Data",
    "Reconnaissance",
    "Web Application Testing",
    "API Testing",
    "Network Assessment",
    "Configuration Review",
    "Reporting",
    "Defense",
];

/// The categories whose playbooks assess systems, so each states the authorized scope.
const ASSESSMENT: [&str; 6] = [
    "Reconnaissance",
    "Web Application Testing",
    "API Testing",
    "Network Assessment",
    "Configuration Review",
    "Reporting",
];

/// The starters that only read public sources, so a fetch can run without asking each time.
const PREAUTHORIZED: [&str; 5] = [
    "Comparison analyst",
    "Fact checker",
    "Passive recon",
    "Researcher",
    "Vulnerability researcher",
];

async fn starters() -> (Vec<PlaybookInfo>, Vec<SkillInfo>) {
    let store = Store::in_memory().unwrap();
    (store.playbooks().await.unwrap(), store.skills().await.unwrap())
}

/// A store at the schema from before categories, changed by `change`, then opened, so every
/// migration from the category one on runs over what `change` left.
fn opened_after(change: &str) -> (tempfile::TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let before = MIGRATIONS.iter().position(|sql| *sql == CATEGORY_MIGRATION).unwrap();
    let old = rusqlite::Connection::open(&path).unwrap();
    old.pragma_update(None, "foreign_keys", true).unwrap();
    for sql in &MIGRATIONS[..before] {
        old.execute_batch(sql).unwrap();
    }
    old.execute_batch(change).unwrap();
    old.pragma_update(None, "user_version", i64::try_from(before).unwrap()).unwrap();
    drop(old);
    let store = Store::open(&path).unwrap();
    (folder, store)
}

#[tokio::test]
async fn a_new_store_holds_every_starter_playbook_and_skill() {
    let (playbooks, skills) = starters().await;
    assert_eq!(playbooks.len(), STARTER_PLAYBOOKS);
    assert_eq!(skills.len(), STARTER_SKILLS);
}

#[tokio::test]
async fn every_starter_is_filed_under_a_known_category_each_holding_playbooks_and_skills() {
    let (playbooks, skills) = starters().await;
    for info in &playbooks {
        let category = info.playbook.category.as_str();
        assert!(CATEGORIES.contains(&category), "{}: {category:?}", info.playbook.name);
    }
    for info in &skills {
        let category = info.skill.category.as_str();
        assert!(CATEGORIES.contains(&category), "{}: {category:?}", info.skill.name);
    }
    for category in CATEGORIES {
        let held = playbooks.iter().filter(|info| info.playbook.category == category).count();
        assert!(held >= MIN_PLAYBOOKS_PER_CATEGORY, "{category} holds {held} playbooks");
        assert!(skills.iter().any(|info| info.skill.category == category), "{category}");
    }
}

#[tokio::test]
async fn every_starter_playbook_includes_a_skill_and_offers_only_built_in_tools() {
    let (playbooks, _) = starters().await;
    for info in &playbooks {
        let spec = &info.playbook;
        assert!(!spec.skills.is_empty(), "{}", spec.name);
        assert!(!spec.description.is_empty() && !spec.instructions.is_empty(), "{}", spec.name);
        for tool in &spec.tools {
            assert!(Builtin::called(tool).is_some(), "{}: {tool}", spec.name);
        }
    }
}

#[tokio::test]
async fn only_the_public_source_readers_preauthorize_and_only_a_fetch_below_g3() {
    let (playbooks, _) = starters().await;
    let mut preauthorizing = BTreeSet::new();
    for info in &playbooks {
        let spec = &info.playbook;
        for tool in &spec.preauthorized {
            assert!(spec.tools.contains(tool), "{}: {tool}", spec.name);
            let floor = Builtin::called(tool).map(Builtin::floor);
            assert!(floor.is_some_and(|grade| grade < Grade::G3), "{}: {tool}", spec.name);
            assert_eq!(tool, "web.fetch", "{}", spec.name);
            preauthorizing.insert(spec.name.as_str());
        }
    }
    assert_eq!(preauthorizing, BTreeSet::from(PREAUTHORIZED));
}

#[tokio::test]
async fn every_security_starter_states_the_scope_it_works_in() {
    let (playbooks, _) = starters().await;
    for info in &playbooks {
        let spec = &info.playbook;
        let boundary = if ASSESSMENT.contains(&spec.category.as_str()) {
            "written permission to test"
        } else if spec.category == "Defense" {
            "own or defend"
        } else {
            continue;
        };
        assert!(spec.instructions.contains(boundary), "{}", spec.name);
    }
}

/// What a seeding migration lists, on a connection migrated up to it, before `seeding!` copies
/// the lists in. Copying leaves out a link to a skill it can't find, so only the lists show one.
fn listed(migration: &str) -> rusqlite::Connection {
    let at = MIGRATIONS.iter().position(|sql| *sql == migration).unwrap();
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    connection.pragma_update(None, "foreign_keys", true).unwrap();
    for sql in &MIGRATIONS[..at] {
        connection.execute_batch(sql).unwrap();
    }
    let (listing, _) = migration.split_once("CREATE TEMP TABLE own_playbooks").unwrap();
    connection.execute_batch(listing).unwrap();
    connection
}

#[test]
fn every_starter_link_and_tool_names_a_playbook_and_skill_its_migration_seeds_or_finds() {
    for migration in [general::MIGRATION, recon::MIGRATION, web::MIGRATION, review::MIGRATION] {
        let lost: Vec<String> = listed(migration)
            .prepare(
                "SELECT playbook || ': ' || skill FROM new_links
                 WHERE skill NOT IN (SELECT name FROM new_skills UNION SELECT name FROM skills)
                    OR playbook NOT IN (SELECT name FROM new_playbooks)
                 UNION ALL SELECT playbook || ': ' || tool FROM new_tools
                 WHERE playbook NOT IN (SELECT name FROM new_playbooks)
                 UNION ALL SELECT playbook || ' twice at ' || position FROM new_links
                 GROUP BY playbook, position HAVING count(*) > 1",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(lost.is_empty(), "{lost:?}");
    }
}

#[tokio::test]
async fn migration_files_the_first_starters_keeps_edits_and_leaves_a_persons_own_uncategorized() {
    let (_folder, store) = opened_after(
        "DELETE FROM playbooks WHERE name = 'Writer';
         UPDATE playbooks SET instructions = 'Mine.' WHERE name = 'Researcher';
         INSERT INTO playbooks (name, description, instructions, model, updated_at)
         VALUES ('Notes', '', 'Take notes.', NULL, 1);",
    );
    assert!(store.playbook("Writer").await.unwrap().is_none());
    let researcher = store.playbook("Researcher").await.unwrap().unwrap().playbook;
    assert_eq!(researcher.category, "Research");
    assert_eq!(researcher.instructions, "Mine.");
    let notes = store.playbook("Notes").await.unwrap().unwrap().playbook;
    assert_eq!(notes.category, "");
    let skills = store.skills().await.unwrap();
    let plain = skills.iter().find(|info| info.skill.name == "Plain language").unwrap();
    assert_eq!(plain.skill.category, "Writing");
    let checker = store.playbook("Fact checker").await.unwrap().unwrap().playbook;
    assert_eq!(checker.category, "Research");
}

/// A person's own playbook or skill that holds a starter's name is theirs, so the migration
/// neither replaces it nor gives a new starter a skill it didn't write.
#[tokio::test]
async fn migration_keeps_a_persons_own_playbook_and_skill_holding_a_starters_name() {
    let (_folder, store) = opened_after(
        "INSERT INTO playbooks (name, description, instructions, model, updated_at)
         VALUES ('Passive recon', '', 'My own.', NULL, 1);
         INSERT INTO skills (name, description, text, updated_at)
         VALUES ('Scope check', '', 'My own check.', 1);",
    );
    let recon = store.playbook("Passive recon").await.unwrap().unwrap().playbook;
    assert_eq!(recon.instructions, "My own.");
    assert!(recon.tools.is_empty() && recon.skills.is_empty(), "{recon:?}");
    assert_eq!(recon.category, "");
    let skills = store.skills().await.unwrap();
    let scope = skills.iter().find(|info| info.skill.name == "Scope check").unwrap();
    assert_eq!((scope.skill.text.as_str(), scope.skill.category.as_str()), ("My own check.", ""));
    let mapper = store.playbook("Surface mapper").await.unwrap().unwrap().playbook;
    assert!(!mapper.skills.contains(&"Scope check".to_owned()), "{mapper:?}");
    assert!(!mapper.skills.is_empty());
}

/// A first starter skill a person deleted stays deleted, and the starters that would have
/// included it are seeded without it.
#[tokio::test]
async fn migration_seeds_a_starter_without_a_first_starter_skill_a_person_deleted() {
    let (_folder, store) = opened_after(
        "DELETE FROM playbook_skills WHERE skill = 'Source checking';
         DELETE FROM skills WHERE name = 'Source checking';",
    );
    let skills = store.skills().await.unwrap();
    assert!(skills.iter().all(|info| info.skill.name != "Source checking"));
    let checker = store.playbook("Fact checker").await.unwrap().unwrap().playbook;
    assert_eq!(checker.skills, ["Claim breakdown"]);
}
