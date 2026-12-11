//! Finding what a path names inside an opened folder, and walking its files. Each name matches
//! an existing one whatever its case, and a link is never followed.

use std::io;
use std::path::{Path, PathBuf};

use cap_std::fs::{Dir, Metadata};

use crate::SandboxError;
use crate::path::{joined, refuse, same_name};

/// The most files and folders a walk looks at before it stops counting, so a program that made
/// millions of them can't stall the daemon.
pub(super) const MAX_WALKED: usize = 5_000;

/// Where a path led: as far as it matched existing names, and the names left to make.
pub(super) struct Located {
    /// The part that exists, with the names it has on disk.
    pub(super) found: Vec<String>,
    /// The names that don't exist yet.
    pub(super) missing: Vec<String>,
    /// The metadata of the last name found, or `None` when nothing matched.
    pub(super) last: Option<Metadata>,
}

impl Located {
    /// Whether every name exists and the last is a folder.
    pub(super) fn is_folder(&self) -> bool {
        self.missing.is_empty() && self.last.as_ref().is_some_and(Metadata::is_dir)
    }
}

/// How far `parts` match names in `dir`. Refuses a link, and a file where a folder must be.
pub(super) fn locate(dir: &Dir, parts: &[String]) -> Result<Located, SandboxError> {
    let mut located = Located { found: Vec::new(), missing: Vec::new(), last: None };
    for (index, part) in parts.iter().enumerate() {
        let parent = PathBuf::from_iter(&located.found);
        let Some(name) = matching(dir, &parent, part)? else {
            located.missing = parts.iter().skip(index).cloned().collect();
            break;
        };
        let at = parent.join(&name);
        let metadata = dir.symlink_metadata(&at).map_err(SandboxError::io("read", &at))?;
        located.found.push(name);
        if metadata.is_symlink() {
            let link = joined(&located.found);
            return refuse(format!("{link} is a link, which a workspace never follows."));
        }
        if index + 1 < parts.len() && !metadata.is_dir() {
            return refuse(format!("{} is a file, not a folder.", joined(&located.found)));
        }
        located.last = Some(metadata);
    }
    Ok(located)
}

/// The name in `dir`'s folder `parent` that `part` names: itself when it exists, or else one
/// that differs only in case.
fn matching(dir: &Dir, parent: &Path, part: &str) -> Result<Option<String>, SandboxError> {
    let entries = match entries_of(dir, parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(SandboxError::io("read", parent)(error)),
    };
    let mut other_case = None;
    for entry in entries {
        let name = entry.map_err(SandboxError::io("read", parent))?.file_name();
        let name = name.to_string_lossy();
        if name == part {
            return Ok(Some(part.to_owned()));
        }
        if other_case.is_none() && same_name(&name, part) {
            other_case = Some(name.into_owned());
        }
    }
    Ok(other_case)
}

/// The entries of `dir`'s folder `at`, where an empty `at` is `dir` itself.
fn entries_of(dir: &Dir, at: &Path) -> io::Result<cap_std::fs::ReadDir> {
    if at.as_os_str().is_empty() { dir.entries() } else { dir.read_dir(at) }
}

/// Hands each file and folder under `dir`, whose path on this machine is `root`, to `visit` by
/// path, until `visit` returns `false` or the walk passes [`MAX_WALKED`] entries. Links are
/// skipped, never followed. `false` when the walk stopped early.
pub(super) fn walk(
    dir: &Dir,
    root: &Path,
    mut visit: impl FnMut(String, &Metadata) -> bool,
) -> Result<bool, SandboxError> {
    let mut folders = vec![PathBuf::new()];
    let mut walked = 0_usize;
    while let Some(folder) = folders.pop() {
        let entries =
            entries_of(dir, &folder).map_err(SandboxError::io("read", root.join(&folder)))?;
        for entry in entries {
            let entry = entry.map_err(SandboxError::io("read", root.join(&folder)))?;
            walked = walked.saturating_add(1);
            if walked > MAX_WALKED {
                return Ok(false);
            }
            let at = folder.join(entry.file_name());
            let metadata =
                dir.symlink_metadata(&at).map_err(SandboxError::io("read", root.join(&at)))?;
            let listed = metadata.is_dir() || metadata.is_file();
            if listed && !visit(shown(&at), &metadata) {
                return Ok(false);
            }
            if metadata.is_dir() {
                folders.push(at);
            }
        }
    }
    Ok(true)
}

/// `at` as a path is shown: its names joined with `/`.
fn shown(at: &Path) -> String {
    let names: Vec<String> =
        at.components().map(|name| name.as_os_str().to_string_lossy().into_owned()).collect();
    joined(&names)
}
