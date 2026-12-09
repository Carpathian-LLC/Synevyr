//! The paths a person or a model may name inside a folder. A path is relative, uses `/`
//! between folders, and every part of it is a name Windows, macOS and Linux all accept, so a
//! workspace made on one system means the same files on another.

#[cfg(test)]
mod tests;

use synevyr_protocol::hidden::hidden;

use crate::SandboxError;

/// The most characters a path may have, so a folder made here still opens on Windows, where a
/// full path past 260 characters fails in many programs, with room left for the home folder.
pub const MAX_PATH_CHARS: usize = 160;
/// The most folders deep a path may go, which no workspace needs more of.
pub const MAX_DEPTH: usize = 16;

/// Names Windows keeps for devices, refused with or without an extension.
const RESERVED: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
/// Device names Windows numbers, refused with any digit after them.
const NUMBERED: [&str; 2] = ["com", "lpt"];
/// Characters Windows refuses in a name.
const FORBIDDEN: [char; 8] = ['<', '>', ':', '"', '|', '?', '*', '\\'];

/// `path` split into its names, or why it's refused. A `.` part means the same folder and is
/// dropped, so `./notes.txt` is `notes.txt`.
///
/// # Errors
///
/// Refuses an empty path, an absolute one, a drive or network path, a `..` part, a part that
/// Windows can't hold, and a path longer or deeper than the limits.
pub fn split_path(path: &str) -> Result<Vec<String>, SandboxError> {
    if path.chars().count() > MAX_PATH_CHARS {
        return refuse(format!("The path is longer than {MAX_PATH_CHARS} characters."));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return refuse(
            "The path starts at the top of the disk. Name a file inside the workspace, such \
             as notes.txt."
                .to_owned(),
        );
    }
    let parts: Vec<String> =
        path.split('/').filter(|part| *part != ".").map(str::to_owned).collect();
    if parts.is_empty() || parts.iter().all(String::is_empty) {
        return refuse("Name a file, such as notes.txt.".to_owned());
    }
    if parts.len() > MAX_DEPTH {
        return refuse(format!("The path goes more than {MAX_DEPTH} folders deep."));
    }
    for part in &parts {
        check_part(part)?;
    }
    Ok(parts)
}

/// Whether two names are the same file on a system that ignores case, as macOS and Windows do
/// by default. Linux is held to the same rule, so a workspace behaves alike everywhere.
#[must_use]
pub fn same_name(left: &str, right: &str) -> bool {
    left == right || left.to_lowercase() == right.to_lowercase()
}

fn check_part(part: &str) -> Result<(), SandboxError> {
    if part.is_empty() {
        return refuse("The path has two slashes in a row. Use one between folders.".to_owned());
    }
    if part == ".." {
        return refuse(
            "The path climbs out with \"..\". Name a file inside the workspace.".to_owned(),
        );
    }
    if let Some(c) = part.chars().find(|c| FORBIDDEN.contains(c)) {
        let why = if c == '\\' {
            "The path uses \\ between folders. Use / instead.".to_owned()
        } else {
            format!("The name {part} holds {c}, which Windows can't keep in a file name.")
        };
        return refuse(why);
    }
    if part.chars().any(|c| c.is_control() || hidden(c).is_some()) {
        return refuse(format!(
            "The name {} has a line break, tab or other hidden character.",
            part.escape_default()
        ));
    }
    if part.ends_with('.') || part.ends_with(' ') {
        return refuse(format!(
            "The name \"{part}\" ends in a dot or a space, which Windows drops. Remove it."
        ));
    }
    if is_reserved(part) {
        return refuse(format!("{part} is a name Windows keeps for a device. Pick another name."));
    }
    Ok(())
}

/// Whether Windows keeps `part`'s stem, the name before its first dot, for a device.
fn is_reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).trim_end().to_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        return true;
    }
    NUMBERED.iter().any(|device| {
        stem.strip_prefix(device).is_some_and(|rest| {
            let mut chars = rest.chars();
            matches!((chars.next(), chars.next()), (Some(c), None) if is_device_digit(c))
        })
    })
}

/// A digit Windows reads after COM or LPT: 0 to 9, and the superscripts 1, 2 and 3.
fn is_device_digit(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '\u{b9}' | '\u{b2}' | '\u{b3}')
}

/// A refusal saying `why`.
pub(crate) fn refuse<T>(why: String) -> Result<T, SandboxError> {
    Err(SandboxError::Refused(why))
}

/// `parts` joined with `/`, as a path is shown and sent.
#[must_use]
pub fn joined(parts: &[String]) -> String {
    parts.join("/")
}
