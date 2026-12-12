//! Sends each request to the handler for its method.

use serde_json::Value;
use synevyr_protocol::methods::{self, CatalogResult, StatusResult, VersionParams, VersionResult};
use synevyr_protocol::version::{self, CURRENT, SUPPORTED};
use synevyr_protocol::{ErrorCode, RpcError};

use crate::context::{Call, params, result};
use crate::{
    VERSION, account_admin, catalog, chat_history, connect_admin, content_admin, integration_admin,
    library, memories, playbooks, plays, provider_admin, runs, session, skills, suggestions,
    tool_admin, workflows, workspace_admin,
};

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
        _ => dispatch_tools(call, method, value).await,
    }
}

/// The tool and playbook methods, kept apart so each match stays short.
async fn dispatch_tools(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::TOOL_LIST => tool_admin::list(call).await,
        methods::TOOL_GRADE => tool_admin::grade(call, params(method, value)?).await,
        methods::TOOL_AUTO => tool_admin::auto(call, params(method, value)?).await,
        methods::TOOL_DECIDE => tool_admin::decide(call, params(method, value)?).await,
        methods::PLAYBOOK_LIST => playbooks::list(call).await,
        methods::PLAYBOOK_SAVE => playbooks::save(call, params(method, value)?).await,
        methods::PLAYBOOK_REMOVE => playbooks::remove(call, params(method, value)?).await,
        methods::PLAYBOOK_RUN => plays::run(call, params(method, value)?).await,
        methods::PLAYBOOK_COPY => library::copy(call, params(method, value)?).await,
        methods::PLAYBOOK_UPDATE => library::update(call, params(method, value)?).await,
        _ => dispatch_improvements(call, method, value).await,
    }
}

/// The suggestion methods, kept apart so each match stays short.
async fn dispatch_improvements(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::PLAYBOOK_SUGGEST => suggestions::suggest(call, params(method, value)?).await,
        methods::SUGGESTION_LIST => suggestions::list(call, params(method, value)?).await,
        methods::SUGGESTION_KEEP => suggestions::keep(call, params(method, value)?).await,
        methods::SUGGESTION_DISCARD => suggestions::discard(call, params(method, value)?).await,
        _ => dispatch_integrations(call, method, value).await,
    }
}

/// The integration methods, kept apart so each match stays short.
async fn dispatch_integrations(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::INTEGRATION_LIST => integration_admin::list(call).await,
        methods::INTEGRATION_ADD => {
            integration_admin::add(call, integration_admin::add_params(value)?).await
        }
        methods::INTEGRATION_REFRESH => {
            integration_admin::refresh(call, params(method, value)?).await
        }
        methods::INTEGRATION_REMOVE => {
            integration_admin::remove(call, params(method, value)?).await
        }
        _ => dispatch_runs(call, method, value).await,
    }
}

/// The run methods, kept apart so each match stays short.
async fn dispatch_runs(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::RUN_LIST => runs::list(call, params(method, value)?).await,
        methods::RUN_GET => runs::get(call, params(method, value)?).await,
        methods::RUN_WATCH => runs::watch(call, params(method, value)?).await,
        methods::RUN_APPROVE => runs::approve(call, params(method, value)?).await,
        methods::RUN_CANCEL => runs::cancel(call, params(method, value)?).await,
        methods::RUN_STEER => runs::steer(call, params(method, value)?).await,
        methods::RUN_DELETE => runs::delete(call, params(method, value)?).await,
        methods::RUN_CLEAR => runs::clear(call, params(method, value)?).await,
        _ => dispatch_know_how(call, method, value).await,
    }
}

/// The skill and memory methods, kept apart so each match stays short.
async fn dispatch_know_how(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::SKILL_LIST => skills::list(call).await,
        methods::SKILL_SAVE => skills::save(call, params(method, value)?).await,
        methods::SKILL_REMOVE => skills::remove(call, params(method, value)?).await,
        methods::SKILL_SWITCH => skills::switch(call, params(method, value)?).await,
        methods::MEMORY_LIST => memories::list(call, params(method, value)?).await,
        methods::MEMORY_KEEP => memories::keep(call, params(method, value)?).await,
        methods::MEMORY_WRITE => memories::write(call, params(method, value)?).await,
        methods::MEMORY_PROMOTE => memories::promote(call, params(method, value)?).await,
        methods::MEMORY_REMOVE => memories::remove(call, params(method, value)?).await,
        _ => dispatch_workspaces(call, method, value).await,
    }
}

