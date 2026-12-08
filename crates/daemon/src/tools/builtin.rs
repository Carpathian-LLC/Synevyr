//! The tools built into the daemon: what each is called, what it takes, the grade it starts
//! at, and how it runs. Each one's result is JSON or plain text the model reads.

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, MAX_MEMORY_CHARS, RunInfo};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::math;
use super::web_fetch::{self, FetchRequest, MAX_TEXT_CHARS, WebClient};
use crate::cut::cap_chars;
use crate::state::Store;

/// The most characters of output `runs.read_output` returns, the same as a fetched page's
/// text, so neither can fill a model's context.
pub(super) const MAX_OUTPUT_CHARS: usize = MAX_TEXT_CHARS;

/// A tool built into the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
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
}

impl Builtin {
    /// Every tool, by name.
    pub const ALL: [Self; 6] = [
        Self::MathCalculate,
        Self::MemorySearch,
        Self::MemorySuggest,
        Self::RunsReadOutput,
        Self::TimeNow,
        Self::WebFetch,
    ];

    /// The name clients and the protocol use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::MathCalculate => "math.calculate",
            Self::MemorySearch => "memory.search",
            Self::MemorySuggest => "memory.suggest",
            Self::RunsReadOutput => "runs.read_output",
            Self::TimeNow => "time.now",
            Self::WebFetch => "web.fetch",
        }
    }

    /// The grade it starts at, the lowest it can be set to. A suggestion is G1 because it
    /// writes only to this machine and a person discards it in one step. A fetch is G2 because
    /// the site sees it, as `action-classification.md` section 1.1 grades anything seen outside
    /// this machine.
    pub const fn floor(self) -> Grade {
        match self {
            Self::MathCalculate | Self::MemorySearch | Self::RunsReadOutput | Self::TimeNow => {
                Grade::G0
            }
            Self::MemorySuggest => Grade::G1,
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
                "The current date and time in UTC, as RFC 3339 text and as seconds since the \
                 Unix epoch. Takes no arguments."
            }
            Self::WebFetch => {
                "Fetches a web page over http or https and returns its readable text, with its \
                 title, the address it ended at after redirects, and its content type. Addresses \
                 on this machine or a private network are refused."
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
        let (properties, required) = match self {
            Self::MathCalculate => (
                json!({ "expression": {
                    "type": "string",
                    "description": "The expression, such as (2 + 3) * 4."
                }}),
                json!(["expression"]),
            ),
            Self::MemorySearch => (
                json!({ "query": {
                    "type": "string",
                    "description": "The words to look for, such as reader audience."
                }}),
                json!(["query"]),
            ),
            Self::MemorySuggest => (
                json!({ "text": {
                    "type": "string",
                    "maxLength": MAX_MEMORY_CHARS,
                    "description": "The fact, in one or two sentences."
                }}),
                json!(["text"]),
            ),
            Self::RunsReadOutput => (
                json!({
                    "run": { "type": "integer", "minimum": 1, "description": "The run's number." },
                    "step": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "One step's position, counting from 0. Leave it out for every step."
                    }
                }),
                json!(["run"]),
            ),
            Self::TimeNow => (json!({}), json!([])),
            Self::WebFetch => (
                json!({
                    "url": { "type": "string", "description": "An absolute http or https address." },
                    "max_bytes": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Read at most this many bytes of the page, when only its start is needed."
                    }
                }),
                json!(["url"]),
            ),
        };
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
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

/// `time.now`.
pub(super) fn time_now(arguments: &Value) -> Result<String, String> {
    let NoArguments {} = arguments_of(Builtin::TimeNow, arguments)?;
    let now = OffsetDateTime::now_utc();
    let utc = now.format(&Rfc3339).map_err(|e| e.to_string())?;
    Ok(json!({ "utc": utc, "unix_seconds": now.unix_timestamp() }).to_string())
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
