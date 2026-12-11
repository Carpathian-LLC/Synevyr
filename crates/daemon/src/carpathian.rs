//! Synevyr's client for Carpathian: the sign-in, OAuth 2.0's authorization code grant with
//! PKCE in the system browser, and the Synevyr API that lists levels, reads a person's
//! entitlements and takes their applications. The contract both sides build against is
//! `architecture.md`'s "Carpathian accounts and access".

mod api;
mod apps;
mod content;
mod discovery;
mod error;
mod pkce;
mod redirect;
mod sign_in;
mod tokens;

#[cfg(test)]
pub(crate) mod tests;

use std::time::Duration;

use reqwest::{Client, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

pub use api::Entitlements;
pub use apps::{NewApp, Registered};
pub use content::{Content, SentPlay, SentPlaybook, SentSkill};
pub use discovery::Metadata;
pub use error::CarpathianError;
use pkce::{challenge, random_token};
use redirect::Redirect;
pub use sign_in::SignedIn;
pub use tokens::{Organization, Tokens};

use crate::addresses::is_this_machine;

/// Carpathian's authorization server, the one issuer Synevyr signs in with. There's no
/// setting for it; tests start the daemon with a fake's address instead.
pub const CARPATHIAN_ISSUER: &str = "https://api.carpathian.ai";

/// Synevyr's client id, registered with Carpathian ahead of time.
const CLIENT_ID: &str = "synevyr";

/// The scope of the access sign-in: the account's name, email and entitlements, and sending
/// applications.
pub const SCOPE: &str = "synevyr";

/// The scope of remote connect's own sign-in, granted for one organization.
pub const CONNECT_SCOPE: &str = "synevyr.connect";

/// The PKCE method Synevyr uses, and the only one it accepts.
const S256: &str = "S256";

/// The `service` sent with the sign-in, so Carpathian's pages know the person came from
/// Synevyr.
const SERVICE: &str = "synevyr";

/// How long one request to Carpathian may take before Synevyr calls it unreachable.
const REQUEST_LIMIT: Duration = Duration::from_secs(30);

/// The authorization server Synevyr signs in with, as its discovery document names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issuer(String);

impl Issuer {
    /// Carpathian, at [`CARPATHIAN_ISSUER`].
    #[must_use]
    pub fn carpathian() -> Self {
        Self(CARPATHIAN_ISSUER.to_owned())
    }

    /// An issuer at `http://127.0.0.1:{port}`, such as a test's fake Carpathian.
    #[must_use]
    pub fn on_this_machine(port: u16) -> Self {
        Self(format!("http://127.0.0.1:{port}"))
    }

    /// The issuer's address, exactly as given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The resource Synevyr's tokens are bound to (RFC 8707).
    fn resource(&self) -> String {
        format!("{}/synevyr", self.0)
    }

    /// The Synevyr API's address for `path`, such as `levels`.
    fn api(&self, path: &str) -> String {
        format!("{}/synevyr/v1/{path}", self.0)
    }

    /// The relay's WebSocket address: `wss` for an `https` issuer, and `ws` for a test's
    /// loopback one.
    ///
    /// # Errors
    ///
    /// Fails when the issuer isn't an address Synevyr sends a token to.
    pub fn relay(&self) -> Result<Url, CarpathianError> {
        let bad = || CarpathianError::Unexpected("the issuer isn't an address".to_owned());
        let mut url = Url::parse(&self.api("relay")).map_err(|_| bad())?;
        let scheme = match url.scheme() {
            "https" => "wss",
            "http" if is_this_machine(&url) => "ws",
            _ => return Err(bad()),
        };
        url.set_scheme(scheme).map_err(|()| bad())?;
        Ok(url)
    }
}

/// Whether Synevyr sends a code or a token to `url`: `https`, or plain `http` to this
/// machine, which only tests use.
#[must_use]
pub fn allowed(url: &Url) -> bool {
    url.scheme() == "https" || (url.scheme() == "http" && is_this_machine(url))
}

/// Talks to one Carpathian issuer over the daemon's shared HTTP client, which follows no
/// redirects.
#[derive(Debug, Clone)]
pub struct Carpathian {
    http: Client,
    issuer: Issuer,
}

impl Carpathian {
    /// A client for `issuer` over `http`.
    #[must_use]
    pub fn new(http: Client, issuer: Issuer) -> Self {
        Self { http, issuer }
    }

    /// The issuer this client talks to.
    #[must_use]
    pub const fn issuer(&self) -> &Issuer {
        &self.issuer
    }
}

/// The JSON body of a successful `response`. A 401 is [`CarpathianError::Unauthorized`], a
/// server error is [`CarpathianError::Down`], and any other failure is Carpathian's refusal.
/// A body that doesn't parse is described by where it broke, never by what it held, since it
/// may hold a token.
async fn json_of<T: DeserializeOwned>(response: Response) -> Result<T, CarpathianError> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(CarpathianError::Unauthorized);
    }
    let body = response.text().await.map_err(CarpathianError::from_http)?;
    if status.is_server_error() {
        return Err(CarpathianError::Down(status.as_u16()));
    }
    if !status.is_success() {
        return Err(CarpathianError::refused(status.as_u16(), &body));
    }
    serde_json::from_str(&body).map_err(|e| {
        let (line, column) = (e.line(), e.column());
        CarpathianError::Unexpected(format!("the JSON differs at line {line}, column {column}"))
    })
}

/// Success for a 2xx answer, whose body is ignored, and the error any other answer means.
async fn emptied(response: Response) -> Result<(), CarpathianError> {
    if response.status().is_success() {
        return Ok(());
    }
    json_of::<serde_json::Value>(response).await.map(drop)
}
