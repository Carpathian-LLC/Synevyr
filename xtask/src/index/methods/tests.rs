use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{CATALOG, Direction, MethodSpec};

use super::{INDEX, render};
use crate::docs::{Tutorial, problems};
use crate::tests::NONE;

const ADD: MethodSpec = MethodSpec {
    name: "provider.add",
    direction: Direction::Request,
    summary: "Connects a provider.",
    params: "AddProviderParams",
    result: "ProviderInfo",
    errors: &[ErrorCode::PROVIDER_EXISTS],
};

const DELTA: MethodSpec = MethodSpec {
    name: "session.delta",
    direction: Direction::ToClient,
    summary: "One piece of a reply.",
    params: "DeltaParams",
    result: "-",
    errors: &[],
};

fn tutorial(path: &str, covers: &[&str]) -> Tutorial {
    Tutorial { path: path.into(), covers: covers.iter().map(|&item| item.to_owned()).collect() }
}

#[test]
fn render_request_lists_its_types_errors_and_tutorial() {
    let text = render(&[ADD], &[tutorial("Documentation/user/tutorials/a.md", &["provider.add"])]);
    let entry = "## `provider.add`\n\nConnects a provider.\n\n\
        - Direction: request, client to daemon, answered with a response\n\
        - Params: `AddProviderParams`\n\
        - Result: `ProviderInfo`\n\
        - Errors: `PROVIDER_EXISTS` (1104)\n\
        - Taught in: [a.md](../../user/tutorials/a.md)\n";
    assert!(text.contains(entry), "{text}");
}

#[test]
fn render_notification_has_no_result_line() {
    let text = render(&[DELTA], &[]);
    assert!(text.contains("- Direction: notification, daemon to client\n"), "{text}");
    assert!(!text.contains("- Result:"), "{text}");
    assert!(text.contains("- Errors: none\n"), "{text}");
}

#[test]
fn render_method_no_tutorial_covers_says_so() {
    let text = render(&[ADD], &[tutorial("Documentation/user/tutorials/a.md", &["other"])]);
    assert!(text.contains("- Taught in: no tutorial yet\n"), "{text}");
}

#[test]
fn render_method_two_tutorials_cover_links_both() {
    let both = [
        tutorial("Documentation/user/tutorials/a.md", &["provider.add"]),
        tutorial("Documentation/user/tutorials/b.md", &["provider.add"]),
    ];
    let text = render(&[ADD], &both);
    assert!(text.contains("[a.md](../../user/tutorials/a.md), [b.md]"), "{text}");
}

#[test]
fn render_names_the_codes_every_method_can_return() {
    let text = render(&[], &[]);
    assert!(text.contains("`PARSE_ERROR` (-32700)") && text.contains("`INTERNAL` (-32603)"));
}

#[test]
fn render_whole_catalog_keeps_the_doc_structure_rules() {
    assert_eq!(problems(INDEX, &render(CATALOG, &[])), NONE);
}
