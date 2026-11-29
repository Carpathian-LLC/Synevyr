use super::{Function, INDEX, public_functions, render, verify, write};
use crate::docs::problems;
use crate::tests::{NONE, TempTree};

fn names(source: &str) -> Vec<String> {
    public_functions(source).unwrap().into_iter().map(|f| f.name).collect()
}

#[test]
fn public_functions_free_function_is_listed_with_its_summary() {
    let found =
        public_functions("/// Picks a route.\n///\n/// More detail.\npub fn pick() {}\n").unwrap();
    assert_eq!(found, [Function { name: "pick".into(), summary: "Picks a route.".into() }]);
}

#[test]
fn public_functions_summary_wrapped_over_two_lines_is_kept_whole() {
    let source =
        "/// Picks the route that\n/// costs least.\n///\n/// More detail.\npub fn pick() {}\n";
    assert_eq!(public_functions(source).unwrap()[0].summary, "Picks the route that costs least.");
}

#[test]
fn public_functions_private_and_crate_visible_functions_are_skipped() {
    assert_eq!(names("fn a() {}\npub(crate) fn b() {}\npub(super) fn c() {}\n"), NONE);
}

#[test]
fn public_functions_inherent_methods_are_named_by_their_type() {
    let source =
        "pub struct Router;\nimpl Router {\n    pub fn route(&self) {}\n    fn hidden() {}\n}\n";
    assert_eq!(names(source), ["Router::route"]);
}

#[test]
fn public_functions_trait_implementations_are_skipped() {
    let source = "struct A;\nimpl Default for A {\n    fn default() -> Self { A }\n}\n";
    assert_eq!(names(source), NONE);
}

#[test]
fn public_functions_public_inline_module_is_prefixed_and_private_one_is_skipped() {
    let source =
        "pub mod wire {\n    pub fn encode() {}\n}\nmod inner {\n    pub fn hidden() {}\n}\n";
    assert_eq!(names(source), ["wire::encode"]);
}

#[test]
fn public_functions_missing_doc_comment_is_marked() {
    assert_eq!(public_functions("pub fn bare() {}\n").unwrap()[0].summary, "(no doc comment)");
}

#[test]
fn public_functions_invalid_rust_is_an_error() {
    assert!(public_functions("pub fn {").is_err());
}

#[test]
fn render_empty_workspace_says_so_and_ends_with_keywords() {
    let text = render(&[]);
    assert!(text.contains("No crate defines a public function yet."), "{text}");
    assert_eq!(problems(INDEX, &text), NONE);
}

#[test]
fn render_lists_each_file_and_its_functions() {
    let files = vec![(
        "crates/a/src/lib.rs".to_owned(),
        vec![Function { name: "go".into(), summary: "Goes.".into() }],
    )];
    let text = render(&files);
    assert!(text.contains("## `crates/a/src/lib.rs`\n\n- `go`: Goes.\n"), "{text}");
    assert!(!text.contains("No crate defines"), "{text}");
    assert_eq!(problems(INDEX, &text), NONE);
}

#[test]
fn verify_index_written_from_the_source_passes_and_goes_stale_on_change() {
    let tree = TempTree::new("index-stale");
    tree.write(INDEX, "").write("crates/a/src/lib.rs", "/// Goes.\npub fn go() {}\n");
    assert!(verify(tree.path()).is_err());
    write(tree.path()).unwrap();
    verify(tree.path()).unwrap();
    tree.write("crates/a/src/lib.rs", "/// Goes.\npub fn go() {}\n/// Stops.\npub fn stop() {}\n");
    assert!(verify(tree.path()).is_err());
}

#[test]
fn verify_stale_method_index_is_named() {
    let tree = TempTree::new("index-methods");
    tree.write(INDEX, "").write("crates/a/src/lib.rs", "/// Goes.\npub fn go() {}\n");
    write(tree.path()).unwrap();
    tree.write(super::methods::INDEX, "# Method index\n");
    let error = verify(tree.path()).unwrap_err().to_string();
    assert!(error.contains("methods.md") && !error.contains("functions.md"), "{error}");
}

#[test]
fn write_links_each_method_to_the_tutorial_that_covers_it() {
    let tree = TempTree::new("index-taught");
    tree.write(INDEX, "")
        .write("Documentation/user/tutorials/first.md", "---\ncovers: [model.list]\n---\n");
    write(tree.path()).unwrap();
    let text = std::fs::read_to_string(tree.path().join(super::methods::INDEX)).unwrap();
    assert!(text.contains("- Taught in: [first.md](../../user/tutorials/first.md)\n"), "{text}");
}

#[test]
fn verify_missing_index_is_stale() {
    let tree = TempTree::new("index-missing");
    tree.write("crates/a/src/lib.rs", "pub fn go() {}\n");
    assert!(verify(tree.path()).is_err());
}

#[test]
fn write_leaves_test_code_out_of_the_index() {
    let tree = TempTree::new("index-tests");
    tree.write(INDEX, "")
        .write("crates/a/src/lib.rs", "/// Goes.\npub fn go() {}\n")
        .write("crates/a/src/lib/tests.rs", "pub fn fixture() {}\n")
        .write("crates/a/tests/flow.rs", "pub fn helper() {}\n")
        .write("crates/a/benches/speed.rs", "pub fn bench() {}\n")
        .write("crates/a/fuzz/frames.rs", "pub fn target() {}\n");
    write(tree.path()).unwrap();
    let text = std::fs::read_to_string(tree.path().join(INDEX)).unwrap();
    assert!(text.contains("`go`"), "{text}");
    for hidden in ["fixture", "helper", "bench", "target"] {
        assert!(!text.contains(hidden), "{hidden} leaked into the index:\n{text}");
    }
}
