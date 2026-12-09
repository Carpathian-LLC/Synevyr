//! The folders models keep files and run code in: one shared by answers that use no playbook,
//! and one for each playbook, under the home's workspaces folder. Each playbook's folder is
//! named by the number the store gives it, so a name no file system takes still has a folder,
//! and the folder of a removed playbook is deleted the next time the workspaces are listed.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use synevyr_protocol::Home;
use synevyr_protocol::python::{ARCHIVE, BUNDLED_IN, FETCHED_IN, UNPACKED_FOR_TESTS};
use synevyr_sandbox::{Folder, Python, Sandbox, SandboxError};
use tokio::sync::OnceCell;

use crate::state::{Numbered, StateError, Store};

/// The folder of the workspace answers with no playbook share.
const GENERAL: &str = "general";

/// What a playbook's folder is named before its number.
const PLAYBOOK_PREFIX: &str = "playbook-";

/// Why a workspace operation failed.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    /// The store couldn't say which folder a playbook's workspace is.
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

    /// The workspace answers with no playbook share.
    #[must_use]
    pub fn general(&self) -> Folder {
        Folder::at(self.root.join(GENERAL))
    }

    /// The workspace of `playbook`, or the general one when there's none. `None` when no
    /// playbook has that name.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn of(
        &self,
        store: &Store,
        playbook: Option<&str>,
    ) -> Result<Option<Folder>, StateError> {
        let Some(playbook) = playbook else {
            return Ok(Some(self.general()));
        };
        Ok(store.playbook_workspace(playbook).await?.map(|number| self.numbered(number)))
    }

    /// Every workspace: the general one first, then each playbook's by its name. Deletes the
    /// folder of each playbook removed since the last time.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn every(&self, store: &Store) -> Result<Vec<(Option<String>, Folder)>, StateError> {
        let numbered = store.playbook_workspaces().await?;
        let root = self.root.clone();
        let held = numbered.clone();
        if let Err(error) = tokio::task::spawn_blocking(move || prune(&root, &held)).await {
            tracing::warn!(%error, "could not delete removed playbooks' workspaces");
        }
        let playbooks = numbered.playbooks.into_iter();
        let playbooks = playbooks.map(|(name, number)| (Some(name), self.numbered(number)));
        Ok(std::iter::once((None, self.general())).chain(playbooks).collect())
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

    /// The folder of the playbook workspace numbered `number`.
    fn numbered(&self, number: u64) -> Folder {
        Folder::at(self.root.join(format!("{PLAYBOOK_PREFIX}{number}")))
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

/// Deletes each playbook folder under `root` whose number no playbook in `numbered` holds. A
/// number above `numbered.highest` belongs to a playbook made since, so its folder stays.
fn prune(root: &Path, numbered: &Numbered) {
    let held: HashSet<u64> = numbered.playbooks.iter().map(|(_, number)| *number).collect();
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(number) = name.to_str().and_then(playbook_number) else {
            continue;
        };
        if number > numbered.highest || held.contains(&number) {
            continue;
        }
        if let Err(error) = fs::remove_dir_all(entry.path()) {
            let folder = entry.path();
            tracing::warn!(folder = %folder.display(), %error, "could not delete a workspace");
        }
    }
}

/// The number in a playbook folder's `name`, or `None` when it isn't one.
fn playbook_number(name: &str) -> Option<u64> {
    let number = name.strip_prefix(PLAYBOOK_PREFIX)?.parse().ok()?;
    (name == format!("{PLAYBOOK_PREFIX}{number}")).then_some(number)
}
