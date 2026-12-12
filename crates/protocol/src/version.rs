//! Protocol versions, and how a client and the daemon agree on one when they connect.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// A protocol version. Minor versions only add; a new major may remove or change. Until
/// Synevyr's first release, a minor may also change a field's meaning, since every client changes
/// with the daemon; `architecture.md` section 4 names each change made that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Version {
    /// Bumped by a breaking change.
    pub major: u32,
    /// Bumped by an addition an older client can ignore.
    pub minor: u32,
}

/// The newest version this build speaks.
pub const CURRENT: Version = Version { major: 2, minor: 12 };

/// Every version this build speaks, newest first. After Synevyr's first release, the daemon
/// keeps the previous major for one release cycle after a breaking change, so an update never
/// strands a client. Protocol 1 shipped in no release, and every client of it changes with the
/// daemon, so 2.0 drops it; `architecture.md` section 4 says why.
pub const SUPPORTED: &[Version] = &[CURRENT];

/// The version both sides speak, given the versions a peer offers: the newest major both
/// support, at the lower of the two minors. `None` when they share no major.
#[must_use]
pub fn negotiate(ours: &[Version], offered: &[Version]) -> Option<Version> {
    ours.iter()
        .filter_map(|mine| {
            offered
                .iter()
                .filter(|theirs| theirs.major == mine.major)
                .map(|theirs| Version { major: mine.major, minor: theirs.minor.min(mine.minor) })
                .max()
        })
        .max()
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
