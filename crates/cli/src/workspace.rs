//! The arguments `synevyr workspace` takes, and the command each one runs: the folders where
//! models write files and run code.

use clap::Subcommand;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{WorkspaceFileParams, WorkspaceParams};

use crate::commands;

#[derive(Subcommand)]
pub enum WorkspaceCommand {
    /// List every workspace, the general one first, with how many files it holds and its
    /// folder on this machine.
    List,
    /// List the files in a workspace, with each one's size and when it last changed.
    Files {
        /// The playbook whose workspace it is. Leave it out for the general workspace.
        #[arg(long)]
        playbook: Option<String>,
    },
    /// Show a file's text.
    Read {
        /// The file's path inside the workspace, from `synevyr workspace files`.
        path: String,
        /// The playbook whose workspace it is. Leave it out for the general workspace.
        #[arg(long)]
        playbook: Option<String>,
    },
    /// Delete a file, along with any folder it leaves empty.
    Delete {
        /// The file's path inside the workspace, from `synevyr workspace files`.
        path: String,
        /// The playbook whose workspace it is. Leave it out for the general workspace.
        #[arg(long)]
        playbook: Option<String>,
    },
    /// Delete every file and folder in a workspace. It asks first.
    Clear {
        /// The playbook whose workspace it is. Leave it out for the general workspace.
        #[arg(long)]
        playbook: Option<String>,
        /// Clear without asking first.
        #[arg(long)]
        yes: bool,
    },
}

/// Runs `synevyr workspace`.
pub async fn workspace_command(home: &Home, command: WorkspaceCommand) -> anyhow::Result<()> {
    match command {
        WorkspaceCommand::List => commands::workspaces(home).await,
        WorkspaceCommand::Files { playbook } => {
            commands::workspace_files(home, &WorkspaceParams { playbook }).await
        }
        WorkspaceCommand::Read { path, playbook } => {
            commands::read_workspace_file(home, &WorkspaceFileParams { playbook, path }).await
        }
        WorkspaceCommand::Delete { path, playbook } => {
            commands::delete_workspace_file(home, &WorkspaceFileParams { playbook, path }).await
        }
        WorkspaceCommand::Clear { playbook, yes } => {
            commands::clear_workspace(home, &WorkspaceParams { playbook }, yes).await
        }
    }
}
