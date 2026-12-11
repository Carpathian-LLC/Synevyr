//! A side's two key pairs: Ed25519 to sign what it sends, X25519 to open what's sealed to it.
//! A public key travels as its 32 raw bytes in base64url without padding. The daemon keeps its
//! private halves in the keychain only.

use aws_lc_rs::agreement::{PrivateKey, X25519};
use aws_lc_rs::encoding::{AsBigEndian, Curve25519SeedBin};
use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use super::ConnectError;
use crate::secrets::Secret;

/// The size of an Ed25519 or X25519 public key.
pub const KEY_LEN: usize = 32;

/// One side's signing and sealing keys.
pub struct Keys {
    sign: Ed25519KeyPair,
    sealing: PrivateKey,
}

/// The private halves as the keychain holds them.
#[derive(Serialize, Deserialize)]
struct Kept {
    sign: String,
    #[serde(rename = "box")]
    sealing: String,
}

impl Keys {
    /// New random keys.
    ///
    /// # Errors
    ///
    /// Fails with [`ConnectError::Crypto`] when the system's randomness fails.
    pub fn generate() -> Result<Self, ConnectError> {
        let sign = Ed25519KeyPair::generate().map_err(|_| ConnectError::Crypto)?;
        let sealing = PrivateKey::generate(&X25519).map_err(|_| ConnectError::Crypto)?;
        Ok(Self { sign, sealing })
    }

    /// The keys kept as `secret` by [`Keys::to_secret`].
    ///
    /// # Errors
    ///
    /// Fails with [`ConnectError::Malformed`] when `secret` isn't two keys.
    pub fn from_secret(secret: &Secret) -> Result<Self, ConnectError> {
        let kept: Kept = serde_json::from_str(secret.expose())
            .map_err(|_| ConnectError::Malformed("the kept keys can't be read".to_owned()))?;
        let sign = Ed25519KeyPair::from_seed_unchecked(&decode(&kept.sign)?)
            .map_err(|_| ConnectError::Crypto)?;
        let sealing = PrivateKey::from_private_key(&X25519, &decode(&kept.sealing)?)
            .map_err(|_| ConnectError::Crypto)?;
        Ok(Self { sign, sealing })
    }

    /// The private halves, for the keychain.
    ///
    /// # Errors
    ///
    /// Fails with [`ConnectError::Crypto`] when a key can't be written out.
    pub fn to_secret(&self) -> Result<Secret, ConnectError> {
        let seed: Result<Curve25519SeedBin<'_>, _> =
            self.sign.seed().and_then(|seed| seed.as_be_bytes());
        let seed = seed.map_err(|_| ConnectError::Crypto)?;
        let sealing: Curve25519SeedBin<'_> =
            self.sealing.as_be_bytes().map_err(|_| ConnectError::Crypto)?;
        let kept = Kept { sign: encode(seed.as_ref()), sealing: encode(sealing.as_ref()) };
        let text = serde_json::to_string(&kept).map_err(|_| ConnectError::Crypto)?;
        Ok(Secret::new(text))
    }

    /// The signing key's public half.
    #[must_use]
    pub fn sign_key(&self) -> String {
        encode(self.sign.public_key().as_ref())
    }

    /// The sealing key's public half.
    ///
    /// # Errors
    ///
    /// Fails with [`ConnectError::Crypto`] when it can't be computed.
    pub fn box_key(&self) -> Result<String, ConnectError> {
        let public = self.sealing.compute_public_key().map_err(|_| ConnectError::Crypto)?;
        Ok(encode(public.as_ref()))
    }

    /// The private sealing key, to open what's sealed to it.
    #[must_use]
    pub const fn sealing(&self) -> &PrivateKey {
        &self.sealing
    }

    /// The signature over `message`, base64url.
    #[must_use]
    pub fn sign(&self, message: &[u8]) -> String {
        encode(self.sign.sign(message).as_ref())
    }
}

/// Whether `signature` is `sign_key`'s over `message`, all base64url but the message.
#[must_use]
pub fn verify(sign_key: &str, message: &[u8], signature: &str) -> bool {
    let (Ok(key), Ok(signature)) = (decode(sign_key), decode(signature)) else {
        return false;
    };
    UnparsedPublicKey::new(&ED25519, key).verify(message, &signature).is_ok()
}

/// Whether `key` is a public key: 32 bytes in base64url.
#[must_use]
pub fn is_public_key(key: &str) -> bool {
    decode(key).is_ok_and(|bytes| bytes.len() == KEY_LEN)
}

/// `bytes` in base64url without padding.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The bytes `text` holds in base64url without padding.
///
/// # Errors
///
/// Fails with [`ConnectError::Malformed`] when `text` isn't base64url.
pub fn decode(text: &str) -> Result<Vec<u8>, ConnectError> {
    URL_SAFE_NO_PAD.decode(text).map_err(|_| ConnectError::Malformed("not base64url".to_owned()))
}

/// `count` random bytes in base64url.
///
/// # Errors
///
/// Fails with [`ConnectError::Crypto`] when the system's randomness fails.
pub fn random(count: usize) -> Result<String, ConnectError> {
    let mut bytes = vec![0; count];
    getrandom::fill(&mut bytes).map_err(|_| ConnectError::Crypto)?;
    Ok(encode(&bytes))
}
