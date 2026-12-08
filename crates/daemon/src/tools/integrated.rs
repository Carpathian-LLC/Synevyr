//! Tools from integrations: the MCP servers a person connects. Each tool is named
//! `<integration>.<tool>` and starts at G3, since only the person knows what a server's tool
//! does. An integration's client connects on its first call and is kept; once its server stops
//! the client is dropped, and the next call connects again.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use synevyr_protocol::methods::Grade;
use tokio_util::sync::CancellationToken;

use super::builtin::{Builtin, MAX_OUTPUT_CHARS};
use crate::context::lock;
use crate::cut::cap_chars;
use crate::integration_secrets;
use crate::integrations::{self, Limits, McpClient, McpError, Scrubber, ToolResult};
use crate::secrets::SecretStore;
use crate::state::{StateError, Store, ToolRow};

/// The grade an integration's tool starts at, since only the person knows what it does.
pub const START: Grade = Grade::G3;

/// The lowest grade an integration's tool can be set to. G0 stays for the tools Synevyr itself
/// knows only read.
pub const FLOOR: Grade = Grade::G1;

/// The longest name OpenAI and Anthropic take for a tool.
const MAX_MODEL_NAME: usize = 64;

/// One tool an integration's server offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegratedTool {
    /// The integration whose server offers it.
    pub integration: String,
    /// The name its server knows it by.
    pub remote: String,
    /// `<integration>.<remote>`, the name clients use.
    pub name: String,
    /// The name a model calls it by.
    pub model_name: String,
    /// What the server says it does.
    pub description: String,
    /// The JSON Schema its arguments follow.
    pub input_schema: Value,
}

/// Why an integration's tools can't all be named.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Conflict {
    /// A tool would share its name with one built into Synevyr.
    #[error(
        "{tool} would share its name with a tool built into Synevyr. Add the integration under \
         another name."
    )]
    Builtin {
        /// The tool's name, `<integration>.<tool>`.
        tool: String,
    },
    /// Two of the server's tools share a name once it's made safe for models.
    #[error(
        "The server offers {first} and {second}, and models would call both {model_name}. \
         Rename one of them on the server."
    )]
    Twins {
        /// The first tool, as the server names it.
        first: String,
        /// The second tool, as the server names it.
        second: String,
        /// The name both would take.
        model_name: String,
    },
}

/// The tools of the integration `integration`, made from what its server listed.
///
/// # Errors
///
/// Fails with the first [`Conflict`]: a tool named like a built-in one, or two that share a
/// name.
pub fn named(integration: &str, rows: &[ToolRow]) -> Result<Vec<IntegratedTool>, Conflict> {
    let mut tools: Vec<IntegratedTool> = Vec::new();
    for row in rows {
        let tool = IntegratedTool::new(integration, row);
        if Builtin::called(&tool.name).or_else(|| Builtin::called(&tool.model_name)).is_some() {
            return Err(Conflict::Builtin { tool: tool.name });
        }
        let twin = |other: &&IntegratedTool| {
            other.model_name == tool.model_name || other.name == tool.name
        };
        if let Some(twin) = tools.iter().find(twin) {
            let (first, second) = (twin.remote.clone(), tool.remote);
            return Err(Conflict::Twins { first, second, model_name: tool.model_name });
        }
        tools.push(tool);
    }
    Ok(tools)
}

impl IntegratedTool {
    fn new(integration: &str, row: &ToolRow) -> Self {
        let safe = |c: char| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' };
        let model_name =
            format!("{integration}_{}", row.name).chars().map(safe).take(MAX_MODEL_NAME).collect();
        let description = if row.description.trim().is_empty() {
            format!("A tool from the {integration} integration.")
        } else {
            row.description.clone()
        };
        Self {
            integration: integration.to_owned(),
            remote: row.name.clone(),
            name: format!("{integration}.{}", row.name),
            model_name,
            description,
            input_schema: row.input_schema.clone(),
        }
    }
}

/// A client for one integration's server, with what blanks the integration's secrets out of
/// everything the server says.
pub struct Connection {
    client: McpClient,
    scrubber: Scrubber,
}

impl Connection {
    /// `client`, whose server's words go through `scrubber`.
    #[must_use]
    pub fn new(client: McpClient, scrubber: Scrubber) -> Self {
        Self { client, scrubber }
    }

    /// Ends the connection, logging why it couldn't end cleanly.
    pub async fn close(self) {
        close_client(self.client, &self.scrubber).await;
    }
}

/// Ends `client`'s connection, logging why it couldn't end cleanly with `scrubber`'s secrets
/// blanked out.
pub async fn close_client(client: McpClient, scrubber: &Scrubber) {
    if let Err(e) = client.close().await {
        tracing::warn!(
            "couldn't close an integration's server: {}",
            scrubber.scrub(&e.to_string())
        );
    }
}

