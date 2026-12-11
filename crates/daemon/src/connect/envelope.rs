//! Envelopes as the relay carries them: the outer fields Carpathian routes and expires by,
//! and the sealed body that repeats them, adds the call, result, event or message, and ends
//! with the sender's signature. The browser builds and opens them the same way.

use std::time::Duration;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::ConnectError;
use super::canonical::canonical;
use super::keys::{Keys, decode, encode, verify};
use super::seal::{open, seal};

/// The largest frame the relay carries.
pub const MAX_ENVELOPE: usize = 256 * 1024;
/// How far past its kind's lifetime an expiry may sit, for clocks that differ.
const CLOCK_SLACK: Duration = Duration::from_secs(60);
/// How long a call or a result lives.
const SHORT_LIFE: Duration = Duration::from_secs(120);
/// How long an event or a message lives.
const LONG_LIFE: Duration = Duration::from_secs(600);
/// The outer fields, which the sealed body repeats.
const OUTER: [&str; 5] = ["id", "from", "to", "kind", "expires_at"];

/// What an envelope carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One method call from a paired browser.
    Call,
    /// The answer to a call.
    Result,
    /// Notifications for a call still going.
    Event,
    /// A message between two paired computers.
    Message,
}

impl Kind {
    /// The kind `name` names, as the envelope spells it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "call" => Some(Self::Call),
            "result" => Some(Self::Result),
            "event" => Some(Self::Event),
            "message" => Some(Self::Message),
            _ => None,
        }
    }

    /// The kind as the envelope spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Result => "result",
            Self::Event => "event",
            Self::Message => "message",
        }
    }

    /// How long an envelope of this kind lives.
    #[must_use]
    pub const fn lifetime(self) -> Duration {
        match self {
            Self::Call | Self::Result => SHORT_LIFE,
            Self::Event | Self::Message => LONG_LIFE,
        }
    }
}

/// The outer fields of an envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outer {
    /// 16 random bytes, base64url.
    pub id: String,
    /// The sender's app or browser id.
    pub from: String,
    /// The receiver's app or browser id.
    pub to: String,
    /// What it carries, as [`Kind::name`] spells it.
    pub kind: String,
    /// When the relay drops it, RFC 3339 in UTC.
    pub expires_at: String,
}

impl Outer {
    /// A new envelope of `kind` from `from` to `to`, expiring its kind's lifetime after `now`.
    ///
    /// # Errors
    ///
    /// Fails with [`ConnectError::Crypto`] when the system's randomness fails.
    pub fn new(from: &str, to: &str, kind: Kind, now: Timestamp) -> Result<Self, ConnectError> {
        let id = super::keys::random(16)?;
        let lives = i64::try_from(kind.lifetime().as_secs()).unwrap_or(i64::MAX);
        let expires = Timestamp::from_second(now.as_second().saturating_add(lives))
            .map_err(|_| ConnectError::Malformed("the clock is out of range".to_owned()))?;
        let (from, to, kind) = (from.to_owned(), to.to_owned(), kind.name().to_owned());
        Ok(Self { id, from, to, kind, expires_at: expires.to_string() })
    }

    /// When it expires, if `now` sits inside its kind's lifetime plus [`CLOCK_SLACK`] of it.
    #[must_use]
    pub fn timely(&self, now: Timestamp) -> Option<Timestamp> {
        let kind = Kind::parse(&self.kind)?;
        let expires: Timestamp = self.expires_at.parse().ok()?;
        let furthest = now.checked_add(kind.lifetime() + CLOCK_SLACK).ok()?;
        (expires > now && expires <= furthest).then_some(expires)
    }

    /// The additional data the seal binds: the canonical JSON of the outer fields.
    fn aad(&self) -> Result<Vec<u8>, ConnectError> {
        let mut value = serde_json::to_value(self).map_err(|_| ConnectError::Crypto)?;
        if let Some(members) = value.as_object_mut() {
            members.insert("type".to_owned(), json!("envelope"));
        }
        canonical(&value)
    }
}

/// An envelope opened, with the outer fields checked against the sealed copy. Its signature
/// isn't checked yet: that needs the sender's key, which [`signed_by`] takes.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The outer fields.
    pub outer: Outer,
    /// The sealed body, `sig` included.
    pub body: Map<String, Value>,
}

/// The `envelope` frame carrying `body` from `sender` to the browser or computer whose
/// sealing key is `receiver_box`.
///
/// # Errors
///
/// Fails when `receiver_box` isn't a sealing key, when the body holds a number without a
/// canonical form, and with [`ConnectError::TooLarge`] past [`MAX_ENVELOPE`].
pub fn seal_envelope(
    sender: &Keys,
    receiver_box: &str,
    outer: &Outer,
    mut body: Map<String, Value>,
) -> Result<String, ConnectError> {
    let copy = serde_json::to_value(outer).map_err(|_| ConnectError::Crypto)?;
    if let Value::Object(fields) = copy {
        body.extend(fields);
    }
    body.remove("sig");
    let sig = sender.sign(&canonical(&Value::Object(body.clone()))?);
    body.insert("sig".to_owned(), Value::String(sig));
    let plaintext = serde_json::to_vec(&body).map_err(|_| ConnectError::Crypto)?;
    let sealed = seal(&decode(receiver_box)?, &outer.aad()?, &plaintext)?;
    let mut frame = serde_json::to_value(outer).map_err(|_| ConnectError::Crypto)?;
    if let Some(members) = frame.as_object_mut() {
        members.insert("type".to_owned(), json!("envelope"));
        members.insert("enc".to_owned(), json!(encode(&sealed.enc)));
        members.insert("ct".to_owned(), json!(encode(&sealed.ct)));
    }
    let text = frame.to_string();
    if text.len() > MAX_ENVELOPE {
        return Err(ConnectError::TooLarge);
    }
    Ok(text)
}

/// Opens the `envelope` frame `frame` with `receiver`'s sealing key.
///
/// # Errors
///
/// Fails with [`ConnectError::Malformed`] when a field is missing or the outer fields and
/// the sealed copy differ, and with [`ConnectError::Crypto`] when the seal doesn't open.
pub fn open_envelope(receiver: &Keys, frame: &Value) -> Result<Opened, ConnectError> {
    let malformed = |what: &str| ConnectError::Malformed(what.to_owned());
    let outer: Outer =
        serde_json::from_value(frame.clone()).map_err(|_| malformed("outer fields"))?;
    let field = |name: &str| frame.get(name).and_then(Value::as_str).ok_or_else(|| malformed(name));
    let (enc, ct) = (decode(field("enc")?)?, decode(field("ct")?)?);
    let plaintext = open(receiver.sealing(), &enc, &outer.aad()?, &ct)?;
    let body: Map<String, Value> =
        serde_json::from_slice(&plaintext).map_err(|_| malformed("sealed body"))?;
    let copy = serde_json::to_value(&outer).map_err(|_| ConnectError::Crypto)?;
    let differs = |name: &&str| body.get(*name) != copy.get(*name);
    if let Some(name) = OUTER.iter().copied().find(differs) {
        return Err(malformed(&format!("the sealed {name} differs from the outer one")));
    }
    Ok(Opened { outer, body })
}

/// Whether `body` ends with `sign_key`'s signature over the rest of it.
#[must_use]
pub fn signed_by(sign_key: &str, body: &Map<String, Value>) -> bool {
    let Some(Value::String(sig)) = body.get("sig") else {
        return false;
    };
    let mut rest = body.clone();
    rest.remove("sig");
    canonical(&Value::Object(rest)).is_ok_and(|bytes| verify(sign_key, &bytes, sig))
}
