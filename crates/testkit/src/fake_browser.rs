//! A browser on Carpathian's site, pairing with a computer and calling it through the relay.
//! It seals, signs and checks with the daemon's own crypto, so a test plays the browser's
//! side of the contract in `architecture.md`'s "Carpathian remote connect".

use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use serde_json::{Map, Value, json};
use synevyr_daemon::connect::ConnectError;
use synevyr_daemon::connect::envelope::{Kind, Outer, open_envelope, seal_envelope, signed_by};
use synevyr_daemon::connect::keys::{self, Keys};
use synevyr_daemon::connect::pairing::{PairKeys, code, commit, decision};

use crate::FakeCarpathian;

/// Bytes in a pairing nonce.
const NONCE_LEN: usize = 32;

/// The computer the browser talks to, as Carpathian lists it.
struct App {
    id: String,
    sign_key: String,
    box_key: String,
}

/// A browser with its own keys. Each call to [`FakeBrowser::pair`] starts a pairing.
pub struct FakeBrowser {
    id: String,
    keys: Keys,
    pairing: Mutex<Option<PairKeys>>,
}

impl FakeBrowser {
    /// A browser Carpathian knows as `id`, with fresh keys.
    ///
    /// # Errors
    ///
    /// Fails when the keys can't be made.
    pub fn new(id: &str) -> Result<Self, ConnectError> {
        Ok(Self { id: id.to_owned(), keys: Keys::generate()?, pairing: Mutex::new(None) })
    }

    /// The id Carpathian knows the browser by.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Asks the registered computer to pair, named `name`, and plays the commit and nonce
    /// steps. Returns the 6-digit code the browser shows, after checking the computer's
    /// nonce against its commitment.
    ///
    /// # Errors
    ///
    /// Fails when a pairing value can't be made.
    ///
    /// # Panics
    ///
    /// When no computer is registered, the relay isn't open, or the computer breaks the
    /// pairing steps.
    pub async fn pair(
        &self,
        carpathian: &FakeCarpathian,
        pairing_id: &str,
        name: &str,
    ) -> Result<String, ConnectError> {
        let app = registered(carpathian);
        let keys = PairKeys {
            pairing_id: pairing_id.to_owned(),
            app_sign_key: app.sign_key.clone(),
            app_box_key: app.box_key.clone(),
            peer_sign_key: self.keys.sign_key(),
            peer_box_key: self.keys.box_key()?,
        };
        carpathian.relay_send(&json!({
            "type": "pair_request", "pairing_id": pairing_id, "from": self.id, "to": app.id,
            "name": name, "sign_key": keys.peer_sign_key, "box_key": keys.peer_box_key,
        }));
        let commitment = field(&carpathian.relay_next().await, "pair_commit", "commit");
        let peer_nonce = keys::random(NONCE_LEN)?;
        carpathian.relay_send(&json!({
            "type": "pair_nonce", "pairing_id": pairing_id, "from": self.id, "to": app.id,
            "nonce": peer_nonce,
        }));
        let app_nonce = field(&carpathian.relay_next().await, "pair_reveal", "nonce");
        assert_eq!(
            commit(&keys, &app_nonce)?,
            commitment,
            "the nonce doesn't match the commitment"
        );
        let shown = code(&keys, &app_nonce, &peer_nonce)?;
        *self.pairing.lock().unwrap_or_else(PoisonError::into_inner) = Some(keys);
        Ok(shown)
    }

    /// Reads the person's decision on the last pairing from the relay and checks the
    /// computer's signature on it. Returns `accept` or `decline`.
    ///
    /// # Errors
    ///
    /// Fails when no pairing ran.
    ///
    /// # Panics
    ///
    /// When the next frame isn't a decision or its signature fails.
    pub async fn decision(&self, carpathian: &FakeCarpathian) -> Result<String, ConnectError> {
        let pairing = self.pairing.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let keys = pairing.ok_or_else(|| ConnectError::Malformed("no pairing ran".to_owned()))?;
        let frame = carpathian.relay_next().await;
        let kind = frame.get("type").and_then(Value::as_str).unwrap_or_default();
        let word = kind.strip_prefix("pair_").unwrap_or_default();
        assert!(["accept", "decline"].contains(&word), "{frame} isn't a pairing decision");
        let sig = frame.get("sig").and_then(Value::as_str).unwrap_or_default();
        let signed = decision(&keys, word)?;
        assert!(keys::verify(&keys.app_sign_key, &signed, sig), "the decision isn't signed");
        Ok(word.to_owned())
    }

    /// An `envelope` frame calling `method` with `params` on the registered computer, and the
    /// envelope's id, which the result names.
    ///
    /// # Errors
    ///
    /// Fails when the envelope can't be sealed.
    ///
    /// # Panics
    ///
    /// When no computer is registered.
    pub fn call(
        &self,
        carpathian: &FakeCarpathian,
        method: &str,
        params: Value,
    ) -> Result<(String, Value), ConnectError> {
        let app = registered(carpathian);
        let outer = Outer::new(&self.id, &app.id, Kind::Call, Timestamp::now())?;
        let mut body = Map::new();
        body.insert("method".to_owned(), json!(method));
        body.insert("params".to_owned(), params);
        let sealed = seal_envelope(&self.keys, &app.box_key, &outer, body)?;
        let frame = serde_json::from_str(&sealed).map_err(|_| ConnectError::Crypto)?;
        Ok((outer.id, frame))
    }

    /// Opens an envelope the computer sent this browser and checks the computer signed it.
    /// Returns the outer fields' kind and the sealed body.
    ///
    /// # Errors
    ///
    /// Fails when it doesn't open.
    ///
    /// # Panics
    ///
    /// When it isn't from the registered computer to this browser, or isn't signed by it.
    pub fn open(
        &self,
        carpathian: &FakeCarpathian,
        frame: &Value,
    ) -> Result<(String, Map<String, Value>), ConnectError> {
        let app = registered(carpathian);
        let opened = open_envelope(&self.keys, frame)?;
        let ends = (opened.outer.from.as_str(), opened.outer.to.as_str());
        assert_eq!(ends, (app.id.as_str(), self.id.as_str()), "the envelope's ends are wrong");
        assert!(signed_by(&app.sign_key, &opened.body), "the computer didn't sign it");
        Ok((opened.outer.kind, opened.body))
    }
}

/// The computer registered with `carpathian`.
fn registered(carpathian: &FakeCarpathian) -> App {
    let app = carpathian.app().unwrap_or_default();
    let text = |name: &str| app.get(name).and_then(Value::as_str).unwrap_or_default().to_owned();
    let app = App { id: text("app_id"), sign_key: text("sign_key"), box_key: text("box_key") };
    assert!(!app.id.is_empty(), "no computer is registered");
    app
}

/// `name` from `frame`, checking the frame is a `kind`.
fn field(frame: &Value, kind: &str, name: &str) -> String {
    assert_eq!(frame.get("type").and_then(Value::as_str), Some(kind), "{frame}");
    frame.get(name).and_then(Value::as_str).unwrap_or_default().to_owned()
}
