//! `hook.list`, `hook.save`, `hook.remove` and `hook.watch`: how a person sees and edits the
//! hooks on a workflow's runs, and how the desktop app hears the notices they send. The engine
//! fires them.

use serde_json::Value;
use synevyr_protocol::methods::{
    self, HookAction, HookNotifiedParams, HookParams, HooksResult, ListHooksParams, SaveHookParams,
};
use synevyr_protocol::{ErrorCode, RpcError};
use tokio::sync::broadcast::error::RecvError;

use crate::context::{Call, cancelled, result, send_notification};
use crate::state::HookSave;
use crate::workflows::not_found as no_workflow;

/// The hooks on one workflow, or on every workflow.
///
/// # Errors
///
/// Fails with `WORKFLOW_NOT_FOUND` when the workflow named isn't saved.
pub async fn list(call: &Call, params: ListHooksParams) -> Result<Value, RpcError> {
    let named = params.workflow.clone();
    let hooks = call.shared.store.hooks(params.workflow).await?;
    let hooks = hooks.ok_or_else(|| no_workflow(named.as_deref().unwrap_or_default()))?;
    result(methods::HOOK_LIST, &HooksResult { hooks })
}

/// Saves the hook, over the saved one its id names or as a new one.
///
/// # Errors
///
/// Fails with `INVALID_PARAMS` at `/starts` when a run hook names no workflow to start or a
/// notify hook names one, with `WORKFLOW_NOT_FOUND` when a workflow it names isn't saved, or
/// with `HOOK_NOT_FOUND` at `/id` when no hook has the id.
pub async fn save(call: &Call, params: SaveHookParams) -> Result<Value, RpcError> {
    let mut hook = params.hook;
    hook.starts = hook.starts.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    match (hook.action, &hook.starts) {
        (HookAction::Run, None) => {
            let why = "A hook that starts a run needs the workflow it starts.";
            return Err(RpcError::invalid_field("/starts", why));
        }
        (HookAction::Notify, Some(_)) => {
            let why = "A hook that notifies starts no workflow, so leave the workflow out.";
            return Err(RpcError::invalid_field("/starts", why));
        }
        (HookAction::Run, Some(_)) | (HookAction::Notify, None) => {}
    }
    match call.shared.store.save_hook(hook, params.id).await? {
        HookSave::Saved(info) => result(methods::HOOK_SAVE, &info),
        HookSave::NoWorkflow(name) => Err(no_workflow(&name)),
        HookSave::NotFound => Err(not_found(params.id.unwrap_or_default())),
    }
}

/// Deletes the hook.
///
/// # Errors
///
/// Fails with `HOOK_NOT_FOUND` at `/id` when no hook has that id.
pub async fn remove(call: &Call, params: HookParams) -> Result<Value, RpcError> {
    if !call.shared.store.remove_hook(params.id).await? {
        return Err(not_found(params.id));
    }
    result(methods::HOOK_REMOVE, &Value::Null)
}

/// Sends every notice a hook sends from now on as `hook.notified`, until the client cancels
/// the request or the daemon stops. A watcher that falls behind loses the notices it missed.
///
/// # Errors
///
/// Fails with `CANCELLED` once cancelled, the only way it ends.
pub async fn watch(call: &Call) -> Result<Value, RpcError> {
    let mut notices = call.shared.engine.hook_notices();
    loop {
        let heard = tokio::select! {
            () = call.cancel.cancelled() => return Err(cancelled()),
            heard = notices.recv() => heard,
        };
        match heard {
            Ok(notice) => {
                let note = HookNotifiedParams { request: call.id.clone(), notice };
                send_notification(&call.out, methods::HOOK_NOTIFIED, &note);
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return Err(cancelled()),
        }
    }
}

/// `HOOK_NOT_FOUND` for hook `id`.
fn not_found(id: u64) -> RpcError {
    let why = format!("No hook has the id {id}. Pick one from the workflow's hooks.");
    RpcError::with_field(ErrorCode::HOOK_NOT_FOUND, "/id", why)
}
