//! Encoding text as base64, base64url, percent-encoding or hex, decoding it back, and hashing
//! it. Decoding takes base64 with or without its padding and ignores spaces and line breaks,
//! as pasted text often holds them.

use std::fmt::Write as _;

use base64::Engine;
use base64::engine::general_purpose::{
    STANDARD, STANDARD_PAD_INDIFFERENT, URL_SAFE_NO_PAD, URL_SAFE_NO_PAD_INDIFFERENT,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha384, Sha512};

/// The formats `text.encode` and `text.decode` take.
pub(super) const FORMATS: [&str; 4] = ["base64", "base64url", "url", "hex"];

/// The hashes `text.hash` works out, SHA-256 first since a call that names none gets it.
pub(super) const ALGORITHMS: [&str; 3] = ["sha256", "sha384", "sha512"];

/// A format text is encoded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Base64,
    Base64Url,
    Url,
    Hex,
}

/// The format `name` names, without regard to case.
fn format_of(name: &str) -> Result<Format, String> {
    let name = name.trim();
    match name.to_ascii_lowercase().as_str() {
        "base64" => Ok(Format::Base64),
        "base64url" => Ok(Format::Base64Url),
        "url" => Ok(Format::Url),
        "hex" => Ok(Format::Hex),
        _ => Err(format!("No format is called {name}. Use one of {}.", FORMATS.join(", "))),
    }
}

/// `text` encoded in `format`.
pub(super) fn encode(text: &str, format: &str) -> Result<Value, String> {
    let bytes = text.as_bytes();
    let encoded = match format_of(format)? {
        Format::Base64 => STANDARD.encode(bytes),
        Format::Base64Url => URL_SAFE_NO_PAD.encode(bytes),
        Format::Url => percent_encode(bytes),
        Format::Hex => hex(bytes),
    };
    Ok(json!({ "text": encoded }))
}

/// The text `encoded` holds in `format`.
pub(super) fn decode(encoded: &str, format: &str) -> Result<Value, String> {
    let format = format_of(format)?;
    let packed: String = encoded.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let bytes = match format {
        Format::Base64 => STANDARD_PAD_INDIFFERENT.decode(&packed).map_err(|e| unreadable(&e))?,
        Format::Base64Url => {
            URL_SAFE_NO_PAD_INDIFFERENT.decode(&packed).map_err(|e| unreadable(&e))?
        }
        Format::Url => percent_decode(encoded)?,
        Format::Hex => unhex(&packed)?,
    };
    let text = String::from_utf8(bytes).map_err(|_| {
        "The decoded bytes aren't UTF-8 text, so they can't be shown as text.".to_owned()
    })?;
    Ok(json!({ "text": text }))
}

/// The SHA-2 hash of `text` named by `algorithm`, SHA-256 when it names none, in lowercase hex.
pub(super) fn hash(text: &str, algorithm: Option<&str>) -> Result<Value, String> {
    let name = algorithm.map_or("sha256", str::trim).to_ascii_lowercase().replace('-', "");
    let bytes = text.as_bytes();
    let digest = match name.as_str() {
        "sha256" => hex(&Sha256::digest(bytes)),
        "sha384" => hex(&Sha384::digest(bytes)),
        "sha512" => hex(&Sha512::digest(bytes)),
        _ => {
            let known = ALGORITHMS.join(", ");
            return Err(format!("No hash is called {name}. Use one of {known}."));
        }
    };
    Ok(json!({ "algorithm": name, "hash": digest }))
}

/// Why base64 text can't be read.
fn unreadable(error: &base64::DecodeError) -> String {
    format!("The text isn't valid base64: {error}.")
}

/// `bytes` in lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len().saturating_mul(2)), |mut text, byte| {
        // Writing to a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The bytes hex `text` holds, in either case.
fn unhex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 {
        return Err("Hex text needs two digits for each byte, and this has an odd number.".into());
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            byte_of(pair).ok_or_else(|| {
                format!("{} isn't a hex byte.", String::from_utf8_lossy(pair))
            })
        })
        .collect()
}

/// The byte two hex digits write, or `None` when `pair` isn't two hex digits. Checked digit by
/// digit, since `u8::from_str_radix` also takes a sign.
fn byte_of(pair: &[u8]) -> Option<u8> {
    if pair.len() != 2 || !pair.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
}

/// `bytes` with every byte but a letter, a digit, `-`, `.`, `_` and `~` written as `%XX`, as
/// RFC 3986 leaves only those unreserved.
fn percent_encode(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            // Writing to a String never fails.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// The bytes percent-encoded `text` holds, each `%XX` read as one byte and `+` kept as it is.
fn percent_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        if byte == b'%' {
            let Some(value) = after.get(..2).and_then(byte_of) else {
                return Err("A % in the text isn't followed by two hex digits.".into());
            };
            bytes.push(value);
            rest = after.get(2..).unwrap_or_default();
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    Ok(bytes)
}
