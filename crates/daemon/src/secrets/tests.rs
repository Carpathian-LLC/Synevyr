use synevyr_protocol::Home;

use super::{KeychainStore, MemoryStore, Secret, SecretStore, provider_account};

#[test]
fn secret_debug_never_shows_the_value() {
    let shown = format!("{:?}", Secret::new("sk-live-123".into()));
    assert_eq!(shown, "Secret(<redacted>)");
}

#[test]
fn memory_store_set_get_delete_round_trips() {
    let store = MemoryStore::default();
    assert_eq!(store.get("a").unwrap(), None);
    store.set("a", &Secret::new("one".into())).unwrap();
    assert_eq!(store.get("a").unwrap().unwrap().expose(), "one");
    store.set("a", &Secret::new("two".into())).unwrap();
    assert_eq!(store.get("a").unwrap().unwrap().expose(), "two");
    store.delete("a").unwrap();
    assert_eq!(store.get("a").unwrap(), None);
}

#[test]
fn memory_store_deleting_nothing_is_not_an_error() {
    MemoryStore::default().delete("missing").unwrap();
}

#[test]
fn keychain_store_service_is_unique_to_its_home() {
    let a = KeychainStore::for_home(&Home::at("/tmp/a"));
    let b = KeychainStore::for_home(&Home::at("/tmp/b"));
    assert_ne!(a.service, b.service);
    assert!(a.service.starts_with("synevyr-"), "{}", a.service);
}

#[test]
fn provider_account_names_the_provider() {
    assert_eq!(provider_account("openai"), "provider/openai");
}
