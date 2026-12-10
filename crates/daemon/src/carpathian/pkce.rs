//! PKCE (Proof Key for Code Exchange, RFC 7636): the secret that ties the code Carpathian
//! sends back to the sign-in that asked for it, and the random `state` that ties the redirect
//! to it.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use super::CarpathianError;

/// How many random bytes a verifier or a state holds: 43 characters once encoded, the
/// shortest verifier RFC 7636 allows.
const RANDOM_BYTES: usize = 32;

/// A fresh random value from the OS, base64url without padding.
///
/// # Errors
///
/// Fails when the OS can't supply random bytes.
pub fn random_token() -> Result<String, CarpathianError> {
    let mut bytes = [0_u8; RANDOM_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|e| CarpathianError::Local(format!("The OS couldn't supply random bytes: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// The S256 challenge for `verifier`: its SHA-256, base64url without padding.
#[must_use]
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
