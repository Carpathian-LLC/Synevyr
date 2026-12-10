//! Python code, run on the pinned CPython build for WASI.
//!
//! The runtime ships with Synevyr as the zip archive `synevyr_protocol::python` pins. On
//! first use the archive is checked against its SHA-256, unpacked under the home's runtimes
//! folder and compiled, and the compiled form is kept beside it so later starts skip the
//! compile. A run sees the workspace as `/`, which is also where relative paths start, and
//! the standard library read-only under `/.python`. It sees nothing else.

mod install;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use tokio_util::sync::CancellationToken;
use wasmtime::Module;

use crate::path::{joined, split_path};
use crate::run::{Job, Mount, Outcome, RunLimits, Sandbox};
use crate::{Folder, SandboxError};

/// Where a run sees the runtime's folder.
const GUEST_HOME: &str = "/.python";

/// How often a run checks that its workspace is still within its limits.
const WATCH: Duration = Duration::from_millis(250);

/// The code to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Python source text, run as `python -c`.
    Code(String),
    /// A file in the workspace, by its workspace path, run as `python <path>`.
    File(String),
}

/// What a Python run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// The run itself.
    pub outcome: Outcome,
    /// Which workspace limit the run pushed the workspace past, in words. A run that passes
    /// one is stopped within a quarter of a second.
    pub over_limits: Option<String>,
}

/// The Python runtime, unpacked and compiled, ready to run code.
pub struct Python {
    sandbox: Sandbox,
    home: PathBuf,
    module: Module,
}

impl Python {
    /// Unpacks the runtime from `archive` into `runtimes` when it isn't there yet, then
    /// compiles it or loads the compiled form kept from an earlier start. The first call
    /// takes seconds; call it off the async runtime.
    ///
    /// # Errors
    ///
    /// Fails with [`SandboxError::RuntimeMissing`] when the archive isn't there,
    /// [`SandboxError::RuntimeAltered`] when its digest isn't the pinned one, and
    /// [`SandboxError::Unpack`] or an I/O error when it can't be unpacked or compiled.
    pub fn load(sandbox: &Sandbox, archive: &Path, runtimes: &Path) -> Result<Self, SandboxError> {
        let home = install::installed(archive, runtimes)?;
        let module = install::compiled(sandbox, &home)?;
        Ok(Self { sandbox: sandbox.clone(), home, module })
    }

    /// The folder the runtime is unpacked in.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Runs `source` with `workspace` as its folder, until it ends, runs out of time,
    /// pushes the workspace past a limit or `stop` is cancelled.
    ///
    /// # Errors
    ///
    /// Refuses a workspace already past a limit and a file path the workspace rules refuse.
    /// Fails when the workspace can't be read or the run can't start.
    pub async fn run(
        &self,
        workspace: &Folder,
        source: &Source,
        limits: RunLimits,
        stop: &CancellationToken,
    ) -> Result<Ran, SandboxError> {
        let checked = workspace.clone();
        let over = off_the_runtime(move || {
            checked.create()?;
            checked.over_limits()
        })
        .await?;
        if let Some(over) = over {
            return Err(SandboxError::Refused(format!(
                "This workspace holds {over}, so code can't run in it. Delete files from it first."
            )));
        }
        let program = match source {
            Source::Code(code) => vec!["-c".to_owned(), code.clone()],
            Source::File(path) => vec![format!("/{}", joined(&split_path(path)?))],
        };
        let root = workspace.root().to_path_buf();
        let stdlib = self.home.join("lib");
        let job = Job {
            args: [vec!["python".to_owned()], program].concat(),
            env: environment(),
            mounts: vec![
                Mount { host: root, guest: "/".to_owned(), writable: true },
                Mount { host: stdlib, guest: format!("{GUEST_HOME}/lib"), writable: false },
            ],
            limits,
        };
        let stop = stop.child_token();
        let watcher = watch(workspace.clone(), stop.clone())?;
        let outcome = self.sandbox.run(&self.module, job, &stop).await;
        drop(watcher);
        let outcome = outcome?;
        let checked = workspace.clone();
        let over_limits = off_the_runtime(move || checked.over_limits()).await?;
        Ok(Ran { outcome, over_limits })
    }
}

/// Runs `work`, which walks the workspace on disk, on tokio's blocking threads, so a folder of
/// thousands of files never holds up the async runtime.
async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SandboxError> + Send + 'static,
) -> Result<T, SandboxError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| SandboxError::Engine(format!("could not check the workspace: {error}")))?
}

/// The environment every run gets: the standard library's place, no bytecode written into
/// the read-only runtime, output that isn't held back, and UTF-8 everywhere.
fn environment() -> Vec<(String, String)> {
    [
        ("PYTHONHOME", GUEST_HOME),
        ("PYTHONDONTWRITEBYTECODE", "1"),
        ("PYTHONUNBUFFERED", "1"),
        ("PYTHONUTF8", "1"),
        ("HOME", "/"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect()
}

/// Cancels `stop` when `workspace` passes a limit, checking until the returned sender is
/// dropped.
fn watch(workspace: Folder, stop: CancellationToken) -> Result<mpsc::Sender<()>, SandboxError> {
    let (send, receive) = mpsc::channel::<()>();
    thread::Builder::new()
        .name("synevyr-sandbox-watch".to_owned())
        .spawn(move || {
            while let Err(RecvTimeoutError::Timeout) = receive.recv_timeout(WATCH) {
                if !matches!(workspace.over_limits(), Ok(None)) {
                    stop.cancel();
                    break;
                }
            }
        })
        .map_err(|error| SandboxError::Engine(format!("could not watch the workspace: {error}")))?;
    Ok(send)
}
