//! A folder a model works in and a person looks after: its files listed, read, written and
//! deleted by path, never outside it. Every path goes through [`split_path`], each name in it
//! matches an existing one whatever its case, as macOS and Windows match names, and a link is
//! never followed, so nothing named here reaches a file outside the folder.

mod lookup;
#[cfg(test)]
mod tests;

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use cap_std::ambient_authority;
use cap_std::fs::{Dir, Metadata};
use lookup::{MAX_WALKED, locate, walk};

use crate::SandboxError;
use crate::path::{joined, refuse, split_path};

/// The most files [`Folder::files`] lists, so a folder a program filled stays quick to show.
pub const MAX_LISTED: usize = 1_000;

/// How much a folder may hold. A write that would pass a limit is refused whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes one write may hold.
    pub file_bytes: u64,
    /// The most files the folder may hold.
    pub files: usize,
    /// The most bytes every file in the folder may hold together.
    pub bytes: u64,
}

impl Limits {
    /// A workspace's limits: a 1 MiB file, 1,000 files and 100 MiB in all, room for scripts,
    /// their data and what they write, while a model can't fill the disk.
    pub const WORKSPACE: Self = Self { file_bytes: 1 << 20, files: 1_000, bytes: 100 << 20 };
}

/// A file in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Its path inside the folder, with `/` between folders.
    pub path: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// When it last changed, in seconds since the Unix epoch.
    pub modified_at: u64,
}

/// A folder's files, by path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The files, sorted by path, at most [`MAX_LISTED`].
    pub files: Vec<FileEntry>,
    /// Whether files were left out, past [`MAX_LISTED`] or past the most entries a walk reads.
    pub truncated: bool,
}

/// How much a folder holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// How many files it holds.
    pub files: usize,
    /// How many bytes they hold together.
    pub bytes: u64,
    /// Whether the count stopped early, so it holds more than this.
    pub more: bool,
}

/// What a read found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// The file's path, with the names it has on disk.
    pub path: String,
    /// The file's size in bytes.
    pub bytes: u64,
    /// Its text, or `None` when it isn't UTF-8 text.
    pub text: Option<String>,
    /// Whether the text stops before the file ends.
    pub truncated: bool,
}

/// What a write left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The file's path, with the names it already had where it matched one.
    pub path: String,
    /// How many bytes it holds.
    pub bytes: u64,
}

/// One folder, by its path on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    root: PathBuf,
    limits: Limits,
}

