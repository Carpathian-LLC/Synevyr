//! The Synevyr daemon: one process that owns routing, providers, credentials and policy, and
//! serves every client over one local socket.
//!
//! [`Daemon::bind`] claims the socket and opens the state store; [`Daemon::run`] serves until
//! its shutdown future resolves.

mod addresses;
pub mod catalog;
mod connection;
mod context;
mod cut;
mod daemon_log;
mod engine;
mod error;
#[cfg(test)]
mod fixtures;
mod handlers;
mod integration_admin;
mod integration_secrets;
pub mod integrations;
mod listener;
mod log_file;
mod memories;
mod model_log;
mod names;
mod playbooks;
mod provider_admin;
pub mod providers;
mod router;
mod runs;
pub mod secrets;
mod session;
mod skills;
mod standing;
pub mod state;
mod tool_admin;
mod tool_loop;
pub mod tools;
mod workflows;
mod workspace_admin;
mod workspaces;

pub use daemon_log::DaemonLog;
pub use error::{DaemonError, IoAction};
pub use listener::Daemon;
pub use secrets::{KeychainStore, MemoryStore, Secret, SecretStore};
pub use workspaces::PythonRuntime;

/// This build's release version, reported by `daemon.status` and `protocol.version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
