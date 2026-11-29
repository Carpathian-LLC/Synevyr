//! The Synevyr daemon: one process that owns routing, providers, credentials and policy, and
//! serves every client over one local socket.
//!
//! [`Daemon::bind`] claims the socket and opens the state store; [`Daemon::run`] serves until
//! its shutdown future resolves.

pub mod catalog;
mod connection;
mod context;
mod engine;
mod error;
mod handlers;
mod listener;
mod names;
mod provider_admin;
pub mod providers;
mod router;
mod runs;
pub mod secrets;
mod session;
pub mod state;
mod workflows;

pub use error::DaemonError;
pub use listener::Daemon;
pub use secrets::{KeychainStore, MemoryStore, Secret, SecretStore};

/// This build's release version, reported by `daemon.status` and `protocol.version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
