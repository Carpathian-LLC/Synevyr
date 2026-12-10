//! The tools built into the daemon: what each is called, what it takes, the grade it starts
//! at, and how it runs. Each one's result is JSON or plain text the model reads.

mod schema;
#[cfg(test)]
mod tests;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, RunInfo};

use super::math;
use super::web_fetch::{self, FetchRequest, MAX_TEXT_CHARS, WebClient};
use crate::cut::cap_chars;
use crate::state::Store;

/// The most characters of output a built-in tool returns, the same as a fetched page's text,
/// so none can fill a model's context.
pub(super) const MAX_OUTPUT_CHARS: usize = MAX_TEXT_CHARS;

/// A tool built into the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// `code.run`.
    CodeRun,
    /// `math.calculate`.
    MathCalculate,
    /// `memory.search`.
    MemorySearch,
    /// `memory.suggest`.
    MemorySuggest,
    /// `runs.read_output`.
    RunsReadOutput,
    /// `time.now`.
    TimeNow,
    /// `web.fetch`.
    WebFetch,
    /// `workspace.list`.
    WorkspaceList,
    /// `workspace.read`.
    WorkspaceRead,
    /// `workspace.write`.
    WorkspaceWrite,
}

impl Builtin {
    /// Every tool, by name.
    pub const ALL: [Self; 10] = [
        Self::CodeRun,
        Self::MathCalculate,
        Self::MemorySearch,
        Self::MemorySuggest,
        Self::RunsReadOutput,
        Self::TimeNow,
        Self::WebFetch,
        Self::WorkspaceList,
        Self::WorkspaceRead,
        Self::WorkspaceWrite,
    ];

