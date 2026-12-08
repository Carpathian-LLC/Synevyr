//! A modern fake's tool calls held open, as a server running a slow tool holds them, until the
//! client hangs up.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::{FakeMcpHttp, State};
use crate::http;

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
    pub async fn call_held(&self) {
        self.state.calls.held.notified().await;
    }

    /// Waits until the client hangs up on a held `tools/call`: the proof that stopping the
    /// call reached the server.
    pub async fn call_dropped(&self) {
        self.state.calls.dropped.notified().await;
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
