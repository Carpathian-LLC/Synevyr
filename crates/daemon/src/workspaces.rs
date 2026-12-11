//! The folders models keep files and run code in, one for each workspace the person made,
//! under the home's workspaces folder. Each is named by the workspace's id, so a name no file
//! system takes still has a folder, and is laid out like a small repository: a `README.md`
//! with the workspace's name and description, and `files` and `notes` folders. The folder of a
//! removed workspace is deleted when it's removed, or the next time the workspaces are listed.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use synevyr_protocol::Home;
use synevyr_protocol::methods::MAX_SHOWN_BYTES;
use synevyr_protocol::python::{ARCHIVE, BUNDLED_IN, FETCHED_IN, UNPACKED_FOR_TESTS};
use synevyr_sandbox::{Folder, Python, Sandbox, SandboxError};
use tokio::sync::OnceCell;

use crate::state::{Numbered, StateError, Store, WorkspaceRename, WorkspaceRow};

/// The file that says what a workspace is for.
const README: &str = "README.md";

/// The folders a new workspace starts with.
const LAYOUT: [&str; 2] = ["files", "notes"];

/// The line under a new workspace's description that says where things go.
const LAYOUT_NOTE: &str = "Keep this project's files in `files/` and notes about it in `notes/`.";

/// Why a workspace operation failed.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    /// The store couldn't save or find the workspace.
    #[error(transparent)]
    Store(#[from] StateError),
    /// The folder refused the operation, or the runtime couldn't run.
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    /// The thread doing the file work stopped.
    #[error("the workspace's worker stopped: {0}")]
    Worker(String),
}

/// Where the Python runtime's archive is, and where it's unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonRuntime {
    /// The archive `synevyr_protocol::python` pins.
    pub archive: PathBuf,
    /// The folder it's unpacked and compiled in.
    pub unpack_into: PathBuf,
}

impl PythonRuntime {
    /// The archive in the `python` folder of `resources`, the folder Synevyr's installed files
    /// sit in, unpacked under `home`'s runtimes folder.
    #[must_use]
    pub fn shipped_in(resources: &Path, home: &Home) -> Self {
        Self { archive: resources.join(BUNDLED_IN).join(ARCHIVE), unpack_into: home.runtimes() }
    }

    /// The archive in the `python` folder beside this program, where the command-line tool's
    /// install puts it, unpacked under `home`'s runtimes folder. When the program's own path
    /// can't be found, code can't run, and a call that runs it says the runtime is missing.
    #[must_use]
    pub fn beside_this_program(home: &Home) -> Self {
        let program = std::env::current_exe().ok();
        let folder = program.as_deref().and_then(Path::parent).unwrap_or(Path::new(""));
        Self::shipped_in(folder, home)
    }

    /// The archive `cargo xtask python` fetched into the build folder of the repository at
    /// `repo`, unpacked where every test shares it, so no test fetches it and each unpacks it
    /// at most once.
    #[must_use]
    pub fn fetched_into(repo: &Path) -> Self {
        let archive = repo.join(FETCHED_IN).join(ARCHIVE);
        Self { archive, unpack_into: repo.join(UNPACKED_FOR_TESTS) }
    }

    /// [`Self::fetched_into`] this repository.
    #[cfg(test)]
    pub(crate) fn fetched() -> Self {
        Self::fetched_into(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    }
}

/// Every workspace, and the runtime code in them runs on.
pub struct Workspaces {
    root: PathBuf,
    runtime: PythonRuntime,
    python: OnceCell<Arc<Python>>,
}

impl fmt::Debug for Workspaces {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loaded = self.python.initialized();
        let mut shown = formatter.debug_struct("Workspaces");
        shown.field("root", &self.root).field("runtime", &self.runtime);
        shown.field("python_loaded", &loaded).finish()
    }
}

impl Workspaces {
    /// The workspaces under `root`, running code on `runtime`, which is loaded the first time
    /// code runs.
    #[must_use]
    pub fn new(root: PathBuf, runtime: PythonRuntime) -> Self {
        Self { root, runtime, python: OnceCell::new() }
    }

