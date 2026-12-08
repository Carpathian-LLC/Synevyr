//! Why a call to the daemon failed, or its params couldn't be prepared.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::path::PathBuf;

use synevyr_protocol::methods::{given_twice, not_a_variable, variable_field};
use synevyr_protocol::{ProtocolError, RpcError};

/// The param a local server's program goes in.
const COMMAND: &str = "/server/command";

/// A call to the daemon failed, or its params couldn't be prepared.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// A local server was given with no program.
    #[error("Give the program that starts the server.")]
    NoProgram,
    /// No folder on the `PATH` has a program by the name a local server gives.
    #[error("No program called {program} is on your PATH. Give its full path.")]
    ProgramNotFound {
        /// The name that was looked for.
        program: String,
    },
    /// A local server's program was named from a folder by a path that isn't a full one, where
    /// the caller has no current folder the user chose. Only the desktop app refuses these, so
    /// the message names its file picker's button.
    #[error(
        "{program} isn't a full path, so Synevyr can't tell which folder it's in. Choose the \
         program with Choose File, or give its full path."
    )]
    RelativeProgram {
        /// The path as given.
        program: String,
    },
    /// A local server's program was named from the current folder, which couldn't be read. The
    /// message holds the system's reason and has no source, so the CLI prints the reason once.
    #[error("Synevyr couldn't read the current folder: {0}")]
    NoCurrentFolder(std::io::Error),
    /// A local server's program has a path that isn't valid Unicode, which the protocol needs.
    #[error("The program's path, {}, isn't valid Unicode.", path.display())]
    NotUnicode {
        /// The path as found.
        path: PathBuf,
    },
    /// A local server's variable has a name no program can read on every platform, refused
    /// with the daemon's own rule and reason before the shell is asked for its value.
    #[error("{}", not_a_variable(variable))]
    NotAVariableName {
        /// The name as it was given.
        variable: String,
    },
    /// A local server's variable was given by name alone, and the shell has no value for it.
    #[error("{variable} isn't set in your shell. Set it there, or give its value.")]
    VariableNotSet {
        /// The variable's name.
        variable: String,
    },
    /// A local server's variable was given by name alone, and the shell's value for it isn't
    /// valid Unicode, which the protocol needs.
    #[error(
        "{variable} is set in your shell, but not to valid text. Change it there, or give its \
         value."
    )]
    VariableNotText {
        /// The variable's name.
        variable: String,
    },
    /// A local server's variable was given more than once, so which value it gets is unclear,
    /// refused with the daemon's own rule and reason. On Windows, which matches a variable's
    /// name in any case, names that differ only in case count as one.
    #[error("{}", given_twice(variable))]
    VariableTwice {
        /// The name as it was given the later time.
        variable: String,
    },
    /// Nothing is listening at the endpoint. The message holds the system's reason and has no
    /// source, so the CLI prints the reason once, before the next step.
    #[error(
        "no Synevyr daemon is running at {} ({reason}). Open the Synevyr app, which starts one, \
         then try again",
        endpoint.display()
    )]
    NotRunning {
        /// Where the client looked.
        endpoint: PathBuf,
        /// What the OS reported.
        reason: std::io::Error,
    },
    /// Another account's process serves the daemon's pipe, so nothing was sent to it. A restart
    /// ends that process, and one that comes back is for whoever manages the computer to look at.
    #[error(
        "the pipe at {} is served by another account's process, not your Synevyr daemon. \
         Nothing was sent to it. Restart your computer, then try again. If it happens again, \
         tell whoever manages this computer",
        endpoint.display()
    )]
    Impostor {
        /// The pipe that was refused.
        endpoint: PathBuf,
    },
    /// The connection failed mid-call. The message holds the system's reason and has no source,
    /// since the CLI prints each source after the message, which would put the reason after
    /// the next step.
    #[error(
        "the connection to the daemon failed: {0}. Try again, and if this keeps happening, \
         restart your computer"
    )]
    Io(std::io::Error),
    /// The daemon closed the connection before answering, as it does when it stops.
    #[error("the daemon closed the connection before answering. Try again")]
    Closed,
    /// A message could not be read or written.
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    /// The daemon answered with an error.
    #[error("{}", .0.message)]
    Rpc(RpcError),
}

impl From<std::io::Error> for ClientError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl ClientError {
    /// The daemon's error, when the daemon answered with one.
    #[must_use]
    pub fn rpc(&self) -> Option<&RpcError> {
        match self {
            Self::Rpc(error) => Some(error),
            Self::NoProgram
            | Self::ProgramNotFound { .. }
            | Self::RelativeProgram { .. }
            | Self::NoCurrentFolder(_)
            | Self::NotUnicode { .. }
            | Self::NotAVariableName { .. }
            | Self::VariableNotSet { .. }
            | Self::VariableNotText { .. }
            | Self::VariableTwice { .. }
            | Self::NotRunning { .. }
            | Self::Impostor { .. }
            | Self::Io(_)
            | Self::Closed
            | Self::Protocol(_) => None,
        }
    }

    /// The JSON Pointer to the param to fix: the one the daemon refused, or the one this crate
    /// couldn't prepare, such as `/server/command` for a program it couldn't find, or
    /// `/server/env/TOKEN` for a variable `TOKEN` given twice or that the shell has no value for,
    /// or `/server/env/MY-TOKEN` for a name no program can read.
    #[must_use]
    pub fn field(&self) -> Option<Cow<'_, str>> {
        match self {
            Self::Rpc(error) => error.field().map(Cow::Borrowed),
            Self::NoProgram
            | Self::ProgramNotFound { .. }
            | Self::RelativeProgram { .. }
            | Self::NoCurrentFolder(_)
            | Self::NotUnicode { .. } => Some(Cow::Borrowed(COMMAND)),
            Self::NotAVariableName { variable }
            | Self::VariableNotSet { variable }
            | Self::VariableNotText { variable }
            | Self::VariableTwice { variable } => Some(Cow::Owned(variable_field(variable))),
            Self::NotRunning { .. }
            | Self::Impostor { .. }
            | Self::Io(_)
            | Self::Closed
            | Self::Protocol(_) => None,
        }
    }
}
