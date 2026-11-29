use std::collections::HashSet;

use synevyr_protocol::methods::Wire;

use super::{PRESETS, entries, find};

#[test]
fn presets_ids_are_unique_and_safe_as_provider_names() {
    let ids: HashSet<&str> = PRESETS.iter().map(|p| p.id).collect();
    assert_eq!(ids.len(), PRESETS.len());
    for preset in PRESETS {
        assert!(crate::names::is_valid(preset.id), "{}", preset.id);
    }
}

#[test]
fn presets_hosted_platforms_use_https_and_local_ones_use_loopback() {
    for preset in PRESETS.iter().filter(|p| !p.base_url.is_empty()) {
        let expected = if preset.local { "http://127.0.0.1:" } else { "https://" };
        assert!(preset.base_url.starts_with(expected), "{}: {}", preset.id, preset.base_url);
        assert!(!preset.base_url.ends_with('/'), "{}", preset.id);
    }
}

#[test]
fn presets_cover_every_wire_format() {
    for wire in [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini] {
        assert!(PRESETS.iter().any(|p| p.wire == wire), "{wire:?}");
    }
}

#[test]
fn presets_carpathian_is_one_entry_among_the_rest() {
    assert_eq!(find("carpathian").unwrap().wire, Wire::OpenAi);
    assert!(PRESETS.len() > 10);
}

#[test]
fn find_unknown_id_is_none() {
    assert_eq!(find("nope"), None);
}

#[test]
fn entries_mirror_the_presets_in_order() {
    let ids: Vec<String> = entries().into_iter().map(|e| e.id).collect();
    let expected: Vec<&str> = PRESETS.iter().map(|p| p.id).collect();
    assert_eq!(ids, expected);
}
