//! `integration.list`, `integration.add`, `integration.refresh` and `integration.remove`.
//!
//! Adding connects to the server and lists its tools before anything is kept, so every stored
//! integration worked at least once. Everything a server says, its tools' descriptions and
//! schemas included, has the integration's secrets blanked out before it's kept or shown.

mod refusal;
mod spec;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, AddIntegrationParams, IntegrationInfo, IntegrationKind, IntegrationParams,
    IntegrationProgressParams, IntegrationStage, IntegrationsResult, ToolInfo,
};
use synevyr_protocol::{ErrorCode, RpcError};

use self::refusal::{conflicting, exists, in_use, keychain_failed, not_found, removed_meanwhile};
use crate::context::{Call, Shared, cancelled, params, result, send_notification};
use crate::integration_secrets::{self, ServerSecrets};
use crate::integrations::{self, Limits, McpClient, McpError, McpServer, Scrubber};
use crate::names;
use crate::state::{IntegrationRow, Removal, ServerRow, ToolRow};
use crate::tools::{Conflict, Connection, Integrated, IntegratedTool, close_client, named};

/// Where the integration's name sits in every method's params.
const NAME: &str = "/name";
/// The HTTP statuses a server answers with when it refuses the key, or wants one.
const KEY_REFUSED: [u16; 2] = [401, 403];
/// Why `integration.add`'s params couldn't be read. Fixed, since the parser's own reason
/// repeats the value it couldn't read, and that value may be a key.
const ADD_SHAPE: &str = "integration.add takes a name and a server: kind \"stdio\" with a \
                         command, args and env, or kind \"http\" with a url and an optional key.";

/// Reads `integration.add`'s params.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` and a message that never repeats a value when `value` doesn't
/// match.
pub fn add_params(value: Value) -> Result<AddIntegrationParams, RpcError> {
    params(methods::INTEGRATION_ADD, value)
        .map_err(|_unread: RpcError| RpcError::new(ErrorCode::INVALID_PARAMS, ADD_SHAPE))
}

/// Every integration, with its tools at the grade each runs at. Secrets are never listed.
///
/// # Errors
///
/// Fails when the store can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let rows = shared.store.integrations().await?;
    let tools = shared.tools.infos(&shared.store).await?;
    let integrations = rows.iter().map(|row| info(row, &tools)).collect();
    result(methods::INTEGRATION_LIST, &IntegrationsResult { integrations })
}

/// Connects a server, lists its tools, and keeps the integration, its secrets in the
/// keychain, only when both work. The client stays open for the tools' first calls.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at the param that's wrong, `INTEGRATION_EXISTS` at `/name`,
/// `INTEGRATION_FAILED` when the server can't be started, reached or listed, at the param to
/// fix when there's one, `TOOL_NAME_CONFLICT` when its tools can't all be named, or
/// `CANCELLED`.
pub async fn add(call: &Call, request: AddIntegrationParams) -> Result<Value, RpcError> {
    let AddIntegrationParams { name, server } = request;
    if !names::is_valid(&name) {
        let why = "An integration's name is up to 32 lowercase letters, digits and dashes, \
                   starting with a letter.";
        return Err(RpcError::invalid_field(NAME, why));
    }
    let (server, secrets) = spec::split(server)?;
    let shared = &call.shared;
    if shared.store.integration(&name).await?.is_some() {
        return Err(exists(&name, "is already connected"));
    }
    let mcp = integration_secrets::server(&server, &secrets).map_err(|e| keychain_failed(&e))?;
    let scrubber = Scrubber::new(&mcp);
    let reached = reach(call, &name, &mcp, &scrubber).await.map_err(Failure::added)?;
    let row = IntegrationRow { name, server, tools: reached.rows, last_error: None };
    let connection = Connection::new(reached.client, scrubber);
    keep(shared, &row, &secrets, reached.tools, connection).await?;
    let infos = shared.tools.infos(&shared.store).await?;
    result(methods::INTEGRATION_ADD, &info(&row, &infos))
}

