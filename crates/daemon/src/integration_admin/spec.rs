//! Checking the server `integration.add` names, and splitting it into what the store keeps
//! and what the OS keychain keeps.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use reqwest::Url;
use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{
    ServerSpec, VariableNames, given_twice, is_variable, not_a_variable, variable_field,
};

use crate::addresses::is_this_machine;
use crate::integration_secrets::ServerSecrets;
use crate::secrets::Secret;
use crate::state::ServerRow;

/// Where `integration.add`'s program param sits, for an error that points at it.
pub const COMMAND: &str = "/server/command";
/// Where its address param sits.
pub const URL: &str = "/server/url";
/// Where its key param sits.
pub const KEY: &str = "/server/key";

/// What to give when the address can't be used.
const URL_EXAMPLE: &str = "Give one such as https://mcp.example.com/mcp.";

/// The server `spec` names, as the store keeps it, and its secrets, as the keychain keeps
/// them. An empty key counts as none.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/server/command` for a program that isn't a full path, at
/// the variable's own pointer, such as `/server/env/FILES-TOKEN`, for a variable name a program
/// can't read, a name that is another's in a different case on Windows, or a value holding a
/// NUL, and at `/server/url` for an address that isn't an http or https URL, or that would
/// carry a key unencrypted to another machine.
pub fn split(spec: ServerSpec) -> Result<(ServerRow, ServerSecrets), RpcError> {
    match spec {
        ServerSpec::Stdio { command, args, env } => {
            local(command, args, env, VariableNames::OF_THIS_PLATFORM)
        }
        ServerSpec::Http { url, key } => remote(&url, key),
    }
}

/// [`split`] of a program, with variables' names told apart as `names` says.
fn local(
    command: String,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    names: VariableNames,
) -> Result<(ServerRow, ServerSecrets), RpcError> {
    if !Path::new(&command).is_absolute() {
        let why = format!(
            "The server's program has to be its full path, and \"{command}\" isn't one. Give \
             the full path to the program."
        );
        return Err(RpcError::invalid_field(COMMAND, why));
    }
    if let Some(name) = env.keys().find(|name| !is_variable(name)) {
        return Err(RpcError::invalid_field(&variable_field(name), not_a_variable(name)));
    }
    if let Some(name) = names.repeated(env.keys().map(String::as_str)) {
        return Err(RpcError::invalid_field(&variable_field(name), given_twice(name)));
    }
    if let Some(name) = env.iter().find_map(|(name, value)| value.contains('\0').then_some(name)) {
        let why = format!(
            "The value of {name} holds a NUL character, which no environment variable can hold. \
             Remove it from the value."
        );
        return Err(RpcError::invalid_field(&variable_field(name), why));
    }
    let variables = env.keys().cloned().collect();
    let env = env.into_iter().map(|(name, value)| (name, Secret::new(value))).collect();
    let secrets = ServerSecrets { url: None, key: None, env };
    Ok((ServerRow::Stdio { command, args, env: variables }, secrets))
}

fn remote(url: &str, key: Option<String>) -> Result<(ServerRow, ServerSecrets), RpcError> {
    let url = url.trim();
    // The parser's reasons name what's wrong without repeating the address, which may hold a
    // token.
    let parsed = Url::parse(url).map_err(|e| {
        RpcError::invalid_field(URL, format!("The address isn't a URL: {e}. {URL_EXAMPLE}"))
    })?;
    if !matches!(parsed.scheme(), "https" | "http") {
        let why = format!("The address has to start with https:// or http://. {URL_EXAMPLE}");
        return Err(RpcError::invalid_field(URL, why));
    }
    let host = parsed.host_str().unwrap_or_default().to_owned();
    if host.is_empty() {
        let why = format!("The address names no server. {URL_EXAMPLE}");
        return Err(RpcError::invalid_field(URL, why));
    }
    let key = key.filter(|key| !key.is_empty());
    if key.is_some() && parsed.scheme() == "http" && !is_this_machine(&parsed) {
        let why = format!(
            "http://{host} would carry your key unencrypted across the network. Use https://, \
             or leave the key out for a server that doesn't need one."
        );
        return Err(RpcError::invalid_field(URL, why));
    }
    let key = key.map(Secret::new);
    let secrets = ServerSecrets { url: Some(Secret::new(url.to_owned())), key, env: Vec::new() };
    Ok((ServerRow::Http { host }, secrets))
}
