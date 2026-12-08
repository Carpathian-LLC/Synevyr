//! Agreeing on a protocol version with a server.
//!
//! MCP has two eras. From 2026-07-28 there is no handshake: every request carries the version
//! and the client's details in `_meta`, and `server/discover` says what the server offers.
//! Before that, a client sends `initialize`, the server answers with a version, and the client
//! confirms with `notifications/initialized`. Synevyr asks `server/discover` first and falls
//! back to `initialize` when the server answers that it doesn't know it. Silence is not such
//! an answer: a server may still be starting, so only the handshake limit ends the wait. A
//! server that refuses the version `initialize` asked for, listing the ones it speaks, is
//! asked once more at the newest version both list.

#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};
use synevyr_protocol::message::Outcome;
use synevyr_protocol::{ErrorCode, RpcError};

use super::McpError;
use super::link::{Link, Outgoing};

/// The version Synevyr asks for first, from the era without a handshake.
pub(super) const LATEST: &str = "2026-07-28";

/// The versions from the era with an `initialize` handshake that Synevyr speaks, newest
/// first.
pub(super) const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// The name Synevyr gives servers for itself.
const CLIENT_NAME: &str = "Synevyr";

const DISCOVER: &str = "server/discover";
/// The request that starts a session with a server from before 2026-07-28.
pub(super) const INITIALIZE: &str = "initialize";
/// The notification that confirms the session `initialize` started.
pub(super) const INITIALIZED: &str = "notifications/initialized";

const META: &str = "_meta";
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

/// The headers and the `_meta` disagree.
pub(super) const HEADER_MISMATCH: i32 = -32_020;
/// The server needs a client capability Synevyr didn't declare.
const MISSING_CAPABILITY: i32 = -32_021;
/// The server doesn't speak the version asked for; `data.supported` lists what it does.
const UNSUPPORTED_VERSION: i32 = -32_022;

/// What the server says about itself, as it said it. Untrusted, for display only.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerInfo {
    /// The server's name, such as `github-mcp`.
    pub name: String,
    /// The server's own release.
    pub version: String,
    /// The MCP version the connection speaks.
    pub protocol_version: String,
    /// What the server says it can do, such as `{"tools": {}}`.
    pub capabilities: Value,
}

/// The era a connection speaks in, with its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Era {
    /// No handshake: every request carries the version in `_meta`.
    Modern(String),
    /// After an `initialize` handshake.
    Legacy(String),
}

impl Era {
    /// The agreed version.
    pub(super) fn version(&self) -> &str {
        match self {
            Self::Modern(version) | Self::Legacy(version) => version,
        }
    }

    /// Whether requests carry the version in `_meta` and headers name the method.
    pub(super) fn is_modern(&self) -> bool {
        matches!(self, Self::Modern(_))
    }

    /// `params` with what every request in this era must carry.
    pub(super) fn stamp(&self, params: Value) -> Value {
        match self {
            Self::Modern(version) => with_meta(params, version),
            Self::Legacy(_) => params,
        }
    }

    /// `result` when it's finished. In the modern era a result may instead stop to ask for
    /// input, such as a form for the user, which Synevyr can't give yet.
    pub(super) fn complete(
        &self,
        result: Value,
        label: &str,
        method: &str,
    ) -> Result<Value, McpError> {
        if !self.is_modern() {
            return Ok(result);
        }
        match result.get("resultType").and_then(Value::as_str) {
            None | Some("complete") => Ok(result),
            Some("input_required") => Err(McpError::InputRequired {
                server: label.to_owned(),
                method: method.to_owned(),
                asks: asks(&result),
            }),
            Some(other) => {
                Err(McpError::malformed(label, format!("an unknown resultType {other}")))
            }
        }
    }
}

/// Every version Synevyr speaks, newest first.
pub(super) fn supported() -> Vec<String> {
    [LATEST].iter().chain(LEGACY.iter()).map(|version| (*version).to_owned()).collect()
}

/// Agrees on a version with the server and returns it with what the server said about itself.
pub(super) async fn run(link: &Link, label: &str) -> Result<(Era, ServerInfo), McpError> {
    match discover(link, label).await? {
        Discovered::Server(info) => Ok((Era::Modern(LATEST.to_owned()), info)),
        Discovered::Unknown => initialize(link, label, LEGACY[0]).await,
        Discovered::Offers(offered) => match newest_shared(&offered) {
            Some(version) => initialize(link, label, version).await,
            None => Err(McpError::UnsupportedVersion { server: label.to_owned(), offered }),
        },
    }
}

/// The newest version from the era with a handshake that both Synevyr and `offered` list.
fn newest_shared(offered: &[String]) -> Option<&'static str> {
    LEGACY.iter().copied().find(|version| offered.iter().any(|o| o == version))
}

/// What `server/discover` turned up.
enum Discovered {
    /// A server in the modern era.
    Server(ServerInfo),
    /// A modern server that doesn't speak [`LATEST`], with the versions it does.
    Offers(Vec<String>),
    /// A server that doesn't know the method, so it's from the era with a handshake.
    Unknown,
}

