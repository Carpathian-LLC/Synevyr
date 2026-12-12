//! Why a web fetch failed, worded for the model that asked, so it can fix the request or move
//! on.

use std::net::IpAddr;
use std::time::Duration;

use reqwest::StatusCode;

use super::{BadPort, BlockReason};

/// A web fetch failed. Each message says what failed and what to try instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    /// The text isn't an absolute URL.
    #[error(
        "{url:?} isn't a web address Synevyr can fetch: {reason}. Give a full address, such as \
         https://example.com/page"
    )]
    InvalidUrl {
        /// The text as given.
        url: String,
        /// What's wrong with it.
        reason: String,
    },
    /// The URL's scheme isn't `http` or `https`.
    #[error(
        "Synevyr fetches only http and https addresses, not {scheme}: addresses. Give an \
         address that starts with https:// or http://"
    )]
    UnsupportedScheme {
        /// The scheme the URL named.
        scheme: String,
    },
    /// The URL carries a user name or password.
    #[error(
        "the address carries a user name or password, and Synevyr never sends credentials \
         with a fetch. Remove them from the address"
    )]
    Credentials,
    /// The host is, or resolves to, an address the network guard refuses.
    #[error(
        "{host} is at {address}, {reason}. Synevyr won't fetch from this machine or a private \
         network, so a page can't reach them through it. Use a public address"
    )]
    Blocked {
        /// The host as the URL named it.
        host: String,
        /// The address it is, or resolved to.
        address: IpAddr,
        /// Why that address is off limits.
        reason: BlockReason,
    },
    /// The URL names a port browsers refuse, where a service other than the web may listen.
    #[error(
        "Synevyr won't fetch from {host} on {port}: browsers refuse that port too, since a \
         service other than the web may listen there and act on the request. Use the address \
         without a port, or a web port such as 443"
    )]
    BlockedPort {
        /// The host as the URL named it.
        host: String,
        /// The port, and the service that uses it.
        port: BadPort,
    },
    /// The host name didn't resolve.
    #[error("could not find {host}: {detail}. Check that the address is spelled right")]
    NotFound {
        /// The host name.
        host: String,
        /// What the system resolver reported.
        detail: String,
    },
    /// The connection failed or was refused.
    #[error("could not connect to {url}: {detail}. Check the address, or try again later")]
    Unreachable {
        /// The URL being fetched.
        url: String,
        /// What failed.
        detail: String,
    },
    /// The fetch took longer than its limit.
    #[error(
        "the page didn't load within {} seconds. The site may be slow or down; try again \
         later, or try another source",
        limit.as_secs_f64()
    )]
    Timeout {
        /// The limit it hit.
        limit: Duration,
    },
    /// The redirect chain was longer than the limit.
    #[error(
        "the page redirected more than {limit} times, last to {last}. Fetch that address \
         directly, or try another source"
    )]
    TooManyRedirects {
        /// The redirect limit.
        limit: usize,
        /// Where the last redirect pointed.
        last: String,
    },
    /// The site answered with a redirect status but no usable `Location`: none, one that isn't
    /// an address, or one longer than any site needs.
    #[error(
        "{url} answered {status} without a usable address for where the page moved. Try another \
         source"
    )]
    BadRedirect {
        /// The URL that answered.
        url: String,
        /// The redirect status.
        status: u16,
    },
    /// The connection dropped while the body was arriving.
    #[error("the connection dropped while reading {url}: {detail}. Try again")]
    Interrupted {
        /// The URL being read.
        url: String,
        /// What failed.
        detail: String,
    },
    /// The page arrived but turning it into text failed.
    #[error("Synevyr could not read the page at {url}. Try another source")]
    Unreadable {
        /// The URL that was read.
        url: String,
    },
    /// The HTTP client couldn't start, such as when the TLS backend fails to initialize.
    #[error("the web client could not start: {0}")]
    Client(String),
}

impl FetchError {
    /// Whether this is what the site or the network did, such as a host no one can find or a
    /// page that didn't load in time, rather than a fetch Synevyr refused to send. It's a
    /// finding about the site, so the model hears it as an answer it can note.
    #[must_use]
    pub const fn is_finding(&self) -> bool {
        matches!(
            self,
            Self::NotFound { .. }
                | Self::Unreachable { .. }
                | Self::Timeout { .. }
                | Self::TooManyRedirects { .. }
                | Self::BadRedirect { .. }
                | Self::Interrupted { .. }
        )
    }
}

/// What an error status means and what the model can do about it, such as "The site answered
/// 404 Not Found. The page isn't there; ...", or `None` for a status that isn't an error.
#[must_use]
pub fn status_note(status: u16) -> Option<String> {
    let code = StatusCode::from_u16(status).ok();
    let is_error = code.is_none_or(|code| code.is_client_error() || code.is_server_error());
    let reason = reason_of(status);
    let hint = hint_for(status);
    is_error.then(|| format!("The site answered {status} {reason}. {hint}."))
}

/// The status's standard reason phrase, or nothing for a code without one.
fn reason_of(status: u16) -> &'static str {
    StatusCode::from_u16(status).ok().and_then(|s| s.canonical_reason()).unwrap_or("")
}

/// What a model can do about an error status.
fn hint_for(status: u16) -> &'static str {
    const OTHERWISE: &str = "Check the address, or try another source";
    let Ok(code) = StatusCode::from_u16(status) else {
        return OTHERWISE;
    };
    match code {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            "The page needs a sign-in or blocks automated readers; try another source"
        }
        StatusCode::NOT_FOUND | StatusCode::GONE => {
            "The page isn't there; check the address or search for where it moved"
        }
        StatusCode::TOO_MANY_REQUESTS => "The site is limiting requests; wait before trying again",
        _ if code.is_server_error() => "The site failed to answer; try again later",
        _ => OTHERWISE,
    }
}
