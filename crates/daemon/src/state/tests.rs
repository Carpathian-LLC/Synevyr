use std::path::Path;

use super::starters::retired::register_digest;
use super::{MIGRATIONS, ProviderRow, StateError, Store};

/// How many migrations had run when run steps didn't yet keep their instruction.
const BEFORE_INSTRUCTIONS: usize = 2;

/// A store at `path`, set up as the daemon opens one, at the schema from before `migration`,
/// so a test can write the rows that migration meets or run it over the tables it was written
/// for. Opening `path` as a [`Store`] then runs every migration from `migration` on.
pub(super) fn migrated_before(path: &Path, migration: &str) -> rusqlite::Connection {
    let before = MIGRATIONS.iter().position(|sql| *sql == migration).unwrap();
    let old = rusqlite::Connection::open(path).unwrap();
    old.pragma_update(None, "foreign_keys", true).unwrap();
    register_digest(&old).unwrap();
    for sql in &MIGRATIONS[..before] {
        old.execute_batch(sql).unwrap();
    }
    old.pragma_update(None, "user_version", i64::try_from(before).unwrap()).unwrap();
    old
}

fn row(name: &str, models: &[&str]) -> ProviderRow {
    ProviderRow {
        name: name.into(),
        catalog: "openai".into(),
        base_url: "https://api.example.test/v1".into(),
        models: models.iter().map(|m| (*m).to_owned()).collect(),
    }
}

#[tokio::test]
async fn insert_provider_then_list_returns_it_with_sorted_models() {
    let store = Store::in_memory().unwrap();
    assert!(store.insert_provider(row("b", &["z", "a"])).await.unwrap());
    store.insert_provider(row("a", &[])).await.unwrap();
    let providers = store.providers().await.unwrap();
    assert_eq!(providers, [row("a", &[]), row("b", &["a", "z"])]);
}

#[tokio::test]
async fn insert_provider_duplicate_name_is_refused_and_keeps_the_original() {
    let store = Store::in_memory().unwrap();
    store.insert_provider(row("a", &["m"])).await.unwrap();
    assert!(!store.insert_provider(row("a", &["other"])).await.unwrap());
    assert_eq!(store.providers().await.unwrap(), [row("a", &["m"])]);
}

#[tokio::test]
async fn replace_models_swaps_the_list() {
    let store = Store::in_memory().unwrap();
    store.insert_provider(row("a", &["old"])).await.unwrap();
    store.replace_models("a", vec!["new".into()]).await.unwrap();
    assert_eq!(store.providers().await.unwrap()[0].models, ["new"]);
}

#[tokio::test]
async fn replace_models_for_a_missing_provider_writes_nothing() {
    let store = Store::in_memory().unwrap();
    store.replace_models("ghost", vec!["m".into()]).await.unwrap();
    assert_eq!(store.providers().await.unwrap(), []);
}

#[tokio::test]
async fn remove_provider_deletes_it_and_its_models() {
    let store = Store::in_memory().unwrap();
    store.insert_provider(row("a", &["m"])).await.unwrap();
    assert!(store.remove_provider("a").await.unwrap());
    assert!(!store.remove_provider("a").await.unwrap());
    store.insert_provider(row("a", &[])).await.unwrap();
    assert_eq!(store.providers().await.unwrap(), [row("a", &[])]);
}

#[tokio::test]
async fn open_reopening_a_file_keeps_its_data_and_runs_no_migration_twice() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    Store::open(&path).unwrap().insert_provider(row("a", &["m"])).await.unwrap();
    let reopened = Store::open(&path).unwrap();
    assert_eq!(reopened.providers().await.unwrap(), [row("a", &["m"])]);
}

#[test]
fn open_file_from_a_newer_synevyr_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let newer = MIGRATIONS.len() + 1;
    let stored = i64::try_from(newer).unwrap();
    rusqlite::Connection::open(&path).unwrap().pragma_update(None, "user_version", stored).unwrap();
    let error = Store::open(&path).err().unwrap();
    assert!(matches!(error, StateError::TooNew { found, .. } if found == newer), "{error}");
}

/// Such a run's later steps have no instruction stored, so it can't go on as it was saved, and
/// it predates workspaces, so no list would show it.
#[tokio::test]
async fn open_a_store_from_before_steps_kept_instructions_clears_its_waiting_runs() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.sqlite3");
    let old = rusqlite::Connection::open(&path).unwrap();
    for sql in &MIGRATIONS[..BEFORE_INSTRUCTIONS] {
        old.execute_batch(sql).unwrap();
    }
    old.pragma_update(None, "user_version", i64::try_from(BEFORE_INSTRUCTIONS).unwrap()).unwrap();
    old.execute_batch(
        "INSERT INTO runs (id, workflow, controller, input, status, started_at)
         VALUES (1, 'w', 'app', 'x', 'waiting', 0);
         INSERT INTO run_steps (run, position, name, kind, status, output)
         VALUES (1, 0, 'Check', 'approval', 'waiting', '');",
    )
    .unwrap();
    drop(old);
    assert_eq!(Store::open(&path).unwrap().run_info(1).await.unwrap(), None);
}

#[tokio::test]
async fn keep_access_keeps_one_copy_and_forget_access_deletes_it() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.kept_access().await.unwrap(), None);
    store.keep_access("{\"a\":1}".into(), 10).await.unwrap();
    store.keep_access("{\"b\":2}".into(), 20).await.unwrap();
    assert_eq!(store.kept_access().await.unwrap(), Some(("{\"b\":2}".into(), 20)));
    store.forget_access().await.unwrap();
    assert_eq!(store.kept_access().await.unwrap(), None);
}