/// The workspace methods, kept apart so each match stays short.
async fn dispatch_workspaces(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::WORKSPACE_CREATE => workspace_admin::create(call, params(method, value)?).await,
        methods::WORKSPACE_LIST => workspace_admin::list(call).await,
        methods::WORKSPACE_RENAME => workspace_admin::rename(call, params(method, value)?).await,
        methods::WORKSPACE_REMOVE => workspace_admin::remove(call, params(method, value)?).await,
        methods::WORKSPACE_FILES => workspace_admin::files(call, params(method, value)?).await,
        methods::WORKSPACE_READ => workspace_admin::read(call, params(method, value)?).await,
        methods::WORKSPACE_SAVE => workspace_admin::save(call, params(method, value)?).await,
        methods::WORKSPACE_MAKE => workspace_admin::make(call, params(method, value)?).await,
        methods::WORKSPACE_MOVE => workspace_admin::move_path(call, params(method, value)?).await,
        methods::WORKSPACE_DELETE => workspace_admin::delete(call, params(method, value)?).await,
        methods::WORKSPACE_CLEAR => workspace_admin::clear(call, params(method, value)?).await,
        _ => dispatch_chats(call, method, value).await,
    }
}

/// The chat history methods, kept apart so each match stays short.
async fn dispatch_chats(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::CHAT_LIST => chat_history::list(call, params(method, value)?).await,
        methods::CHAT_GET => chat_history::get(call, params(method, value)?).await,
        methods::CHAT_DELETE => chat_history::delete(call, params(method, value)?).await,
        _ => dispatch_workflows(call, method, value).await,
    }
}

/// The workflow methods, kept apart so each match stays short.
async fn dispatch_workflows(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::WORKFLOW_LIST => workflows::list(call, params(method, value)?).await,
        methods::WORKFLOW_GET => workflows::get(call, params(method, value)?).await,
        methods::WORKFLOW_SAVE => workflows::save(call, params(method, value)?).await,
        methods::WORKFLOW_REMOVE => workflows::remove(call, params(method, value)?).await,
        methods::WORKFLOW_RUN => workflows::run(call, params(method, value)?).await,
        _ => dispatch_accounts(call, method, value).await,
    }
}

/// The Carpathian account, access and content methods, kept apart so each match stays short.
async fn dispatch_accounts(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::ACCOUNT_STATUS => account_admin::status(call).await,
        methods::ACCOUNT_SIGN_IN => account_admin::sign_in(call).await,
        methods::ACCOUNT_SIGN_OUT => account_admin::sign_out(call).await,
        methods::ACCESS_LIST => account_admin::list(call).await,
        methods::ACCESS_APPLY => account_admin::apply(call, params(method, value)?).await,
        methods::CONTENT_STATUS => content_admin::status(call),
        methods::CONTENT_REFRESH => content_admin::refresh(call).await,
        _ => dispatch_connect(call, method, value).await,
    }
}

/// The remote connect methods.
async fn dispatch_connect(call: &Call, method: &str, value: Value) -> Result<Value, RpcError> {
    match method {
        methods::CONNECT_STATUS => connect_admin::status(call).await,
        methods::CONNECT_TURN_ON => connect_admin::turn_on(call).await,
        methods::CONNECT_TURN_OFF => connect_admin::turn_off(call).await,
        methods::CONNECT_PAIR_DECIDE => {
            connect_admin::pair_decide(call, params(method, value)?).await
        }
        methods::CONNECT_UNPAIR => connect_admin::unpair(call, params(method, value)?).await,
        methods::CONNECT_MODELS => connect_admin::models(call, params(method, value)?).await,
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
