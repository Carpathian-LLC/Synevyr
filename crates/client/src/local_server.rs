//! Preparing a local server's `integration.add` params: the program by its full path, and the
//! variables it gets. The CLI and the desktop app both prepare them here, each with the `PATH`
//! and the variables of the shell its user works in, since the daemon may run with others.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use synevyr_protocol::methods::{VariableNames, is_variable};

use crate::ClientError;

/// The permission bits that let someone run a file, on Unix.
#[cfg(unix)]
const EXECUTABLE_BITS: u32 = 0o111;

/// A variable a local server gets, as its user gave it: the name and the value apart, so a
/// name holding `=` is checked whole, as [`is_variable`] sees it.
#[derive(Deserialize)]
pub struct Variable {
    /// The name, as typed.
    pub name: String,
    /// The value, or `None` for the value the user's shell has, so a secret needn't be typed
    /// out.
    pub value: Option<String>,
}

impl fmt::Debug for Variable {
    /// The name alone, since the value may be a secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Variable").field("name", &self.name).finish_non_exhaustive()
    }
}

/// The variables a local server gets: each `given` with its value, or with the value `lookup`
/// finds for it in the user's shell when it has none.
///
/// # Errors
///
/// Fails with [`ClientError::NotAVariableName`] for a name [`is_variable`] refuses, before
/// `lookup` is asked, with [`ClientError::VariableTwice`] for a name given twice, in any case
/// on Windows, and for a name without a value, with [`ClientError::VariableNotSet`] when
/// `lookup` finds none and [`ClientError::VariableNotText`] when the one it finds isn't valid
/// Unicode.
pub fn variables(
    given: Vec<Variable>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> Result<BTreeMap<String, String>, ClientError> {
    variables_compared(given, lookup, VariableNames::OF_THIS_PLATFORM)
}

/// [`variables`], with names told apart as `names` says.
fn variables_compared(
    given: Vec<Variable>,
    lookup: impl Fn(&str) -> Option<OsString>,
    names: VariableNames,
) -> Result<BTreeMap<String, String>, ClientError> {
    if let Some(unread) = given.iter().find(|variable| !is_variable(&variable.name)) {
        return Err(ClientError::NotAVariableName { variable: unread.name.clone() });
    }
    if let Some(again) = names.repeated(given.iter().map(|variable| variable.name.as_str())) {
        return Err(ClientError::VariableTwice { variable: again.to_owned() });
    }
    given
        .into_iter()
        .map(|Variable { name, value }| {
            let value = match value {
                Some(value) => value,
                None => shells(&name, &lookup)?,
            };
            Ok((name, value))
        })
        .collect()
}

/// The value `lookup` finds for `name` in the user's shell.
fn shells(name: &str, lookup: impl Fn(&str) -> Option<OsString>) -> Result<String, ClientError> {
    let value =
        lookup(name).ok_or_else(|| ClientError::VariableNotSet { variable: name.to_owned() })?;
    value.into_string().map_err(|_| ClientError::VariableNotText { variable: name.to_owned() })
}

/// What a program path that names a folder but isn't a full path, such as `bin/server`, means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relative {
    /// The path from the current folder, as a terminal takes it. The CLI's current folder is
    /// the one its user typed the command in.
    FromCurrentFolder,
    /// Refused. The desktop app's current folder is none its user chose, so the path could
    /// name any program.
    Refused,
}

/// The full path of the program `command` names, as text: itself when it's a full path, from
/// the current folder when it names a folder and `relative` allows it, or else the first match
/// in the folders `path` lists, as the `PATH` variable does. A folder there that isn't a full
/// path, an empty entry included, follows `relative` too: searched from the current folder, or
/// passed over. Each name is tried as Windows'
/// `cmd.exe` tries it with `PATHEXT`, here `extensions`: a name whose extension isn't one of
/// them is tried as given and then with each added, a name with none only with each added, and
/// a name ending in a period only as given.
/// A path that no file matches is kept as given, a relative one made full first, so the
/// daemon's refusal to start it names the path the user meant.
///
/// # Errors
///
/// Fails with [`ClientError::NoProgram`] when `command` is blank,
/// [`ClientError::ProgramNotFound`] when no folder has it,
/// [`ClientError::RelativeProgram`] for a relative path `relative` refuses, with
/// [`ClientError::NoCurrentFolder`] when a relative path can't be resolved, and with
/// [`ClientError::NotUnicode`] when the path found can't be sent.
pub fn located(
    command: &str,
    path: Option<OsString>,
    extensions: &[String],
    relative: Relative,
) -> Result<String, ClientError> {
    let found = found(command, path, extensions, relative)?;
    found
        .into_os_string()
        .into_string()
        .map_err(|path| ClientError::NotUnicode { path: path.into() })
}

