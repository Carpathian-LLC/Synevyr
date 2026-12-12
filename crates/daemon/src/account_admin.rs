//! `account.status`, `account.sign_in`, `account.sign_out`, `access.list` and
//! `access.apply`: signing in to Carpathian from the app, seeing the access levels, and
//! applying for one. Also the check that hides a playbook, skill or tool whose level the
//! person doesn't hold.

#[cfg(test)]
mod tests;

use serde_json::Value;
use synevyr_protocol::methods::{
    self, ApplyParams, MAX_APPLICATION_NAME_CHARS, MAX_APPLICATION_TEXT_CHARS, SignInProgressParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::account::Account;
use crate::carpathian::CarpathianError;
use crate::context::{Call, cancelled, internal, result, send_notification};

/// What a person reads whenever Carpathian can't be reached or its answer can't be trusted.
pub const UNREACHABLE: &str =
    "Synevyr couldn't reach Carpathian's servers. Check your connection and try again.";

/// What a person reads whenever Carpathian answers with a server error: the connection works,
/// and Carpathian's servers don't.
pub const DOWN: &str = "Carpathian isn't answering right now. Try again later.";

/// Who's signed in.
///
/// # Errors
///
/// Fails when the keychain can't be read.
pub async fn status(call: &Call) -> Result<Value, RpcError> {
    let status = call.shared.account.status().await.map_err(|error| failed(&error))?;
    result(methods::ACCOUNT_STATUS, &status)
}

/// Signs in through the system browser. Sends `account.progress` with the address the app
/// opens, then waits for the person to finish.
///
/// # Errors
///
/// Fails with `SIGN_IN_FAILED` when the person declines, the time runs out or Carpathian
/// refuses, `CARPATHIAN_UNREACHABLE` when it can't be reached, and `CANCELLED`.
pub async fn sign_in(call: &Call) -> Result<Value, RpcError> {
    let signed_in = call.shared.account.sign_in(sign_in_progress(call), &call.cancel).await;
    let account = signed_in.map_err(|error| failed(&error))?;
    crate::account::kept::save(&call.shared).await;
    crate::content::refresh(&call.shared).await;
    result(methods::ACCOUNT_SIGN_IN, &account)
}

/// Signs out, and notes that no content from Carpathian is downloaded.
///
/// # Errors
///
/// Fails when the keychain entry can't be deleted.
pub async fn sign_out(call: &Call) -> Result<Value, RpcError> {
    call.shared.account.sign_out().await.map_err(|error| failed(&error))?;
    crate::account::kept::save(&call.shared).await;
    call.shared.downloads.forget();
    result(methods::ACCOUNT_SIGN_OUT, &Value::Null)
}

/// Every level, lowest rank first, with the person's status in each.
///
/// # Errors
///
/// Fails when the keychain can't be read.
pub async fn list(call: &Call) -> Result<Value, RpcError> {
    let access = call.shared.account.access().await.map_err(|error| failed(&error))?;
    result(methods::ACCESS_LIST, &access)
}

/// Sends an application, after checking it as Carpathian will.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at the field that's wrong, `LEVEL_NOT_FOUND`,
/// `NOT_SIGNED_IN`, `APPLICATION_REFUSED` with Carpathian's reason, or
/// `CARPATHIAN_UNREACHABLE`.
pub async fn apply(call: &Call, params: ApplyParams) -> Result<Value, RpcError> {
    let application = checked(&call.shared.account, &params)?;
    let level = call.shared.account.apply(&application).await.map_err(refused)?;
    result(methods::ACCESS_APPLY, &level)
}

/// Whether the person may use a playbook, skill or tool in `category`, sent by Carpathian for
/// `level` or saved on this computer when `level` is `None`, asking Carpathian first when
/// what the daemon holds is too old to trust. A caller answers `false` with the same
/// not-found error an unknown name gets, so something hidden can't be told from something
/// missing.
///
/// # Errors
///
/// Fails with `CARPATHIAN_UNREACHABLE` when something gated is judged on entitlements older
/// than the maximum age and Carpathian can't be asked again.
pub async fn admit(
    account: &Account,
    category: &str,
    level: Option<&str>,
) -> Result<bool, RpcError> {
    account.admit(category, level).await.map_err(|error| failed(&error))
}

/// Refuses a tool's work in `category` unless the person may use that category, as
/// [`admit`] judges. A model calls tools by category, so there's no name to answer as unknown.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` when the person doesn't hold the level `category` needs, and
/// with `CARPATHIAN_UNREACHABLE` when Carpathian can't confirm it.
pub async fn require(account: &Account, category: &str) -> Result<(), RpcError> {
    if admit(account, category, None).await? {
        return Ok(());
    }
    let category = category.trim();
    Err(RpcError::new(ErrorCode::INVALID_PARAMS, format!("{category} isn't open to this person.")))
}

/// Refuses saving a playbook or skill under `category` unless the person may use it, as
/// [`admit`] judges.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/category` when the person doesn't hold the level
/// `category` needs, and with `CARPATHIAN_UNREACHABLE` when Carpathian can't confirm it.
pub async fn require_category(account: &Account, category: &str) -> Result<(), RpcError> {
    if admit(account, category, None).await? {
        return Ok(());
    }
    let why =
        format!("You don't have access to {}. Apply for it on the Access page.", category.trim());
    Err(RpcError::with_field(ErrorCode::INVALID_PARAMS, "/category", why))
}

/// `params` trimmed, when every field holds what Carpathian accepts and the level is one a
/// person applies for.
fn checked(account: &Account, params: &ApplyParams) -> Result<ApplyParams, RpcError> {
    let level = params.level.trim();
    let found = account.level(level).ok_or_else(|| {
        RpcError::with_field(ErrorCode::LEVEL_NOT_FOUND, "/level", format!("No level is {level}."))
    })?;
    if found.open {
        let open = format!("{} is open to everyone and needs no application.", found.name);
        return Err(RpcError::invalid_field("/level", open));
    }
    if !params.authorized_only {
        let confirm =
            "Confirm you test only systems you own or have written authorization to test.";
        return Err(RpcError::invalid_field("/authorized_only", confirm));
    }
    if !params.accepts_policy {
        let accept = "Accept Carpathian's acceptable-use policy to apply.";
        return Err(RpcError::invalid_field("/accepts_policy", accept));
    }
    Ok(ApplyParams {
        level: found.id,
        organization: within("organization", &params.organization, MAX_APPLICATION_NAME_CHARS)?,
        role: within("role", &params.role, MAX_APPLICATION_NAME_CHARS)?,
        intended_use: within("intended_use", &params.intended_use, MAX_APPLICATION_TEXT_CHARS)?,
        scope: within("scope", &params.scope, MAX_APPLICATION_TEXT_CHARS)?,
        authorized_only: true,
        accepts_policy: true,
    })
}

/// `text` trimmed, when it holds 1 to `most` characters. `field` names it.
fn within(field: &str, text: &str, most: usize) -> Result<String, RpcError> {
    let text = text.trim();
    let shown = field.replace('_', " ");
    if text.is_empty() {
        return Err(RpcError::invalid_field(&format!("/{field}"), format!("Enter your {shown}.")));
    }
    if text.chars().count() > most {
        let long = format!("Keep your {shown} to {most} characters.");
        return Err(RpcError::invalid_field(&format!("/{field}"), long));
    }
    Ok(text.to_owned())
}

/// Sends `account.progress` to `call`'s client with the sign-in address the app opens.
pub(crate) fn sign_in_progress(call: &Call) -> impl FnOnce(String) + Send + use<> {
    let (out, request) = (call.out.clone(), call.id.clone());
    move |url: String| {
        let progress = SignInProgressParams { request, url };
        send_notification(&out, methods::ACCOUNT_PROGRESS, &progress);
    }
}

/// `error` from a sign-in, sign-out or listing, as the protocol names it. A failure to reach
/// Carpathian or trust its answer reads the same one sentence everywhere, a server error from
/// Carpathian reads another, and the detail of either goes to the daemon log. No variant holds
/// a token.
pub(crate) fn failed(error: &CarpathianError) -> RpcError {
    let message = error.to_string();
    match error {
        CarpathianError::Cancelled => cancelled(),
        CarpathianError::Down(_) => {
            tracing::warn!(%error, "Carpathian answered with a server error");
            RpcError::new(ErrorCode::CARPATHIAN_UNREACHABLE, DOWN)
        }
        CarpathianError::Unreachable(_)
        | CarpathianError::Unexpected(_)
        | CarpathianError::Unauthorized => {
            tracing::warn!(%error, "Carpathian couldn't be reached or answered wrongly");
            RpcError::new(ErrorCode::CARPATHIAN_UNREACHABLE, UNREACHABLE)
        }
        CarpathianError::Refused { .. }
        | CarpathianError::SignIn(_)
        | CarpathianError::SignedOut => RpcError::new(ErrorCode::SIGN_IN_FAILED, message),
        CarpathianError::Local(_) => internal(message),
    }
}

/// `error` from an application, as the protocol names it. Carpathian's `field` becomes the
/// pointer a client marks.
fn refused(error: CarpathianError) -> RpcError {
    match error {
        CarpathianError::SignedOut => RpcError::new(
            ErrorCode::NOT_SIGNED_IN,
            "Sign in to Carpathian under Settings to apply for a level.",
        ),
        CarpathianError::Refused { status: 404, description, .. } => {
            RpcError::with_field(ErrorCode::LEVEL_NOT_FOUND, "/level", description)
        }
        CarpathianError::Refused { description, field: Some(field), .. }
            if field.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') =>
        {
            RpcError::with_field(ErrorCode::APPLICATION_REFUSED, &format!("/{field}"), description)
        }
        CarpathianError::Refused { description, .. } => {
            RpcError::new(ErrorCode::APPLICATION_REFUSED, description)
        }
        CarpathianError::Unreachable(_)
        | CarpathianError::Down(_)
        | CarpathianError::Unexpected(_)
        | CarpathianError::Unauthorized
        | CarpathianError::Local(_)
        | CarpathianError::SignIn(_)
        | CarpathianError::Cancelled => failed(&error),
    }
}
