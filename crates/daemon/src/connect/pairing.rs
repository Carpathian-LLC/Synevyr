//! The values pairing hashes and signs, which the browser computes the same way: the
//! commitment to the computer's nonce, the 6-digit code both screens show, and the signed
//! decision. Every key and nonce is base64url, and every hash is over canonical JSON.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::ConnectError;
use super::canonical::canonical;
use super::keys::encode;

/// How many codes there are: 6 digits.
const CODES: u64 = 1_000_000;

/// The pairing and the four public keys in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairKeys {
    /// The pairing's id, which the browser chose.
    pub pairing_id: String,
    /// The computer's signing key.
    pub app_sign_key: String,
    /// The computer's sealing key.
    pub app_box_key: String,
    /// The browser's signing key.
    pub peer_sign_key: String,
    /// The browser's sealing key.
    pub peer_box_key: String,
}

impl PairKeys {
    /// The pairing's fields with the `extra` ones added, as a JSON object.
    fn with(&self, extra: &[(&str, &str)]) -> Value {
        let mut value = json!({
            "pairing_id": self.pairing_id,
            "app_sign_key": self.app_sign_key,
            "app_box_key": self.app_box_key,
            "peer_sign_key": self.peer_sign_key,
            "peer_box_key": self.peer_box_key,
        });
        if let Some(members) = value.as_object_mut() {
            for (name, field) in extra {
                members.insert((*name).to_owned(), Value::String((*field).to_owned()));
            }
        }
        value
    }
}

/// The commitment to `app_nonce`: SHA-256 of the canonical JSON of the pairing, the four keys
/// and the nonce, base64url.
///
/// # Errors
///
/// Never in practice: the value holds only strings.
pub fn commit(keys: &PairKeys, app_nonce: &str) -> Result<String, ConnectError> {
    let value = keys.with(&[("purpose", "commit"), ("app_nonce", app_nonce)]);
    Ok(encode(&Sha256::digest(canonical(&value)?)))
}

/// The 6-digit code both screens show.
///
/// # Errors
///
/// Never in practice: the value holds only strings.
pub fn code(keys: &PairKeys, app_nonce: &str, peer_nonce: &str) -> Result<String, ConnectError> {
    let value =
        keys.with(&[("purpose", "code"), ("app_nonce", app_nonce), ("peer_nonce", peer_nonce)]);
    let digest = Sha256::digest(canonical(&value)?);
    let mut first = [0; 8];
    first.copy_from_slice(digest.get(..8).unwrap_or(&[0; 8]));
    Ok(format!("{:06}", u64::from_be_bytes(first) % CODES))
}

/// The bytes the computer signs for `decision`, `accept` or `decline`.
///
/// # Errors
///
/// Never in practice: the value holds only strings.
pub fn decision(keys: &PairKeys, decision: &str) -> Result<Vec<u8>, ConnectError> {
    canonical(&keys.with(&[("decision", decision)]))
}
