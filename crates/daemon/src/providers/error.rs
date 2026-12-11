//! How a provider call fails, and how a provider's error text is kept safe to show.

#[cfg(test)]
mod tests;

use reqwest::StatusCode;

use super::Endpoint;
use crate::secrets::Secret;

/// A provider call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    /// The connection failed or dropped.
    #[error("could not reach the provider: {0}")]
    Unreachable(String),
    /// The provider answered with an error status. A server error says the provider isn't
    /// answering right now, since the connection worked and the provider's servers didn't.
    #[error("{}", refused_text(*.status, .body))]
    Refused {
        /// The HTTP status.
        status: u16,
        /// The start of its error body.
        body: String,
    },
    /// The provider answered in a shape this wire format doesn't expect.
    #[error("the provider's reply was not what its API documents: {0}")]
    Unexpected(String),
    /// The model doesn't take tools. The same request without tools can still be answered.
    #[error("the model can't use tools: {0}")]
    NoTools(String),
}

impl ProviderError {
    /// This error with every copy of `endpoint`'s key blanked out and its text cut to a
    /// readable length, through [`Secret::excerpt`], since an error's text comes from the
    /// provider and some servers echo the key they were sent.
    #[must_use]
    pub fn without_key(self, endpoint: &Endpoint) -> Self {
        let blank = |text: String| Secret::excerpt(&text, endpoint.key.as_ref());
        match self {
            Self::Unreachable(text) => Self::Unreachable(blank(text)),
            Self::Refused { status, body } => Self::Refused { status, body: blank(body) },
            Self::Unexpected(text) => Self::Unexpected(blank(text)),
            Self::NoTools(text) => Self::NoTools(blank(text)),
        }
    }
}

/// What a provider that answered `status` with `body` said, read for a person.
fn refused_text(status: u16, body: &str) -> String {
    if StatusCode::from_u16(status).is_ok_and(|code| code.is_server_error()) {
        format!("the provider isn't answering right now ({status}: {body}). Try again later.")
    } else {
        format!("the provider answered {status}: {body}")
    }
}
