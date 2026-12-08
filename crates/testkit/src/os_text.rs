//! Text the system passes to a process that no Unicode string can hold.

use std::ffi::OsString;

/// An argument or a variable's value no Unicode string can hold, which the system may still
/// pass to a process: a byte UTF-8 never starts with, on macOS and Linux.
#[cfg(unix)]
#[must_use]
pub fn not_unicode() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![0xff])
}

/// An argument or a variable's value no Unicode string can hold, which the system may still
/// pass to a process: half of a UTF-16 pair with no other half, on Windows.
#[cfg(windows)]
#[must_use]
pub fn not_unicode() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    /// The first half of a UTF-16 pair, which valid UTF-16 never leaves alone.
    const LONE_SURROGATE: u16 = 0xd800;
    OsString::from_wide(&[LONE_SURROGATE])
}
