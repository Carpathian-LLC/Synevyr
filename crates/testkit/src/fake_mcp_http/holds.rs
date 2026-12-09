//! A modern fake's tool calls held open, as a server running a slow tool holds them, until the
//! client hangs up.

#[cfg(test)]
mod tests;

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::{FakeMcpHttp, State};
use crate::http;
use crate::wait::wait_for;

/// Whether tool calls are held, and the signals a test waits on.
#[derive(Default)]
pub(super) struct CallHold {
    /// Every `tools/call` is held from now on.
    holds: AtomicBool,
    /// A call is being held.
    held: Notify,
    /// The client hung up on a held call.
    dropped: Notify,
}

impl CallHold {
    /// Whether a `tools/call` is held now.
    pub(super) fn holds(&self) -> bool {
        self.holds.load(Ordering::SeqCst)
    }
}

impl FakeMcpHttp {
    /// From now on, a modern fake starts the stream of every `tools/call` and sends nothing on
    /// it, as a server running a slow tool does, until the client hangs up.
    pub fn hold_tool_calls(&self) {
        self.state.calls.holds.store(true, Ordering::SeqCst);
    }

    /// Waits until a `tools/call` is being held.
    ///
    /// # Panics
    ///
    /// When no call arrives in time, as when the daemon never called the tool, so the test
    /// fails instead of hanging.
    pub async fn call_held(&self) {
        let missing = "the fake MCP server held no tool call";
        let why = "the daemon never called its tool";
        wait_for(&self.state.calls.held, missing, why).await;
    }

    /// Waits until the client hangs up on a held `tools/call`: the proof that stopping the
    /// call reached the server.
    ///
    /// # Panics
    ///
    /// When no client hangs up in time, as when the daemon kept the call open after the chat
    /// or run was cancelled, so the test fails instead of hanging.
    pub async fn call_dropped(&self) {
        let missing = "no client hung up on the fake MCP server's held call";
        let why = "the daemon kept the call going after it was stopped";
        wait_for(&self.state.calls.dropped, missing, why).await;
    }
}

/// Starts the stream of the call `stream` carries and holds it until the client hangs up.
pub(super) async fn hold(stream: &mut TcpStream, state: &State) -> io::Result<()> {
    http::start_stream(stream).await?;
    state.calls.held.notify_one();
    http::until_hang_up(stream).await;
    state.calls.dropped.notify_one();
    Ok(())
}
