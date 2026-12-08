//! The stop of each stream the window can cancel by its request id.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};

use tokio::sync::oneshot;

/// How many stops are kept for requests with no stream yet. The window's Stop can reach the app
/// before the request it stops, and a stop for a stream that already ended waits here until
/// newer ones push it out, so the list needs a bound.
pub(super) const EARLY_STOPS: usize = 64;

/// The stop of each stream running now, and the stops that came before their stream.
#[derive(Default)]
pub(super) struct Streams {
    live: HashMap<String, oneshot::Sender<()>>,
    /// Oldest first.
    early: VecDeque<String>,
}

impl Streams {
    /// Stops the stream for `request`, or the next one to start with that id when none runs.
    pub(super) fn stop(&mut self, request: &str) {
        if let Some(stop) = self.live.remove(request) {
            // A stream that ended as the stop arrived has nothing left to stop.
            let _ = stop.send(());
            return;
        }
        if self.early.len() == EARLY_STOPS {
            self.early.pop_front();
        }
        self.early.push_back(request.to_owned());
    }

    /// Takes on a stream for `request` and returns where its stop arrives. A stop that came
    /// first is taken at once, so the stream is stopped before it begins.
    pub(super) fn listen(&mut self, request: &str) -> oneshot::Receiver<()> {
        let (stop, stopped) = oneshot::channel();
        let waiting = self.early.len();
        self.early.retain(|early| early != request);
        if self.early.len() == waiting {
            self.live.insert(request.to_owned(), stop);
        } else {
            // A dropped sender reads as stopped.
            drop(stop);
        }
        stopped
    }

    /// Forgets `request` once its stream has ended, unless a newer stream has taken the same
    /// id: that one's stop is still listened for, and dropping it would stop it.
    pub(super) fn forget(&mut self, request: &str) {
        if self.live.get(request).is_some_and(oneshot::Sender::is_closed) {
            self.live.remove(request);
        }
    }
}
