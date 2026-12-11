//! Carpathian remote connect, as `architecture.md`'s "Carpathian remote connect" describes
//! it: a second sign-in for one organization, this computer's keys, the relay connection,
//! pairing, the calls a paired browser may make, and Carpathian's models. The daemon holds
//! all of it, so it works with the window closed. The crypto modules are public so the
//! testkit's browser seals and signs exactly as a browser does.

pub mod canonical;
pub mod envelope;
mod inbound;
pub mod keys;
mod models;
mod pair;
pub mod pairing;
mod relay;
mod remote;
pub mod seal;
mod switch;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use crate::carpathian::{CONNECT_SCOPE, Carpathian, CarpathianError};
use crate::context::lock;
use crate::login::Login;
use crate::secrets::{Secret, SecretStore};

pub use models::set_models;
pub use pair::decide;
pub use switch::{start, status, turn_off, turn_on, unpair};

/// The keychain account remote connect's refresh token is kept under.
pub const REFRESH: &str = "carpathian/connect";
/// The keychain account this computer's private keys are kept under.
pub const KEYS: &str = "carpathian/connect-keys";

/// Building, sealing or opening something remote connect sends failed.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// A key, seal or signature operation failed, which the crypto library says no more about.
    #[error("a key, seal or signature didn't check out")]
    Crypto,
    /// What arrived isn't shaped as the relay contract says.
    #[error("{0}")]
    Malformed(String),
    /// The envelope would pass the relay's size limit.
    #[error("the envelope is larger than the relay carries")]
    TooLarge,
}

/// Remote connect as the daemon holds it.
pub struct Connect {
    login: Login,
    secrets: Arc<dyn SecretStore>,
    live: Mutex<Live>,
}

/// What lives in memory only: the connection, the keys read from the keychain, pairings in
/// progress, and the envelope ids already seen.
#[derive(Default)]
struct Live {
    online: bool,
    removed: bool,
    keys: Option<Arc<keys::Keys>>,
    pairings: HashMap<String, pair::Pairing>,
    seen: HashMap<String, Timestamp>,
    outbox: Option<UnboundedSender<String>>,
    stop: Option<CancellationToken>,
}

impl Connect {
    /// Remote connect through `carpathian`, keeping its secrets in `secrets`. It's off until
    /// [`start`] finds it was on or the person turns it on.
    #[must_use]
    pub fn new(carpathian: Carpathian, secrets: Arc<dyn SecretStore>) -> Self {
        let login = Login::new(carpathian, Arc::clone(&secrets), REFRESH, CONNECT_SCOPE);
        Self { login, secrets, live: Mutex::new(Live::default()) }
    }

    /// Sends `frame` to the relay, dropping it while the daemon isn't connected: nothing the
    /// daemon sends waits for a connection.
    fn to_relay(&self, frame: String) {
        if let Some(outbox) = lock(&self.live).outbox.as_ref() {
            // A closed outbox means the connection just dropped, which is the same as offline.
            let _ = outbox.send(frame);
        }
    }

    /// The keys read at start or made at turn-on, while remote connect is on.
    fn keys(&self) -> Option<Arc<keys::Keys>> {
        lock(&self.live).keys.clone()
    }

    /// Runs `call` with remote connect's access token, refreshing it once when Carpathian
    /// refuses it.
    async fn authorized<T, F, R>(&self, call: F) -> Result<T, CarpathianError>
    where
        F: Fn(Secret) -> R,
        R: Future<Output = Result<T, CarpathianError>>,
    {
        let mut session = self.login.session().await;
        self.login.authorized(&mut session, call).await
    }
}
