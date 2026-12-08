//! Connecting to the Synevyr daemon. Every client, the CLI and the Synevyr agent included,
//! reaches the daemon only through this crate, so none of them can touch daemon internals.
//!
//! [`Client::connect`] finds the daemon for a home folder and negotiates a protocol version.
//! Each method then sends one request and waits for its answer. [`local_server`] prepares a
//! local server's params from the user's shell, before they're sent.

mod client;
mod error;
pub mod local_server;
mod transport;

pub use client::Client;
pub use error::ClientError;
