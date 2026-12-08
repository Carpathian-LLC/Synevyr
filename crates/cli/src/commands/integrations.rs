//! `synevyr integration`: the MCP servers you connect so models can call their tools.

use anyhow::bail;
use synevyr_client::local_server::{Relative, Variable, located, pathext, variables};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    AddIntegrationParams, IntegrationInfo, IntegrationKind, IntegrationStage, ServerSpec,
};

use super::{connect, prompt_key, read_stdin_line, stop_signal};
use crate::output;

/// The server `synevyr integration add` connects, as given at the command line.
pub enum ServerArgs {
    /// A program on this machine.
    Local {
        /// The program, then its arguments.
        command: Vec<String>,
        /// Variables for it, each `NAME=VALUE`, or `NAME` for the value this shell has.
        env: Vec<String>,
    },
    /// A server reached over HTTP.
    Remote {
        /// Its address.
        url: String,
        /// Where its key comes from.
        key: KeyFrom,
    },
}

/// Where a remote server's key comes from. Never a flag's value, which `ps` and the shell's
/// history would show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFrom {
    /// The server takes no key.
    Nowhere,
    /// A hidden prompt.
    Prompt,
    /// One line of standard input.
    Stdin,
}

/// `synevyr integration list`.
pub async fn integrations(home: &Home) -> anyhow::Result<()> {
    let integrations = connect(home).await?.integrations().await?.integrations;
    if integrations.is_empty() {
        output::line("No integrations. Connect an MCP server with `synevyr integration add`.");
        return Ok(());
    }
    let mut rows = vec![vec!["NAME".into(), "KIND".into(), "SERVER".into(), "TOOLS".into()]];
    rows.extend(integrations.iter().map(|info| {
        let kind = match info.kind {
            IntegrationKind::Stdio => "local",
            IntegrationKind::Http => "remote",
        };
        vec![info.name.clone(), kind.to_owned(), info.display.clone(), info.tools.len().to_string()]
    }));
    output::columns(&rows);
    for info in &integrations {
        if let Some(why) = &info.last_error {
            output::line(&format!("{} failed last time: {why}", info.name));
        }
    }
    Ok(())
}

/// `synevyr integration add`: connects the server, then names each tool it added.
pub async fn add_integration(home: &Home, name: String, server: ServerArgs) -> anyhow::Result<()> {
    let server = spec(&name, server)?;
    let mut client = connect(home).await?;
    let params = AddIntegrationParams { name, server };
    let info = client.add_integration(&params, staged, stop_signal()).await?;
    output::line(&format!("Connected {} with {} tool(s):", info.name, info.tools.len()));
    graded(&info);
    Ok(())
}

/// `synevyr integration refresh`.
pub async fn refresh_integration(home: &Home, name: &str) -> anyhow::Result<()> {
    let mut client = connect(home).await?;
    let info = client.refresh_integration(name, staged, stop_signal()).await?;
    output::line(&format!("Refreshed {} with {} tool(s):", info.name, info.tools.len()));
    graded(&info);
    Ok(())
}

/// `synevyr integration remove`.
pub async fn remove_integration(home: &Home, name: &str) -> anyhow::Result<()> {
    connect(home).await?.remove_integration(name).await?;
    output::line(&format!("Disconnected {name} and deleted its tools and secrets."));
    Ok(())
}

/// Says which stage connecting has reached.
fn staged(stage: IntegrationStage) {
    output::line(match stage {
        IntegrationStage::Connecting => "Connecting to the server.",
        IntegrationStage::Listing => "Listing its tools.",
    });
}

/// Each of the integration's tools with the grade it runs at, then how to change one.
fn graded(info: &IntegrationInfo) {
    for tool in &info.tools {
        output::line(&format!("  {}  {}", tool.name, tool.grade));
    }
    if !info.tools.is_empty() {
        output::line("Calls at G3 wait for you. Change a tool's grade with `synevyr tool grade`.");
    }
}

/// The server `server` names, as `integration.add` takes it: a program by its full path, and
/// a key read from where `server` says, asked for as `name`'s.
fn spec(name: &str, server: ServerArgs) -> anyhow::Result<ServerSpec> {
    match server {
        ServerArgs::Local { command, env } => {
            let mut words = command.into_iter();
            let Some(program) = words.next() else {
                bail!("Give the server's program after --, such as -- npx -y files-server.");
            };
            let path = std::env::var_os("PATH");
            let command = located(&program, path, &pathext(), Relative::FromCurrentFolder)?;
            let env = env.into_iter().map(flag_variable).collect();
            let env = variables(env, |variable| std::env::var_os(variable))?;
            Ok(ServerSpec::Stdio { command, args: words.collect(), env })
        }
        ServerArgs::Remote { url, key } => {
            let key = match key {
                KeyFrom::Nowhere => None,
                KeyFrom::Prompt => Some(prompt_key(name)?),
                KeyFrom::Stdin => Some(read_stdin_line()?),
            };
            Ok(ServerSpec::Http { url, key })
        }
    }
}

/// The variable an `--env` gives: `NAME=VALUE`, split at the first `=`, or `NAME` alone for
/// the value this shell has.
fn flag_variable(item: String) -> Variable {
    match item.split_once('=') {
        Some((name, value)) => Variable { name: name.to_owned(), value: Some(value.to_owned()) },
        None => Variable { name: item, value: None },
    }
}
