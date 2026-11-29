//! Sends each request to the handler for its method.

use serde_json::Value;
use synevyr_protocol::methods::{self, CatalogResult, StatusResult, VersionParams, VersionResult};
use synevyr_protocol::version::{self, CURRENT, SUPPORTED};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, params, result};
use crate::{VERSION, catalog, provider_admin, runs, session, workflows};

/// Handles one request after the connection has negotiated a version.
///
/// # Errors
///
/// Returns the method's error, or `METHOD_NOT_FOUND` for a method the daemon doesn't serve.
pub async fn dispatch(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::DAEMON_STATUS => status(call).await,
        methods::PROVIDER_CATALOG => result(method, &CatalogResult { entries: catalog::entries() }),
        methods::PROVIDER_ADD => provider_admin::add(call, params(method, value)?).await,
        methods::PROVIDER_LIST => provider_admin::list(call).await,
        methods::PROVIDER_REMOVE => provider_admin::remove(call, params(method, value)?).await,
        methods::MODEL_LIST => provider_admin::models(call).await,
        methods::SESSION_COMPLETE => session::complete(call, params(method, value)?).await,
        _ => dispatch_workflows(call, method, value).await,
    }
}

/// The workflow and run methods, kept apart so each match stays short.
async fn dispatch_workflows(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::WORKFLOW_SAVE => workflows::save(call, params(method, value)?).await,
        methods::WORKFLOW_LIST => workflows::list(call).await,
        methods::WORKFLOW_REMOVE => workflows::remove(call, params(method, value)?).await,
        methods::WORKFLOW_RUN => workflows::run(call, params(method, value)?).await,
        methods::RUN_LIST => runs::list(call, params(method, value)?).await,
        methods::RUN_GET => runs::get(call, params(method, value)?).await,
        methods::RUN_WATCH => runs::watch(call, params(method, value)?).await,
        methods::RUN_APPROVE => runs::approve(call, params(method, value)?).await,
        methods::RUN_CANCEL => runs::cancel(call, params(method, value)?).await,
        unknown => Err(RpcError::new(
            ErrorCode::METHOD_NOT_FOUND,
            format!("The daemon has no method {unknown}."),
        )),
    }
}

/// Agrees on a protocol version, the one call allowed before negotiation. Returns the result
/// and the name the client gave itself.
///
/// # Errors
///
/// Fails with `VERSION_UNSUPPORTED`, listing the daemon's versions, when the client shares
/// none of them.
pub fn negotiate(value: Value) -> Result<(Value, String), RpcError> {
    let offered: VersionParams = params(methods::PROTOCOL_VERSION, value)?;
    let agreed = version::negotiate(SUPPORTED, &offered.versions).ok_or_else(|| {
        RpcError::new(
            ErrorCode::VERSION_UNSUPPORTED,
            format!("This daemon speaks protocol {CURRENT}. Update {} to match.", offered.client),
        )
        .with_data(serde_json::json!({ "supported": SUPPORTED }))
    })?;
    let agreed = result(
        methods::PROTOCOL_VERSION,
        &VersionResult { version: agreed, daemon: VERSION.to_owned() },
    )?;
    Ok((agreed, offered.client))
}

async fn status(call: &Call) -> Result<Value, RpcError> {
    let providers = call.shared.store.providers().await?;
    let status = StatusResult {
        daemon: VERSION.to_owned(),
        protocol: CURRENT,
        uptime_seconds: call.shared.started.elapsed().as_secs(),
        providers: u64::try_from(providers.len()).unwrap_or(u64::MAX),
    };
    result(methods::DAEMON_STATUS, &status)
}
