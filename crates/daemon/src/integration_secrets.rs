//! An integration's secrets: a remote server's URL and key, and a local server's environment
//! values. The OS keychain holds them, never the state file, and a
//! [`crate::integrations::Scrubber`] blanks them out of everything a server says before a
//! person, a model or a log sees it.

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use crate::integrations::McpServer;
use crate::secrets::{Secret, SecretError, SecretStore};
use crate::state::ServerRow;

/// The OS keychain failed, or lacks a secret an integration needs.
#[derive(Debug, thiserror::Error)]
pub enum KeychainError {
    /// The keychain refused the request.
    #[error(transparent)]
    Refused(#[from] SecretError),
    /// The thread waiting on the keychain stopped.
    #[error("the OS keychain's worker stopped: {0}")]
    Worker(String),
    /// The keychain holds nothing for a secret the integration needs, named here.
    #[error("The OS keychain has no {0} for this integration. Remove it and add it again.")]
    Missing(String),
}

/// An integration's secrets.
#[derive(Default)]
pub struct ServerSecrets {
    /// A remote server's URL.
    pub url: Option<Secret>,
    /// A remote server's key, when it takes one.
    pub key: Option<Secret>,
    /// A local server's environment values, by variable.
    pub env: Vec<(String, Secret)>,
}

/// Stores `secrets` as the integration `name`'s. A URL or key `secrets` lacks is deleted, so
/// one an earlier integration of that name left never reaches this one.
///
/// # Errors
///
/// Fails when the keychain refuses a write.
pub async fn store(
    keychain: &Arc<dyn SecretStore>,
    name: &str,
    secrets: &ServerSecrets,
) -> Result<(), KeychainError> {
    let mut writes =
        vec![(url_account(name), secrets.url.clone()), (key_account(name), secrets.key.clone())];
    for (variable, value) in &secrets.env {
        writes.push((env_account(name, variable), Some(value.clone())));
    }
    blocking(keychain, move |keychain| {
        writes.iter().try_for_each(|(account, secret)| match secret {
            Some(secret) => keychain.set(account, secret),
            None => keychain.delete(account),
        })
    })
    .await
}

/// The secrets the keychain holds for the integration `name`, whose server `row` describes.
///
/// # Errors
///
/// Fails when the keychain can't be read.
pub async fn load(
    keychain: &Arc<dyn SecretStore>,
    name: &str,
    row: &ServerRow,
) -> Result<ServerSecrets, KeychainError> {
    let name = name.to_owned();
    let (remote, variables) = match row {
        ServerRow::Stdio { env, .. } => (false, env.clone()),
        ServerRow::Http { .. } => (true, Vec::new()),
    };
    blocking(keychain, move |keychain| {
        let mut secrets = ServerSecrets::default();
        if remote {
            secrets.url = keychain.get(&url_account(&name))?;
            secrets.key = keychain.get(&key_account(&name))?;
        }
        for variable in variables {
            if let Some(value) = keychain.get(&env_account(&name, &variable))? {
                secrets.env.push((variable, value));
            }
        }
        Ok(secrets)
    })
    .await
}

/// Deletes every secret the integration `name`, whose server `row` describes, holds.
///
/// # Errors
///
/// Fails when the keychain refuses a delete.
pub async fn delete(
    keychain: &Arc<dyn SecretStore>,
    name: &str,
    row: &ServerRow,
) -> Result<(), KeychainError> {
    let mut accounts = vec![url_account(name), key_account(name)];
    if let ServerRow::Stdio { env, .. } = row {
        accounts.extend(env.iter().map(|variable| env_account(name, variable)));
    }
    blocking(keychain, move |keychain| {
        accounts.iter().try_for_each(|account| keychain.delete(account))
    })
    .await
}

/// The server `row` describes, with its `secrets` filled in.
///
/// # Errors
///
/// Fails with [`KeychainError::Missing`] when `secrets` lacks the URL or an environment value
/// the server needs.
pub fn server(row: &ServerRow, secrets: &ServerSecrets) -> Result<McpServer, KeychainError> {
    match row {
        ServerRow::Stdio { command, args, env } => {
            let mut values = Vec::new();
            for variable in env {
                let value = secrets.env.iter().find(|(name, _)| name == variable);
                let (_, value) =
                    value.ok_or_else(|| KeychainError::Missing(format!("value for {variable}")))?;
                values.push((variable.clone(), value.expose().to_owned()));
            }
            let program = PathBuf::from(command);
            Ok(McpServer::Local { program, args: args.clone(), env: values, working_dir: None })
        }
        ServerRow::Http { .. } => {
            let url = secrets.url.as_ref().ok_or_else(|| KeychainError::Missing("URL".into()))?;
            Ok(McpServer::Remote { url: url.expose().to_owned(), bearer: secrets.key.clone() })
        }
    }
}

/// Runs `work` against the keychain on a blocking thread, since every keychain call blocks.
/// The Carpathian account keeps its refresh token through it too.
///
/// # Errors
///
/// Fails with what `work` failed with, or when its thread stopped.
pub async fn blocking<T, F>(keychain: &Arc<dyn SecretStore>, work: F) -> Result<T, KeychainError>
where
    T: Send + 'static,
    F: FnOnce(&dyn SecretStore) -> Result<T, SecretError> + Send + 'static,
{
    let keychain = Arc::clone(keychain);
    tokio::task::spawn_blocking(move || work(keychain.as_ref()))
        .await
        .map_err(|e| KeychainError::Worker(e.to_string()))?
        .map_err(KeychainError::from)
}

/// The account an integration's URL is stored under.
fn url_account(name: &str) -> String {
    format!("integration/{name}/url")
}

/// The account an integration's key is stored under.
fn key_account(name: &str) -> String {
    format!("integration/{name}/key")
}

/// The account the value of an integration's environment variable `variable` is stored under.
fn env_account(name: &str, variable: &str) -> String {
    format!("integration/{name}/env/{variable}")
}
