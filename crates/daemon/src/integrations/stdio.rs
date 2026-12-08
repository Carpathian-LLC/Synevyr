//! Local servers: a program Synevyr starts and speaks to in JSON-RPC lines over its stdin and
//! stdout. Its stderr goes to the log at debug level, with its environment values blanked out,
//! and never mixes with the protocol.
//!
//! The server runs in its own process group on macOS and Linux, and in a job object on
//! Windows, both from the `process-wrap` crate. Killing the group or the job ends every process
//! the server started, so closing never leaves one behind.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::peer::{self, Ending, Peer};
use super::{CLOSE_GRACE, McpError, Naming};
use crate::context::lock;

/// How many of the server's last stderr lines an error repeats.
const STDERR_TAIL: usize = 20;

/// The longest stderr line kept. The rest of a longer line is dropped, so a server that
/// writes without newlines can't grow memory.
const MAX_STDERR_LINE: usize = 1_000;

/// How much stderr is read at a time.
const STDERR_CHUNK: usize = 8 * 1024;

/// What starts a local server.
pub(super) struct Launch<'a> {
    /// The program's absolute path.
    pub(super) program: &'a Path,
    /// Its arguments.
    pub(super) args: &'a [String],
    /// Variables added to the environment it inherits.
    pub(super) env: &'a [(String, String)],
    /// The folder it starts in.
    pub(super) working_dir: Option<&'a Path>,
}

/// A running local server.
pub(super) struct Link {
    /// The conversation over its stdin and stdout.
    pub(super) peer: Peer,
    /// Dropping this closes the server's stdin and starts shutting it down.
    pub(super) stop: DropGuard,
    /// The supervisor, which finishes once the server and everything it started are gone.
    pub(super) done: JoinHandle<Result<(), McpError>>,
}

/// The server's last stderr lines, oldest first.
type Tail = Arc<Mutex<VecDeque<String>>>;

/// Starts the program and the tasks around it, with messages of at most `max` bytes. Errors
/// and log lines name the server as `naming` does.
pub(super) fn spawn(launch: &Launch<'_>, naming: &Naming, max: usize) -> Result<Link, McpError> {
    let program = launch.program;
    if !program.is_absolute() {
        return Err(McpError::NotAbsolute { program: program.to_owned() });
    }
    let mut tree = Tree::new(command(launch).spawn().map_err(|e| spawn_error(program, &e))?);
    let child = tree.child.as_mut();
    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin().take(), child.stdout().take(), child.stderr().take())
    else {
        let reason = "its standard streams couldn't be opened".to_owned();
        return Err(McpError::Spawn { program: program.to_owned(), reason });
    };
    let stop = CancellationToken::new();
    let (peer, ending) = peer::start(stdout, stdin, naming.clone(), max, stop.clone());
    let tail = Tail::default();
    let stderr = tokio::spawn(drain_stderr(stderr, naming.clone(), Arc::clone(&tail)));
    let label = naming.label.clone();
    let parts = Supervised { tree, ending, stop: stop.clone(), stderr, tail, label };
    Ok(Link { peer, stop: stop.drop_guard(), done: tokio::spawn(supervise(parts)) })
}

impl Link {
    /// Closes the server's stdin, gives it [`CLOSE_GRACE`] to exit, then kills its process
    /// group or job.
    ///
    /// # Errors
    ///
    /// Fails with [`McpError::Lingering`] when a process the server started still holds its
    /// output open after the kill, which happens only if it left the group or job.
    pub(super) async fn close(self) -> Result<(), McpError> {
        let Self { peer, stop, done } = self;
        drop(stop);
        drop(peer);
        // The supervisor only ends early by panicking, and its process tree was killed as it
        // unwound.
        done.await.unwrap_or(Ok(()))
    }
}

