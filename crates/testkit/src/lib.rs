//! Fixtures every Synevyr test shares, so no test file grows its own copy.
//!
//! - [`TestDaemon`]: a daemon in this process on a temp home, with keys kept in memory.
//! - [`FakeProvider`]: an HTTP server that speaks any supported wire format, records what it
//!   was sent, and can hold a reply open to test cancellation.
//!
//! Fixtures return `Result` and leave unwrapping to the test, since a library crate may not
//! panic.

mod daemon;
mod fake_provider;
mod http;

pub use daemon::TestDaemon;
pub use fake_provider::{FakeProvider, Recorded, Reply};