/// Connects to an integration's server afresh and takes the tools it offers now, closing the
/// client it had. A failure keeps the tools it had, and becomes its last error. An integration
/// removed meanwhile keeps nothing the refresh found, even when another was added under its
/// name since.
///
/// # Errors
///
/// Fails with `INTEGRATION_NOT_FOUND` at `/name`, also when the integration was removed during
/// the refresh, `INTEGRATION_FAILED` when the server can't be started, reached or listed,
/// `TOOL_NAME_CONFLICT`, or `CANCELLED`.
pub async fn refresh(call: &Call, request: IntegrationParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let integrated = shared.tools.integrated();
    // Read together, so no remove falls between the row and its count.
    let (row, removals) = {
        let _changing = integrated.changing().await;
        (stored(shared, &request.name).await?, integrated.removals(&request.name))
    };
    if let Err(error) = renew(call, &row, removals).await {
        let changing = integrated.changing().await;
        // A cancelled refresh says nothing about the server, and one removed meanwhile has no
        // integration left to note it on.
        if error.code != ErrorCode::CANCELLED && integrated.removals(&row.name) == removals {
            shared.store.set_integration_error(&row.name, Some(error.message.clone())).await?;
        }
        drop(changing);
        return Err(error);
    }
    let row = stored(shared, &row.name).await?;
    let infos = shared.tools.infos(&shared.store).await?;
    result(methods::INTEGRATION_REFRESH, &info(&row, &infos))
}

/// Disconnects an integration no saved playbook offers a tool of: closes its client, and
/// deletes its tools, their grades and its secrets.
///
/// # Errors
///
/// Fails with `INTEGRATION_NOT_FOUND` at `/name`, with `INTEGRATION_IN_USE` at `/name`, naming
/// the playbooks, when a saved playbook offers one of its tools, or when the store or keychain
/// refuses.
pub async fn remove(call: &Call, request: IntegrationParams) -> Result<Value, RpcError> {
    let shared = &call.shared;
    let integrated = shared.tools.integrated();
    let changing = integrated.changing().await;
    let row = stored(shared, &request.name).await?;
    match shared.store.remove_integration(&row.name).await? {
        Removal::Removed => {}
        Removal::NotFound => return Err(not_found(&row.name)),
        Removal::InUse(playbooks) => return Err(in_use(&row.name, &playbooks)),
    }
    let slot = integrated.uninstall(&row.name);
    let deleted = integration_secrets::delete(&shared.secrets, &row.name, &row.server).await;
    drop(changing);
    if let Some(slot) = slot {
        Integrated::close(slot).await;
    }
    deleted.map_err(|e| keychain_failed(&e))?;
    result(methods::INTEGRATION_REMOVE, &serde_json::json!({}))
}

/// A server connected, its tools listed and named.
struct Reached {
    client: McpClient,
    /// The tools as the store keeps them.
    rows: Vec<ToolRow>,
    /// The same tools as the registry offers them.
    tools: Vec<IntegratedTool>,
}

/// Why reaching a server and naming its tools failed.
enum Failure {
    /// The request was cancelled.
    Cancelled,
    /// The server's tools can't all be named.
    Conflict(Conflict),
    /// The server failed. `integration.add` answers with `code`, at `field` when one param is
    /// the one to fix, and `why` tells what happened with the integration's secrets blanked
    /// out.
    Server { code: ErrorCode, field: Option<&'static str>, why: String },
}

impl Failure {
    fn of(error: &McpError, scrubber: &Scrubber) -> Self {
        if matches!(error, McpError::Cancelled { .. }) {
            return Self::Cancelled;
        }
        let (code, field) = pointed(error);
        Self::Server { code, field, why: scrubber.scrub(&error.to_string()) }
    }

    /// The error `integration.add` answers with, pointing at the param to fix.
    fn added(self) -> RpcError {
        match self {
            Self::Cancelled => cancelled(),
            Self::Conflict(conflict) => conflicting(&conflict),
            Self::Server { code, field: Some(field), why } => {
                RpcError::with_field(code, field, why)
            }
            Self::Server { code, field: None, why } => RpcError::new(code, why),
        }
    }