fn command(launch: &Launch<'_>) -> CommandWrap {
    let mut command = CommandWrap::with_new(launch.program, |cmd| {
        cmd.args(launch.args)
            .envs(launch.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(folder) = launch.working_dir {
            cmd.current_dir(folder);
        }
        let inherited = std::env::var_os("PATH");
        if let Some(path) = program_first(launch.program, inherited.as_deref(), launch.env) {
            cmd.env("PATH", path);
        }
    });
    #[cfg(unix)]
    command.wrap(process_wrap::tokio::ProcessGroup::leader());
    #[cfg(windows)]
    command
        .wrap(process_wrap::tokio::CreationFlags(
            windows::Win32::System::Threading::CREATE_NO_WINDOW,
        ))
        .wrap(process_wrap::tokio::JobObject);
    command.wrap(KillOnDrop);
    command
}

/// The `PATH` a local server starts with: its program's folder, then the `PATH` the daemon
/// has. A daemon the desktop app started has the short `PATH` a launch from the Dock or a
/// desktop launcher gets, so a script such as `npx`, which runs `node` from the same folder,
/// would find no `node`. `None`, which keeps the `PATH` the server inherits, when `env` sets
/// `PATH` itself or the folder can't go in one.
fn program_first(
    program: &Path,
    inherited: Option<&OsStr>,
    env: &[(String, String)],
) -> Option<OsString> {
    let sets_path = |name: &str| {
        if cfg!(windows) { name.eq_ignore_ascii_case("PATH") } else { name == "PATH" }
    };
    if env.iter().any(|(name, _)| sets_path(name)) {
        return None;
    }
    let folder = program.parent()?.to_owned();
    let inherited = inherited.iter().flat_map(std::env::split_paths);
    std::env::join_paths(std::iter::once(folder).chain(inherited)).ok()
}

fn spawn_error(program: &Path, error: &io::Error) -> McpError {
    if error.kind() == io::ErrorKind::NotFound {
        return McpError::ProgramNotFound { program: program.to_owned() };
    }
    McpError::Spawn { program: program.to_owned(), reason: error.to_string() }
}

/// The server's process group or job. Dropped before the supervisor has reaped it, it kills
/// every process in it, so even an aborted task leaves nothing running.
struct Tree {
    child: Box<dyn ChildWrapper>,
    reaped: bool,
}

impl Tree {
    fn new(child: Box<dyn ChildWrapper>) -> Self {
        Self { child, reaped: false }
    }

    fn kill(&mut self) {
        // Fails only when nothing in the group is left to kill.
        let _ = self.child.start_kill();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if !self.reaped {
            self.kill();
        }
    }
}

/// Everything the supervisor owns.
struct Supervised {
    tree: Tree,
    ending: Ending,
    stop: CancellationToken,
    stderr: JoinHandle<()>,
    tail: Tail,
    label: String,
}

/// The first sign the server is done.
enum First {
    Exited(io::Result<ExitStatus>),
    OutputEnded,
    Closing,
}

/// Waits for the server to exit, its output to end, or the client to close, then shuts the
/// whole tree down and records why the conversation ended.
async fn supervise(parts: Supervised) -> Result<(), McpError> {
    let Supervised { mut tree, ending, stop, mut stderr, tail, label } = parts;
    let Ending { mut reader, ended } = ending;
    // The reader's verdict once it has finished. Its handle can be awaited only once, and the
    // output often ends just before the exit is seen.
    let mut verdict = None;
    let first = tokio::select! {
        status = tree.child.wait() => First::Exited(status),
        broken = &mut reader => {
            verdict = Some(broken.ok().flatten());
            First::OutputEnded
        }
        () = stop.cancelled() => First::Closing,
    };
    let closing = matches!(first, First::Closing);
    stop.cancel();
    let status = shut_down(&mut tree, first).await;
    let broken = match verdict {
        Some(broken) => broken,
        None => timeout(CLOSE_GRACE, &mut reader).await.ok().and_then(Result::ok).flatten(),
    };
    reader.abort();
    let drained = timeout(CLOSE_GRACE, &mut stderr).await.is_ok();
    stderr.abort();
    let reason = broken.unwrap_or_else(|| {
        if closing {
            McpError::Closed { server: label.clone() }
        } else {
            exited(&label, &status, &tail)
        }
    });
    ended.send_replace(Some(reason));
    if drained {
        return Ok(());
    }
    tracing::warn!(server = %label, "a process the MCP server started still holds its stderr");
    Err(McpError::Lingering { server: label })
}

/// Gives the server [`CLOSE_GRACE`] to exit unless it already has, then kills its whole tree
/// and reaps it.
async fn shut_down(tree: &mut Tree, first: First) -> io::Result<ExitStatus> {
    let status = match first {
        First::Exited(status) => Some(status),
        First::OutputEnded | First::Closing => timeout(CLOSE_GRACE, tree.child.wait()).await.ok(),
    };
    tree.kill();
    let status = match status {
        Some(status) => status,
        None => tree.child.wait().await,
    };
    tree.reaped = true;
    status
}

fn exited(label: &str, status: &io::Result<ExitStatus>, tail: &Tail) -> McpError {
    McpError::Exited {
        server: label.to_owned(),
        status: match status {
            Ok(status) => status.to_string(),
            Err(e) => e.to_string(),
        },
        stderr: lock(tail).iter().cloned().collect(),
    }
}

/// Reads the server's stderr until it closes, logging each line and keeping the last
/// [`STDERR_TAIL`] for errors, both with the server's secrets blanked out. It keeps reading
/// past a too-long line, so the server never blocks on a full pipe.
async fn drain_stderr<R>(mut stderr: R, naming: Naming, tail: Tail)
where
    R: AsyncRead + Unpin,
{
    let mut chunk = vec![0_u8; STDERR_CHUNK];
    let mut line = Vec::new();
    let mut cut = false;
    loop {
        let read = match stderr.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        for &byte in chunk.get(..read).unwrap_or_default() {
            if byte == b'\n' {
                keep(&naming, &tail, &line, cut);
                line.clear();
                cut = false;
            } else if line.len() < MAX_STDERR_LINE {
                line.push(byte);
            } else {
                cut = true;
            }
        }
    }
    keep(&naming, &tail, &line, cut);
}

/// Logs one stderr line and keeps it in `tail`, with the server's secrets blanked out. A `cut`
/// line lost its end, which may have cut through a secret, so a start of one it ends with goes
/// too.
fn keep(naming: &Naming, tail: &Tail, line: &[u8], cut: bool) {
    let text = String::from_utf8_lossy(line);
    let text = if cut {
        // The cut may split a character, which reads as a replacement character.
        naming.scrubber.scrub_start(text.trim_end_matches(char::REPLACEMENT_CHARACTER))
    } else {
        naming.scrubber.scrub(text.trim_end_matches('\r'))
    };
    if text.trim().is_empty() {
        return;
    }
    tracing::debug!(server = %naming.label, "{text}");
    let mut tail = lock(tail);
    if tail.len() == STDERR_TAIL {
        tail.pop_front();
    }
    tail.push_back(text);
}
