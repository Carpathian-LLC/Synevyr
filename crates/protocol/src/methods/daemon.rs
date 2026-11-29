//! Negotiating a version and asking the daemon how it is.

use serde::{Deserialize, Serialize};

use crate::Version;

/// Parameters of `protocol.version`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionParams {
    /// The client's name and version, for the audit log.
    pub client: String,
    /// Every version the client speaks.
    pub versions: Vec<Version>,
}

/// Result of `protocol.version`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionResult {
    /// The version both sides now speak.
    pub version: Version,
    /// The daemon's release version.
    pub daemon: String,
}

/// Result of `daemon.status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusResult {
    /// The daemon's release version.
    pub daemon: String,
    /// The newest protocol version the daemon speaks.
    pub protocol: Version,
    /// Seconds since the daemon started.
    pub uptime_seconds: u64,
    /// How many providers are configured.
    pub providers: u64,
}