async fn discover(link: &Link, label: &str) -> Result<Discovered, McpError> {
    let era = Era::Modern(LATEST.to_owned());
    let mut out = Outgoing::new(DISCOVER, era.stamp(json!({})), Some(LATEST));
    out.probe = true;
    let outcome = match link.request(out).await {
        Ok(outcome) => outcome,
        // A refusal other than a bad key is how an older HTTP server says it doesn't know the
        // method, since one that keeps sessions refuses any request outside a session.
        Err(McpError::Http { status, .. }) if !matches!(status, 401 | 403) => {
            return Ok(Discovered::Unknown);
        }
        Err(error) => return Err(error),
    };
    match outcome {
        Outcome::Result(result) => {
            let result = era.complete(result, label, DISCOVER)?;
            let info = result.get(META).and_then(|meta| meta.get(META_SERVER));
            server_info(label, info, &result, LATEST).map(Discovered::Server)
        }
        Outcome::Error(error) => match error.code.0 {
            UNSUPPORTED_VERSION => Ok(Discovered::Offers(offered(&error))),
            HEADER_MISMATCH | MISSING_CAPABILITY => {
                Err(McpError::Rpc { server: label.to_owned(), method: DISCOVER.to_owned(), error })
            }
            // Older servers say they don't know a method in more than one code: method not
            // found, or invalid params from those that check a request's shape first.
            _ => Ok(Discovered::Unknown),
        },
    }
}

/// How a server answered one `initialize`.
enum Answer {
    /// It started the session, with this result.
    Started(Value),
    /// It refused the version asked for, and speaks these.
    Offers(Vec<String>),
}

/// Starts a session at `version`. A server that refuses it and lists the versions it speaks,
/// as the MCP specification shows, is asked once more at the newest version both list.
async fn initialize(
    link: &Link,
    label: &str,
    version: &str,
) -> Result<(Era, ServerInfo), McpError> {
    let offered = match send_initialize(link, label, version).await? {
        Answer::Started(result) => return agree(link, label, &result).await,
        Answer::Offers(offered) => offered,
    };
    let Some(shared) = newest_shared(&offered) else {
        return Err(McpError::UnsupportedVersion { server: label.to_owned(), offered });
    };
    match send_initialize(link, label, shared).await? {
        Answer::Started(result) => agree(link, label, &result).await,
        Answer::Offers(offered) => {
            Err(McpError::UnsupportedVersion { server: label.to_owned(), offered })
        }
    }
}

/// Sends one `initialize` asking for `version`.
async fn send_initialize(link: &Link, label: &str, version: &str) -> Result<Answer, McpError> {
    let params = json!({
        "protocolVersion": version,
        "capabilities": {},
        "clientInfo": client_info(),
    });
    let mut out = Outgoing::new(INITIALIZE, params, None);
    // MCP forbids cancelling `initialize`, so stopping it sends nothing, as for a probe.
    out.probe = true;
    match link.request(out).await? {
        Outcome::Result(result) => Ok(Answer::Started(result)),
        Outcome::Error(error) if error.code == ErrorCode::INVALID_PARAMS && has_offer(&error) => {
            Ok(Answer::Offers(offered(&error)))
        }
        Outcome::Error(error) => {
            let method = INITIALIZE.to_owned();
            Err(McpError::Rpc { server: label.to_owned(), method, error })
        }
    }
}

/// Goes on at the version the server answered `initialize` with, which may differ from the
/// one asked for, and confirms with `notifications/initialized`. A version Synevyr doesn't
/// speak ends the handshake instead, as MCP asks of a client, and so does [`LATEST`], whose
/// era has no `initialize` to answer.
async fn agree(link: &Link, label: &str, result: &Value) -> Result<(Era, ServerInfo), McpError> {
    let agreed = result
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| McpError::malformed(label, "an initialize result without a version"))?;
    let Some(agreed) = LEGACY.iter().find(|known| **known == agreed) else {
        if agreed == LATEST {
            let reason = format!("an initialize answer at MCP {LATEST}, which has no initialize");
            return Err(McpError::malformed(label, reason));
        }
        let offered = vec![agreed.to_owned()];
        return Err(McpError::UnsupportedVersion { server: label.to_owned(), offered });
    };
    let info = server_info(label, result.get("serverInfo"), result, agreed)?;
    link.notify(INITIALIZED, json!({}), Some(agreed)).await?;
    Ok((Era::Legacy((*agreed).to_owned()), info))
}

fn server_info(
    label: &str,
    info: Option<&Value>,
    result: &Value,
    version: &str,
) -> Result<ServerInfo, McpError> {
    let field = |key: &str| info.and_then(|info| info.get(key)).and_then(Value::as_str);
    let name = field("name").ok_or_else(|| McpError::malformed(label, "no serverInfo name"))?;
    Ok(ServerInfo {
        name: name.to_owned(),
        version: field("version").unwrap_or_default().to_owned(),
        protocol_version: version.to_owned(),
        capabilities: result.get("capabilities").cloned().unwrap_or_else(|| json!({})),
    })
}

fn with_meta(params: Value, version: &str) -> Value {
    let mut params = if let Value::Object(params) = params { params } else { Map::new() };
    let meta = params.entry(META).or_insert_with(|| json!({}));
    if let Some(meta) = meta.as_object_mut() {
        meta.insert(META_VERSION.to_owned(), json!(version));
        meta.insert(META_CAPABILITIES.to_owned(), json!({}));
        meta.insert(META_CLIENT.to_owned(), client_info());
    }
    Value::Object(params)
}

fn client_info() -> Value {
    json!({ "name": CLIENT_NAME, "version": crate::VERSION })
}

fn has_offer(error: &RpcError) -> bool {
    error.data.as_ref().and_then(|data| data.get("supported")).is_some()
}

fn offered(error: &RpcError) -> Vec<String> {
    let supported = error.data.as_ref().and_then(|data| data.get("supported"));
    supported
        .and_then(Value::as_array)
        .map(|versions| versions.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn asks(result: &Value) -> Vec<String> {
    let requests = result.get("inputRequests").and_then(Value::as_object);
    requests
        .map(|requests| {
            let methods = requests.values().filter_map(|ask| ask.get("method"));
            methods.filter_map(Value::as_str).map(str::to_owned).collect()
        })
        .unwrap_or_default()
}
