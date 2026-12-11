//! `content.status` and `content.refresh`: where the download of the playbooks and skills
//! Carpathian sends stands, and starting one at once.

use serde_json::Value;
use synevyr_protocol::methods;
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, result};

/// Where the download stands.
///
/// # Errors
///
/// Fails only when the answer can't be written.
pub fn status(call: &Call) -> Result<Value, RpcError> {
    result(methods::CONTENT_STATUS, &call.shared.downloads.status())
}

/// Starts a download unless one is running, and answers at once with where it stands.
///
/// # Errors
///
/// Fails with `NOT_SIGNED_IN` without a sign-in, and when the keychain can't be read.
pub async fn refresh(call: &Call) -> Result<Value, RpcError> {
    let signed_in = call.shared.account.signed_in().await;
    if !signed_in.map_err(|error| crate::account_admin::failed(&error))? {
        let why = "Sign in to Carpathian under Settings to download its playbooks and skills.";
        return Err(RpcError::new(ErrorCode::NOT_SIGNED_IN, why));
    }
    result(methods::CONTENT_REFRESH, &crate::content::start(&call.shared))
}
