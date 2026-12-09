//! `code.run`: runs Python a model wrote, in its workspace, on the pinned runtime the sandbox
//! loads. A run has no network, sees only the workspace and the standard library, and stops at
//! its time, memory and output limits.

#[cfg(test)]
mod tests;

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use synevyr_sandbox::python::{Ran, Source};
use synevyr_sandbox::{Ending, Folder, Outcome, RunLimits};
use tokio_util::sync::CancellationToken;

use super::builtin::{Builtin, MAX_OUTPUT_CHARS, arguments_of};
use crate::cut::cap_chars;
use crate::workspaces::Workspaces;

/// How long a run may take when the call doesn't say.
pub(super) const DEFAULT_SECONDS: u64 = 30;

/// The longest a call may let a run take: room for a slow computation, while a run that
/// never ends gives its answer back within two minutes.
pub(super) const MAX_SECONDS: u64 = 120;

/// The most memory a run may grow to: room for the interpreter and a large data set, while
/// a few runs at once stay within an ordinary machine's memory.
pub(super) const MEMORY_BYTES: usize = 512 << 20;

/// The most bytes the sandbox keeps from each of standard output and standard error.
const OUTPUT_BYTES: usize = 64 << 10;

/// The most characters of each stream that go back to the model, so the two together stay
/// within the output limit every built-in tool keeps to.
const STREAM_CHARS: usize = MAX_OUTPUT_CHARS / 2;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    code: Option<String>,
    path: Option<String>,
    timeout_seconds: Option<u64>,
}

/// `code.run`, in `folder`. Dropping the future stops the run.
pub(super) async fn code_run(
    workspaces: &Workspaces,
    folder: &Folder,
    arguments: &Value,
) -> Result<String, String> {
    let (source, limits) = planned(arguments)?;
    let python = workspaces.python().await.map_err(|e| e.to_string())?;
    let ran = python.run(folder, &source, limits, &CancellationToken::new()).await;
    Ok(report(ran.map_err(|e| e.to_string())?).to_string())
}

/// What `arguments` ask to run, and the limits it runs within.
fn planned(arguments: &Value) -> Result<(Source, RunLimits), String> {
    let Run { code, path, timeout_seconds } = arguments_of(Builtin::CodeRun, arguments)?;
    let source = match (code, path) {
        (Some(code), None) => Source::Code(code),
        (None, Some(path)) => Source::File(path),
        (Some(_), Some(_)) => return Err("Give `code` or `path`, not both.".to_owned()),
        (None, None) => {
            return Err(
                "Give `code` to run, or the `path` of a .py file in the workspace.".to_owned()
            );
        }
    };
    let seconds = timeout_seconds.unwrap_or(DEFAULT_SECONDS);
    if !(1..=MAX_SECONDS).contains(&seconds) {
        return Err(format!("`timeout_seconds` must be from 1 to {MAX_SECONDS}."));
    }
    let time = Duration::from_secs(seconds);
    Ok((source, RunLimits { time, memory_bytes: MEMORY_BYTES, output_bytes: OUTPUT_BYTES }))
}

/// `ran` as the model reads it.
fn report(ran: Ran) -> Value {
    let Outcome { ending, stdout, stderr, memory_refused, elapsed } = ran.outcome;
    let (ending, exit_code, fault) = match ending {
        Ending::Exited(code) => ("exited", Some(code), None),
        Ending::TimedOut => ("timed_out", None, None),
        Ending::Stopped => ("stopped", None, None),
        Ending::Trapped(fault) => ("trapped", None, Some(fault)),
    };
    let (out, out_cut) = cap_chars(stdout.text(), STREAM_CHARS);
    let (err, err_cut) = cap_chars(stderr.text(), STREAM_CHARS);
    json!({
        "ending": ending,
        "exit_code": exit_code,
        "fault": fault,
        "stdout": out,
        "stdout_truncated": stdout.truncated || out_cut,
        "stderr": err,
        "stderr_truncated": stderr.truncated || err_cut,
        "memory_refused": memory_refused,
        "over_limits": ran.over_limits,
        "milliseconds": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
    })
}
