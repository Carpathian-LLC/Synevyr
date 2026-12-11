//! The arguments `synevyr workspace` takes, and the command each one runs: the workspaces a
//! person makes, one for each project, where chats keep files and run code.

use clap::Subcommand;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    CreateWorkspaceParams, MakeWorkspacePathParams, MoveWorkspacePathParams, RenameWorkspaceParams,
    WorkspaceFileParams, WorkspaceParams,
};

use crate::commands;

#[derive(Subcommand)]
pub enum WorkspaceCommand {
    /// Make a workspace for a project. Its folder starts with a README.md holding the name and
    /// description, plus a files folder and a notes folder.
    Create {
        /// What to call it, such as the project's name.
        name: String,
        /// A line about the project, kept in the README.md.
        #[arg(long, default_value = "")]
        description: String,
    },
    /// List every workspace by name, with its id, how many files it holds and its folder on
    /// this machine.
    List,
    /// Give a workspace a new name.
    Rename {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// Its new name.
        name: String,
    },
    /// Remove a workspace and delete its folder with every file in it. It asks first.
    Remove {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// Remove without asking first.
        #[arg(long)]
        yes: bool,
    },
    /// List the files in a workspace, with each one's size and when it last changed.
    Files {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
    },
    /// Show a file's text.
    Read {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// The file's path inside the workspace, from `synevyr workspace files`.
        path: String,
    },
    /// Save the text read from standard input to a file, making the file and its folders when
    /// they aren't there yet.
    Save {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// The file's path inside the workspace, such as notes/plan.md.
        path: String,
    },
    /// Make an empty file, or a folder with --folder.
    Make {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// The new file's or folder's path inside the workspace.
        path: String,
        /// Make a folder instead of a file.
        #[arg(long)]
        folder: bool,
    },
    /// Move or rename a file or folder.
    Move {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// The path of the file or folder to move, from `synevyr workspace files`.
        path: String,
        /// Its new path inside the workspace.
        to: String,
    },
    /// Delete a file, or a folder with everything in it.
    Delete {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// The file's or folder's path inside the workspace, from `synevyr workspace files`.
        path: String,
    },
    /// Delete every file and folder in a workspace and start it over with a new README.md. It
    /// asks first.
    Clear {
        /// The workspace's id, from `synevyr workspace list`.
        workspace: u64,
        /// Clear without asking first.
        #[arg(long)]
        yes: bool,
    },
}

/// Runs `synevyr workspace`.
pub async fn workspace_command(home: &Home, command: WorkspaceCommand) -> anyhow::Result<()> {
    match command {
        WorkspaceCommand::Create { name, description } => {
            commands::create_workspace(home, &CreateWorkspaceParams { name, description }).await
        }
        WorkspaceCommand::List => commands::workspaces(home).await,
        WorkspaceCommand::Rename { workspace, name } => {
            commands::rename_workspace(home, &RenameWorkspaceParams { workspace, name }).await
        }
        WorkspaceCommand::Remove { workspace, yes } => {
            commands::remove_workspace(home, &WorkspaceParams { workspace }, yes).await
        }
        WorkspaceCommand::Files { workspace } => {
            commands::workspace_files(home, &WorkspaceParams { workspace }).await
        }
        WorkspaceCommand::Read { workspace, path } => {
            commands::read_workspace_file(home, &WorkspaceFileParams { workspace, path }).await
        }
        WorkspaceCommand::Save { workspace, path } => {
            commands::save_workspace_file(home, &WorkspaceFileParams { workspace, path }).await
        }
        WorkspaceCommand::Make { workspace, path, folder } => {
            commands::make_workspace_path(
                home,
                &MakeWorkspacePathParams { workspace, path, folder },
            )
            .await
        }
        WorkspaceCommand::Move { workspace, path, to } => {
            commands::move_workspace_path(home, &MoveWorkspacePathParams { workspace, path, to })
                .await
        }
        WorkspaceCommand::Delete { workspace, path } => {
            commands::delete_workspace_file(home, &WorkspaceFileParams { workspace, path }).await
        }
        WorkspaceCommand::Clear { workspace, yes } => {
            commands::clear_workspace(home, &WorkspaceParams { workspace }, yes).await
        }
    }
}
