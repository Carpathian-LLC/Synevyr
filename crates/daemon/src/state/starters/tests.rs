use std::collections::BTreeSet;
use std::fmt::Write as _;

use synevyr_protocol::methods::{Grade, PlaybookInfo, SkillInfo};

use super::{
    CATEGORY_MIGRATION, FLAG_MIGRATION, MERGE_MIGRATION, everyday, general, recon, review, web,
};
use crate::fixtures::boosters;
use crate::state::tests::migrated_before;
use crate::state::{MIGRATIONS, Store};
use crate::tools::Builtin;

/// How many playbooks and skills a new store holds: the first two of each, and the ones filed
/// by category after them, less the Defense and Security Testing ones migration 25 retired, the
/// 25 everyday skills migration 31 adds, the 53 `wider` adds, and the one `helpers` adds.
const STARTER_PLAYBOOKS: usize = 12;
const STARTER_SKILLS: usize = 93;

/// The fewest starter playbooks a category holds, so each category offers a choice.
const MIN_PLAYBOOKS_PER_CATEGORY: usize = 2;

/// Every category a starter playbook is filed under. Carpathian sends the gated ones.
const PLAYBOOK_CATEGORIES: [&str; 3] = ["Research", "Writing", "Data"];

/// Every category a starter skill is filed under: the playbooks' categories, and five that
/// hold only skills.
const SKILL_CATEGORIES: [&str; 8] =
    ["Research", "Writing", "Data", "Coding", "Planning", "Support", "Studying", "Business"];

/// Phrases that stop the work to ask the person or wait on them, matched without case. A starter
/// works from what the request and the workspace show, and states what it assumed instead, so a
/// Play runs with no one there to answer.
const ASKING: [&str; 19] = [
    "ask the person",
    "ask the user",
    "ask which",
    "ask what",
    "ask how",
    "ask who",
    "ask whether",
    "ask for the",
    "ask for examples",
    "or ask",
    "and ask",
    "ask them",
    "wait for",
    "wait until",
    "check with the person",
    "confirm with the person",
    "the person to confirm",
    "unless the person agrees",
    "before going on",
];

/// Each category `MERGE_MIGRATION` folds into another, spelled as a person might have saved it,
/// with the category it files that playbook or skill under.
const MERGED: [(&str, &str); 6] = [
    ("Reporting", "Writing"),
    ("configuration review", "Defense"),
    ("RECONNAISSANCE", "Defense"),
    ("Network Assessment", "Security Testing"),
    ("Web Application Testing", "Security Testing"),
    ("api testing", "Security Testing"),
];

/// The starters that only read public sources, so a fetch can run without asking each time.
const PREAUTHORIZED: [&str; 3] = ["Comparison analyst", "Fact checker", "Researcher"];

async fn starters() -> (Vec<PlaybookInfo>, Vec<SkillInfo>) {
    let store = Store::in_memory().unwrap();
    (store.playbooks().await.unwrap(), store.skills().await.unwrap())
}

/// A store at the schema from before categories, changed by `change`, then opened, so every
/// migration from the category one on runs over what `change` left.
fn opened_after(change: &str) -> (tempfile::TempDir, Store) {
    opened_before(CATEGORY_MIGRATION, change)
}

