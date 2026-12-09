use super::violations;
use crate::tests::NONE;

#[test]
fn violations_layout_as_documented_has_none() {
    let graph = vec![
        ("synevyr-protocol", vec![]),
        ("synevyr-client", vec!["synevyr-protocol"]),
        ("synevyr-agent", vec!["synevyr-protocol", "synevyr-client"]),
        ("synevyr-cli", vec!["synevyr-protocol", "synevyr-client", "synevyr-daemon"]),
        ("synevyr-daemon", vec!["synevyr-protocol", "synevyr-sandbox"]),
        ("synevyr-sandbox", vec!["synevyr-protocol"]),
        ("xtask", vec!["synevyr-protocol"]),
    ];
    assert_eq!(violations(&graph), NONE);
}

#[test]
fn violations_sandbox_depending_on_the_daemon_is_refused() {
    let found = violations(&[("synevyr-sandbox", vec!["synevyr-protocol", "synevyr-daemon"])]);
    assert_eq!(found, ["synevyr-sandbox may not depend on synevyr-daemon"]);
}

#[test]
fn violations_xtask_depending_on_the_daemon_is_refused() {
    let found = violations(&[("xtask", vec!["synevyr-protocol", "synevyr-daemon"])]);
    assert_eq!(found, ["xtask may not depend on synevyr-daemon"]);
}

#[test]
fn violations_agent_depending_on_the_daemon_is_refused() {
    let found = violations(&[("synevyr-agent", vec!["synevyr-client", "synevyr-daemon"])]);
    assert_eq!(found, ["synevyr-agent may not depend on synevyr-daemon"]);
}

#[test]
fn violations_protocol_depending_on_anything_is_refused() {
    let found = violations(&[("synevyr-protocol", vec!["synevyr-client"])]);
    assert_eq!(found, ["synevyr-protocol may not depend on synevyr-client"]);
}

#[test]
fn violations_shipped_crate_depending_on_testkit_is_refused() {
    let found = violations(&[("synevyr-daemon", vec!["synevyr-testkit"])]);
    assert_eq!(found, ["synevyr-daemon may not depend on synevyr-testkit"]);
}

#[test]
fn violations_testkit_may_depend_on_any_crate() {
    let found = violations(&[("synevyr-testkit", vec!["synevyr-daemon", "synevyr-agent"])]);
    assert_eq!(found, NONE);
}

#[test]
fn violations_crate_with_no_rule_is_refused() {
    let found = violations(&[("synevyr-router", vec![])]);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("no row in the dependency rules"), "{found:?}");
}

#[test]
fn verify_this_workspace_passes() {
    super::verify(&crate::repo_root().unwrap()).unwrap();
}
