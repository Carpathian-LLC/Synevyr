use std::ffi::OsString;
use std::path::Path;

use serde_json::{Value, json};

use super::{API_KEY, APPLE_ID, Notarization, Release, check_identity, notarization, read_config};
use crate::tests::TempTree;

/// A lookup that finds exactly the variables in `names` set.
fn set(names: &[&'static str]) -> impl Fn(&str) -> bool {
    let names = names.to_vec();
    move |name| names.contains(&name)
}

/// The desktop app's Tauri config, as it is in this repository.
fn app_config() -> Value {
    let path = crate::repo_root().unwrap().join("crates/app/tauri.conf.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn notarization_with_no_apple_variables_set_is_skipped() {
    assert_eq!(notarization(set(&[])).unwrap(), Notarization::Skipped);
}

#[test]
fn notarization_with_the_apple_id_set_uses_the_apple_id() {
    assert_eq!(notarization(set(&APPLE_ID)).unwrap(), Notarization::AppleId);
}

#[test]
fn notarization_with_the_api_key_set_uses_the_api_key() {
    assert_eq!(notarization(set(&API_KEY)).unwrap(), Notarization::ApiKey);
}

#[test]
fn notarization_with_both_sets_uses_the_apple_id_as_tauri_does() {
    let both = [APPLE_ID, API_KEY].concat();
    assert_eq!(notarization(set(&both)).unwrap(), Notarization::AppleId);
}

#[test]
fn notarization_with_part_of_the_apple_id_set_fails_naming_the_rest() {
    let error = notarization(set(&["APPLE_ID", "APPLE_PASSWORD"])).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "to notarize, set APPLE_TEAM_ID too, or unset APPLE_ID, APPLE_PASSWORD to build without \
         notarizing"
    );
}

#[test]
fn notarization_with_part_of_the_api_key_set_fails_naming_the_rest() {
    let error = notarization(set(&["APPLE_API_ISSUER"])).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "to notarize, set APPLE_API_KEY, APPLE_API_KEY_PATH too, or unset APPLE_API_ISSUER to \
         build without notarizing"
    );
}

#[test]
fn check_identity_unset_fails_saying_where_to_find_the_name() {
    let error = check_identity(None).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "set APPLE_SIGNING_IDENTITY to the name of your Developer ID Application certificate, \
         which `security find-identity -v -p codesigning` lists"
    );
}

#[test]
fn check_identity_empty_fails() {
    assert!(check_identity(Some(OsString::new())).is_err());
}

#[test]
fn check_identity_ad_hoc_fails() {
    assert!(check_identity(Some(OsString::from("-"))).is_err());
}

#[test]
fn check_identity_naming_a_certificate_passes() {
    check_identity(Some(OsString::from("Developer ID Application: Example (ABCDE12345)"))).unwrap();
}

#[test]
fn read_config_takes_the_product_name_and_build_number() {
    let tree = TempTree::new("release-config");
    let config = json!({"productName": "Synevyr", "bundle": {"macOS": {"bundleVersion": "7"}}});
    tree.write("tauri.conf.json", &config.to_string());
    let read = read_config(&tree.path().join("tauri.conf.json")).unwrap();
    assert_eq!(read, ("Synevyr".to_owned(), "7".to_owned()));
}

#[test]
fn read_config_without_a_build_number_fails_naming_it() {
    let tree = TempTree::new("release-no-build");
    tree.write("tauri.conf.json", &json!({"productName": "Synevyr"}).to_string());
    let error = read_config(&tree.path().join("tauri.conf.json")).unwrap_err();
    assert!(format!("{error:#}").ends_with("has no /bundle/macOS/bundleVersion"), "{error:#}");
}

#[test]
fn disk_image_is_the_universal_dmg_tauri_writes() {
    let release = Release {
        product: "Synevyr".to_owned(),
        version: "1.2.3".to_owned(),
        build: "7".to_owned(),
    };
    assert_eq!(
        release.disk_image(Path::new("/build")),
        Path::new("/build/universal-apple-darwin/release/bundle/dmg/Synevyr_1.2.3_universal.dmg")
    );
}

#[test]
fn app_config_leaves_the_version_to_the_workspace_cargo_toml() {
    assert_eq!(app_config().pointer("/version"), None);
}

#[test]
fn app_config_signs_ad_hoc_so_no_certificate_is_named_in_the_repo() {
    assert_eq!(app_config().pointer("/bundle/macOS/signingIdentity"), Some(&json!("-")));
}

#[test]
fn app_config_points_the_installer_window_at_a_background_that_exists() {
    let config = app_config();
    let background =
        config.pointer("/bundle/macOS/dmg/background").and_then(Value::as_str).unwrap();
    assert!(crate::repo_root().unwrap().join("crates/app").join(background).is_file());
}

#[test]
fn app_config_has_a_build_number_for_the_release() {
    let path = crate::repo_root().unwrap().join("crates/app/tauri.conf.json");
    read_config(&path).unwrap();
}
