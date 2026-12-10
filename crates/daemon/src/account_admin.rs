//! `account.status`, `account.sign_in`, `account.sign_out`, `access.list` and
//! `access.apply`: signing in to Carpathian from the app, seeing the access levels, and
//! applying for one. Also the gate a run start checks before it loads a gated playbook.

#[cfg(test)]
mod tests;

use serde_json::{Value, json};
use synevyr_protocol::methods::{
    self, ApplyParams, MAX_APPLICATION_NAME_CHARS, MAX_APPLICATION_TEXT_CHARS, SignInProgressParams,
};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::access::ENTITLEMENT_MAX_AGE;
use crate::account::Account;
use crate::carpathian::CarpathianError;
use crate::context::{Call, cancelled, internal, result, send_notification};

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
    let (out, request) = (call.out.clone(), call.id.clone());
    let show = move |url: String| {
        let progress = SignInProgressParams { request, url };
        send_notification(&out, methods::ACCOUNT_PROGRESS, &progress);
    };
    let signed_in = call.shared.account.sign_in(show, &call.cancel).await;
    let account = signed_in.map_err(|error| failed(&error))?;
    result(methods::ACCOUNT_SIGN_IN, &account)
}

/// Signs out.
///
/// # Errors
///
/// Fails when the keychain entry can't be deleted.
pub async fn sign_out(call: &Call) -> Result<Value, RpcError> {
    call.shared.account.sign_out().await.map_err(|error| failed(&error))?;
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

/// Refuses to go on with a playbook in `category` unless the person holds the level it
/// needs, asking Carpathian first when the entitlements held are too old to trust.
///
/// # Errors
///
/// Fails with `ACCESS_REQUIRED`, naming the level in its data, or with
/// `CARPATHIAN_UNREACHABLE` when the entitlements are stale and can't be fetched.
pub async fn require(account: &Account, category: &str) -> Result<(), RpcError> {
    let gate = account.checked_gate(category).await.map_err(|error| {
        let minutes = ENTITLEMENT_MAX_AGE.as_secs() / 60;
        let stale = format!("Synevyr's last check of your access is over {minutes} minutes old");
        RpcError::new(ErrorCode::CARPATHIAN_UNREACHABLE, format!("{stale}. {error}"))
    })?;
    let Some(gate) = gate.filter(|gate| !gate.granted) else {
        return Ok(());
    };
    let category = category.trim();
    let message = format!(
        "{category} playbooks need the {} level from Carpathian. Sign in under Settings, then \
         apply for it under Access.",
        gate.level_name
    );
    Err(RpcError::new(ErrorCode::ACCESS_REQUIRED, message)
        .with_data(json!({ "level": gate.level })))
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

/// `error` from a sign-in, sign-out or listing, as the protocol names it.
fn failed(error: &CarpathianError) -> RpcError {
    let message = error.to_string();
    match error {
        CarpathianError::Cancelled => cancelled(),
        CarpathianError::Unreachable(_)
        | CarpathianError::Unexpected(_)
        | CarpathianError::Unauthorized => {
            RpcError::new(ErrorCode::CARPATHIAN_UNREACHABLE, message)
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
        | CarpathianError::Unexpected(_)
        | CarpathianError::Unauthorized
        | CarpathianError::Local(_)
        | CarpathianError::SignIn(_)
        | CarpathianError::Cancelled => failed(&error),
    }
}
