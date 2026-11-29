use synevyr_protocol::methods::CATALOG;

use super::{Tutorial, covers, problems, tutorials, uncovered, verify};
use crate::tests::{NONE, TempTree};

const GOOD: &str = "# A\n\nText.\n\n## Keywords\n\na, b\n";
const TUTORIAL: &str = "Documentation/user/tutorials/all.md";

/// A tutorial that covers every protocol method, so a tree holding it passes the coverage rule.
fn covering_all() -> String {
    let items: Vec<String> = CATALOG.iter().map(|spec| format!("  - {}", spec.name)).collect();
    format!("---\ncovers:\n{}\n---\n{GOOD}", items.join("\n"))
}

#[test]
fn covers_block_list_reads_each_entry() {
    let body = "---\ncovers:\n  - synevyr ask\n  - \"$/cancel\"\ntitle: x\n---\n# A\n";
    assert_eq!(covers(body), ["synevyr ask", "$/cancel"]);
}

#[test]
fn covers_inline_list_reads_each_entry() {
    assert_eq!(covers("---\ncovers: [status, 'model.list']\n---\n"), ["status", "model.list"]);
}

#[test]
fn covers_outside_front_matter_is_ignored() {
    assert_eq!(covers("# A\n\ncovers: [status]\n"), NONE);
    assert_eq!(covers("---\ntitle: x\n---\ncovers: [status]\n"), NONE);
}

#[test]
fn uncovered_names_each_method_no_tutorial_teaches() {
    let partial = Tutorial { path: TUTORIAL.into(), covers: vec!["protocol.version".into()] };
    let found = uncovered(&[partial]);
    assert_eq!(found.len(), CATALOG.len() - 1, "{found:?}");
    assert!(found.iter().any(|line| line.contains("session.complete")), "{found:?}");
    assert!(!found.iter().any(|line| line.contains("protocol.version")), "{found:?}");
}

#[test]
fn uncovered_every_method_covered_has_none() {
    let tutorial = Tutorial { path: TUTORIAL.into(), covers: covers(&covering_all()) };
    assert_eq!(uncovered(&[tutorial]), NONE);
}

#[test]
fn tutorials_reads_only_the_tutorials_folder() {
    let tree = TempTree::new("docs-tutorials");
    tree.write(TUTORIAL, "---\ncovers: [a]\n---\n").write("Documentation/user/b.md", GOOD);
    let found = tutorials(tree.path()).unwrap();
    assert_eq!(found, [Tutorial { path: TUTORIAL.into(), covers: vec!["a".into()] }]);
}

#[test]
fn verify_method_no_tutorial_covers_is_named() {
    let tree = TempTree::new("docs-uncovered");
    tree.write("README.md", GOOD).write("CLAUDE.md", GOOD);
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains("protocol method session.complete"), "{error}");
}
const NO_KEYWORDS: &str = "the last section must be '## Keywords'";
const NO_COVERS: &str = "a tutorial opens with front matter whose first key is covers:";

#[test]
fn problems_doc_ending_in_keywords_has_none() {
    assert_eq!(problems("Documentation/a.md", GOOD), NONE);
}

#[test]
fn problems_doc_with_a_section_after_keywords_is_flagged() {
    let body = "# A\n\n## Keywords\n\na\n\n## Later\n";
    assert_eq!(problems("Documentation/a.md", body), [NO_KEYWORDS]);
}

#[test]
fn problems_doc_with_no_sections_is_flagged() {
    assert_eq!(problems("README.md", "# A\n\nText.\n"), [NO_KEYWORDS]);
}

#[test]
fn problems_heading_inside_a_code_block_is_not_a_section() {
    let body = "# A\n\n## Keywords\n\na\n\n```md\n## Example\n```\n";
    assert_eq!(problems("Documentation/a.md", body), NONE);
}

#[test]
fn problems_tutorial_without_covers_front_matter_is_flagged() {
    let path = "Documentation/user/tutorials/start.md";
    assert_eq!(problems(path, GOOD), [NO_COVERS]);
    assert_eq!(problems(path, &format!("---\ncovers: [status]\n---\n{GOOD}")), NONE);
}

#[test]
fn problems_covers_rule_applies_only_to_tutorials() {
    assert_eq!(problems("Documentation/user/guides/start.md", GOOD), NONE);
}

#[test]
fn verify_repo_with_a_broken_doc_names_the_file() {
    let tree = TempTree::new("docs-broken");
    tree.write("README.md", GOOD)
        .write("CLAUDE.md", GOOD)
        .write("Documentation/agent/a.md", GOOD)
        .write("Documentation/user/b.md", "# B\n");
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains("Documentation/user/b.md"), "{error}");
    assert!(!error.contains("agent/a.md"), "{error}");
}

#[test]
fn verify_root_readme_is_held_to_the_rules() {
    let tree = TempTree::new("docs-root");
    tree.write("README.md", "# R\n").write("CLAUDE.md", GOOD);
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains("README.md"), "{error}");
}

#[test]
fn verify_docs_outside_the_documentation_folder_are_held_to_the_rules() {
    let tree = TempTree::new("docs-everywhere");
    tree.write("README.md", GOOD)
        .write("CLAUDE.md", GOOD)
        .write(".claude/skills/x/SKILL.md", "# X\n")
        .write("crates/a/README.md", "# A\n");
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains(".claude/skills/x/SKILL.md"), "{error}");
    assert!(error.contains("crates/a/README.md"), "{error}");
}

#[test]
fn verify_hook_rules_and_license_are_exempt() {
    let tree = TempTree::new("docs-exempt");
    tree.write("README.md", GOOD)
        .write("CLAUDE.md", GOOD)
        .write(".claude/hooks/hard_rules.md", "# Rules\n")
        .write("LICENSE.md", "# License\n")
        .write(TUTORIAL, &covering_all());
    verify(tree.path()).unwrap();
}

#[test]
fn verify_any_other_root_markdown_is_held_to_the_rules() {
    let tree = TempTree::new("docs-root-other");
    tree.write("README.md", GOOD)
        .write("CLAUDE.md", GOOD)
        .write("notes.md", "# Notes\n")
        .write(TUTORIAL, &covering_all());
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains("notes.md"), "{error}");
}

#[test]
fn verify_clean_repo_passes() {
    let tree = TempTree::new("docs-clean");
    tree.write("README.md", GOOD)
        .write("CLAUDE.md", GOOD)
        .write("Documentation/a.md", GOOD)
        .write(TUTORIAL, &covering_all());
    verify(tree.path()).unwrap();
}
