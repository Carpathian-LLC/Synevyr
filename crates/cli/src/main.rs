//! `synevyr`: runs the daemon, and talks to it from the terminal.
//!
//! Every command except `daemon` is a client of a running daemon. Runs have only
//! `playbook run`, which starts one; the console and other clients follow runs over the same
//! socket.

mod commands;
mod know_how;
mod output;
mod playbook;
mod workflow;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{ArgAction, ArgGroup, Args, Parser, Subcommand};
use synevyr_protocol::Home;
use synevyr_protocol::methods::Grade;

/// Route AI work across every provider, from one daemon on your machine.
#[derive(Parser)]
#[command(name = "synevyr", version)]
struct Cli {
    /// The Synevyr home folder. Defaults to your user's data folder.
    #[arg(long, global = true, value_name = "DIR")]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the daemon in this terminal until Ctrl-C.
    Daemon,
    /// Show the daemon's version, uptime and connected providers.
    Status,
    /// Connect, list and remove AI providers.
    #[command(subcommand)]
    Provider(ProviderCommand),
    /// List every model the connected providers offer, asking each afresh.
    Models,
    /// List the tools models can call, set the grade each runs at, and decide waiting calls.
    #[command(subcommand)]
    Tool(ToolCommand),
    /// List, show, save, run and remove playbooks: books on one topic, each with its Plays in
    /// order and the tools its model may call.
    #[command(subcommand)]
    Playbook(playbook::PlaybookCommand),
    /// List, show, save and remove skills: know-how a playbook includes, such as how to
    /// triage a phishing report.
    #[command(subcommand)]
    Skill(know_how::SkillCommand),
    /// List, keep, write, promote and remove memories: facts later answers read, in one
    /// workspace or in all. A model can only suggest one, and it reaches no model until you
    /// keep it.
    #[command(subcommand)]
    Memory(know_how::MemoryCommand),
    /// Make, list, rename and remove workspaces, one for each project, and see and tidy the
    /// files chats keep in each.
    #[command(subcommand)]
    Workspace(workspace::WorkspaceCommand),
    /// List, show, save, run and remove a workspace's workflows: playbooks on a canvas,
    /// joined by arrows whose rules choose the path a run takes.
    #[command(subcommand)]
    Workflow(workflow::WorkflowCommand),
    /// Connect your own MCP servers, on this machine or remote, so models can call their
    /// tools. List, refresh and remove them.
    #[command(subcommand)]
    Integration(IntegrationCommand),
    /// Ask a model something and stream its answer. A tool call that waits for you is asked
    /// about here. Ctrl-C stops it.
    Ask {
        /// The model to ask, as its id or provider/id. Optional when only one is connected, or
        /// when the playbook sets one.
        #[arg(long, short)]
        model: Option<String>,
        /// The playbook to take on, from `synevyr playbook list`. Its instructions go first,
        /// and the model is offered only its tools.
        #[arg(long)]
        playbook: Option<String>,
        /// The workspace to work in, by its id from `synevyr workspace list`. Files the model
        /// writes and code it runs stay in that workspace's folder.
        #[arg(long, short)]
        workspace: u64,
        /// What to ask.
        #[arg(required = true)]
        prompt: Vec<String>,
    },
}

#[derive(Subcommand)]
enum ProviderCommand {
    /// List every AI platform Synevyr can connect to.
    Catalog,
    /// Connect a platform from the catalog. Hosted platforms prompt for their API key.
    Add {
        /// The platform's id, from `synevyr provider catalog`.
        platform: String,
        /// The name to know this provider by. Defaults to the platform's id.
        #[arg(long)]
        name: Option<String>,
        /// The platform's address, for self-hosted servers and Azure.
        #[arg(long, value_name = "URL")]
        url: Option<String>,
        /// Read the API key from standard input instead of prompting.
        #[arg(long)]
        key_stdin: bool,
    },
    /// List the connected providers.
    List,
    /// Disconnect a provider and delete its key.
    Remove {
        /// The provider's name.
        name: String,
    },
}

#[derive(Subcommand)]
enum ToolCommand {
    /// List every tool models can call, with the grade it runs at, its floor and whether it's
    /// on Auto.
    List,
    /// Set the grade a tool runs at. Calls at G2 and G3 wait for you to approve them, unless
    /// the tool is on Auto.
    Grade {
        /// The tool's name, from `synevyr tool list`.
        tool: String,
        /// G0, G1, G2 or G3, no lower than the tool's floor.
        #[arg(value_parser = commands::parse_grade)]
        grade: Grade,
    },
    /// Put a tool on Auto, so its calls run without asking at any grade, or take it off.
    Auto {
        /// The tool's name, from `synevyr tool list`.
        tool: String,
        /// `on` or `off`.
        #[arg(value_parser = commands::parse_auto, action = ArgAction::Set)]
        auto: bool,
    },
    /// Approve or decline a tool call that waits for you, by its id.
    #[command(group(ArgGroup::new("decision").required(true).args(["approve", "decline"])))]
    Decide {
        /// The call's id, from the chat's `session.tool` notification or the run's step.
        call: String,
        /// Run the call.
        #[arg(long)]
        approve: bool,
        /// Don't run the call. The model hears it was declined and goes on without it.
        #[arg(long)]
        decline: bool,
    },
}

