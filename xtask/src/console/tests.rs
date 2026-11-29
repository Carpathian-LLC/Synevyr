use std::fs::File;
use std::time::{Duration, SystemTime};

use super::{BUNDLE, CHECKS, FOLDER, INSTALLED, LOCKFILE, needs_install, program};
use crate::tests::TempTree;

/// A console folder whose lockfile and install record were last written `locked` and
/// `installed` seconds after the epoch.
fn console_written(name: &str, locked: u64, installed: u64) -> TempTree {
    let tree = TempTree::new(name);
    tree.write(LOCKFILE, "{}").write(INSTALLED, "{}");
    for (file, seconds) in [(LOCKFILE, locked), (INSTALLED, installed)] {
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        let written = File::options().write(true).open(tree.path().join(file)).unwrap();
        written.set_modified(when).unwrap();
    }
    tree
}

#[test]
fn needs_install_no_packages_installed_is_true() {
    let tree = TempTree::new("console-empty");
    tree.write(LOCKFILE, "{}");
    assert!(needs_install(tree.path()));
}

#[test]
fn needs_install_install_newer_than_the_lockfile_is_false() {
    assert!(!needs_install(console_written("console-current", 100, 200).path()));
}

#[test]
fn needs_install_lockfile_changed_after_the_install_is_true() {
    assert!(needs_install(console_written("console-stale", 300, 200).path()));
}

fn scripts() -> serde_json::Value {
    let root = crate::repo_root().unwrap();
    let manifest = std::fs::read_to_string(root.join(FOLDER).join("package.json")).unwrap();
    serde_json::from_str::<serde_json::Value>(&manifest).unwrap()["scripts"].clone()
}

#[test]
fn checks_and_bundle_each_name_a_script_the_console_defines() {
    let scripts = scripts();
    for script in CHECKS.iter().chain([&BUNDLE]) {
        assert!(scripts.get(script).is_some(), "console/package.json has no {script} script");
    }
}

#[test]
fn checks_run_format_then_lint_then_types_then_tests() {
    assert_eq!(CHECKS, ["format:check", "lint", "typecheck", "test"]);
}

#[test]
fn program_is_npm_with_the_launcher_this_platform_needs() {
    assert!(program().starts_with("npm"));
}
