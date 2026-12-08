//! When reading a fetched page must stop: at the fetch's deadline, or as soon as the fetch is
//! dropped, such as when the turn it serves is cancelled. Reading runs on a blocking thread,
//! which neither a timeout nor dropping a future can stop, so it checks here as it goes.

#[cfg(test)]
mod tests;

use std::time::Instant;

use tokio_util::sync::{CancellationToken, DropGuard};

/// When reading a page must stop. Clones share the same stop.
#[derive(Debug, Clone)]
pub(super) struct Stop {
    deadline: Option<Instant>,
    dropped: CancellationToken,
}

impl Stop {
    /// A stop that comes at `deadline`, or never when there's none, unless the guard from
    /// [`Stop::cancel_on_drop`] drops first.
    pub(super) fn at(deadline: Option<Instant>) -> Self {
        Self { deadline, dropped: CancellationToken::new() }
    }

    /// Whether reading must stop now.
    pub(super) fn is_due(&self) -> bool {
        self.dropped.is_cancelled()
            || self.deadline.is_some_and(|deadline| Instant::now() >= deadline)
    }

    /// A guard that brings the stop to now when it drops. Hold it in the future that waits on
    /// the reading, so dropping that future stops the reading too.
    pub(super) fn cancel_on_drop(&self) -> DropGuard {
        self.dropped.clone().drop_guard()
    }
}