/// Where an integration's client is kept: empty until its first call, and again once its
/// server stops.
pub type Slot = Arc<tokio::sync::Mutex<Option<Arc<Connection>>>>;

/// One integration's tools and client.
struct Linked {
    tools: Vec<Arc<IntegratedTool>>,
    slot: Slot,
}

/// Every integration's tools, and the client each one's calls go through.
pub struct Integrated {
    keychain: Arc<dyn SecretStore>,
    linked: Mutex<BTreeMap<String, Linked>>,
    /// How many times each integration has been removed since the daemon started, so a
    /// refresh can tell the integration it began on from one added again under its name.
    removals: Mutex<BTreeMap<String, u64>>,
    /// Held while an integration is added, refreshed or removed, so the store, the keychain
    /// and the tools in place change together.
    changes: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for Integrated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<String> = lock(&self.linked).keys().cloned().collect();
        f.debug_struct("Integrated").field("integrations", &names).finish_non_exhaustive()
    }
}

impl Integrated {
    /// No integrations yet; their secrets are read from `keychain`.
    #[must_use]
    pub fn new(keychain: Arc<dyn SecretStore>) -> Self {
        Self {
            keychain,
            linked: Mutex::default(),
            removals: Mutex::default(),
            changes: tokio::sync::Mutex::default(),
        }
    }

    /// Waits until no other integration is being added, refreshed or removed, and holds that
    /// until the guard drops. Hold it only to write, never while a server connects.
    pub async fn changing(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.changes.lock().await
    }

    /// Puts every stored integration's tools in place, without starting any server. A stored
    /// tool that fails [`integrations::check_tool`] is left out and logged, as a fresh tool list's
    /// is. An integration whose tools can't be named keeps none, and says why in its last error.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read or written.
    pub async fn load(&self, store: &Store) -> Result<(), StateError> {
        for mut row in store.integrations().await? {
            row.tools.retain(|tool| usable(&row.name, tool));
            match named(&row.name, &row.tools) {
                Ok(tools) => drop(self.install(&row.name, tools, None)),
                Err(conflict) => {
                    tracing::warn!(integration = %row.name, "{conflict}");
                    store.set_integration_error(&row.name, Some(conflict.to_string())).await?;
                }
            }
        }
        Ok(())
    }

    /// Puts `tools` in place as the integration `name`'s, with `connection` as its client when
    /// one is open. Returns the slot of the client it had, for [`Self::close`].
    pub fn install(
        &self,
        name: &str,
        tools: Vec<IntegratedTool>,
        connection: Option<Connection>,
    ) -> Option<Slot> {
        let slot = Arc::new(tokio::sync::Mutex::new(connection.map(Arc::new)));
        let linked = Linked { tools: tools.into_iter().map(Arc::new).collect(), slot };
        lock(&self.linked).insert(name.to_owned(), linked).map(|old| old.slot)
    }

    /// Takes the integration `name`'s tools away, as it's removed, and counts the removal in
    /// [`Self::removals`]. Returns the slot of its client, for [`Self::close`].
    pub fn uninstall(&self, name: &str) -> Option<Slot> {
        let mut removals = lock(&self.removals);
        let count = removals.entry(name.to_owned()).or_default();
        *count = count.saturating_add(1);
        drop(removals);
        lock(&self.linked).remove(name).map(|old| old.slot)
    }

    /// How many times the integration `name` has been removed since the daemon started. A
    /// refresh reads it as it begins, and keeps nothing it found once it has changed.
    #[must_use]
    pub fn removals(&self, name: &str) -> u64 {
        lock(&self.removals).get(name).copied().unwrap_or_default()
    }

    /// Closes the client `slot` holds. One a call still uses closes when that call ends, as
    /// dropping a client stops a local server.
    pub async fn close(slot: Slot) {
        let held = slot.lock().await.take();
        if let Some(connection) = held.and_then(Arc::into_inner) {
            connection.close().await;
        }
    }

    /// Takes every integration's tools away and closes every client, all at once.
    pub async fn close_all(&self) {
        let linked = std::mem::take(&mut *lock(&self.linked));
        futures_util::future::join_all(linked.into_values().map(|linked| Self::close(linked.slot)))
            .await;
    }

