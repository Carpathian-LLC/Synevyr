use anyhow::bail;

use super::{GATES, Gate, run_cargo, run_gates};
use crate::tests::TempTree;

const MEMBER: &str = "version = \"0.1.0\"\nedition = \"2024\"\npublish = false\n";

#[test]
fn run_gates_all_passing_runs_every_gate_in_order() {
    let mut ran = Vec::new();
    run_gates(&[("a", 1), ("b", 2), ("c", 3)], |label, _| {
        ran.push(label.to_owned());
        Ok(())
    })
    .unwrap();
    assert_eq!(ran, ["a", "b", "c"]);
}

#[test]
fn run_gates_failure_stops_the_run_and_names_the_gate() {
    let mut ran = Vec::new();
    let error = run_gates(&[("a", 1), ("b", 2), ("c", 3)], |label, gate| {
        ran.push(label.to_owned());
        if *gate == 2 {
            bail!("broken");
        }
        Ok(())
    })
    .unwrap_err();
    assert_eq!(ran, ["a", "b"]);
    assert_eq!(format!("{error:#}"), "the b check failed: broken");
}

#[test]
fn gates_order_and_commands_match_the_testing_standard_section_5() {
    let gates: Vec<(&str, String)> = GATES
        .iter()
        .map(|(label, gate)| match gate {
            Gate::Cargo(args) => (*label, format!("cargo {}", args.join(" "))),
            Gate::InProcess(_) => (*label, "in process".to_owned()),
        })
        .collect();
    assert_eq!(
        gates,
        [
            ("python", "in process".to_owned()),
            ("console", "in process".to_owned()),
            ("format", "cargo fmt --all --check".to_owned()),
            ("lints", "cargo clippy --workspace --all-targets -- --deny warnings".to_owned()),
            ("tests", "cargo test --workspace --quiet".to_owned()),
            ("indexes", "in process".to_owned()),
            ("docs", "in process".to_owned()),
            ("crate boundaries", "in process".to_owned()),
            ("dependencies", "cargo deny --log-level error check".to_owned()),
        ]
    );
}

#[test]
fn checkout_line_endings_are_lf_on_every_platform() {
    let path = crate::repo_root().unwrap().join(".gitattributes");
    let attributes = std::fs::read_to_string(&path).unwrap_or_default();
    let pinned =
        attributes.lines().any(|line| line.split_whitespace().eq(["*", "text=auto", "eol=lf"]));
    assert!(pinned, "{} must hold `* text=auto eol=lf`:\n{attributes}", path.display());
}

#[test]
fn dependencies_policy_workspace_path_dependency_passes() {
    let policy = std::fs::read_to_string(crate::repo_root().unwrap().join(".deny.toml")).unwrap();
    let tree = TempTree::new("deny-paths");
    tree.write(".deny.toml", &policy)
        .write(
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"a\", \"b\"]\n\n\
             [workspace.dependencies]\nb = { path = \"b\" }\n",
        )
        .write(
            "a/Cargo.toml",
            &format!("[package]\nname = \"a\"\n{MEMBER}\n[dependencies]\nb.workspace = true\n"),
        )
        .write("b/Cargo.toml", &format!("[package]\nname = \"b\"\n{MEMBER}"))
        .write("a/src/lib.rs", "")
        .write("b/src/lib.rs", "");
    let cargo = std::env::var_os("CARGO").unwrap();
    run_cargo(&cargo, tree.path(), &["deny", "--log-level", "error", "check", "bans"]).unwrap();
}
