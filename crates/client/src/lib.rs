//! Connecting to the Synevyr daemon. Every client, the CLI and the Synevyr agent included,
//! reaches the daemon only through this crate, so none of them can touch daemon internals.
//!
//! [`Client::connect`] finds the daemon for a home folder and negotiates a protocol version.
//! Each method then sends one request and waits for its answer.

mod client;
mod error;
mod transport;

pub use client::Client;
pub use error::ClientError;
