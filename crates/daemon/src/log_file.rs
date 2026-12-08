//! A log file that stays bounded, which the model log and the daemon log both write through.
//! A line that would take the log past its limit first moves it to the one previous file,
//! replacing the one before, so the log and its previous file together stay near twice the
//! limit.
//!
//! Nothing here reports through `tracing`: the daemon log writes through this module, and a
//! report from inside it would be a line about writing a line.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What a previous file's name carries before the log's own extension.
const PREVIOUS: &str = "previous";

/// Appends `line` to the log at `path`. When the line would take a log that holds anything
/// past `limit` bytes, the log first moves to its previous file, so one long line still lands.
///
/// On Windows a program reading the log can hold it in place, which fails the move. The line
/// still lands, past the limit, and the next line tries the move again. The move's error comes
/// back as `Ok(Some(error))`, for the caller to report.
///
/// # Errors
///
/// Fails when the line can't be written.
pub(crate) fn append(path: &Path, line: &str, limit: u64) -> io::Result<Option<io::Error>> {
    let size = fs::metadata(path).map_or(0, |metadata| metadata.len());
    let length = u64::try_from(line.len()).unwrap_or(u64::MAX);
    let held = if size > 0 && size.saturating_add(length) > limit {
        fs::rename(path, previous(path)).err()
    } else {
        None
    };
    OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())?;
    Ok(held)
}

/// Where the log at `path` goes when it's set aside: `model-calls.jsonl` becomes
/// `model-calls.previous.jsonl` and `daemon.log` becomes `daemon.previous.log`, so each keeps
/// the extension that opens it.
pub(crate) fn previous(path: &Path) -> PathBuf {
    let mut extension = OsString::from(PREVIOUS);
    if let Some(own) = path.extension() {
        extension.push(".");
        extension.push(own);
    }
    path.with_extension(extension)
}
