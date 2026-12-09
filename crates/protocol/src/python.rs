//! The Python runtime code a model writes runs on: CPython built for WASI, the same file on
//! every system Synevyr ships for. The build fetches the archive once and checks it against
//! [`SHA256`], the app ships it unchanged, and the daemon checks it again before first use, so
//! no byte of it is taken on trust. The pin lives here because the build tool, the daemon and
//! the app each need it, and this is the one crate all three depend on.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// How many bytes [`digest`] reads at a time.
const CHUNK: usize = 64 * 1024;

/// The CPython version.
pub const VERSION: &str = "3.15.2";
/// The archive's file name, as released and as shipped.
pub const ARCHIVE: &str = "python-3.15.2-wasi_sdk-33.zip";
/// Where the build fetches the archive from: the release of Brett Cannon's CPython WASI builds,
/// published under the MIT license by a CPython core developer.
pub const URL: &str = "https://github.com/brettcannon/cpython-wasi-build/releases/download/v3.15.2/python-3.15.2-wasi_sdk-33.zip";
/// The archive's SHA-256, in lowercase hex. A file with any other hash is never unpacked.
pub const SHA256: &str = "b8a63559c56760bbdc310dedb74fd69d10bcbafae26b705bea0ad353ad256888";
/// The archive's size in bytes.
pub const BYTES: u64 = 15_528_008;
/// The WebAssembly program inside the archive.
pub const PROGRAM: &str = "python.wasm";
/// The folder inside the archive that holds the standard library, which the program looks for
/// under its home.
pub const STDLIB: &str = "lib/python3.15";
/// The folder the app and the command-line tool keep the archive in, beside their resources.
pub const BUNDLED_IN: &str = "python";
/// Where the build keeps the archive it fetched, relative to the repository root: under
/// `target`, which git ignores and `cargo clean` empties.
pub const FETCHED_IN: &str = "target/python-wasi";
/// Where tests unpack the fetched archive, relative to the repository root. Every test shares
/// it, so only the first test run on a machine unpacks and compiles the runtime.
pub const UNPACKED_FOR_TESTS: &str = "target/python-wasi/runtimes";

/// The SHA-256 of the file at `path`, in lowercase hex, the way [`SHA256`] is written.
///
/// # Errors
///
/// Fails when the file can't be opened or read.
pub fn digest(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut chunk)?;
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        hasher.update(bytes);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        // Writing to a String never fails.
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}