    /// The tool `name` names: the name a model calls it by, or the one clients use.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<Arc<IntegratedTool>> {
        let linked = lock(&self.linked);
        let mut tools = linked.values().flat_map(|linked| &linked.tools);
        tools.find(|tool| tool.name == name || tool.model_name == name).cloned()
    }

    /// Every integration's tools, by integration and then by tool.
    #[must_use]
    pub fn tools(&self) -> Vec<Arc<IntegratedTool>> {
        lock(&self.linked).values().flat_map(|linked| linked.tools.iter().cloned()).collect()
    }

    /// Runs a call of `tool` with `arguments` on its server, connecting first when no client
    /// is open, and returns what goes back to the model with the integration's secrets blanked
    /// out. Dropping the future stops the call.
    pub async fn run(
        &self,
        store: &Store,
        tool: &IntegratedTool,
        arguments: &Value,
    ) -> Result<String, String> {
        let name = &tool.integration;
        let slot = lock(&self.linked).get(name).map(|linked| Arc::clone(&linked.slot));
        let slot = slot.ok_or_else(|| format!("The {name} integration was removed."))?;
        let connection = self.connected(store, name, &slot).await?;
        let cancel = CancellationToken::new();
        let called = connection.client.call_tool(&tool.remote, arguments.clone(), &cancel).await;
        match called {
            Ok(result) => outcome(&connection.scrubber, result),
            Err(error) => {
                let why = connection.scrubber.scrub(&error.to_string());
                if stopped(&error) {
                    let mut held = slot.lock().await;
                    if held.as_ref().is_some_and(|held| Arc::ptr_eq(held, &connection)) {
                        *held = None;
                    }
                    record(store, name, Some(why.clone())).await;
                }
                Err(why)
            }
        }
    }

    /// The client `slot` holds for the integration `name`, connected now when it holds none.
    async fn connected(
        &self,
        store: &Store,
        name: &str,
        slot: &Slot,
    ) -> Result<Arc<Connection>, String> {
        let mut held = slot.lock().await;
        if let Some(connection) = held.as_ref() {
            return Ok(Arc::clone(connection));
        }
        let connection = match self.connect(store, name).await {
            Ok(connection) => Arc::new(connection),
            Err(why) => {
                record(store, name, Some(why.clone())).await;
                return Err(why);
            }
        };
        record(store, name, None).await;
        *held = Some(Arc::clone(&connection));
        Ok(connection)
    }

    /// A new client for the integration `name`, from its row in `store` and its secrets in the
    /// keychain.
    async fn connect(&self, store: &Store, name: &str) -> Result<Connection, String> {
        let row = store.integration(name).await.map_err(|e| e.to_string())?;
        let row = row.ok_or_else(|| format!("The {name} integration was removed."))?;
        let secrets = integration_secrets::load(&self.keychain, name, &row.server).await;
        let secrets = secrets.map_err(|e| e.to_string())?;
        let server =
            integration_secrets::server(&row.server, &secrets).map_err(|e| e.to_string())?;
        let scrubber = Scrubber::new(&server);
        match McpClient::connect(&server, Limits::default()).await {
            Ok(client) => Ok(Connection::new(client, scrubber)),
            Err(e) => Err(scrubber.scrub(&e.to_string())),
        }
    }
}

/// Whether the stored `tool` passes [`integrations::check_tool`], logging why when it doesn't.
fn usable(integration: &str, tool: &ToolRow) -> bool {
    integrations::check_tool(&tool.name, None, Some(&tool.description), &tool.input_schema)
        .inspect_err(|reason| integrations::log_left_out(integration, reason))
        .is_ok()
}

/// Whether `error` means the server stopped or can't be reached, so its client is no use.
fn stopped(error: &McpError) -> bool {
    matches!(
        error,
        McpError::Exited { .. }
            | McpError::Closed { .. }
            | McpError::Unreachable { .. }
            | McpError::Http { .. }
    )
}

/// Keeps `error` as the integration `name`'s last, or clears it with `None`. A store that
/// can't be written only costs the note, so the failure is logged rather than returned.
async fn record(store: &Store, name: &str, error: Option<String>) {
    if let Err(e) = store.set_integration_error(name, error).await {
        tracing::warn!(integration = %name, "couldn't keep the integration's last error: {e}");
    }
}

/// What goes back to the model for `result`: its content, one piece a line, or its
/// structured result when it has no content, cut to [`MAX_OUTPUT_CHARS`]. A tool that ran and
/// failed is an `Err`.
fn outcome(scrubber: &Scrubber, result: ToolResult) -> Result<String, String> {
    let ToolResult { content, is_error, structured } = result;
    let text = if content.is_empty() {
        structured.map(|value| scrubber.scrub_value(value).to_string()).unwrap_or_default()
    } else {
        let pieces: Vec<String> = content.iter().map(ToString::to_string).collect();
        scrubber.scrub(&pieces.join("\n"))
    };
    let text = match cap_chars(text, MAX_OUTPUT_CHARS) {
        (kept, true) => format!(
            "{kept}\n[The tool returned more than {MAX_OUTPUT_CHARS} characters; the rest was cut.]"
        ),
        (text, false) => text,
    };
    if is_error { Err(text) } else { Ok(text) }
}
