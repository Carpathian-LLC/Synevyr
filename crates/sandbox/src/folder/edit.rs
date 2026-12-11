//! Changing what a folder holds by hand: making an empty file or folder, moving or renaming
//! one, and deleting one with everything in it. Each path is held to the same rules as a read
//! or a write, so none of these reaches outside the folder, by `..` or through a link.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use cap_std::fs::{Dir, OpenOptions};

use super::Folder;
use super::lookup::locate;
use crate::SandboxError;
use crate::path::{joined, refuse, same_name, split_path};

impl Folder {
    /// Makes an empty file at `path`, or a folder when `folder`, with the folders above it,
    /// and gives back its path with the names it matched on disk.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse, one through a link or a file, one where something is
    /// already there in any case, and a file past the folder's file limit.
    pub fn make(&self, path: &str, folder: bool) -> Result<String, SandboxError> {
        let parts = split_path(path)?;
        self.create()?;
        let dir = self.opened()?.ok_or_else(|| SandboxError::NotFound(joined(&parts)))?;
        let located = locate(&dir, &parts)?;
        if located.missing.is_empty() {
            return refuse(already(&located.found));
        }
        // A folder adds no file, which `room_for` reads as replacing one of no bytes.
        self.room_for(&dir, 0, folder.then_some(0))?;
        let names: Vec<String> = located.found.into_iter().chain(located.missing).collect();
        let at = PathBuf::from_iter(&names);
        if folder {
            dir.create_dir_all(&at).map_err(SandboxError::io("make", self.root.join(&at)))?;
        } else {
            self.make_parents(&dir, &at)?;
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            dir.open_with(&at, &options).map_err(SandboxError::io("make", self.root.join(&at)))?;
        }
        Ok(joined(&names))
    }

    /// Moves the file or folder at `from` to `to`, making the folders above `to`, and gives
    /// back its new path. Changing only the case of its name renames it.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse and one through a link or a file. Refuses with
    /// [`SandboxError::TargetRefused`] a `to` the rules refuse, one where something else is
    /// already there, and a folder moved inside itself. Fails with [`SandboxError::NotFound`]
    /// when nothing is at `from`.
    pub fn rename(&self, from: &str, to: &str) -> Result<String, SandboxError> {
        let source = split_path(from)?;
        let target = split_path(to).map_err(at_target)?;
        let not_found = || SandboxError::NotFound(joined(&source));
        let dir = self.opened()?.ok_or_else(not_found)?;
        let moved = locate(&dir, &source)?;
        if !moved.missing.is_empty() {
            return Err(not_found());
        }
        let into = locate(&dir, &target).map_err(at_target)?;
        let mut names: Vec<String> = into.found.iter().chain(&into.missing).cloned().collect();
        let itself = into.found.len() == moved.found.len() && same_path(&into.found, &moved.found);
        if into.missing.is_empty() && !itself {
            return Err(SandboxError::TargetRefused(already(&into.found)));
        }
        if moved.is_folder() && names.len() > moved.found.len() && same_path(&moved.found, &names) {
            let why = format!("{} can't move inside itself.", joined(&moved.found));
            return Err(SandboxError::TargetRefused(why));
        }
        // The last name is kept as typed, so a rename can change only its case.
        if let (Some(last), Some(typed)) = (names.last_mut(), target.last()) {
            last.clone_from(typed);
        }
        let (old, new) = (PathBuf::from_iter(&moved.found), PathBuf::from_iter(&names));
        self.make_parents(&dir, &new)?;
        dir.rename(&old, &dir, &new).map_err(SandboxError::io("move", self.root.join(&old)))?;
        Ok(joined(&names))
    }

    /// Deletes the file at `path`, or the folder there with everything in it. The folder it
    /// was in stays, even when it's left empty.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse and one through a link, and fails with
    /// [`SandboxError::NotFound`] when nothing is there.
    pub fn delete(&self, path: &str) -> Result<(), SandboxError> {
        let parts = split_path(path)?;
        let not_found = || SandboxError::NotFound(joined(&parts));
        let dir = self.opened()?.ok_or_else(not_found)?;
        let located = locate(&dir, &parts)?;
        if !located.missing.is_empty() {
            return Err(not_found());
        }
        let at = PathBuf::from_iter(&located.found);
        // A link inside a deleted folder is removed itself, never followed.
        let deleted =
            if located.is_folder() { dir.remove_dir_all(&at) } else { dir.remove_file(&at) };
        deleted.map_err(SandboxError::io("delete", self.root.join(&at)))
    }

    /// Makes the folders above `at` in `dir` that don't exist yet.
    pub(super) fn make_parents(&self, dir: &Dir, at: &Path) -> Result<(), SandboxError> {
        match at.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            Some(parent) => {
                dir.create_dir_all(parent).map_err(SandboxError::io("make", self.root.join(parent)))
            }
            None => Ok(()),
        }
    }
}

/// `error` as the refusal of the path a move was to go to, when the rules refused that path.
fn at_target(error: SandboxError) -> SandboxError {
    if let SandboxError::Refused(why) = error { SandboxError::TargetRefused(why) } else { error }
}

/// Why a name that's taken can't be made or moved onto.
fn already(found: &[String]) -> String {
    format!("{} is already there. Choose another name.", joined(found))
}

/// Whether `prefix` names the same folders as the start of `path`, whatever their case.
fn same_path(prefix: &[String], path: &[String]) -> bool {
    prefix.len() <= path.len()
        && prefix.iter().zip(path).all(|(left, right)| same_name(left, right))
}