    /// The error `integration.refresh` answers with. Its one param is the name of an
    /// integration that exists, so no failure points at it.
    fn refreshed(self) -> RpcError {
        match self {
            Self::Cancelled => cancelled(),
            Self::Conflict(conflict) => {
                RpcError::new(ErrorCode::TOOL_NAME_CONFLICT, conflict.to_string())
            }
            Self::Server { why, .. } => RpcError::new(ErrorCode::INTEGRATION_FAILED, why),
        }
    }
}

/// Connects to `server` for the integration `name`, telling the client each stage as it
/// starts, then lists and names its tools. The client closes when a later stage fails.
async fn reach(
    call: &Call,
    name: &str,
    server: &McpServer,
    scrubber: &Scrubber,
) -> Result<Reached, Failure> {
    progress(call, name, IntegrationStage::Connecting);
    let connecting = McpClient::connect(server, Limits::default());
    let client = tokio::select! {
        () = call.cancel.cancelled() => return Err(Failure::Cancelled),
        client = connecting => client.map_err(|e| Failure::of(&e, scrubber))?,
    };
    progress(call, name, IntegrationStage::Listing);
    let listed = client.list_tools(&call.cancel).await.map_err(|e| Failure::of(&e, scrubber));
    let rows = listed.map(|tools| tools.into_iter().map(|tool| row_of(tool, scrubber)).collect());
    let named = rows.and_then(|rows: Vec<ToolRow>| match named(name, &rows) {
        Ok(tools) => Ok((rows, tools)),
        Err(conflict) => Err(Failure::Conflict(conflict)),
    });
    match named {
        Ok((rows, tools)) => Ok(Reached { client, rows, tools }),
        Err(failure) => {
            close_client(client, scrubber).await;
            Err(failure)
        }
    }
}

/// Stores the integration `row` describes and its `secrets`, then puts `tools` in place with
/// `connection` as their client. Nothing is kept, and `connection` closes, when a step fails.
async fn keep(
    shared: &Shared,
    row: &IntegrationRow,
    secrets: &ServerSecrets,
    tools: Vec<IntegratedTool>,
    connection: Connection,
) -> Result<(), RpcError> {
    let integrated = shared.tools.integrated();
    let changing = integrated.changing().await;
    if let Err(error) = save(shared, row, secrets).await {
        drop(changing);
        connection.close().await;
        return Err(error);
    }
    let old = integrated.install(&row.name, tools, Some(connection));
    drop(changing);
    if let Some(old) = old {
        Integrated::close(old).await;
    }
    Ok(())
}

/// Stores `row`, then `secrets`, taking `row` back out when the keychain refuses.
async fn save(
    shared: &Shared,
    row: &IntegrationRow,
    secrets: &ServerSecrets,
) -> Result<(), RpcError> {
    if !shared.store.insert_integration(row.clone()).await? {
        return Err(exists(&row.name, "was just connected"));
    }
    // A secret left under this name by a wiped state file or a failed remove must never reach
    // the new integration, so the keychain ends up holding exactly what this request gave.
    if let Err(error) = integration_secrets::store(&shared.secrets, &row.name, secrets).await {
        shared.store.forget_integration(&row.name).await?;
        return Err(keychain_failed(&error));
    }
    Ok(())
}

/// Connects to the server `row` describes afresh and puts the tools it offers now in place,
/// with the new client. The client it had closes. When the integration has been removed since
/// it had `removals`, the new client closes and nothing changes.
async fn renew(call: &Call, row: &IntegrationRow, removals: u64) -> Result<(), RpcError> {
    let shared = &call.shared;
    let keychain = &shared.secrets;
    let secrets = integration_secrets::load(keychain, &row.name, &row.server).await;
    let secrets = secrets.map_err(|e| keychain_failed(&e))?;
    let server = integration_secrets::server(&row.server, &secrets);
    let server = server.map_err(|e| keychain_failed(&e))?;
    let scrubber = Scrubber::new(&server);
    let reached = reach(call, &row.name, &server, &scrubber).await.map_err(Failure::refreshed)?;
    let connection = Connection::new(reached.client, scrubber);
    let integrated = shared.tools.integrated();
    let changing = integrated.changing().await;
    let removed = integrated.removals(&row.name) != removals;
    if removed || !shared.store.replace_integration_tools(&row.name, reached.rows).await? {
        drop(changing);
        connection.close().await;
        return Err(removed_meanwhile(&row.name));
    }
    let old = integrated.install(&row.name, reached.tools, Some(connection));
    drop(changing);
    if let Some(old) = old {
        Integrated::close(old).await;
    }
    Ok(())
}

/// Tells the client that asked that the integration `name` has reached `stage`.
fn progress(call: &Call, name: &str, stage: IntegrationStage) {
    let params =
        IntegrationProgressParams { request: call.id.clone(), integration: name.to_owned(), stage };
    send_notification(&call.out, methods::INTEGRATION_PROGRESS, &params);
}

/// `tool` as the store keeps it, described by its description, or its title when it has
/// none, with the integration's secrets blanked out.
fn row_of(tool: integrations::Tool, scrubber: &Scrubber) -> ToolRow {
    let integrations::Tool { name, title, description, input_schema, .. } = tool;
    let description = description.or(title).unwrap_or_default();
    ToolRow {
        name,
        description: scrubber.scrub(&description),
        input_schema: scrubber.scrub_value(input_schema),
    }
}

/// The integration `row` describes as clients see it, with its tools among `tools`.
fn info(row: &IntegrationRow, tools: &[ToolInfo]) -> IntegrationInfo {
    let (kind, display) = match &row.server {
        ServerRow::Stdio { command, .. } => {
            (IntegrationKind::Stdio, integrations::file_name(Path::new(command)))
        }
        ServerRow::Http { host } => (IntegrationKind::Http, host.clone()),
    };
    let tools = tools
        .iter()
        .filter(|tool| tool.integration.as_deref() == Some(row.name.as_str()))
        .cloned()
        .collect();
    IntegrationInfo {
        name: row.name.clone(),
        kind,
        display,
        tools,
        last_error: row.last_error.clone(),
    }
}

/// The integration `name`, or `INTEGRATION_NOT_FOUND` at `/name`.
async fn stored(shared: &Shared, name: &str) -> Result<IntegrationRow, RpcError> {
    shared.store.integration(name).await?.ok_or_else(|| not_found(name))
}

/// The code `integration.add` gives `error`, and the param the person should fix, when it's
/// one param.
fn pointed(error: &McpError) -> (ErrorCode, Option<&'static str>) {
    let failed = ErrorCode::INTEGRATION_FAILED;
    match error {
        McpError::NotAbsolute { .. } => (ErrorCode::INVALID_PARAMS, Some(spec::COMMAND)),
        McpError::InvalidKey { .. } => (ErrorCode::INVALID_PARAMS, Some(spec::KEY)),
        McpError::InvalidUrl { .. } => (ErrorCode::INVALID_PARAMS, Some(spec::URL)),
        McpError::ProgramNotFound { .. } | McpError::Spawn { .. } => (failed, Some(spec::COMMAND)),
        McpError::Http { status, .. } if KEY_REFUSED.contains(status) => (failed, Some(spec::KEY)),
        McpError::Http { .. } | McpError::Unreachable { .. } => (failed, Some(spec::URL)),
        McpError::Exited { .. }
        | McpError::HandshakeTimedOut { .. }
        | McpError::TimedOut { .. }
        | McpError::UnsupportedVersion { .. }
        | McpError::Malformed { .. }
        | McpError::Rpc { .. }
        | McpError::InputRequired { .. }
        | McpError::TooManyTools { .. }
        | McpError::Cancelled { .. }
        | McpError::Closed { .. }
        | McpError::Lingering { .. } => (failed, None),
    }
}
