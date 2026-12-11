//! Content from Carpathian (protocol 2.2): the playbooks and skills Carpathian sends for the
//! levels a signed-in person holds. The daemon downloads them at sign-in, when it starts and
//! every hour after. These methods say where that download stands and start one at once.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Where the download of Carpathian's playbooks and skills stands.
pub const CONTENT_STATUS: &str = "content.status";
/// Starts a download of Carpathian's playbooks and skills now.
pub const CONTENT_REFRESH: &str = "content.refresh";

/// Where the download of Carpathian's playbooks and skills stands, as `content.status` and
/// `content.refresh` answer it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ContentStatus {
    /// Nothing downloaded since the daemon started: no one is signed in, or the first download
    /// hasn't begun.
    #[default]
    NotDownloaded,
    /// A download is running.
    Downloading,
    /// The last download finished.
    UpToDate {
        /// The playbooks from Carpathian the daemon keeps.
        playbooks: u32,
        /// The skills from Carpathian the daemon keeps.
        skills: u32,
        /// When the download finished, in seconds since the Unix epoch.
        checked_at: u64,
    },
    /// The last download failed, and what was kept before stays.
    Failed {
        /// What couldn't be done, in words for the person.
        problem: String,
    },
}

pub(super) const STATUS: MethodSpec = MethodSpec {
    name: CONTENT_STATUS,
    direction: Direction::Request,
    summary: "Where the download of Carpathian's playbooks and skills stands, with the counts \
              and time of the last one that finished.",
    params: "none",
    result: "ContentStatus",
    errors: &[ErrorCode::NOT_NEGOTIATED],
};

pub(super) const REFRESH: MethodSpec = MethodSpec {
    name: CONTENT_REFRESH,
    direction: Direction::Request,
    summary: "Starts a download of Carpathian's playbooks and skills and answers at once with \
              the status. One already running is answered, never doubled.",
    params: "none",
    result: "ContentStatus",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::NOT_SIGNED_IN],
};
