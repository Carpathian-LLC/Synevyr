//! The commands the Integrations screen calls: list, add, refresh and remove the MCP servers a
//! person connects, and choose a server's program with the system's file picker.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::Deserialize;
use synevyr_client::ClientError;
use synevyr_client::local_server::{Relative, Variable, located, pathext, variables};
use synevyr_protocol::methods::{
    AddIntegrationParams, IntegrationInfo, IntegrationStage, ServerSpec,
};
use tauri::ipc::Channel;
use tauri::{Runtime, State, WebviewWindow};

use crate::backend::Backend;
use crate::error::CommandError;
use crate::picker;
use crate::shell::Shell;

/// The integration the add form sends.
#[derive(Debug, Deserialize)]
pub struct NewIntegration {
    /// Its name, such as `files`.
    name: String,
    /// The server it connects to.
    server: NewServer,
}

/// The server the add form sends. A local server is given as the user would give it in a
/// terminal, and the app prepares it in the user's shell.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum NewServer {
    /// A program on this machine.
    Stdio {
        /// The program: its full path, or a name the user's `PATH` finds, such as `npx`.
        command: String,
        /// What the program is started with, in order.
        args: Vec<String>,
        /// Its variables, each a name and a value, or no value for the one the user's shell
        /// has.
        env: Vec<Variable>,
    },
    /// A server elsewhere.
    Http {
        /// The server's MCP address.
        url: String,
        /// A key the server takes as a bearer token, if it needs one.
        key: Option<String>,
    },
}

/// Shown as the [`ServerSpec`] it becomes, whose own `Debug` redacts each argument, value,
/// address and key, so a log line never holds a secret the form carried. The stand-in holds no
/// copy of any of them.
impl fmt::Debug for NewServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = match self {
            Self::Stdio { command, args, env } => ServerSpec::Stdio {
                command: command.clone(),
                args: vec![String::new(); args.len()],
                env: env.iter().map(|variable| (variable.name.clone(), String::new())).collect(),
            },
            Self::Http { url: _, key } => {
                ServerSpec::Http { url: String::new(), key: key.as_ref().map(|_| String::new()) }
            }
        };
        shown.fmt(f)
    }
}

/// Every integration with its tools, for the Integrations screen.
#[tauri::command]
pub async fn integrations(
    backend: State<'_, Backend>,
) -> Result<Vec<IntegrationInfo>, CommandError> {
    backend.integrations().await
}

/// Connects the server `integration` names and keeps it once its tools are listed. Each stage
/// goes to `on_stage` as it starts, and [`super::cancel`] with the same `request` stops the
/// add, keeping nothing.
#[tauri::command]
pub async fn add_integration(
    backend: State<'_, Backend>,
    shell: State<'_, Shell>,
    request: String,
    integration: NewIntegration,
    on_stage: Channel<IntegrationStage>,
) -> Result<IntegrationInfo, CommandError> {
    // A window that closed mid-add can't receive the rest; the add still ends.
    let send_stage = |stage| drop(on_stage.send(stage));
    let params = prepared(integration, shell.inner());
    backend.add_integration(request, params, send_stage).await
}

/// Connects to the integration `name`'s server afresh and takes the tools it offers now, each
/// stage going to `on_stage`. [`super::cancel`] with the same `request` stops it, and the
/// integration keeps the tools it had.
#[tauri::command]
pub async fn refresh_integration(
    backend: State<'_, Backend>,
    request: String,
    name: String,
    on_stage: Channel<IntegrationStage>,
) -> Result<IntegrationInfo, CommandError> {
    let send_stage = |stage| drop(on_stage.send(stage));
    backend.refresh_integration(request, &name, send_stage).await
}

/// Disconnects an integration and deletes its tools. One whose tools a saved playbook offers
/// stays, and the error names the playbooks.
#[tauri::command]
pub async fn remove_integration(
    backend: State<'_, Backend>,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_integration(&name).await
}

/// Asks the system's file picker for a local server's program, over `window`, and gives its
/// full path, or `None` when the user closes the picker.
#[tauri::command]
pub async fn pick_program<R: Runtime>(
    window: WebviewWindow<R>,
) -> Result<Option<String>, CommandError> {
    picker::pick_program(window).await
}

/// The `integration.add` params for `integration`, with a local server's program found on the
/// `PATH` of the user's shell and each variable given by name alone taken from that shell, as
/// the user's terminal would. The daemon may run with other variables, so the app looks here.
/// A program path such as `bin/server` is refused, since the app's current folder is none the
/// user chose. A program the shell's `PATH` lacks, or a variable the shell lacks or holds as
/// invalid text, has the next add read the shell again, so the user can fix it there and try
/// again.
async fn prepared(
    integration: NewIntegration,
    shell: &Shell,
) -> Result<AddIntegrationParams, ClientError> {
    let NewIntegration { name, server } = integration;
    let server = match server {
        NewServer::Http { url, key } => ServerSpec::Http { url, key },
        NewServer::Stdio { command, args, env } => {
            let vars = shell.vars().await;
            let found = located(&command, vars.get("PATH"), &pathext(), Relative::Refused)
                .and_then(|command| {
                    variables(env, |variable| vars.get(variable)).map(|env| (command, env))
                });
            if matches!(
                found,
                Err(ClientError::ProgramNotFound { .. }
                    | ClientError::VariableNotSet { .. }
                    | ClientError::VariableNotText { .. })
            ) {
                shell.read_again().await;
            }
            let (command, env) = found?;
            ServerSpec::Stdio { command, args, env }
        }
    };
    Ok(AddIntegrationParams { name, server })
}
