//! `cargo xtask docs --check`: every documentation file keeps the structure that
//! `Documentation/agent/standards/documentation.md` requires, and every protocol method is
//! taught by a guided tutorial.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use synevyr_protocol::methods::CATALOG;

use crate::walk;

/// The hooks' rule text, matching the folder the write hook exempts.
const HOOKS: &str = ".claude/hooks/";
/// Legal text, which this repo does not write, as in the write hook.
const NOT_DOCS: &[&str] = &["LICENSE.md"];
/// Tutorials open with front matter naming what they teach.
const TUTORIALS: &str = "Documentation/user/tutorials/";
const FENCE: &str = "```";

/// One guided tutorial and what its `covers:` list says it teaches.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Tutorial {
    /// Repo-relative, with forward slashes.
    pub(crate) path: String,
    /// The CLI commands and protocol methods it teaches.
    pub(crate) covers: Vec<String>,
}

/// Checks every markdown file under `root`, the same set the write hook holds to these rules,
/// and that every protocol method is taught by a tutorial.
///
/// # Errors
///
/// Fails listing every file that breaks a rule and every method no tutorial covers, or when a
/// file can't be read.
pub(crate) fn verify(root: &Path) -> Result<()> {
    let mut found = Vec::new();
    for path in walk::files(root, "md")? {
        let shown = walk::display(root, &path);
        if shown.starts_with(HOOKS) || NOT_DOCS.contains(&shown.as_str()) {
            continue;
        }
        let body = fs::read_to_string(&path).with_context(|| format!("could not read {shown}"))?;
        found.extend(problems(&shown, &body).into_iter().map(|rule| format!("{shown}: {rule}")));
    }
    found.extend(uncovered(&tutorials(root)?));
    if !found.is_empty() {
        bail!("documentation breaks its structure rules:\n  {}", found.join("\n  "));
    }
    Ok(())
}

/// The structure rules `body` breaks, for a file at the repo-relative `path`.
#[must_use]
pub(crate) fn problems(path: &str, body: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    if last_heading(body) != Some("Keywords") {
        found.push("the last section must be '## Keywords'");
    }
    if path.starts_with(TUTORIALS) && !body.starts_with("---\ncovers:") {
        found.push("a tutorial opens with front matter whose first key is covers:");
    }
    found
}

/// Every tutorial under `root`, in path order.
///
/// # Errors
///
/// Fails when a tutorial can't be read.
pub(crate) fn tutorials(root: &Path) -> Result<Vec<Tutorial>> {
    walk::files(&root.join(TUTORIALS), "md")?
        .into_iter()
        .map(|path| {
            let shown = walk::display(root, &path);
            let body =
                fs::read_to_string(&path).with_context(|| format!("could not read {shown}"))?;
            Ok(Tutorial { covers: covers(&body), path: shown })
        })
        .collect()
}

/// One line per protocol method that no tutorial's `covers:` list names.
#[must_use]
pub(crate) fn uncovered(tutorials: &[Tutorial]) -> Vec<String> {
    CATALOG
        .iter()
        .filter(|spec| !tutorials.iter().any(|t| t.covers.iter().any(|item| item == spec.name)))
        .map(|spec| format!("protocol method {} is in no tutorial's covers: list", spec.name))
        .collect()
}

/// The items of the `covers:` key in `body`'s front matter, written inline as `[a, b]` or as
/// one `- item` per line.
#[must_use]
pub(crate) fn covers(body: &str) -> Vec<String> {
    let Some(rest) = body.strip_prefix("---\n") else {
        return Vec::new();
    };
    let matter = rest.split("\n---").next().unwrap_or_default();
    let mut found = Vec::new();
    let mut in_list = false;
    for line in matter.lines() {
        if let Some(value) = line.strip_prefix("covers:") {
            let inline = value.trim().strip_prefix('[').and_then(|v| v.strip_suffix(']'));
            found.extend(inline.into_iter().flat_map(|v| v.split(',')).filter_map(item));
            in_list = inline.is_none();
        } else if in_list && let Some(entry) = line.trim_start().strip_prefix("- ") {
            found.extend(item(entry));
        } else {
            in_list = false;
        }
    }
    found
}

/// One list entry, unquoted, or `None` when it's blank.
fn item(entry: &str) -> Option<String> {
    let entry = entry.trim().trim_matches(['"', '\'']);
    (!entry.is_empty()).then(|| entry.to_owned())
}

/// The text of the last second-level heading outside a code block.
fn last_heading(body: &str) -> Option<&str> {
    let mut in_fence = false;
    let mut last = None;
    for line in body.lines() {
        if line.trim_start().starts_with(FENCE) {
            in_fence = !in_fence;
        } else if !in_fence {
            last = line.strip_prefix("## ").map(str::trim).or(last);
        }
    }
    last
}
