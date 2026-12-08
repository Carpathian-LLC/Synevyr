use serde_json::json;
use synevyr_protocol::ErrorCode;
use synevyr_testkit::assert_names_no_command;

use super::{pinned, resolve};
use crate::state::ProviderRow;

fn provider(name: &str, models: &[&str]) -> ProviderRow {
    ProviderRow {
        name: name.into(),
        catalog: "openai".into(),
        base_url: "https://x.test/v1".into(),
        models: models.iter().map(|m| (*m).to_owned()).collect(),
    }
}

fn routed(requested: Option<&str>, providers: &[ProviderRow]) -> (String, String) {
    let route = resolve(requested, providers).unwrap();
    (route.provider.name, route.model)
}

#[test]
fn resolve_no_providers_fails_with_how_to_add_one() {
    let error = resolve(Some("m"), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::NO_PROVIDER);
    assert!(error.message.contains("Connect one"), "{}", error.message);
}

#[test]
fn resolve_refusals_say_what_to_do_without_a_command_line_flag() {
    let several = [provider("a", &["x"]), provider("b", &["x", "y"])];
    for refusal in [
        resolve(None, &[]),
        resolve(Some("nope"), &several),
        resolve(None, &[provider("a", &[])]),
        resolve(None, &several),
        resolve(Some("x"), &several),
    ] {
        assert_names_no_command(&refusal.unwrap_err().message);
    }
}

#[test]
fn resolve_bare_model_goes_to_the_provider_that_offers_it() {
    let providers = [provider("a", &["x"]), provider("b", &["y"])];
    assert_eq!(routed(Some("y"), &providers), ("b".into(), "y".into()));
}

#[test]
fn resolve_model_offered_twice_requires_the_provider_and_lists_both() {
    let providers = [provider("a", &["x"]), provider("b", &["x", "y"])];
    let error = resolve(Some("x"), &providers).unwrap_err();
    assert_eq!(error.code, ErrorCode::MODEL_REQUIRED);
    assert_eq!(error.data, Some(json!({ "available": ["a/x", "b/x"] })));
    assert!(error.message.contains("a/x") && error.message.contains("b/x"), "{}", error.message);
}

#[test]
fn resolve_model_id_that_starts_with_another_providers_name_is_reached_by_its_own_prefix() {
    let providers = [provider("openai", &["gpt-4o"]), provider("openrouter", &["openai/gpt-4o"])];
    assert_eq!(routed(Some("openai/gpt-4o"), &providers), ("openai".into(), "gpt-4o".into()));
    assert_eq!(
        routed(Some("openrouter/openai/gpt-4o"), &providers),
        ("openrouter".into(), "openai/gpt-4o".into())
    );
}

#[test]
fn resolve_provider_prefix_picks_that_provider_even_for_an_unlisted_model() {
    let providers = [provider("a", &["x"]), provider("b", &["x"])];
    assert_eq!(routed(Some("b/x"), &providers), ("b".into(), "x".into()));
    assert_eq!(routed(Some("b/new"), &providers), ("b".into(), "new".into()));
}

#[test]
fn resolve_model_id_containing_a_slash_still_matches_its_provider() {
    let providers = [provider("openrouter", &["openai/gpt-4o"])];
    assert_eq!(
        routed(Some("openai/gpt-4o"), &providers),
        ("openrouter".into(), "openai/gpt-4o".into())
    );
}

#[test]
fn resolve_unknown_model_lists_what_is_available() {
    let error = resolve(Some("nope"), &[provider("a", &["x"])]).unwrap_err();
    assert_eq!(error.code, ErrorCode::MODEL_NOT_FOUND);
    assert_eq!(error.data, Some(json!({"available": ["a/x"]})));
}

#[test]
fn resolve_no_model_named_with_exactly_one_available_uses_it() {
    let providers = [provider("a", &[]), provider("carpathian", &["bluejay"])];
    assert_eq!(routed(None, &providers), ("carpathian".into(), "bluejay".into()));
}

#[test]
fn resolve_no_model_named_with_several_available_asks_for_one() {
    let error = resolve(None, &[provider("a", &["x", "y"])]).unwrap_err();
    assert_eq!(error.code, ErrorCode::MODEL_REQUIRED);
    assert_eq!(error.data, Some(json!({"available": ["a/x", "a/y"]})));
}

#[test]
fn resolve_no_model_named_and_none_reported_fails() {
    let error = resolve(None, &[provider("a", &[])]).unwrap_err();
    assert_eq!(error.code, ErrorCode::MODEL_NOT_FOUND);
}

#[test]
fn pinned_goes_to_that_provider_alone_even_for_an_unlisted_model() {
    let providers = [provider("a", &["x"]), provider("b", &["x"])];
    let route = pinned("b", "x", &providers).unwrap();
    assert_eq!((route.provider.name.as_str(), route.model.as_str()), ("b", "x"));
    let route = pinned("b", "gone", &providers).unwrap();
    assert_eq!((route.provider.name.as_str(), route.model.as_str()), ("b", "gone"));
}

#[test]
fn pinned_provider_no_longer_connected_fails_without_moving_to_another() {
    let error = pinned("a", "x", &[provider("b", &["x"])]).unwrap_err();
    assert_eq!(error.code, ErrorCode::PROVIDER_NOT_FOUND);
    assert!(error.message.contains("a is no longer connected"), "{}", error.message);
}
