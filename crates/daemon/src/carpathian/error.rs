//! What can go wrong talking to Carpathian. No variant holds a token: the text of each comes
//! from Synevyr, or from Carpathian's error code and description, cut to a readable length.

use crate::error::http_cause;
use crate::secrets::Secret;

/// A request to Carpathian that didn't get what it asked for.
#[derive(Debug, thiserror::Error)]
pub enum CarpathianError {
    /// Carpathian couldn't be reached.
    #[error("Synevyr couldn't reach Carpathian ({0}). Check your connection and try again.")]
    Unreachable(String),
    /// Carpathian was reached and answered with this server error status, so the connection
    /// is fine and its servers aren't answering.
    #[error("Carpathian isn't answering right now (status {0}). Try again later.")]
    Down(u16),
    /// Carpathian answered in a way the contract doesn't allow.
    #[error("Carpathian's answer wasn't one Synevyr can trust: {0}")]
    Unexpected(String),
    /// Carpathian refused the request with an OAuth or API error.
    #[error("{description}")]
    Refused {
        /// The HTTP status.
        status: u16,
        /// Carpathian's error code, such as `invalid_grant`.
        error: String,
        /// Carpathian's sentence for the person.
        description: String,
        /// The request field at fault, when Carpathian named one.
        field: Option<String>,
    },
    /// The access token was refused with a 401.
    #[error("Carpathian refused the sign-in's access token.")]
    Unauthorized,
    /// There's no sign-in, or Carpathian ended it.
    #[error("You're not signed in to Carpathian.")]
    SignedOut,
    /// The sign-in in the browser ended without a code.
    #[error("{0}")]
    SignIn(String),
    /// The person cancelled the sign-in.
    #[error("The sign-in was cancelled.")]
    Cancelled,
    /// The OS couldn't supply random bytes, or the keychain or a socket failed.
    #[error("{0}")]
    Local(String),
}

impl CarpathianError {
    /// A failure of the HTTP client, in the system's words without the address.
    pub(crate) fn from_http(error: reqwest::Error) -> Self {
        Self::Unreachable(http_cause(error))
    }

    /// Carpathian's error body, `{"error", "error_description", "field"}`, for a response
    /// with `status`. A body that isn't one is described by the status alone.
    pub(crate) fn refused(status: u16, body: &str) -> Self {
        let parsed: Option<ErrorBody> = serde_json::from_str(body).ok();
        let ErrorBody { error, error_description, field } = parsed.unwrap_or_default();
        let description = error_description.map_or_else(
            || format!("Carpathian refused the request with status {status}."),
            |text| Secret::excerpt(&text, None),
        );
        Self::Refused { status, error: error.unwrap_or_default(), description, field }
    }

    /// Whether Carpathian refused with the OAuth or API error code `code`.
    pub(crate) fn is(&self, code: &str) -> bool {
        matches!(self, Self::Refused { error, .. } if error == code)
    }
}

/// An error body as Carpathian writes it.
#[derive(Default, serde::Deserialize)]
struct ErrorBody {
    error: Option<String>,
    error_description: Option<String>,
    field: Option<String>,
}
