//! The refusals the integration methods answer with, each pointing at the param to fix when
//! there's one.

use synevyr_protocol::{ErrorCode, RpcError};

use super::NAME;
use crate::context::internal;
use crate::integration_secrets::KeychainError;
use crate::tools::Conflict;

/// `INTEGRATION_NOT_FOUND` at `/name`.
pub(super) fn not_found(name: &str) -> RpcError {
    let why = format!("No integration is called {name}.");
    RpcError::with_field(ErrorCode::INTEGRATION_NOT_FOUND, NAME, why)
}

/// `INTEGRATION_NOT_FOUND` at `/name`, for an integration removed while it refreshed. Another
/// may have been added under its name since.
pub(super) fn removed_meanwhile(name: &str) -> RpcError {
    let why = format!("{name} was removed during the refresh, so the tools it found weren't kept.");
    RpcError::with_field(ErrorCode::INTEGRATION_NOT_FOUND, NAME, why)
}

/// `INTEGRATION_EXISTS` at `/name`, saying `how` the name was taken.
pub(super) fn exists(name: &str, how: &str) -> RpcError {
    let why = format!("An integration called {name} {how}. Give this one another name.");
    RpcError::with_field(ErrorCode::INTEGRATION_EXISTS, NAME, why)
}

/// `INTEGRATION_IN_USE` at `/name`, naming the `playbooks` that offer one of `name`'s tools.
pub(super) fn in_use(name: &str, playbooks: &[String]) -> RpcError {
    let why = format!(
        "Tools from {name} are offered by {}. Take them out of those playbooks, then remove \
         {name}.",
        playbooks.join(", ")
    );
    RpcError::with_field(ErrorCode::INTEGRATION_IN_USE, NAME, why)
}

/// `TOOL_NAME_CONFLICT`, at `/name` when another name for the integration would end it.
pub(super) fn conflicting(conflict: &Conflict) -> RpcError {
    match conflict {
        Conflict::Builtin { .. } => {
            RpcError::with_field(ErrorCode::TOOL_NAME_CONFLICT, NAME, conflict.to_string())
        }
        Conflict::Twins { .. } => {
            RpcError::new(ErrorCode::TOOL_NAME_CONFLICT, conflict.to_string())
        }
    }
}

/// A keychain failure: one the person can fix by adding the integration again, or one inside
/// the daemon.
pub(super) fn keychain_failed(error: &KeychainError) -> RpcError {
    match error {
        KeychainError::Missing(_) => {
            RpcError::new(ErrorCode::INTEGRATION_FAILED, error.to_string())
        }
        KeychainError::Refused(_) | KeychainError::Worker(_) => internal(error.to_string()),
    }
}
