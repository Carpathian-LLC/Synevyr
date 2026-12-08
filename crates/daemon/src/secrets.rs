//! Provider keys: held only in the OS keychain, and in memory only inside a [`Secret`]. A
//! server's own words pass through [`Secret::excerpt`] before an error shows them.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use synevyr_protocol::Home;

use crate::cut::cap_chars;

/// How much of a server's text an error keeps, so a huge HTML error page stays readable.
const EXCERPT_LIMIT: usize = 300;
/// What a key a server echoes back reads as wherever text would show it.
pub const KEY_BLANKED: &str = "[API key]";
/// The fewest characters a key needs to be blanked out of errors. A shorter one is a
/// placeholder for a server that checks no key, such as the `ollama` Ollama's documentation
/// passes, and blanking it would blank those letters wherever the error has them, as in
/// Ollama's own `registry.ollama.ai`.
const SHORTEST_BLANKED_KEY: usize = 8;

/// A key or token. It never prints, logs or serializes what it holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Wraps `value`.
    #[must_use]
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value, for the one place that sends it to its provider.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The start of `text`, words a server sent, safe to show: every copy of `key` blanked
    /// out, then cut to a readable length. Blanking comes first, since a cut through the key
    /// would leave its start where no blanking finds it. A key too short to be a secret is a
    /// placeholder, and stays.
    #[must_use]
    pub fn excerpt(text: &str, key: Option<&Self>) -> String {
        let blanked = match key {
            Some(key) => key.blank(text, KEY_BLANKED),
            None => text.to_owned(),
        };
        cap_chars(blanked, EXCERPT_LIMIT).0
    }

    /// `text` with every copy of this secret replaced by `label`. A secret too short to be
    /// one is a placeholder, and stays.
    #[must_use]
    pub fn blank(&self, text: &str, label: &str) -> String {
        if self.0.chars().count() >= SHORTEST_BLANKED_KEY {
            text.replace(&self.0, label)
        } else {
            text.to_owned()
        }
    }
}

/// `value` with each string and field name in it passed through `blank`. The parser stops
/// nesting at 128 levels, which bounds the depth this walks.
pub fn blank_value(value: Value, blank: &impl Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(blank(&text)),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|item| blank_value(item, blank)).collect())
        }
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(name, item)| (blank(&name), blank_value(item, blank)))
                .collect(),
        ),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_)) => other,
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

/// The OS credential store failed.
#[derive(Debug, thiserror::Error)]
#[error("the OS keychain refused the request: {0}")]
pub struct SecretError(String);

/// Where provider keys are kept. The daemon calls it off the async runtime, since every OS
/// keychain call blocks.
pub trait SecretStore: Send + Sync + 'static {
    /// The secret stored under `account`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// Fails when the credential store can't be read.
    fn get(&self, account: &str) -> Result<Option<Secret>, SecretError>;

    /// Stores `secret` under `account`, replacing what was there.
    ///
    /// # Errors
    ///
    /// Fails when the credential store refuses the write.
    fn set(&self, account: &str, secret: &Secret) -> Result<(), SecretError>;

    /// Deletes what `account` holds. Deleting nothing is not an error.
    ///
    /// # Errors
    ///
    /// Fails when the credential store refuses the delete.
    fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// The OS keychain: Keychain Services on macOS, Credential Manager on Windows, the Secret
/// Service on Linux. Each home gets its own service name, so installs never share keys.
pub struct KeychainStore {
    service: String,
}

impl KeychainStore {
    /// The keychain entries belonging to `home`.
    #[must_use]
    pub fn for_home(home: &Home) -> Self {
        Self { service: format!("synevyr-{:016x}", home.fingerprint()) }
    }

    fn entry(&self, account: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(&self.service, account).map_err(|e| SecretError(e.to_string()))
    }
}

impl SecretStore for KeychainStore {
    fn get(&self, account: &str) -> Result<Option<Secret>, SecretError> {
        match self.entry(account)?.get_password() {
            Ok(value) => Ok(Some(Secret(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(SecretError(error.to_string())),
        }
    }

    fn set(&self, account: &str, secret: &Secret) -> Result<(), SecretError> {
        self.entry(account)?.set_password(secret.expose()).map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(SecretError(error.to_string())),
        }
    }
}

/// A store that lives only as long as the process, for tests. Nothing reaches the keychain.
#[derive(Default)]
pub struct MemoryStore {
    entries: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        // A panic while holding the lock can't leave a map half-written, so the data is sound.
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<Secret>, SecretError> {
        Ok(self.entries().get(account).cloned().map(Secret))
    }

    fn set(&self, account: &str, secret: &Secret) -> Result<(), SecretError> {
        self.entries().insert(account.to_owned(), secret.expose().to_owned());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.entries().remove(account);
        Ok(())
    }
}

/// The account a provider's key is stored under.
#[must_use]
pub fn provider_account(provider: &str) -> String {
    format!("provider/{provider}")
}
