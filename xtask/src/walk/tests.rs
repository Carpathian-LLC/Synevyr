use std::path::{Path, PathBuf};

use super::{display, files};
use crate::tests::TempTree;

#[test]
fn files_nested_tree_returns_matches_sorted_and_skips_build_output() {
    let tree = TempTree::new("walk-nested");
    for relative in ["b/z.md", "a.md", "b/a.md", "b/c.rs", "target/x.md", "node_modules/y.md"] {
        tree.write(relative, "");
    }
    let found: Vec<String> =
        files(tree.path(), "md").unwrap().iter().map(|path| display(tree.path(), path)).collect();
    assert_eq!(found, ["a.md", "b/a.md", "b/z.md"]);
}

#[test]
fn files_nested_checkout_is_skipped() {
    let tree = TempTree::new("walk-checkout");
    tree.write("a.md", "").write("worktree/.git", "gitdir: elsewhere\n").write("worktree/b.md", "");
    let found: Vec<String> =
        files(tree.path(), "md").unwrap().iter().map(|path| display(tree.path(), path)).collect();
    assert_eq!(found, ["a.md"]);
}

#[cfg(unix)]
#[test]
fn files_symlinked_folder_is_not_followed() {
    let tree = TempTree::new("walk-symlink");
    tree.write("docs/a.md", "");
    std::os::unix::fs::symlink(tree.path(), tree.path().join("docs/loop")).unwrap();
    let found: Vec<String> =
        files(tree.path(), "md").unwrap().iter().map(|path| display(tree.path(), path)).collect();
    assert_eq!(found, ["docs/a.md"]);
}

#[test]
fn files_missing_folder_returns_nothing() {
    let tree = TempTree::new("walk-missing");
    assert_eq!(files(&tree.path().join("absent"), "md").unwrap(), Vec::<PathBuf>::new());
}

#[test]
fn display_nested_path_uses_forward_slashes() {
    let root = Path::new("repo");
    assert_eq!(display(root, &root.join("crates").join("a").join("lib.rs")), "crates/a/lib.rs");
}