    /// The workspaces under `root`, running code on the runtime this repository's build
    /// fetched.
    #[cfg(test)]
    pub(crate) fn testing(root: &Path) -> Self {
        Self::new(root.to_path_buf(), PythonRuntime::fetched())
    }

    /// The folder of the workspace with id `id`.
    #[must_use]
    pub fn folder(&self, id: u64) -> Folder {
        Folder::at(self.root.join(id.to_string()))
    }

    /// The workspace with id `id` and its folder, or `None` when there's no such workspace.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn of(
        &self,
        store: &Store,
        id: u64,
    ) -> Result<Option<(WorkspaceRow, Folder)>, StateError> {
        Ok(store.workspace(id).await?.map(|row| (row, self.folder(id))))
    }

    /// Every workspace by name, with its folder. Deletes the folder of each workspace removed
    /// whose folder outlived it.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn every(&self, store: &Store) -> Result<Vec<(WorkspaceRow, Folder)>, StateError> {
        let numbered = store.workspaces().await?;
        let root = self.root.clone();
        let held = numbered.clone();
        if let Err(error) = tokio::task::spawn_blocking(move || prune(&root, &held)).await {
            tracing::warn!(%error, "could not delete removed workspaces' folders");
        }
        let folders = numbered.workspaces.into_iter().map(|row| {
            let folder = self.folder(row.id);
            (row, folder)
        });
        Ok(folders.collect())
    }

    /// Saves a workspace named `name` and makes its folder, or returns `None` when another
    /// workspace has that name. When the folder can't be made, the workspace isn't kept.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written or the folder can't be made.
    pub async fn create(
        &self,
        store: &Store,
        name: &str,
        description: &str,
    ) -> Result<Option<(WorkspaceRow, Folder)>, WorkspaceError> {
        let Some(row) = store.create_workspace(name, description).await? else {
            return Ok(None);
        };
        let folder = self.folder(row.id);
        let (target, text) = (folder.clone(), readme(name, description));
        if let Err(error) = blocking(move || lay_out(&target, &text)).await {
            store.remove_workspace(row.id).await?;
            return Err(error);
        }
        Ok(Some((row, folder)))
    }

    /// Gives the workspace with id `id` the name `name`, and its `README.md` the new heading
    /// when it still starts with the old one.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn rename(
        &self,
        store: &Store,
        id: u64,
        name: &str,
    ) -> Result<WorkspaceRename, StateError> {
        let renamed = store.rename_workspace(id, name).await?;
        if let WorkspaceRename::Renamed { old } = &renamed {
            let (folder, old, name) = (self.folder(id), old.clone(), name.to_owned());
            if let Err(error) = blocking(move || retitle(&folder, &old, &name)).await {
                tracing::warn!(%error, "could not put a workspace's new name in its README.md");
            }
        }
        Ok(renamed)
    }

    /// Deletes everything in the folder of `row`'s workspace, then lays it out again the way
    /// [`Workspaces::create`] does, so it holds a fresh `README.md`, `files/` and `notes/`.
    ///
    /// # Errors
    ///
    /// Fails when the folder can't be emptied or laid out again.
    pub async fn clear(&self, row: &WorkspaceRow) -> Result<(), WorkspaceError> {
        let (folder, text) = (self.folder(row.id), readme(&row.name, &row.description));
        blocking(move || {
            folder.clear()?;
            lay_out(&folder, &text)
        })
        .await
    }

    /// Removes the workspace with id `id` and deletes its folder. Returns whether there was
    /// one. A folder that can't be deleted now is deleted the next time the workspaces are
    /// listed.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub async fn remove(&self, store: &Store, id: u64) -> Result<bool, StateError> {
        if !store.remove_workspace(id).await? {
            return Ok(false);
        }
        let folder = self.folder(id).root().to_path_buf();
        let deleted = tokio::task::spawn_blocking(move || match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        });
        if let Err(error) = deleted.await.map_err(|error| error.to_string()).and_then(|done| done) {
            tracing::warn!(%error, "could not delete a removed workspace");
        }
        Ok(true)
    }

    /// The Python runtime, unpacked and compiled the first time it's asked for. A failure is
    /// not kept, so the next call tries again.
    ///
    /// # Errors
    ///
    /// Fails when the runtime's archive is missing or altered, or it can't be unpacked or
    /// compiled.
    pub async fn python(&self) -> Result<Arc<Python>, WorkspaceError> {
        let python = self
            .python
            .get_or_try_init(|| async {
                let runtime = self.runtime.clone();
                let load =
                    move || Python::load(&Sandbox::new()?, &runtime.archive, &runtime.unpack_into);
                blocking(load).await.map(Arc::new)
            })
            .await?;
        Ok(Arc::clone(python))
    }
}

