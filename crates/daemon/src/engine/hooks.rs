//! Fires a run's hooks when it finishes, fails or starts waiting on a person. A notify hook
//! sends a notice to every `hook.watch` stream; a run hook starts its workflow with the run's
//! final output. A run a hook starts is driven like any other, with no approval carried over,
//! so its G2 and G3 calls wait unless a playbook pre-authorized them. A chain of hooks starts
//! no run deeper than [`MAX_HOOK_DEPTH`].

use std::sync::Arc;

use synevyr_protocol::methods::{
    HookAction, HookEvent, HookInfo, HookNotice, HookStart, MAX_HOOK_DEPTH,
};
use tokio::sync::broadcast;

use super::Engine;
use crate::context::Shared;
use crate::state::{Firing, StateError};

impl Engine {
    /// A receiver of every notice a hook sends from now on.
    pub fn hook_notices(&self) -> broadcast::Receiver<HookNotice> {
        self.notices.subscribe()
    }
}

/// Fires the hooks `event` on run `run` sets off. A hook that can't fire is logged and
/// skipped, since the run it's on has moved on either way.
pub(super) async fn fire(shared: &Arc<Shared>, run: u64, event: HookEvent) {
    if let Err(error) = fired(shared, run, event).await {
        tracing::warn!(run, %error, "a hook on the run couldn't fire");
    }
}

async fn fired(shared: &Arc<Shared>, run: u64, event: HookEvent) -> Result<(), StateError> {
    let Some(firing) = shared.store.firing(run, event).await? else {
        return Ok(());
    };
    for hook in &firing.hooks {
        match (hook.hook.action, &hook.hook.starts) {
            (HookAction::Notify, _) => send_notice(&shared.engine, run, hook, &firing),
            (HookAction::Run, Some(starts)) => {
                start_next(shared, run, hook.id, starts, &firing).await?;
            }
            // The store's CHECK constraint keeps a run hook from lacking its workflow.
            (HookAction::Run, None) => {}
        }
    }
    Ok(())
}

fn send_notice(engine: &Engine, run: u64, hook: &HookInfo, firing: &Firing) {
    let workflow = firing.workflow.clone();
    let text = match hook.hook.event {
        HookEvent::Finished => format!("{workflow} run {run} finished."),
        HookEvent::Failed => format!("{workflow} run {run} failed."),
        HookEvent::Waiting => format!("{workflow} run {run} is waiting on you."),
    };
    let notice = HookNotice { hook: hook.id, run, workflow, event: hook.hook.event, text };
    // No watcher means no receiver: the desktop app isn't open, and nobody hears it.
    let _ = engine.notices.send(notice);
}

/// Starts the workflow `starts` with what run `run` hands on, unless the chain is as deep as
/// it may go or the daemon is stopping.
async fn start_next(
    shared: &Arc<Shared>,
    run: u64,
    hook: u64,
    starts: &str,
    firing: &Firing,
) -> Result<(), StateError> {
    if firing.depth >= MAX_HOOK_DEPTH {
        tracing::warn!(run, hook, "a chain of hooks reached its depth limit, so it stops here");
        return Ok(());
    }
    if shared.stopping.is_cancelled() {
        return Ok(());
    }
    let start = HookStart { hook, run };
    let begun = shared.store.start_hooked_run(start, starts.to_owned(), firing.hand_on.clone());
    if let Some((_, plan)) = begun.await? {
        super::start(shared, plan);
    }
    Ok(())
}
