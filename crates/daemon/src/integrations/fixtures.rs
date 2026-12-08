//! What the integrations tests share: a client over an in-memory pipe to a scripted server.

use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};
use synevyr_testkit::ScriptedPeer;
use tokio_util::sync::CancellationToken;

use super::link::Link;
use super::peer::{self, Ending};
use super::{Limits, MAX_MESSAGE, McpClient, McpError, McpServer, Naming, Tool, ToolResult, stdio};

/// The label a scripted server goes by.
pub(super) const LABEL: &str = "scripted";

/// How the engine speaks of a local server labeled [`LABEL`] that was given the variables
/// `env`, each a name and its value.
pub(super) fn naming(env: &[(&str, &str)]) -> Naming {
    let env = env.iter().map(|&(name, value)| (name.to_owned(), value.to_owned())).collect();
    let program = PathBuf::from("/bin").join(LABEL);
    Naming::of(&McpServer::Local { program, args: Vec::new(), env, working_dir: None })
}

/// A scripted server and a link to it. Closing the link ends the conversation at once, and a
/// server that closes its side ends it with [`McpError::Closed`].
pub(super) fn scripted_link() -> (ScriptedPeer, Link) {
    let (server, client) = ScriptedPeer::connect();
    let (read, write) = tokio::io::split(client);
    let stop = CancellationToken::new();
    let (peer, Ending { reader, ended }) =
        peer::start(read, write, naming(&[]), MAX_MESSAGE, stop.clone());
    let stopped = stop.clone();
    let done = tokio::spawn(async move {
        let broken = tokio::select! {
            broken = reader => broken.ok().flatten(),
            () = stopped.cancelled() => None,
        };
        ended.send_replace(Some(broken.unwrap_or(McpError::Closed { server: LABEL.to_owned() })));
        Ok(())
    });
    (server, Link::Stdio(stdio::Link { peer, stop: stop.drop_guard(), done }))
}

/// What a modern scripted server answers to `server/discover`.
pub(super) fn discovered() -> Value {
    json!({
        "resultType": "complete",
        "supportedVersions": ["2026-07-28"],
        "capabilities": { "tools": { "listChanged": true } },
        "_meta": {
            "io.modelcontextprotocol/serverInfo": { "name": "scripted-server", "version": "4.2.0" }
        },
    })
}

/// Lists the tools with a token nothing cancels.
pub(super) async fn uncancelled_list(client: &McpClient) -> Result<Vec<Tool>, McpError> {
    client.list_tools(&CancellationToken::new()).await
}

/// Calls `name` with a token nothing cancels.
pub(super) async fn uncancelled_call(
    client: &McpClient,
    name: &str,
    arguments: Value,
) -> Result<ToolResult, McpError> {
    client.call_tool(name, arguments, &CancellationToken::new()).await
}

/// A client connected to a scripted server in the modern era.
pub(super) async fn modern_client(limits: Limits) -> io::Result<(ScriptedPeer, McpClient)> {
    modern_client_named(naming(&[]), limits).await
}

/// [`modern_client`], speaking of the server as `naming` does, so a test can give it secrets.
pub(super) async fn modern_client_named(
    naming: Naming,
    limits: Limits,
) -> io::Result<(ScriptedPeer, McpClient)> {
    let (mut server, link) = scripted_link();
    let script = async {
        let discover = server.receive("server/discover").await?;
        server.reply(&discover, discovered()).await
    };
    let (client, scripted) = tokio::join!(McpClient::start(link, naming, limits), script);
    scripted?;
    Ok((server, client.map_err(io::Error::other)?))
}