/// Runs `work` on a blocking thread, since every file operation blocks.
///
/// # Errors
///
/// Fails with what `work` failed with, or when its thread stopped.
pub async fn blocking<T, F>(work: F) -> Result<T, WorkspaceError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, SandboxError> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| WorkspaceError::Worker(error.to_string()))?
        .map_err(WorkspaceError::from)
}

/// A new workspace's `README.md`: its name as the heading, the description under it when it
/// has one, then where things go.
fn readme(name: &str, description: &str) -> String {
    let description = description.trim();
    let about = if description.is_empty() { String::new() } else { format!("{description}\n\n") };
    format!("# {name}\n\n{about}{LAYOUT_NOTE}\n")
}

/// Writes `readme` into `folder` and makes the folders a workspace starts with.
fn lay_out(folder: &Folder, readme: &str) -> Result<(), SandboxError> {
    folder.write(README, readme)?;
    for name in LAYOUT {
        let path = folder.root().join(name);
        fs::create_dir_all(&path).map_err(|reason| SandboxError::Io {
            action: "make",
            path,
            reason,
        })?;
    }
    Ok(())
}

/// Swaps the `# old` heading at the top of `folder`'s `README.md` for `# name`. A README that
/// is gone, isn't text, or starts some other way is left as it is.
fn retitle(folder: &Folder, old: &str, name: &str) -> Result<(), SandboxError> {
    let contents = match folder.read(README, MAX_SHOWN_BYTES) {
        Ok(contents) => contents,
        Err(SandboxError::NotFound(_)) => return Ok(()),
        Err(error) => return Err(error),
    };
    let new =
        contents.text.filter(|_| !contents.truncated).and_then(|text| retitled(&text, old, name));
    new.map_or(Ok(()), |text| folder.write(README, &text).map(drop))
}

/// `text` with its first line `# old` swapped for `# name`, or `None` when it doesn't start
/// with that line.
fn retitled(text: &str, old: &str, name: &str) -> Option<String> {
    let rest = text.strip_prefix(&format!("# {old}"))?;
    (rest.is_empty() || rest.starts_with('\n')).then(|| format!("# {name}{rest}"))
}

/// Deletes each folder under `root` named by an id no workspace in `numbered` holds. An id
/// above `numbered.highest` belongs to a workspace made since, so its folder stays.
fn prune(root: &Path, numbered: &Numbered) {
    let held: HashSet<u64> = numbered.workspaces.iter().map(|row| row.id).collect();
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(folder_id) else {
            continue;
        };
        if id > numbered.highest || held.contains(&id) {
            continue;
        }
        if let Err(error) = fs::remove_dir_all(entry.path()) {
            let folder = entry.path();
            tracing::warn!(folder = %folder.display(), %error, "could not delete a workspace");
        }
    }
}

/// The id a workspace folder's `name` holds, or `None` when it isn't one, such as `07`.
fn folder_id(name: &str) -> Option<u64> {
    let id: u64 = name.parse().ok()?;
    (name == id.to_string()).then_some(id)
}
