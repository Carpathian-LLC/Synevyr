//! The seal on every relayed envelope: HPKE (RFC 9180) in base mode with DHKEM(X25519,
//! HKDF-SHA256), HKDF-SHA256 and AES-256-GCM, built from aws-lc-rs's X25519, HMAC, HKDF and
//! AES-GCM. Each envelope is a fresh single-shot context, so its sequence number is 0 and its
//! nonce is the base nonce.

use aws_lc_rs::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{self, PrivateKey, UnparsedPublicKey, X25519};
use aws_lc_rs::{hkdf, hmac};

use super::ConnectError;

/// The relay contract's version, which is the seal's info string.
pub const INFO: &[u8] = b"synevyr-relay-v1";

/// The KEM's id: DHKEM(X25519, HKDF-SHA256).
const KEM_ID: u16 = 0x0020;
/// The KDF's id: HKDF-SHA256.
const KDF_ID: u16 = 0x0001;
/// HPKE's mode for a seal with no pre-shared key and no sender key.
const MODE_BASE: u8 = 0x00;
/// The size of an X25519 shared secret and of the KEM's output.
const SECRET_LEN: usize = 32;

/// An AEAD, the id RFC 9180 gives it, and the info string the context binds.
pub(crate) struct Suite {
    pub(crate) id: u16,
    pub(crate) aead: &'static aead::Algorithm,
    pub(crate) info: &'static [u8],
}

/// The suite remote connect seals with: AES-256-GCM under [`INFO`].
pub(crate) const AES_256: Suite = Suite { id: 0x0002, aead: &aead::AES_256_GCM, info: INFO };

/// A sealed body and the encapsulated key the receiver opens it with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    /// The sender's ephemeral X25519 public key.
    pub enc: Vec<u8>,
    /// The ciphertext with its tag.
    pub ct: Vec<u8>,
}

/// Seals `plaintext` to the X25519 public key `receiver`, bound to `aad`.
///
/// # Errors
///
/// Fails with [`ConnectError::Crypto`] when `receiver` isn't an X25519 public key.
pub fn seal(receiver: &[u8], aad: &[u8], plaintext: &[u8]) -> Result<Sealed, ConnectError> {
    let ephemeral = PrivateKey::generate(&X25519).map_err(crypto)?;
    seal_from(&AES_256, &ephemeral, receiver, aad, plaintext)
}

/// Opens what [`seal`] sealed to `receiver`'s public half.
///
/// # Errors
///
/// Fails with [`ConnectError::Crypto`] when the body was sealed to another key, or it, `enc`
/// or `aad` changed on the way.
pub fn open(
    receiver: &PrivateKey,
    enc: &[u8],
    aad: &[u8],
    ct: &[u8],
) -> Result<Vec<u8>, ConnectError> {
    open_with(&AES_256, receiver, enc, aad, ct)
}

