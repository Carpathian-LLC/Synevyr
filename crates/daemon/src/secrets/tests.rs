use serde_json::json;
use synevyr_protocol::Home;

use super::{KeychainStore, MemoryStore, Secret, SecretStore, blank_value, provider_account};

#[test]
fn secret_debug_never_shows_the_value() {
    let shown = format!("{:?}", Secret::new("sk-live-123".into()));
    assert_eq!(shown, "Secret(<redacted>)");
}

fn key(value: &str) -> Secret {
    Secret::new(value.into())
}

#[test]
fn excerpt_long_text_keeps_its_start() {
    assert_eq!(Secret::excerpt(&"x".repeat(1_000), None).chars().count(), 300);
    assert_eq!(Secret::excerpt("short", None), "short");
}

#[test]
fn excerpt_echoed_key_is_blanked_everywhere() {
    let shown = Secret::excerpt("bad key test-key, test-key", Some(&key("test-key")));
    assert_eq!(shown, "bad key [API key], [API key]");
}

#[test]
fn excerpt_placeholder_key_shorter_than_the_floor_leaves_words_whole() {
    let body = "registry.ollama.ai/library/gemma:2b does not support tools";
    assert_eq!(Secret::excerpt(body, Some(&key("ollama"))), body);
}

#[test]
fn excerpt_key_across_the_cut_leaves_no_part_of_it() {
    let text = format!("{}test-key", "a".repeat(296));
    let cut = Secret::excerpt(&text, Some(&key("test-key")));
    assert!(!cut.contains("test"), "{cut}");
    assert_eq!(cut.chars().count(), 300);
}

#[test]
fn blank_puts_the_label_in_place_of_every_copy_and_leaves_a_placeholder_whole() {
    assert_eq!(
        key("token-abcdefgh").blank("a token-abcdefgh b token-abcdefgh", "[T]"),
        "a [T] b [T]"
    );
    assert_eq!(key("dev").blank("dev mode", "[MODE]"), "dev mode");
}

#[test]
fn blank_value_passes_every_string_and_field_name_through_and_keeps_the_rest() {
    let value = json!({ "ab": ["xab", 3, true, null, { "b": "a" }] });
    let blanked = blank_value(value, &|text| text.replace('a', "_"));
    assert_eq!(blanked, json!({ "_b": ["x_b", 3, true, null, { "b": "_" }] }));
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
