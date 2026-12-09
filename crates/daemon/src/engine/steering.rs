//! What a person sends a run while it goes: instructions its model reads on its next turn,
//! and standing approvals that let the run's later G2 calls of a tool run without asking.
//!
//! Both live only as long as the run's task. An instruction still waiting when the run ends
//! is dropped, and its sender hears the run finished. A standing approval lapses when the run
//! ends or the daemon stops, so a run picked back up after a restart asks again.

#[cfg(test)]
mod tests;

use tokio::sync::oneshot;

use super::Engine;
use crate::standing::Grants;

/// A run's waiting instructions and standing approvals.
#[derive(Debug, Default)]
pub(super) struct Steering {
    /// The number the next instruction takes, so a sender that gives up withdraws its own.
    next: u64,
    /// The instructions the model hasn't read yet, in the order they came.
    waiting: Vec<Steer>,
    /// The standing approvals a person gave the run.
    grants: Grants,
}

/// An instruction waiting for the model's next turn.
#[derive(Debug)]
struct Steer {
    number: u64,
    text: String,
    /// Fires once the model has the instruction.
    taken: oneshot::Sender<()>,
}

impl Engine {
    /// Queues `text` for run `id`'s model to read on its next turn. Returns the instruction's
    /// number, to withdraw it, and a receiver that hears once the model has it, or `None` when
    /// the run isn't being driven.
    pub(crate) fn steer(&self, id: u64, text: String) -> Option<(u64, oneshot::Receiver<()>)> {
        let mut active = self.lock();
        let steering = &mut active.get_mut(&id)?.steering;
        let (taken, took) = oneshot::channel();
        let number = steering.next;
        steering.next = number.saturating_add(1);
        steering.waiting.push(Steer { number, text, taken });
        Some((number, took))
    }

    /// Takes instruction `number` of run `id` back before the model reads it. `false` when the
    /// model already has it, or the run ended.
    pub(crate) fn withdraw(&self, id: u64, number: u64) -> bool {
        let mut active = self.lock();
        let Some(run) = active.get_mut(&id) else {
            return false;
        };
        let waiting = &mut run.steering.waiting;
        let before = waiting.len();
        waiting.retain(|steer| steer.number != number);
        waiting.len() < before
    }

    /// Lets run `id`'s later G2 calls of `tool` run without asking, on the standing approval a
    /// person gave with call `call`. `false` when the run isn't being driven, or that call
    /// already gave one.
    pub(crate) fn grant(&self, id: u64, tool: &str, call: &str) -> bool {
        self.lock().get_mut(&id).is_some_and(|run| run.steering.grants.give(tool, call))
    }

    /// Takes back the standing approval given with call `call` of run `id`.
    pub(crate) fn revoke(&self, id: u64, call: &str) {
        if let Some(run) = self.lock().get_mut(&id) {
            run.steering.grants.revoke(call);
        }
    }

    /// Takes every instruction waiting for run `id`'s model, in the order they came, each with
    /// where to say the model has it.
    pub(super) fn take_steers(&self, id: u64) -> Vec<(String, oneshot::Sender<()>)> {
        let mut active = self.lock();
        let Some(run) = active.get_mut(&id) else {
            return Vec::new();
        };
        let waiting = std::mem::take(&mut run.steering.waiting);
        waiting.into_iter().map(|steer| (steer.text, steer.taken)).collect()
    }

    /// Whether an instruction waits for run `id`'s model.
    pub(super) fn steered(&self, id: u64) -> bool {
        self.lock().get(&id).is_some_and(|run| !run.steering.waiting.is_empty())
    }

    /// The call whose standing approval lets a G2 call of `tool` in run `id` run without
    /// asking, counting the call toward that approval's limit, or `None` when none has room.
    pub(super) fn standing(&self, id: u64, tool: &str) -> Option<String> {
        self.lock().get_mut(&id)?.steering.grants.spend(tool)
    }
}
