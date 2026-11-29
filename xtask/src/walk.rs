//! Finding files in the repository tree, the same way for every check.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Folders no check reads: build output, version control and installed packages.
const SKIPPED: &[&str] = &["target", ".git", "node_modules"];

/// Every file under `dir` whose extension is `extension`, sorted so output never depends on
/// the order the filesystem returns entries in. A missing `dir` has no files.
///
/// # Errors
///
/// Fails when a folder under `dir` can't be read.
pub(crate) fn files(dir: &Path, extension: &str) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    if dir.is_dir() {
        collect(dir, extension, &mut found)?;
    }
    found.sort();
    Ok(found)
}

fn collect(dir: &Path, extension: &str, found: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(dir).with_context(|| format!("could not read {}", dir.display()))?;
    for entry in entries {
        let entry = entry.with_context(|| format!("could not list {}", dir.display()))?;
        let path = entry.path();
        // The entry's own type, so a symlinked folder is never followed into a loop.
        let kind =
            entry.file_type().with_context(|| format!("could not stat {}", path.display()))?;
        if kind.is_dir() {
            if !is_skipped(&path) {
                collect(&path, extension, found)?;
            }
        } else if path.extension().is_some_and(|ext| ext == extension) {
            found.push(path);
        }
    }
    Ok(())
}

/// A folder no check reads, by name, or because it holds its own `.git` and so is another
/// checkout, such as a worktree, whose files belong to that checkout.
fn is_skipped(dir: &Path) -> bool {
    let named =
        dir.file_name().and_then(|name| name.to_str()).is_some_and(|name| SKIPPED.contains(&name));
    named || dir.join(".git").exists()
}

/// `path` relative to `root`, with forward slashes on every platform, as the docs and the
/// generated indexes write paths.
#[must_use]
pub(crate) fn display(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