/// The extensions this platform tries on a program named without one: those Windows'
/// `PATHEXT` lists, and none elsewhere or when it's unset.
#[must_use]
pub fn pathext() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let listed = std::env::var("PATHEXT").ok();
    listed
        .iter()
        .flat_map(|listed| listed.split(';'))
        .filter(|extension| !extension.is_empty())
        .map(str::to_owned)
        .collect()
}

fn found(
    command: &str,
    path: Option<OsString>,
    extensions: &[String],
    relative: Relative,
) -> Result<PathBuf, ClientError> {
    if command.trim().is_empty() {
        return Err(ClientError::NoProgram);
    }
    let given = Path::new(command);
    if given.is_absolute() {
        return Ok(first_program(given, extensions).unwrap_or_else(|| given.to_owned()));
    }
    if given.components().count() > 1 {
        let full = match relative {
            Relative::FromCurrentFolder => {
                std::path::absolute(given).map_err(ClientError::NoCurrentFolder)?
            }
            Relative::Refused => {
                return Err(ClientError::RelativeProgram { program: command.to_owned() });
            }
        };
        return Ok(first_program(&full, extensions).unwrap_or(full));
    }
    let path = path.unwrap_or_default();
    std::env::split_paths(&path)
        .filter_map(|folder| full_folder(folder, relative))
        .find_map(|folder| first_program(&folder.join(command), extensions))
        .ok_or_else(|| ClientError::ProgramNotFound { program: command.to_owned() })
}

/// `folder`, one the `PATH` lists, as a full path: as it is when it's one, or else from the
/// current folder when `relative` allows it, as a shell searches it. An empty entry, as in
/// `/usr/bin::/bin`, is the current folder. `None`, so the search goes on to the next folder,
/// when `relative` refuses it or the current folder can't be read.
fn full_folder(folder: PathBuf, relative: Relative) -> Option<PathBuf> {
    if folder.is_absolute() {
        return Some(folder);
    }
    match relative {
        Relative::FromCurrentFolder if folder.as_os_str().is_empty() => {
            std::path::absolute(".").ok()
        }
        Relative::FromCurrentFolder => std::path::absolute(folder).ok(),
        Relative::Refused => None,
    }
}

/// The first file `path` may be, in the order [`candidates`] tries them, that this account may
/// run.
fn first_program(path: &Path, extensions: &[String]) -> Option<PathBuf> {
    candidates(path, extensions).into_iter().find(|candidate| is_program(candidate))
}

/// The files `path` may be, in the order `cmd.exe` tries them: itself alone when its extension
/// is one of `extensions`, in any case, when it ends in a period, which says it has no
/// extension, as `CreateProcess` takes it, or when there are none to add; itself and then with
/// each of `extensions` added when its extension is another, as in `python3.11`; and only with
/// each added when it has none, so `npx` finds `npx.cmd` and never the shell script beside it.
fn candidates(path: &Path, extensions: &[String]) -> Vec<PathBuf> {
    let own = path.extension().map(|own| own.to_string_lossy());
    let listed = |own: &str| {
        extensions.iter().any(|extension| {
            extension.strip_prefix('.').is_some_and(|extension| extension.eq_ignore_ascii_case(own))
        })
    };
    let ends_in_a_period = path.as_os_str().as_encoded_bytes().ends_with(b".");
    if extensions.is_empty() || ends_in_a_period || own.as_deref().is_some_and(listed) {
        return vec![path.to_owned()];
    }
    let added = extensions.iter().map(|extension| {
        let mut name = path.as_os_str().to_owned();
        name.push(OsStr::new(extension));
        PathBuf::from(name)
    });
    own.is_some().then(|| path.to_owned()).into_iter().chain(added).collect()
}

/// Whether `path` is a file this account may run.
#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & EXECUTABLE_BITS != 0)
}

/// Whether `path` is a file this account may run.
#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
    path.is_file()
}