impl Folder {
    /// The folder at `root`, made when first written to, with a workspace's limits.
    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), limits: Limits::WORKSPACE }
    }

    /// The same folder held to `limits`.
    #[must_use]
    pub fn with_limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// Its path on this machine.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The limits it's held to.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Makes the folder when it doesn't exist yet.
    ///
    /// # Errors
    ///
    /// Fails when the folder can't be made.
    pub fn create(&self) -> Result<(), SandboxError> {
        std::fs::create_dir_all(&self.root).map_err(SandboxError::io("make", &self.root))
    }

    /// Its files, sorted by path. A link and an empty folder aren't listed.
    ///
    /// # Errors
    ///
    /// Fails when the folder can't be read.
    pub fn files(&self) -> Result<Listing, SandboxError> {
        let Some(dir) = self.opened()? else {
            return Ok(Listing::default());
        };
        let mut files = Vec::new();
        // The walk stops early past `MAX_LISTED` files or past its own limit on entries, and
        // either way some files went unlisted.
        let finished = walk(&dir, &self.root, |path, metadata| {
            if files.len() == MAX_LISTED {
                return false;
            }
            files.push(FileEntry { path, bytes: metadata.len(), modified_at: seconds(metadata) });
            true
        })?;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Listing { files, truncated: !finished })
    }

    /// How much it holds.
    ///
    /// # Errors
    ///
    /// Fails when the folder can't be read.
    pub fn usage(&self) -> Result<Usage, SandboxError> {
        let Some(dir) = self.opened()? else {
            return Ok(Usage::default());
        };
        self.usage_in(&dir)
    }

    /// Which of its limits it's past, in words, or `None` within them all. A program can pass
    /// them while it runs, since its writes go straight to the folder; a Python run checks
    /// this as it goes and is stopped when it does.
    ///
    /// # Errors
    ///
    /// Fails when the folder can't be read.
    pub fn over_limits(&self) -> Result<Option<String>, SandboxError> {
        let usage = self.usage()?;
        let Limits { files, bytes, .. } = self.limits;
        if usage.more {
            return Ok(Some(format!("more than {MAX_WALKED} files and folders")));
        }
        if usage.files > files {
            return Ok(Some(format!("more than {files} files")));
        }
        Ok((usage.bytes > bytes).then(|| format!("more than {bytes} bytes")))
    }

    /// The file at `path`: its size, and its text up to `max_bytes` bytes.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse, one through a link and a folder, and fails with
    /// [`SandboxError::NotFound`] when nothing is there.
    pub fn read(&self, path: &str, max_bytes: usize) -> Result<Contents, SandboxError> {
        let (dir, found) = self.existing(path)?;
        let at = PathBuf::from_iter(&found);
        let failed = |action| SandboxError::io(action, self.root.join(&at));
        let file = dir.open(&at).map_err(failed("open"))?;
        let bytes = file.metadata().map_err(failed("read"))?.len();
        let mut read = Vec::new();
        let limit = u64::try_from(max_bytes).unwrap_or(u64::MAX);
        file.take(limit).read_to_end(&mut read).map_err(failed("read"))?;
        let truncated = bytes > u64::try_from(read.len()).unwrap_or(u64::MAX);
        let path = joined(&found);
        Ok(Contents { path, bytes, text: text_of(read, truncated), truncated })
    }

    /// Writes `contents` to the file at `path`, replacing what it held and making the folders
    /// it names.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse, one through a link or a file, a folder, and a write
    /// past a limit.
    pub fn write(&self, path: &str, contents: &str) -> Result<Written, SandboxError> {
        let parts = split_path(path)?;
        let size = u64::try_from(contents.len()).unwrap_or(u64::MAX);
        if size > self.limits.file_bytes {
            return refuse(format!(
                "The file would hold {size} bytes, past the {} bytes one write may hold. Write \
                 it in smaller files.",
                self.limits.file_bytes
            ));
        }
        self.create()?;
        let dir = self.opened()?.ok_or_else(|| SandboxError::NotFound(path.to_owned()))?;
        let located = locate(&dir, &parts)?;
        if located.is_folder() {
            return refuse(format!("{} is a folder. Name a file inside it.", joined(&parts)));
        }
        let replaced =
            if located.missing.is_empty() { located.last.map(|m| m.len()) } else { None };
        self.room_for(&dir, size, replaced)?;
        let names: Vec<String> = located.found.into_iter().chain(located.missing).collect();
        let at = PathBuf::from_iter(&names);
        if let Some(parent) = at.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            dir.create_dir_all(parent).map_err(SandboxError::io("make", self.root.join(parent)))?;
        }
        dir.write(&at, contents).map_err(SandboxError::io("write", self.root.join(&at)))?;
        Ok(Written { path: joined(&names), bytes: size })
    }

    /// Deletes the file at `path`, then each folder above it that it left empty.
    ///
    /// # Errors
    ///
    /// Refuses a path the rules refuse, one through a link and a folder, and fails with
    /// [`SandboxError::NotFound`] when nothing is there.
    pub fn delete(&self, path: &str) -> Result<(), SandboxError> {
        let (dir, found) = self.existing(path)?;
        let at = PathBuf::from_iter(&found);
        dir.remove_file(&at).map_err(SandboxError::io("delete", self.root.join(&at)))?;
        for parent in at.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()) {
            // A folder that still holds something stays, and so does every one above it.
            if dir.remove_dir(parent).is_err() {
                break;
            }
        }
        Ok(())
    }

    /// Deletes every file and folder inside it, keeping the folder itself.
    ///
    /// # Errors
    ///
    /// Fails when something in it can't be deleted.
    pub fn clear(&self) -> Result<(), SandboxError> {
        let Some(dir) = self.opened()? else {
            return Ok(());
        };
        let entries = dir.entries().map_err(SandboxError::io("read", &self.root))?;
        for entry in entries {
            let entry = entry.map_err(SandboxError::io("read", &self.root))?;
            let name = entry.file_name();
            let failed = |action| SandboxError::io(action, self.root.join(&name));
            let kind = entry.file_type().map_err(failed("read"))?;
            let removed =
                if kind.is_dir() { dir.remove_dir_all(&name) } else { dir.remove_file(&name) };
            removed.map_err(failed("delete"))?;
        }
        Ok(())
    }

    /// The folder, opened so no path leaves it, or `None` when it doesn't exist.
    fn opened(&self) -> Result<Option<Dir>, SandboxError> {
        match Dir::open_ambient_dir(&self.root, ambient_authority()) {
            Ok(dir) => Ok(Some(dir)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(SandboxError::io("open", &self.root)(error)),
        }
    }

    /// The opened folder and the names of the file `path` names, which must exist.
    fn existing(&self, path: &str) -> Result<(Dir, Vec<String>), SandboxError> {
        let parts = split_path(path)?;
        let not_found = || SandboxError::NotFound(joined(&parts));
        let dir = self.opened()?.ok_or_else(not_found)?;
        let located = locate(&dir, &parts)?;
        if !located.missing.is_empty() {
            return Err(not_found());
        }
        if located.is_folder() {
            return refuse(format!("{} is a folder. Name a file inside it.", joined(&parts)));
        }
        Ok((dir, located.found))
    }

    /// Refuses a write of `size` bytes, replacing a file of `replaced` bytes or adding one,
    /// that would take the folder past its limits.
    fn room_for(&self, dir: &Dir, size: u64, replaced: Option<u64>) -> Result<(), SandboxError> {
        let usage = self.usage_in(dir)?;
        let Limits { files, bytes, .. } = self.limits;
        let count = usage.files.saturating_add(usize::from(replaced.is_none()));
        if usage.more {
            return refuse(format!(
                "The workspace holds more than {MAX_WALKED} files and folders. Delete what it \
                 no longer needs first."
            ));
        }
        if count > files {
            return refuse(format!(
                "The workspace would hold more than {files} files. Delete files it no longer \
                 needs first."
            ));
        }
        let total = usage.bytes.saturating_sub(replaced.unwrap_or(0)).saturating_add(size);
        if total > bytes {
            return refuse(format!(
                "The workspace would hold {total} bytes, past the {bytes} bytes it may hold. \
                 Delete files it no longer needs first."
            ));
        }
        Ok(())
    }

    fn usage_in(&self, dir: &Dir) -> Result<Usage, SandboxError> {
        let mut usage = Usage::default();
        let more = !walk(dir, &self.root, |_, metadata| {
            usage.files = usage.files.saturating_add(1);
            usage.bytes = usage.bytes.saturating_add(metadata.len());
            true
        })?;
        Ok(Usage { more, ..usage })
    }
}

/// When the file `metadata` describes last changed, in seconds since the Unix epoch, or 0 when
/// the system doesn't say.
fn seconds(metadata: &Metadata) -> u64 {
    let modified = metadata.modified().map(cap_std::time::SystemTime::into_std);
    modified.ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// `read` as text, or `None` when it isn't UTF-8. When `cut`, a character the cut split is
/// dropped rather than calling the whole file not text.
fn text_of(read: Vec<u8>, cut: bool) -> Option<String> {
    match String::from_utf8(read) {
        Ok(text) => Some(text),
        Err(error) => {
            let utf8 = error.utf8_error();
            if !cut || utf8.error_len().is_some() {
                return None;
            }
            let mut bytes = error.into_bytes();
            bytes.truncate(utf8.valid_up_to());
            String::from_utf8(bytes).ok()
        }
    }
}
