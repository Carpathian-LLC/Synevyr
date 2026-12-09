//! The Synevyr wire protocol: JSON-RPC 2.0 messages, one per line, over a local socket.
//!
//! Every client speaks exactly this: the CLI, the Synevyr agent, and any harness built on the
//! SDKs. The daemon is the only server. Method names, their parameters and results, and the
//! error codes all live here, so the two ends can't disagree.

pub mod error;
pub mod hidden;
pub mod home;
pub mod message;
pub mod methods;
#[cfg(windows)]
#[expect(unsafe_code, reason = "Win32 calls with no safe wrapper; each block states its SAFETY")]
pub mod pipe;
pub mod python;
pub mod version;

pub use error::ProtocolError;
pub use home::Home;
pub use message::{ErrorCode, Message, Notification, Request, RequestId, Response, RpcError};
pub use version::Version;
