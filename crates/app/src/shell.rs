//! The variables of the user's shell, which the app needs to find a program the way the user's
//! terminal finds it.
//!
//! An app opened from Finder, the Dock or a desktop launcher starts with a short `PATH`, such
//! as `/usr/bin:/bin:/usr/sbin:/sbin` on macOS, so a program installed with Homebrew, nvm or a
//! package manager in the user's home isn't on it, and neither is a variable the user's shell
//! sets, such as a token. On macOS and Linux the app asks the user's login shell for its
//! variables the first time it needs one, and keeps them until an add finds its program isn't
//! on the `PATH` there, or a variable it needs isn't set there or isn't valid text, so a person
//! who fixes their startup files can try again without quitting the app. A read that fails is
//! kept for no later use. On Windows an app opened from the Start menu gets the same variables
//! a new terminal does, and an app started from a terminal already has that terminal's, so
//! both use their own.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::timeout;

/// How long the login shell gets to print its variables. A shell whose startup files wait on
/// something, such as a password prompt, is given up on, and the app's own variables are used.
const SHELL_LIMIT: Duration = Duration::from_secs(10);

/// The most of the login shell's output the read holds, startup files' lines included: many
/// times the variables `env` can be started with, which on macOS share `getconf ARG_MAX`,
/// 1 MiB, with its arguments. A shell that prints more is given up on, as a slow one is.
const READ_LIMIT: u64 = 16 * 1024 * 1024;

/// How the marker the login shell prints before and after its variables starts. Each read adds
/// a number of its own, so lines the startup files print are told apart from the variables.
const MARKER: &str = "__SYNEVYR_SHELL_ENV__";

/// Why a login shell's variables weren't read.
#[derive(Debug, PartialEq, Eq)]
enum Unread {
    /// The shell couldn't be started.
    NotStarted,
    /// Its output ended, or failed, before its variables did.
    Ended,
    /// It printed more than [`READ_LIMIT`] before its variables ended.
    TooLong,
    /// It took longer than its limit.
    TooSlow,
}

impl Unread {
    /// Why, as the daemon log says it.
    fn reason(&self) -> &'static str {
        match self {
            Self::NotStarted => "the login shell couldn't be started",
            Self::Ended => "the login shell's output ended before its variables did",
            Self::TooLong => "the login shell printed more than the app reads",
            Self::TooSlow => "the login shell didn't print its variables in time",
        }
    }
}

/// The user's shell, read when first needed and again after [`Shell::read_again`].
pub struct Shell {
    /// The login shell to ask, or `None` to use this process's own variables.
    login: Option<PathBuf>,
    /// How long the login shell gets to print its variables.
    limit: Duration,
    /// The variables the last read that worked gave, until [`Shell::read_again`]. The lock is
    /// held through a read, so only one runs at a time, and a use waiting on it takes what it
    /// read.
    read: Mutex<Option<Arc<Vars>>>,
}

/// The variables a shell has.
pub enum Vars {
    /// The ones the login shell printed.
    Read(HashMap<String, OsString>),
    /// This process's own, which on Windows match a name in any case, as Windows does.
    Own,
}

impl Vars {
    /// The value of `name`, if it's set, as the system holds it, valid Unicode or not.
    pub fn get(&self, name: &str) -> Option<OsString> {
        match self {
            Self::Read(vars) => vars.get(name).cloned(),
            Self::Own => std::env::var_os(name),
        }
    }
}

impl Shell {
    /// The shell of the user running the app: their login shell on macOS and Linux when the
    /// app wasn't started from a terminal, or else this process's own variables.
    pub fn of_this_user() -> Self {
        let login = login_shell(std::env::var_os("SHELL"), std::io::stdin().is_terminal());
        Self { login, limit: SHELL_LIMIT, read: Mutex::new(None) }
    }

    /// The login shell at `shell`, given `limit` to print its variables.
    #[cfg(test)]
    pub fn login(shell: PathBuf, limit: Duration) -> Self {
        Self { login: Some(shell), limit, read: Mutex::new(None) }
    }

