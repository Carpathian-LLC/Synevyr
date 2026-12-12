//! `command.run`: runs a program installed on this computer, such as nmap, in its workspace
//! folder. Unlike `code.run`, a command reaches the network and anything the person's account
//! can, so it starts at G2. No shell runs it: the program gets its arguments as given.

#[cfg(test)]
mod tests;

use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_sandbox::Folder;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::time::Instant;

use super::builtin::{Builtin, MAX_OUTPUT_CHARS, arguments_of};
use crate::cut::cap_chars;

/// How long a command may take when the call doesn't say.
const DEFAULT_SECONDS: u64 = 60;

/// The longest a call may let a command take: room for a scan of a few hosts, while a command
/// that never ends gives its answer back within ten minutes.
pub(super) const MAX_SECONDS: u64 = 600;

/// The most bytes kept from each of standard output and standard error. The rest is read and
/// dropped, so a command that prints a lot never stalls on a full pipe.
const OUTPUT_BYTES: usize = 64 << 10;

/// The most characters of each stream that go back to the model, so the two together stay
/// within the output limit every built-in tool keeps to.
const STREAM_CHARS: usize = MAX_OUTPUT_CHARS / 2;

/// How many bytes one read takes from a stream.
const READ_BYTES: usize = 8 << 10;

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// It exited with its code, or with `None` when it ended without one, such as on a signal.
    Exited(Option<i32>),
    /// It ran past its time and was stopped.
    TimedOut,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    program: String,
    #[serde(default)]
    args: Vec<String>,
    timeout_seconds: Option<u64>,
}

/// What a stream printed: the bytes kept, and whether more came after them.
type Kept = (Vec<u8>, bool);

/// `command.run`, in `folder`. Dropping the future stops the command.
pub(super) async fn command_run(folder: &Folder, arguments: &Value) -> Result<String, String> {
    let Run { program, args, timeout_seconds } = arguments_of(Builtin::CommandRun, arguments)?;
    let seconds = timeout_seconds.unwrap_or(DEFAULT_SECONDS);
    if !(1..=MAX_SECONDS).contains(&seconds) {
        return Err(format!("`timeout_seconds` must be from 1 to {MAX_SECONDS}."));
    }
    let started = Instant::now();
    let deadline = started + Duration::from_secs(seconds);
    let mut child = Command::new(&program)
        .args(&args)
        .current_dir(folder.root())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Couldn't start `{program}`: {e}. Check it's installed."))?;
    let stdout = tokio::spawn(read_capped(child.stdout.take(), deadline));
    let stderr = tokio::spawn(read_capped(child.stderr.take(), deadline));
    let ending = match tokio::time::timeout_at(deadline, child.wait()).await {
        Ok(Ok(status)) => Ending::Exited(status.code()),
        Ok(Err(e)) => return Err(format!("Couldn't wait for `{program}`: {e}.")),
        Err(_) => {
            if let Err(error) = child.kill().await {
                tracing::debug!(%error, "couldn't stop a command past its time");
            }
            Ending::TimedOut
        }
    };
    let stdout = stdout.await.unwrap_or_default();
    let stderr = stderr.await.unwrap_or_default();
    Ok(command_report(ending, &stdout, &stderr, started.elapsed()).to_string())
}

/// What `stream` prints until it closes or `deadline` passes: its first [`OUTPUT_BYTES`], and
/// whether more came. `None`, a stream never piped, printed nothing. The deadline matters when
/// the program leaves something running that holds the stream open, which stopping the program
/// doesn't stop.
async fn read_capped<R: AsyncRead + Unpin>(stream: Option<R>, deadline: Instant) -> Kept {
    let mut kept = Vec::new();
    let mut truncated = false;
    let Some(mut stream) = stream else {
        return (kept, truncated);
    };
    let mut buffer = vec![0_u8; READ_BYTES];
    loop {
        match tokio::time::timeout_at(deadline, stream.read(&mut buffer)).await {
            Ok(Ok(0) | Err(_)) | Err(_) => return (kept, truncated),
            Ok(Ok(read)) => {
                let take = read.min(OUTPUT_BYTES.saturating_sub(kept.len()));
                kept.extend_from_slice(buffer.get(..take).unwrap_or_default());
                truncated |= take < read;
            }
        }
    }
}

/// The command as the model reads it: how it ended, what it printed, and how long it took.
fn command_report(ending: Ending, stdout: &Kept, stderr: &Kept, elapsed: Duration) -> Value {
    let (out, out_cut) = cap_chars(String::from_utf8_lossy(&stdout.0).into_owned(), STREAM_CHARS);
    let (err, err_cut) = cap_chars(String::from_utf8_lossy(&stderr.0).into_owned(), STREAM_CHARS);
    let (ended, exit_code) = match ending {
        Ending::Exited(code) => ("exited", code),
        Ending::TimedOut => ("timed_out", None),
    };
    json!({
        "ending": ended,
        "exit_code": exit_code,
        "stdout": out,
        "stdout_truncated": stdout.1 || out_cut,
        "stderr": err,
        "stderr_truncated": stderr.1 || err_cut,
        "milliseconds": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
    })
}
