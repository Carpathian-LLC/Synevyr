//! The arguments `synevyr workflow` takes, and the command each one runs: the chains of
//! playbooks a workspace keeps, joined by arrows whose rules choose the path a run takes.

use clap::Subcommand;
use synevyr_protocol::Home;
use synevyr_protocol::methods::{RunWorkflowParams, WorkflowParams};

use crate::commands;

#[derive(Subcommand)]
pub enum WorkflowCommand {
    /// List the workflows in a workspace, with how many boxes and arrows each has.
    List {
        /// The workspace, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: u64,
    },
    /// Print a workflow as the JSON `synevyr workflow save` takes: its boxes, where each
    /// sits, and its arrows with their rules.
    Show {
        /// The workflow's name, from `synevyr workflow list`.
        name: String,
        /// The workspace, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: u64,
    },
    /// Save the workflow read as JSON from standard input, as `synevyr workflow show` prints
    /// it. Edit a saved one with --replaces.
    Save {
        /// The workspace to keep it in, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: u64,
        /// The saved workflow this edits, by name. A different name in the JSON renames it.
        #[arg(long, value_name = "NAME")]
        replaces: Option<String>,
    },
    /// Run a workflow: each box runs, then the run follows every arrow whose rules match.
    Run {
        /// The workflow's name, from `synevyr workflow list`.
        name: String,
        /// The workspace, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: u64,
        /// Run every box automatically this time: no Play stops for your OK, every tool call
        /// runs without asking, and a You Decide rule takes the first arrow that matches.
        #[arg(long)]
        automatic: bool,
        /// What the first boxes work on.
        #[arg(required = true)]
        input: Vec<String>,
    },
    /// Delete a workflow. Its runs stay in the history.
    Remove {
        /// The workflow's name, from `synevyr workflow list`.
        name: String,
        /// The workspace, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: u64,
    },
}

/// Runs `synevyr workflow`.
pub async fn workflow_command(home: &Home, command: WorkflowCommand) -> anyhow::Result<()> {
    match command {
        WorkflowCommand::List { workspace } => commands::workflows(home, workspace).await,
        WorkflowCommand::Show { name, workspace } => {
            commands::show_workflow(home, &WorkflowParams { workspace, name }).await
        }
        WorkflowCommand::Save { workspace, replaces } => {
            commands::save_workflow(home, workspace, replaces).await
        }
        WorkflowCommand::Run { name, workspace, automatic, input } => {
            let input = input.join(" ");
            let params =
                RunWorkflowParams { workspace, workflow: name, input, automatic, max_turns: None };
            commands::run_workflow(home, &params).await
        }
        WorkflowCommand::Remove { name, workspace } => {
            commands::remove_workflow(home, &WorkflowParams { workspace, name }).await
        }
    }
}