    /// A shell whose variables are `vars`.
    #[cfg(test)]
    pub fn with(vars: HashMap<String, OsString>) -> Self {
        let read = Mutex::new(Some(Arc::new(Vars::Read(vars))));
        Self { login: None, limit: SHELL_LIMIT, read }
    }

    /// The shell's variables, read the first time they're needed and kept. A login shell that
    /// can't start, fails, prints more than [`READ_LIMIT`], or takes longer than its limit,
    /// [`SHELL_LIMIT`] for the user's own, leaves this process's own for this use alone, the
    /// daemon log says why, and the next use asks it again.
    pub async fn vars(&self) -> Arc<Vars> {
        let mut kept = self.read.lock().await;
        if let Some(vars) = kept.as_ref() {
            return Arc::clone(vars);
        }
        let Some(shell) = &self.login else {
            return Arc::new(Vars::Own);
        };
        match printed(shell, self.limit).await {
            Ok(read) => Arc::clone(kept.insert(Arc::new(Vars::Read(read)))),
            Err(unread) => {
                let (shell, reason) = (shell.display(), unread.reason());
                tracing::warn!(%shell, "using the app's own variables this time: {reason}");
                Arc::new(Vars::Own)
            }
        }
    }

    /// Has the next use read the shell again: an add found its program isn't on the `PATH`
    /// there, or a variable it needs isn't set there or isn't valid text, and the user may fix
    /// their startup files and try again.
    pub async fn read_again(&self) {
        *self.read.lock().await = None;
    }
}

/// The login shell to ask: `shell`, the `SHELL` variable, on macOS and Linux, unless a
/// terminal started the app and so handed it that terminal's variables already.
fn login_shell(shell: Option<OsString>, from_terminal: bool) -> Option<PathBuf> {
    if cfg!(windows) || from_terminal {
        return None;
    }
    shell.filter(|shell| !shell.is_empty()).map(PathBuf::from)
}

/// A login shell and every program it started, ended when this is dropped: once its variables
/// are read, given up on, or the read itself is dropped. On macOS and Linux they share a process
/// group with the shell as its leader, and the whole group is killed before the shell is
/// reaped, so the group's ID can't have gone to another process.
struct Started(Box<dyn ChildWrapper>);

impl Drop for Started {
    fn drop(&mut self) {
        // Fails only when nothing in the group is left to kill.
        let _ = self.0.start_kill();
    }
}

/// The variables `shell` prints within `limit`, started as a terminal starts it: interactive
/// and as a login shell, so it reads the same startup files.
async fn printed(shell: &Path, limit: Duration) -> Result<HashMap<String, OsString>, Unread> {
    let marker = marker();
    let script = format!("echo {marker}; env -0; echo {marker}");
    let (flags, name) = started_as(shell);
    let mut command = CommandWrap::with_new(shell, |command| {
        command
            .args(flags)
            .arg(&script)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(name) = &name {
            start_under(command, name);
        }
    });
    #[cfg(unix)]
    command.wrap(process_wrap::tokio::ProcessGroup::leader());
    let mut started = Started(command.spawn().map_err(|_| Unread::NotStarted)?);
    let output = started.0.stdout().take().ok_or(Unread::NotStarted)?;
    let read =
        timeout(limit, through_markers(output, &marker)).await.map_err(|_| Unread::TooSlow)??;
    parsed(&read, &marker).ok_or(Unread::Ended)
}

/// The marker for one read: [`MARKER`] and a number drawn for it, so no variable a startup
/// file sets can start with it by chance.
fn marker() -> String {
    format!("{MARKER}{:016x}", RandomState::new().hash_one(()))
}

/// The flags that start `shell` interactive and as a login shell, ahead of the command, and
/// the name to start it under when that differs from its own. csh and tcsh refuse `-l` beside
/// any other flag, so they're started interactive, under their name with a leading dash, as a
/// terminal starts a login shell, so they read `.login` as well as `.cshrc` or `.tcshrc`.
fn started_as(shell: &Path) -> (&'static [&'static str], Option<String>) {
    match shell.file_name().and_then(|name| name.to_str()) {
        Some(name @ ("csh" | "tcsh")) => (&["-i", "-c"], Some(format!("-{name}"))),
        _ => (&["-i", "-l", "-c"], None),
    }
}

