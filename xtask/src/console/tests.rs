use std::fs::File;
use std::time::{Duration, SystemTime};

use super::{BUNDLE, CHECKS, DEV, FOLDER, INSTALLED, LOCKFILE, needs_install, program};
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
fn checks_bundle_and_dev_each_name_a_script_the_console_defines() {
    let scripts = scripts();
    for script in CHECKS.iter().chain([&BUNDLE, &DEV]) {
        assert!(scripts.get(script).is_some(), "console/package.json has no {script} script");
    }
}

#[test]
fn dev_script_serves_on_the_fixed_port_the_app_loads_in_dev() {
    let root = crate::repo_root().unwrap();
    let config = std::fs::read_to_string(root.join("crates/app/tauri.conf.json")).unwrap();
    let config: serde_json::Value = serde_json::from_str(&config).unwrap();
    let url = config["build"]["devUrl"].as_str().unwrap();
    let port = url.rsplit(':').next().unwrap();
    let dev = scripts()[DEV].as_str().unwrap().to_owned();
    assert!(dev.contains(&format!("--port {port}")), "{dev} doesn't serve {url}");
    assert!(dev.contains("--strictPort"), "{dev} can move off {url} when the port is taken");
    let before = "cargo xtask python && cargo xtask console --dev";
    assert_eq!(config["build"]["beforeDevCommand"], before);
}

#[test]
fn checks_run_format_then_lint_then_types_then_tests() {
    assert_eq!(CHECKS, ["format:check", "lint", "typecheck", "test"]);
}

#[test]
fn program_is_npm_with_the_launcher_this_platform_needs() {
    assert!(program().starts_with("npm"));
}