/// A store at the schema from before `migration`, changed by `change`, then opened, so every
/// migration from `migration` on runs over what `change` left.
fn opened_before(migration: &str, change: &str) -> (tempfile::TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let before = MIGRATIONS.iter().position(|sql| *sql == migration).unwrap();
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
async fn every_starter_playbook_is_filed_under_a_known_category_each_holding_a_choice() {
    let (playbooks, _) = starters().await;
    for info in &playbooks {
        let category = info.playbook.category.as_str();
        assert!(PLAYBOOK_CATEGORIES.contains(&category), "{}: {category:?}", info.playbook.name);
    }
    for category in PLAYBOOK_CATEGORIES {
        let held = playbooks.iter().filter(|info| info.playbook.category == category).count();
        assert!(held >= MIN_PLAYBOOKS_PER_CATEGORY, "{category} holds {held} playbooks");
    }
}

#[tokio::test]
async fn every_starter_skill_is_filed_under_a_known_category_each_holding_one() {
    let (_, skills) = starters().await;
    for info in &skills {
        let category = info.skill.category.as_str();
        assert!(SKILL_CATEGORIES.contains(&category), "{}: {category:?}", info.skill.name);
    }
    for category in SKILL_CATEGORIES {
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

/// The starters that assess systems, which the recon, web and review migrations seed, so each
/// states the authorized scope.
fn assessing() -> Vec<String> {
    let mut names = Vec::new();
    for migration in [recon::MIGRATION, web::MIGRATION, review::MIGRATION] {
        let connection = listed(migration);
        let mut statement = connection.prepare("SELECT name FROM new_playbooks").unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        names.extend(rows.collect::<Result<Vec<String>, _>>().unwrap());
    }
    names
}

#[tokio::test]
async fn every_security_starter_states_the_scope_it_works_in() {
    let assessing = assessing();
    let (playbooks, _) = starters().await;
    for info in &playbooks {
        let spec = &info.playbook;
        let boundary = if assessing.contains(&spec.name) {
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
    assert!(recon.tools == ["command.run"] && recon.skills.is_empty(), "{recon:?}");
    assert_eq!(recon.category, "");
    let skills = store.skills().await.unwrap();
    let scope = skills.iter().find(|info| info.skill.name == "Scope check").unwrap();
    assert_eq!((scope.skill.text.as_str(), scope.skill.category.as_str()), ("My own check.", ""));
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
    assert_eq!(checker.skills, ["Claim breakdown", "Search strategy"]);
}

/// The names in `table` whose starter flag is off, sorted.
fn unflagged(store: &Store, table: &str) -> Vec<String> {
    let connection = store.connection.lock().unwrap();
    let sql = format!("SELECT name FROM {table} WHERE starter = 0 ORDER BY name");
    let mut statement = connection.prepare(&sql).unwrap();
    statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
}

#[tokio::test]
async fn a_new_store_flags_every_playbook_and_skill_as_a_starter() {
    let store = Store::in_memory().unwrap();
    assert_eq!(unflagged(&store, "playbooks"), Vec::<String>::new());
    assert_eq!(unflagged(&store, "skills"), Vec::<String>::new());
}

/// A person's own playbook or skill holding a starter's name or category, and a starter a
/// person filed elsewhere, are theirs, so the flag stays off on each.
#[tokio::test]
async fn flag_migration_leaves_a_persons_own_playbooks_and_skills_unflagged() {
    let (_folder, store) = opened_before(
        FLAG_MIGRATION,
        "DELETE FROM playbooks WHERE name = 'Writer';
         INSERT INTO playbooks (name, category, description, instructions, model, updated_at)
         VALUES ('Writer', '', '', 'My own.', NULL, 1),
                ('Notes', 'Research', '', 'Take notes.', NULL, 1);
         UPDATE playbooks SET category = 'Mine' WHERE name = 'Summarizer';
         INSERT INTO skills (name, category, description, text, updated_at)
         VALUES ('My check', 'Research', '', 'Check.', 1);",
    );
    assert_eq!(unflagged(&store, "playbooks"), ["Notes", "Summarizer", "Writer"]);
    assert_eq!(unflagged(&store, "skills"), ["My check"]);
}

/// A playbook and a skill named `Mine <n>` under each old category `MERGED` lists, and two
/// under categories the migration leaves alone.
fn saved_under_old_categories() -> String {
    let kept = [("Kept 0", "Gardening"), ("Kept 1", "Reporting tools")];
    let mine = MERGED.iter().enumerate().map(|(n, (old, _))| (format!("Mine {n}"), *old));
    let mut sql = String::new();
    for (name, category) in mine.chain(kept.map(|(name, category)| (name.to_owned(), category))) {
        write!(
            sql,
            "INSERT INTO playbooks (name, category, description, instructions, model, updated_at)
             VALUES ('{name}', '{category}', '', 'Mine.', NULL, 1);
             INSERT INTO skills (name, category, description, text, updated_at)
             VALUES ('{name}', '{category}', '', 'Mine.', 1);"
        )
        .unwrap();
    }
    sql
}

/// The category of the playbook and of the skill named `name`.
async fn categories_of(store: &Store, name: &str) -> (String, String) {
    let playbook = store.playbook(name).await.unwrap().unwrap().playbook;
    let skills = store.skills().await.unwrap();
    let skill = skills.into_iter().find(|info| info.skill.name == name).unwrap();
    (playbook.category, skill.skill.category)
}

#[tokio::test]
async fn merge_migration_files_a_persons_own_from_each_old_category_under_its_new_one() {
    let (_folder, store) = opened_before(MERGE_MIGRATION, &saved_under_old_categories());
    for (n, (old, new)) in MERGED.iter().enumerate() {
        let (playbook, skill) = categories_of(&store, &format!("Mine {n}")).await;
        assert_eq!((playbook.as_str(), skill.as_str()), (*new, *new), "{old}");
    }
}

#[tokio::test]
async fn merge_migration_leaves_a_category_it_does_not_fold_as_it_was() {
    let (_folder, store) = opened_before(MERGE_MIGRATION, &saved_under_old_categories());
    for (name, category) in [("Kept 0", "Gardening"), ("Kept 1", "Reporting tools")] {
        let (playbook, skill) = categories_of(&store, name).await;
        assert_eq!((playbook.as_str(), skill.as_str()), (category, category), "{name}");
    }
}

#[tokio::test]
async fn merge_migration_files_the_starters_seeded_under_old_categories_and_keeps_their_flag() {
    let (_folder, store) = opened_before(MERGE_MIGRATION, "");
    let playbook = store.playbook("Report writer").await.unwrap().unwrap().playbook;
    assert_eq!(playbook.category, "Writing");
    assert_eq!(unflagged(&store, "playbooks"), Vec::<String>::new());
    assert_eq!(unflagged(&store, "skills"), Vec::<String>::new());
}

/// A person's own skill holding an everyday starter's name is theirs, so migration 31 keeps it
/// as it was and unflagged, and seeds the rest.
#[tokio::test]
async fn everyday_migration_keeps_a_persons_own_skill_holding_a_starters_name() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    migrated_before(&path, everyday::MIGRATION)
        .execute_batch(
            "INSERT INTO skills (name, category, description, text, updated_at)
             VALUES ('Code review', 'Mine', '', 'My own review.', 1);",
        )
        .unwrap();
    let store = Store::open(&path).unwrap();
    let skills = store.skills().await.unwrap();
    let mine = skills.iter().find(|info| info.skill.name == "Code review").unwrap();
    let kept = (mine.skill.text.as_str(), mine.skill.category.as_str());
    assert_eq!(kept, ("My own review.", "Mine"));
    assert_eq!(unflagged(&store, "skills"), ["Code review"]);
    assert_eq!(skills.len(), STARTER_SKILLS);
}

#[tokio::test]
async fn every_starter_skill_playbook_and_play_reads_without_shouting_or_scripted_rituals() {
    let store = Store::in_memory().unwrap();
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare(
            "SELECT 'skill ' || name, description || ' ' || text FROM skills WHERE starter = 1
             UNION ALL
             SELECT 'playbook ' || name, description || ' ' || instructions FROM playbooks
             WHERE starter = 1
             UNION ALL
             SELECT 'play ' || playbook || ': ' || name, name || ' ' || instructions FROM plays
             WHERE playbook IN (SELECT name FROM playbooks WHERE starter = 1)",
        )
        .unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    let mut read = 0;
    for row in rows {
        let (starter, text): (String, String) = row.unwrap();
        assert_eq!(boosters(&text), Vec::<&str>::new(), "{starter}");
        read += 1;
    }
    assert!(read > STARTER_SKILLS + STARTER_PLAYBOOKS, "{read}");
}

/// The sentences in `text` that open with "Ask", and the phrases in it that stop to ask or wait.
fn asking(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let opened = text
        .split(['.', ':', '?', '!', '\n'])
        .map(str::trim_start)
        .filter(|sentence| sentence.starts_with("Ask "))
        .map(str::to_owned);
    let starts_word = |at: usize| !lower[..at].ends_with(char::is_alphabetic);
    let said = |phrase: &&str| lower.match_indices(*phrase).any(|(at, _)| starts_word(at));
    let phrases = ASKING.into_iter().filter(said).map(str::to_owned);
    opened.chain(phrases).collect()
}

#[tokio::test]
async fn every_starter_skill_and_playbook_works_on_without_asking_or_waiting() {
    let store = Store::in_memory().unwrap();
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare(
            "SELECT 'skill ' || name, description || ' ' || text FROM skills WHERE starter = 1
             UNION ALL
             SELECT 'playbook ' || name, description || ' ' || instructions FROM playbooks
             WHERE starter = 1",
        )
        .unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
    let mut read = 0;
    for row in rows {
        let (starter, text): (String, String) = row.unwrap();
        assert_eq!(asking(&text), Vec::<String>::new(), "{starter}");
        read += 1;
    }
    assert_eq!(read, STARTER_SKILLS + STARTER_PLAYBOOKS);
}
