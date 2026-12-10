//! Putting the runtime in place: checking the archive, unpacking it, and compiling it once.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use synevyr_protocol::python::{self, PROGRAM, SHA256, VERSION};
use wasmtime::Module;
use zip::ZipArchive;

use crate::SandboxError;
use crate::run::Sandbox;

/// The file an unpacked runtime holds the archive's digest in. It's written last, so a
/// runtime without it was never finished.
const MARKER: &str = ".installed";

/// The compiled program kept beside the runtime.
const COMPILED: &str = "python.cwasm";

/// The file a load locks while it installs, so one load at a time, in this process or
/// another, unpacks the runtime or replaces a folder an unfinished install left.
const LOCK: &str = ".installing";

/// What the folder a load unpacks into is named before its [`scratch`] suffix.
const UNPACKING: &str = ".unpacking";

/// How long a load's scratch file or folder goes unchanged before it counts as left behind. A
/// load takes seconds, so one this old belongs to a load that stopped partway.
const STALE: Duration = Duration::from_hours(1);

/// The runtime's folder under `runtimes`, unpacked from `archive` when it isn't there or
/// came from another archive.
pub(super) fn installed(archive: &Path, runtimes: &Path) -> Result<PathBuf, SandboxError> {
    let home = runtimes.join(format!("python-{VERSION}"));
    if finished(&home) {
        return Ok(home);
    }
    verify(archive)?;
    let _held = locked(runtimes)?;
    // Another load may have finished it while this one waited for the lock.
    if finished(&home) {
        return Ok(home);
    }
    sweep(runtimes, UNPACKING);
    let staging = runtimes.join(scratch(UNPACKING));
    unpack(archive, &staging)?;
    let marker = staging.join(MARKER);
    fs::write(&marker, SHA256).map_err(SandboxError::io("write", &marker))?;
    // A load that never finished may have left its folder behind. With the lock held, no
    // other load is unpacking or replacing it.
    remove(&home)?;
    fs::rename(&staging, &home).map_err(SandboxError::io("move into place", &home))?;
    Ok(home)
}

/// Waits for the install lock in `runtimes`, held until the returned file is dropped. The
/// system lets it go when a load is killed, so a stopped load never leaves it held.
fn locked(runtimes: &Path) -> Result<File, SandboxError> {
    fs::create_dir_all(runtimes).map_err(SandboxError::io("make", runtimes))?;
    let path = runtimes.join(LOCK);
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(SandboxError::io("open", &path))?;
    file.lock().map_err(SandboxError::io("lock", &path))?;
    Ok(file)
}

/// Removes each file or folder in `folder` whose name starts with `prefix` and that hasn't
/// changed for [`STALE`], left by a load that stopped partway, such as when the daemon was
/// killed mid-unpack.
pub(super) fn sweep(folder: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let left = entry.file_name().to_str().is_some_and(|name| name.starts_with(prefix));
        let stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > STALE));
        if left && stale {
            let path = entry.path();
            // Another load may be sweeping it too; whichever removes it, it's gone.
            let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(&path));
        }
    }
}

/// Whether `home` holds a runtime unpacked in full from the pinned archive.
fn finished(home: &Path) -> bool {
    let marked = fs::read_to_string(home.join(MARKER)).is_ok_and(|kept| kept.trim() == SHA256);
    marked && home.join(PROGRAM).is_file()
}

/// Checks that `archive` is there and holds the pinned bytes. A relative path, as when the
/// folder Synevyr's files sit in couldn't be found, counts as missing, so the folder the
/// program started in is never searched.
pub(super) fn verify(archive: &Path) -> Result<(), SandboxError> {
    if !archive.is_absolute() || !archive.is_file() {
        return Err(SandboxError::RuntimeMissing(archive.to_path_buf()));
    }
    let found = python::digest(archive).map_err(SandboxError::io("read", archive))?;
    if found != SHA256 {
        return Err(SandboxError::RuntimeAltered(archive.to_path_buf()));
    }
    Ok(())
}

/// Unpacks every entry of `archive` under `into`, refusing an entry that names a place
/// outside it.
pub(super) fn unpack(archive: &Path, into: &Path) -> Result<(), SandboxError> {
    let file = File::open(archive).map_err(SandboxError::io("open", archive))?;
    let mut zip = ZipArchive::new(file).map_err(|error| SandboxError::Unpack(error.to_string()))?;
    for index in 0..zip.len() {
        let mut entry =
            zip.by_index(index).map_err(|error| SandboxError::Unpack(error.to_string()))?;
        let Some(name) = entry.enclosed_name() else {
            return Err(SandboxError::Unpack(format!(
                "{} names a place outside the runtime's folder",
                entry.name().unwrap_or_default()
            )));
        };
        let to = into.join(name);
        if entry.is_dir() {
            fs::create_dir_all(&to).map_err(SandboxError::io("make", &to))?;
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(SandboxError::io("make", parent))?;
        }
        let mut out = File::create(&to).map_err(SandboxError::io("write", &to))?;
        io::copy(&mut entry, &mut out).map_err(SandboxError::io("write", &to))?;
    }
    Ok(())
}

/// `name` with this process and a count after it, so a file or folder one load writes is one
/// no other load writes, in this process or another.
pub(super) fn scratch(name: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{name}.{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Removes `folder` and everything in it, when it's there.
fn remove(folder: &Path) -> Result<(), SandboxError> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(SandboxError::io("remove", folder)(error))
        }
        _ => Ok(()),
    }
}

/// The runtime's program, compiled: loaded from the form an earlier start kept, or compiled
/// now and kept for the next start.
pub(super) fn compiled(sandbox: &Sandbox, home: &Path) -> Result<Module, SandboxError> {
    let kept = home.join(COMPILED);
    if let Some(module) = load_kept(sandbox, &kept) {
        return Ok(module);
    }
    let program = home.join(PROGRAM);
    let module = Module::from_file(sandbox.engine(), &program)
        .map_err(|error| SandboxError::engine(&error))?;
    let bytes = module.serialize().map_err(|error| SandboxError::engine(&error))?;
    sweep(home, &format!("{COMPILED}."));
    let part = home.join(format!("{}.part", scratch(COMPILED)));
    fs::write(&part, bytes).map_err(SandboxError::io("write", &part))?;
    fs::rename(&part, &kept).map_err(SandboxError::io("move into place", &kept))?;
    Ok(module)
}

/// The kept compiled program, or `None` when there's none or this engine can't use it.
#[expect(
    unsafe_code,
    reason = "loading compiled code skips the compile that takes seconds on every start"
)]
fn load_kept(sandbox: &Sandbox, kept: &Path) -> Option<Module> {
    if !kept.is_file() {
        return None;
    }
    // SAFETY: wasmtime runs a compiled file's code as native code without checking it, so
    // the file must be one this engine wrote. `compiled` writes it, through a `.part` file
    // renamed into place so a half-written file never has the name, inside the runtime's
    // folder under the Synevyr home, which only this account writes and which no run can
    // see. wasmtime refuses a file from another wasmtime version or engine settings, and
    // that refusal falls back to compiling again.
    unsafe { Module::deserialize_file(sandbox.engine(), kept) }.ok()
}
