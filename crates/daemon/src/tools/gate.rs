//! The tool calls waiting for a person. Each waits here until `tool.decide` or `run.approve`
//! sends it a decision, or the chat or run it belongs to stops.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use synevyr_protocol::methods::ToolCallInfo;
use tokio::sync::oneshot;

use crate::context::lock;

/// A person's decision on a waiting call.
#[derive(Debug)]
pub struct Decision {
    /// `true` runs the call; `false` declines it.
    pub approve: bool,
    /// Where the call goes once it starts running or is declined, so whoever decided hears
    /// what came of it. Dropped unanswered when the chat or run stops first.
    pub taken: oneshot::Sender<ToolCallInfo>,
}

/// One waiting call's place in the gate.
#[derive(Debug)]
struct Waiter {
    /// The run it belongs to, or `None` for a chat.
    run: Option<u64>,
    decide: oneshot::Sender<Decision>,
}

type Waiters = Arc<Mutex<HashMap<String, Waiter>>>;

/// Every call waiting for a person, by call id.
#[derive(Debug, Default)]
pub struct Gate {
    waiting: Waiters,
}

impl Gate {
    /// Puts call `call`, of run `run` when it belongs to one, in the gate. Register a call
    /// before announcing it waits, so a decision sent the moment it's announced finds it.
    #[must_use]
    pub fn wait(&self, call: &str, run: Option<u64>) -> Waiting {
        let (decide, decision) = oneshot::channel();
        lock(&self.waiting).insert(call.to_owned(), Waiter { run, decide });
        Waiting { gate: Arc::clone(&self.waiting), call: call.to_owned(), decision }
    }

    /// Takes call `call` out of the gate, to send it a decision. `None` when it isn't waiting.
    #[must_use]
    pub fn take(&self, call: &str) -> Option<oneshot::Sender<Decision>> {
        lock(&self.waiting).remove(call).map(|waiter| waiter.decide)
    }

    /// Takes the call run `run` waits on out of the gate, to send it a decision. `None` when
    /// none of its calls waits.
    #[must_use]
    pub fn take_for_run(&self, run: u64) -> Option<oneshot::Sender<Decision>> {
        let mut waiting = lock(&self.waiting);
        let call = waiting.iter().find(|(_, waiter)| waiter.run == Some(run)).map(|(id, _)| id);
        let call = call.cloned()?;
        waiting.remove(&call).map(|waiter| waiter.decide)
    }
}

/// A call in the gate. Dropping it takes the call out, so a decision sent after its chat or
/// run stopped finds nothing waiting.
#[derive(Debug)]
pub struct Waiting {
    gate: Waiters,
    call: String,
    decision: oneshot::Receiver<Decision>,
}

impl Waiting {
    /// The decision, once a person sends one, or `None` when the gate dropped the call
    /// without one.
    pub async fn decision(&mut self) -> Option<Decision> {
        (&mut self.decision).await.ok()
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        lock(&self.gate).remove(&self.call);
    }
}
