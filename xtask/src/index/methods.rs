//! The method index, generated from the protocol's own method list and the tutorials that
//! teach each method, so the list a client author reads is the list the daemon serves.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{CATALOG, Direction, MethodSpec};

use crate::docs::{self, Tutorial};

/// Where the generated index lives.
pub(crate) const INDEX: &str = "Documentation/agent/indexes/methods.md";
/// Where the index sits relative to the tutorials it links, so links resolve from `INDEX`.
const TO_DOCUMENTATION: &str = "../../";
const DOCUMENTATION: &str = "Documentation/";
/// The JSON-RPC codes any method can return, which each entry leaves out.
const EVERY_METHOD: &[ErrorCode] = &[
    ErrorCode::PARSE_ERROR,
    ErrorCode::INVALID_REQUEST,
    ErrorCode::METHOD_NOT_FOUND,
    ErrorCode::INVALID_PARAMS,
    ErrorCode::INTERNAL,
];

const HEADER: &str = "# Method index\n\n\
Every JSON-RPC method and notification the daemon speaks, with the types that carry it and the \
tutorial that teaches it. `cargo xtask index` generates this file from `CATALOG` in \
`crates/protocol/src/methods.rs` and the tutorials' `covers:` lists, so never edit it by hand: \
`cargo xtask check` fails when it doesn't match.\n";
const FOOTER: &str = "## Keywords\n\n\
method index, protocol methods, JSON-RPC, notifications, error codes, params, results, \
tutorials, covers, generated, xtask index\n";

/// The index text for the repository at `root`.
///
/// # Errors
///
/// Fails when a tutorial can't be read.
pub(crate) fn render_repo(root: &Path) -> Result<String> {
    Ok(render(CATALOG, &docs::tutorials(root)?))
}

/// The index text for `methods`, each linked to the `tutorials` that cover it.
#[must_use]
pub(crate) fn render(methods: &[MethodSpec], tutorials: &[Tutorial]) -> String {
    let mut text = String::from(HEADER);
    let _ = write!(text, "\nEvery method can also fail with {}.\n", codes(EVERY_METHOD));
    for spec in methods {
        let _ = write!(text, "\n## `{}`\n\n{}\n\n", spec.name, spec.summary);
        let _ = writeln!(text, "- Direction: {}", direction(spec.direction));
        let _ = writeln!(text, "- Params: `{}`", spec.params);
        if spec.direction == Direction::Request {
            let _ = writeln!(text, "- Result: `{}`", spec.result);
        }
        let errors = if spec.errors.is_empty() { "none".to_owned() } else { codes(spec.errors) };
        let _ = writeln!(text, "- Errors: {errors}");
        let _ = writeln!(text, "- Taught in: {}", taught_in(spec.name, tutorials));
    }
    text.push('\n');
    text.push_str(FOOTER);
    text
}

fn direction(direction: Direction) -> &'static str {
    match direction {
        Direction::Request => "request, client to daemon, answered with a response",
        Direction::ToClient => "notification, daemon to client",
        Direction::ToDaemon => "notification, client to daemon",
    }
}

fn codes(codes: &[ErrorCode]) -> String {
    let named: Vec<String> =
        codes.iter().map(|code| format!("`{}` ({})", code.name(), code.0)).collect();
    named.join(", ")
}

fn taught_in(method: &str, tutorials: &[Tutorial]) -> String {
    let links: Vec<String> = tutorials
        .iter()
        .filter(|tutorial| tutorial.covers.iter().any(|item| item == method))
        .map(|tutorial| {
            let relative = tutorial.path.strip_prefix(DOCUMENTATION).unwrap_or(&tutorial.path);
            let name = relative.rsplit('/').next().unwrap_or(relative);
            format!("[{name}]({TO_DOCUMENTATION}{relative})")
        })
        .collect();
    if links.is_empty() { "no tutorial yet".to_owned() } else { links.join(", ") }
}
