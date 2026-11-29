//! `synevyr`: runs the daemon, and talks to it from the terminal.
//!
//! Every command except `daemon` is a client of a running daemon, so anything the console can
//! do, a script can do too.

mod commands;
mod output;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use synevyr_protocol::Home;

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
    /// Ask a model something and stream its answer. Ctrl-C stops it.
    Ask {
        /// The model to ask, as its id or provider/id. Optional when only one is connected.
        #[arg(long, short)]
        model: Option<String>,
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
        Command::Provider(ProviderCommand::Catalog) => commands::catalog(&home).await,
        Command::Provider(ProviderCommand::Add { platform, name, url, key_stdin }) => {
            commands::add_provider(&home, platform, name, url, key_stdin).await
        }
        Command::Provider(ProviderCommand::List) => commands::providers(&home).await,
        Command::Provider(ProviderCommand::Remove { name }) => {
            commands::remove_provider(&home, &name).await
        }
        Command::Models => commands::models(&home).await,
        Command::Ask { model, prompt } => commands::ask(&home, model, &prompt.join(" ")).await,
    }
}