/// [`seal`] with a chosen suite and ephemeral key, which a known-answer test fixes.
pub(crate) fn seal_from(
    suite: &Suite,
    ephemeral: &PrivateKey,
    receiver: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Sealed, ConnectError> {
    let enc = ephemeral.compute_public_key().map_err(crypto)?.as_ref().to_vec();
    let dh = shared(ephemeral, receiver)?;
    let secret = kem_secret(&dh, &[enc.as_slice(), receiver].concat())?;
    let context = key_schedule(suite, &secret)?;
    let mut ct = plaintext.to_vec();
    let sealed = context.key.seal_in_place_append_tag(nonce(&context)?, Aad::from(aad), &mut ct);
    sealed.map_err(crypto)?;
    Ok(Sealed { enc, ct })
}

/// [`open`] with a chosen suite.
pub(crate) fn open_with(
    suite: &Suite,
    receiver: &PrivateKey,
    enc: &[u8],
    aad: &[u8],
    ct: &[u8],
) -> Result<Vec<u8>, ConnectError> {
    let public = receiver.compute_public_key().map_err(crypto)?;
    let dh = shared(receiver, enc)?;
    let secret = kem_secret(&dh, &[enc, public.as_ref()].concat())?;
    let context = key_schedule(suite, &secret)?;
    let mut body = ct.to_vec();
    let opened = context.key.open_in_place(nonce(&context)?, Aad::from(aad), &mut body);
    let opened = opened.map_err(crypto)?;
    Ok(opened.to_vec())
}

/// The key and base nonce of a single-shot context.
struct Context {
    key: LessSafeKey,
    base_nonce: [u8; aead::NONCE_LEN],
}

/// The nonce of the context's one message, whose sequence number is 0.
fn nonce(context: &Context) -> Result<Nonce, ConnectError> {
    Nonce::try_assume_unique_for_key(&context.base_nonce).map_err(crypto)
}

/// The X25519 shared secret of `private` and the public key `peer`.
fn shared(private: &PrivateKey, peer: &[u8]) -> Result<Vec<u8>, ConnectError> {
    let peer = UnparsedPublicKey::new(&X25519, peer);
    agreement::agree(private, peer, ConnectError::Crypto, |dh| Ok(dh.to_vec()))
}

/// DHKEM's `ExtractAndExpand`.
fn kem_secret(dh: &[u8], kem_context: &[u8]) -> Result<Vec<u8>, ConnectError> {
    let suite = [b"KEM".as_slice(), &KEM_ID.to_be_bytes()].concat();
    let prk = labeled_extract(&suite, &[], b"eae_prk", dh);
    labeled_expand(&suite, &prk, b"shared_secret", kem_context, SECRET_LEN)
}

/// HPKE's `KeySchedule` in base mode with an empty PSK.
fn key_schedule(suite: &Suite, shared_secret: &[u8]) -> Result<Context, ConnectError> {
    let id =
        [b"HPKE".as_slice(), &KEM_ID.to_be_bytes(), &KDF_ID.to_be_bytes(), &suite.id.to_be_bytes()]
            .concat();
    let psk_id_hash = labeled_extract(&id, &[], b"psk_id_hash", &[]);
    let info_hash = labeled_extract(&id, &[], b"info_hash", suite.info);
    let context = [[MODE_BASE].as_slice(), &psk_id_hash, &info_hash].concat();
    let secret = labeled_extract(&id, shared_secret, b"secret", &[]);
    let key_len = suite.aead.key_len();
    let key = labeled_expand(&id, &secret, b"key", &context, key_len)?;
    let nonce = labeled_expand(&id, &secret, b"base_nonce", &context, aead::NONCE_LEN)?;
    let key = UnboundKey::new(suite.aead, &key).map_err(crypto)?;
    let base_nonce = nonce.try_into().map_err(|_| ConnectError::Crypto)?;
    Ok(Context { key: LessSafeKey::new(key), base_nonce })
}

/// `LabeledExtract(salt, label, ikm)`: HKDF-Extract over the labeled input.
fn labeled_extract(suite: &[u8], salt: &[u8], label: &[u8], ikm: &[u8]) -> Vec<u8> {
    let input = [b"HPKE-v1".as_slice(), suite, label, ikm].concat();
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, salt), &input).as_ref().to_vec()
}

/// `LabeledExpand(prk, label, info, length)`: HKDF-Expand over the labeled info.
fn labeled_expand(
    suite: &[u8],
    prk: &[u8],
    label: &[u8],
    info: &[u8],
    length: usize,
) -> Result<Vec<u8>, ConnectError> {
    let prefix = u16::try_from(length).map_err(|_| ConnectError::Crypto)?.to_be_bytes();
    let labeled = [prefix.as_slice(), b"HPKE-v1", suite, label, info].concat();
    let prk = hkdf::Prk::new_less_safe(hkdf::HKDF_SHA256, prk);
    let mut out = vec![0; length];
    let parts = [labeled.as_slice()];
    prk.expand(&parts, Length(length)).and_then(|okm| okm.fill(&mut out)).map_err(crypto)?;
    Ok(out)
}

/// An output length for HKDF-Expand.
struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

/// aws-lc-rs refused, which it says no more about.
fn crypto(_: aws_lc_rs::error::Unspecified) -> ConnectError {
    ConnectError::Crypto
}