    /// The name clients and the protocol use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::CodeRun => "code.run",
            Self::MathCalculate => "math.calculate",
            Self::MemorySearch => "memory.search",
            Self::MemorySuggest => "memory.suggest",
            Self::RunsReadOutput => "runs.read_output",
            Self::TimeNow => "time.now",
            Self::WebFetch => "web.fetch",
            Self::WorkspaceList => "workspace.list",
            Self::WorkspaceRead => "workspace.read",
            Self::WorkspaceWrite => "workspace.write",
        }
    }

    /// The grade it starts at, the lowest it can be set to. A suggestion, a write to the
    /// workspace and a run of code are G1 because each changes only files on this machine,
    /// which a person discards in one step, and code runs with no network. A fetch is G2
    /// because the site sees it, as `action-classification.md` section 1.1 grades anything
    /// seen outside this machine.
    pub const fn floor(self) -> Grade {
        match self {
            Self::MathCalculate
            | Self::MemorySearch
            | Self::RunsReadOutput
            | Self::TimeNow
            | Self::WorkspaceList
            | Self::WorkspaceRead => Grade::G0,
            Self::CodeRun | Self::MemorySuggest | Self::WorkspaceWrite => Grade::G1,
            Self::WebFetch => Grade::G2,
        }
    }

    /// Whether it works only in an answer given with a playbook, since it reads or writes that
    /// playbook's memories.
    pub const fn needs_playbook(self) -> bool {
        matches!(self, Self::MemorySearch | Self::MemorySuggest)
    }

    /// What it does, in the words a model reads to decide when to call it.
    pub const fn description(self) -> &'static str {
        match self {
            Self::CodeRun => {
                "Runs Python 3.15 in the workspace, a folder of files kept between answers, and \
                 returns how it ended, its exit code and what it printed. Give `code` to run \
                 source text, or `path` to run a .py file in the workspace. The code sees the \
                 workspace as /, where relative paths start too. It has the standard library \
                 and nothing else: no network and no way to install packages. A run stops \
                 after `timeout_seconds`, 30 unless given and at most 120, and can't grow past \
                 512 MiB of memory."
            }
            Self::MathCalculate => {
                "Works out an arithmetic expression and returns the number. Use it rather than \
                 working sums out yourself. Supports + - * / % ^ and parentheses, the functions \
                 sqrt, abs, round, floor, ceil, ln, log10, exp, sin, cos and tan (in radians), \
                 and the constants pi and e."
            }
            Self::MemorySearch => {
                "Searches the memories a person kept for this playbook, including older ones the \
                 system message leaves out. Returns the kept memories that hold any of the \
                 words, the best matches first."
            }
            Self::MemorySuggest => {
                "Suggests one short fact worth remembering in later answers in this role, such \
                 as who the reader is or which tools the team runs. A person decides whether to \
                 keep it; until then no answer sees it. Never suggest secrets or passwords."
            }
            Self::RunsReadOutput => {
                "Reads what a Synevyr workflow run produced: its status, and each step's name, \
                 status and output. Give `step` for one step's alone; steps count from 0."
            }
            Self::TimeNow => {
                "The current date and time: `utc` as RFC 3339 text, `unix_seconds` since the \
                 Unix epoch, `local` as RFC 3339 text in the computer's time zone, and `zone`, \
                 that zone's IANA name such as Europe/Kyiv, or null when it has none. Takes no \
                 arguments."
            }
            Self::WebFetch => {
                "Fetches a web page over http or https and returns its readable text, with its \
                 title, the address it ended at after redirects, and its content type. Addresses \
                 on this machine or a private network are refused."
            }
            Self::WorkspaceList => {
                "Lists the files in the workspace, a folder of files kept between answers, with \
                 each one's path, size in bytes and when it last changed. Takes no arguments."
            }
            Self::WorkspaceRead => {
                "Reads a text file in the workspace by its path, such as notes/plan.md. Text \
                 past 100,000 characters is cut short."
            }
            Self::WorkspaceWrite => {
                "Writes text to a file in the workspace by its path, such as notes/plan.md, \
                 making the folders the path names and replacing what the file held. A file \
                 holds at most 1 MiB, and the workspace at most 1,000 files and 100 MiB."
            }
        }
    }

    /// The name a model calls it by: [`Self::name`] with `_` for `.`, since OpenAI and
    /// Anthropic take only letters, digits, `_` and `-` in a tool's name.
    pub fn model_name(self) -> String {
        self.name().replace('.', "_")
    }

    /// The tool `name` names: the name a model calls it by, or the one clients use. A name
    /// one of these answers to is always the built-in's, wherever else it's stored, such as
    /// for an integration's tool kept from before the built-in existed.
    pub fn called(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name || tool.model_name() == name)
    }

    /// The JSON Schema its arguments follow.
    pub fn input_schema(self) -> Value {
        schema::input_schema(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expression {
    expression: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunOutput {
    run: u64,
    step: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fetch {
    url: String,
    max_bytes: Option<usize>,
}

/// `arguments` read as `tool`'s, or why they don't fit.
pub(super) fn arguments_of<T: DeserializeOwned>(
    tool: Builtin,
    arguments: &Value,
) -> Result<T, String> {
    T::deserialize(arguments)
        .map_err(|e| format!("The arguments don't fit {}'s schema: {e}.", tool.model_name()))
}

/// `time.now`: one instant as UTC, as Unix seconds, and as the clock time in the zone the
/// computer is set to, with that zone's IANA name, or null when the system's zone has none.
pub(super) fn time_now(arguments: &Value) -> Result<String, String> {
    let NoArguments {} = arguments_of(Builtin::TimeNow, arguments)?;
    let now = Timestamp::now();
    let zone = TimeZone::system();
    let local = now.display_with_offset(zone.to_offset(now)).to_string();
    let answer = json!({
        "utc": now.to_string(),
        "unix_seconds": now.as_second(),
        "local": local,
        "zone": zone.iana_name(),
    });
    Ok(answer.to_string())
}

/// `math.calculate`.
pub(super) fn math_calculate(arguments: &Value) -> Result<String, String> {
    let Expression { expression } = arguments_of(Builtin::MathCalculate, arguments)?;
    math::calculate(&expression).map_err(|e| e.to_string())
}

/// `runs.read_output`.
pub(super) async fn runs_read_output(store: &Store, arguments: &Value) -> Result<String, String> {
    let RunOutput { run, step } = arguments_of(Builtin::RunsReadOutput, arguments)?;
    let info = store.run_info(run).await.map_err(|e| e.to_string())?;
    let info = info.ok_or_else(|| format!("There's no run {run}."))?;
    if let Some(step) = step
        && step >= info.steps.len()
    {
        let Some(last) = info.steps.len().checked_sub(1) else {
            return Err(format!("Run {run} has no steps, so it has no step {step}."));
        };
        return Err(format!("Run {run} has no step {step}. Its steps count from 0 to {last}."));
    }
    Ok(output_of(&info, step).to_string())
}

/// Run `info` as `runs.read_output` shows it: every step, or only `only`, with the outputs cut
/// to [`MAX_OUTPUT_CHARS`] together.
fn output_of(info: &RunInfo, only: Option<usize>) -> Value {
    let mut left = MAX_OUTPUT_CHARS;
    let mut truncated = false;
    let steps: Vec<Value> = (0..)
        .zip(&info.steps)
        .filter(|(position, _)| only.is_none_or(|only| only == *position))
        .map(|(position, step)| {
            let (output, cut) = cap_chars(step.output.clone(), left);
            truncated |= cut;
            left -= output.chars().count();
            json!({ "step": position, "name": step.name, "status": step.status, "output": output })
        })
        .collect();
    let summary = &info.summary;
    json!({
        "run": summary.id,
        "workflow": summary.workflow,
        "status": summary.status,
        "error": summary.error,
        "steps": steps,
        "truncated": truncated
    })
}

/// `web.fetch`. Dropping the future stops the fetch.
pub(super) async fn web_fetch(client: &WebClient, arguments: &Value) -> Result<String, String> {
    let Fetch { url, max_bytes } = arguments_of(Builtin::WebFetch, arguments)?;
    let fetched = web_fetch::fetch(client, &FetchRequest { url, max_bytes })
        .await
        .map_err(|e| e.to_string())?;
    let page = json!({
        "final_url": fetched.final_url,
        "status": fetched.status,
        "content_type": fetched.content_type,
        "title": fetched.title,
        "text": fetched.text,
        "description": fetched.description,
        "truncated": fetched.truncated,
        "bytes_read": fetched.bytes_read
    });
    Ok(page.to_string())
}