#[derive(Subcommand)]
enum IntegrationCommand {
    /// Connect an MCP server and add its tools. Each starts at G3, so its calls wait for you.
    /// Nothing is kept unless the server answers and lists its tools.
    Add(AddIntegration),
    /// List every integration, its server and how many tools it adds.
    List,
    /// Connect to an integration's server afresh and take the tools it offers now.
    Refresh {
        /// The integration's name, from `synevyr integration list`.
        name: String,
    },
    /// Disconnect an integration and delete its tools and secrets.
    Remove {
        /// The integration's name, from `synevyr integration list`.
        name: String,
    },
}

/// An MCP server, as `synevyr integration add` takes it: a program on this machine after --,
/// or a remote server's --url.
#[derive(Args)]
#[command(group(ArgGroup::new("server").required(true).args(["url", "command"])))]
struct AddIntegration {
    /// The name to know it by: lowercase letters, digits and dashes, such as files. Its tools
    /// are named after it, such as files.search.
    #[arg(long)]
    name: String,
    /// A remote server's address: the URL its documentation gives.
    #[arg(long, value_name = "URL", conflicts_with = "env")]
    url: Option<String>,
    /// Type the remote server's key at a hidden prompt.
    #[arg(long, requires = "url", conflicts_with = "key_stdin")]
    ask_key: bool,
    /// Read the remote server's key from standard input.
    #[arg(long, requires = "url")]
    key_stdin: bool,
    /// A variable for the program, as NAME=VALUE, or NAME alone to pass the value this shell
    /// has. Repeat it once for each variable. Values are kept in your OS keychain.
    #[arg(long = "env", value_name = "NAME[=VALUE]")]
    env: Vec<String>,
    /// The program to start and its arguments, after --, such as -- npx -y files-server.
    #[arg(last = true, value_name = "COMMAND")]
    command: Vec<String>,
}

impl AddIntegration {
    fn into_server(self) -> commands::ServerArgs {
        match self.url {
            Some(url) => {
                let key = match (self.ask_key, self.key_stdin) {
                    (true, _) => commands::KeyFrom::Prompt,
                    (false, true) => commands::KeyFrom::Stdin,
                    (false, false) => commands::KeyFrom::Nowhere,
                };
                commands::ServerArgs::Remote { url, key }
            }
            None => commands::ServerArgs::Local { command: self.command, env: self.env },
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            output::failure(&error);
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    // The keychain service and the Windows pipe hash the home's path, so a relative path would
    // let two homes in different folders share keys.
    let home = match cli.home {
        Some(root) => Home::at(std::path::absolute(&root)?),
        None => Home::discover()?,
    };
    match cli.command {
        Command::Daemon => commands::daemon(&home).await,
        Command::Status => commands::status(&home).await,
        Command::Provider(command) => provider_command(&home, command).await,
        Command::Tool(command) => tool_command(&home, command).await,
        Command::Playbook(command) => playbook::playbook_command(&home, command).await,
        Command::Skill(command) => know_how::skill_command(&home, command).await,
        Command::Memory(command) => know_how::memory_command(&home, command).await,
        Command::Workspace(command) => workspace::workspace_command(&home, command).await,
        Command::Workflow(command) => workflow::workflow_command(&home, command).await,
        Command::Integration(command) => integration_command(&home, command).await,
        Command::Models => commands::models(&home).await,
        Command::Ask { model, playbook, workspace, prompt } => {
            commands::ask(&home, model, playbook, workspace, &prompt.join(" ")).await
        }
    }
}

async fn provider_command(home: &Home, command: ProviderCommand) -> anyhow::Result<()> {
    match command {
        ProviderCommand::Catalog => commands::catalog(home).await,
        ProviderCommand::Add { platform, name, url, key_stdin } => {
            commands::add_provider(home, platform, name, url, key_stdin).await
        }
        ProviderCommand::List => commands::providers(home).await,
        ProviderCommand::Remove { name } => commands::remove_provider(home, &name).await,
    }
}

async fn tool_command(home: &Home, command: ToolCommand) -> anyhow::Result<()> {
    match command {
        ToolCommand::List => commands::tools(home).await,
        ToolCommand::Grade { tool, grade } => commands::grade_tool(home, &tool, grade).await,
        ToolCommand::Auto { tool, auto } => commands::auto_tool(home, &tool, auto).await,
        ToolCommand::Decide { call, approve, .. } => {
            commands::decide_call(home, &call, approve).await
        }
    }
}

async fn integration_command(home: &Home, command: IntegrationCommand) -> anyhow::Result<()> {
    match command {
        IntegrationCommand::Add(added) => {
            let name = added.name.clone();
            commands::add_integration(home, name, added.into_server()).await
        }
        IntegrationCommand::List => commands::integrations(home).await,
        IntegrationCommand::Refresh { name } => commands::refresh_integration(home, &name).await,
        IntegrationCommand::Remove { name } => commands::remove_integration(home, &name).await,
    }
}