/// Starts `command` under `name`, the first argument a program sees as its own name.
#[cfg(unix)]
fn start_under(command: &mut Command, name: &str) {
    command.arg0(name);
}

/// Windows asks no login shell, so it starts none under another name.
#[cfg(not(unix))]
fn start_under(_command: &mut Command, _name: &str) {}

/// What `output` gives, up to the end of the variables after the first `marker`, and no more
/// than [`READ_LIMIT`]. A program the startup files started may hold the output open long
/// after the shell is done, so the read stops there.
async fn through_markers(output: impl AsyncRead + Unpin, marker: &str) -> Result<Vec<u8>, Unread> {
    let mut output = BufReader::new(output.take(READ_LIMIT));
    let mut read = Vec::new();
    let end = closing(marker);
    loop {
        let start = read.len();
        if output.read_until(b'\n', &mut read).await.map_err(|_| Unread::Ended)? == 0 {
            let past = output.get_ref().limit() == 0;
            return Err(if past { Unread::TooLong } else { Unread::Ended });
        }
        // The end lies in one line, so each line is searched once.
        let line = read.get(start..).unwrap_or_default();
        if start_of(line, &end).is_some() && between(&read, marker).is_some() {
            return Ok(read);
        }
    }
}

/// What ends the variables: the marker printed right after the NUL that ends the last one.
/// No value can hold a NUL, so no value can end them early.
fn closing(marker: &str) -> Vec<u8> {
    [b"\0".as_slice(), marker.as_bytes()].concat()
}

/// Where `pattern` first starts in `bytes`.
fn start_of(bytes: &[u8], pattern: &[u8]) -> Option<usize> {
    bytes.windows(pattern.len()).position(|window| window == pattern)
}

/// The bytes between the first `marker` in `output` and the end of the variables after it,
/// once both are there.
fn between<'a>(output: &'a [u8], marker: &str) -> Option<&'a [u8]> {
    let rest = output.get(start_of(output, marker.as_bytes())? + marker.len()..)?;
    rest.get(..start_of(rest, &closing(marker))?)
}

/// The variables between the first `marker` in `output` and the end after it, each
/// `NAME=VALUE` ended by a NUL, as `env -0` prints them. A value is kept as the system holds
/// it, so one that isn't valid Unicode can be named as such; a name that isn't is passed over,
/// since no one can give it. `None` when a marker is missing or nothing is between them.
fn parsed(output: &[u8], marker: &str) -> Option<HashMap<String, OsString>> {
    let vars: HashMap<String, OsString> =
        between(output, marker)?.split(|byte| *byte == 0).filter_map(variable).collect();
    (!vars.is_empty()).then_some(vars)
}

/// The name and value of one `NAME=VALUE` entry, after the line break that may lead it.
fn variable(entry: &[u8]) -> Option<(String, OsString)> {
    let entry = entry.get(entry.iter().take_while(|byte| **byte == b'\n').count()..)?;
    let mut parts = entry.splitn(2, |byte| *byte == b'=');
    let (name, value) = (parts.next()?, parts.next()?);
    Some((std::str::from_utf8(name).ok()?.to_owned(), os_text(value)?))
}

/// `bytes` as the system holds a variable's value on macOS and Linux.
#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "Windows' version can fail")]
fn os_text(bytes: &[u8]) -> Option<OsString> {
    use std::os::unix::ffi::OsStrExt;
    Some(std::ffi::OsStr::from_bytes(bytes).to_owned())
}

/// Windows reads no login shell, so it never holds a value as bytes; one that isn't UTF-8 is
/// passed over.
#[cfg(not(unix))]
fn os_text(bytes: &[u8]) -> Option<OsString> {
    std::str::from_utf8(bytes).ok().map(OsString::from)
}
