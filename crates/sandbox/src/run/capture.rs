//! Catching what a program prints, up to a cap, without ever refusing a write.
//!
//! A program that prints forever must not fill the daemon's memory, and it must not fail
//! either: a refused write turns into an error inside the program, and the output then
//! reports that error instead of what the program was doing. So every write is accepted,
//! the first bytes up to the cap are kept, and the rest is only counted as dropped.

#[cfg(test)]
mod tests;

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use tokio::io::AsyncWrite;
use wasmtime_wasi::cli::{IsTerminal, StdoutStream};
use wasmtime_wasi::p2::{OutputStream, Pollable, StreamResult};
use wasmtime_wasi_io::bytes::Bytes;

/// How many bytes one write may hand over. Any size works, since every write is accepted.
const PERMIT: usize = 64 * 1024;

/// What a program printed to one stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Printed {
    /// The first bytes printed, at most the cap.
    pub bytes: Vec<u8>,
    /// Whether the program printed past the cap. What came after it was dropped.
    pub truncated: bool,
}

impl Printed {
    /// The bytes as text. Bytes that aren't UTF-8, such as a character the cap cut in
    /// half, show as the replacement character.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

/// One output stream of a running program, shared between the program and the runner.
#[derive(Debug, Clone)]
pub(crate) struct Capture {
    cap: usize,
    kept: Arc<Mutex<Printed>>,
}

impl Capture {
    /// A stream that keeps the first `cap` bytes.
    pub(crate) fn new(cap: usize) -> Self {
        Self { cap, kept: Arc::new(Mutex::new(Printed::default())) }
    }

    /// Takes one write: keeps what fits under the cap and marks the rest as dropped.
    pub(crate) fn keep(&self, bytes: &[u8]) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let room = self.cap.saturating_sub(kept.bytes.len());
        let (fits, dropped) = bytes.split_at(bytes.len().min(room));
        kept.bytes.extend_from_slice(fits);
        if !dropped.is_empty() {
            kept.truncated = true;
        }
    }

    /// Everything kept so far.
    pub(crate) fn printed(&self) -> Printed {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl IsTerminal for Capture {
    fn is_terminal(&self) -> bool {
        false
    }
}

impl StdoutStream for Capture {
    fn async_stream(&self) -> Box<dyn tokio::io::AsyncWrite + Send + Sync> {
        Box::new(self.clone())
    }

    fn p2_stream(&self) -> Box<dyn OutputStream> {
        Box::new(self.clone())
    }
}

impl OutputStream for Capture {
    fn write(&mut self, bytes: Bytes) -> StreamResult<()> {
        self.keep(&bytes);
        Ok(())
    }

    fn flush(&mut self) -> StreamResult<()> {
        Ok(())
    }

    fn check_write(&mut self) -> StreamResult<usize> {
        Ok(PERMIT)
    }
}

#[wasmtime_wasi::async_trait]
impl Pollable for Capture {
    async fn ready(&mut self) {}
}

impl AsyncWrite for Capture {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.keep(buf);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
