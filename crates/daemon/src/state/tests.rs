use super::{MIGRATIONS, ProviderRow, StateError, Store};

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
