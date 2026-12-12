//! The tools built into the daemon: what each is called, what it takes, the grade it starts
//! at, and how it runs. Each one's result is JSON or plain text the model reads. The first fourteen
//! are listed here; later ones come in families, each in its own module.

mod described;
mod schema;
#[cfg(test)]
mod tests;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use synevyr_protocol::methods::{Grade, RunInfo};

use super::clock::ClockTool;
use super::math;
use super::playbook::PlaybookTool;
use super::skill::SkillTool;
use super::text::TextTool;
use super::web_fetch::{self, FetchRequest, MAX_TEXT_CHARS, WebClient};
use crate::cut::cap_chars;
use crate::state::Store;

/// The most characters of output a built-in tool returns, the same as a fetched page's text,
/// so none can fill a model's context.
pub(super) const MAX_OUTPUT_CHARS: usize = MAX_TEXT_CHARS;

/// A tool built into the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// A clock tool, such as `time.convert`.
    Clock(ClockTool),
    /// A playbook tool, such as `playbook.create`.
    Playbook(PlaybookTool),
    /// A skill tool, such as `skill.create`.
    Skill(SkillTool),
    /// A text tool, such as `text.diff`.
    Text(TextTool),
    /// `code.run`.
    CodeRun,
    /// `command.run`.
    CommandRun,
    /// `math.calculate`.
    MathCalculate,
    /// `memory.edit`.
    MemoryEdit,
    /// `memory.save`.
    MemorySave,
    /// `memory.search`.
    MemorySearch,
    /// `memory.suggest`.
    MemorySuggest,
    /// `runs.list`.
    RunsList,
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
    /// The first fourteen tools, which no family holds.
    const FIRST: [Self; 14] = [
        Self::CodeRun,
        Self::CommandRun,
        Self::MathCalculate,
        Self::MemoryEdit,
        Self::MemorySave,
        Self::MemorySearch,
        Self::MemorySuggest,
        Self::RunsList,
        Self::RunsReadOutput,
        Self::TimeNow,
        Self::WebFetch,
        Self::WorkspaceList,
        Self::WorkspaceRead,
        Self::WorkspaceWrite,
    ];

    /// Every tool, by name.
    pub fn all() -> Vec<Self> {
        let mut all: Vec<Self> = Self::FIRST.into_iter().collect();
        all.extend(ClockTool::ALL.map(Self::Clock));
        all.extend(PlaybookTool::ALL.map(Self::Playbook));
        all.extend(SkillTool::ALL.map(Self::Skill));
        all.extend(TextTool::ALL.map(Self::Text));
        all.sort_unstable_by_key(|tool| tool.name());
        all
    }

    /// The name clients and the protocol use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clock(tool) => tool.name(),
            Self::Playbook(tool) => tool.name(),
            Self::Skill(tool) => tool.name(),
            Self::Text(tool) => tool.name(),
            Self::CodeRun => "code.run",
            Self::CommandRun => "command.run",
            Self::MathCalculate => "math.calculate",
            Self::MemoryEdit => "memory.edit",
            Self::MemorySave => "memory.save",
            Self::MemorySearch => "memory.search",
            Self::MemorySuggest => "memory.suggest",
            Self::RunsList => "runs.list",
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
    /// which a person discards in one step, and code runs with no network. A fetch and a
    /// command are G2 because a site sees them, as `action-classification.md` section 1.1
    /// grades anything seen outside this machine.
    pub const fn floor(self) -> Grade {
        match self {
            Self::Playbook(tool) => tool.floor(),
            Self::Skill(tool) => tool.floor(),
            Self::Clock(_)
            | Self::Text(_)
            | Self::MathCalculate
            | Self::MemorySearch
            | Self::RunsList
            | Self::RunsReadOutput
            | Self::TimeNow
            | Self::WorkspaceList
            | Self::WorkspaceRead => Grade::G0,
            Self::CodeRun
            | Self::MemoryEdit
            | Self::MemorySave
            | Self::MemorySuggest
            | Self::WorkspaceWrite => Grade::G1,
            Self::CommandRun | Self::WebFetch => Grade::G2,
        }
    }

    /// What it does, in the words a model reads to decide when to call it.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Clock(tool) => tool.description(),
            Self::Playbook(tool) => tool.description(),
            Self::Skill(tool) => tool.description(),
            Self::Text(tool) => tool.description(),
            Self::CodeRun => described::CODE_RUN,
            Self::CommandRun => described::COMMAND_RUN,
            Self::MathCalculate => described::MATH_CALCULATE,
            Self::MemoryEdit => described::MEMORY_EDIT,
            Self::MemorySave => described::MEMORY_SAVE,
            Self::MemorySearch => described::MEMORY_SEARCH,
            Self::MemorySuggest => described::MEMORY_SUGGEST,
            Self::RunsList => described::RUNS_LIST,
            Self::RunsReadOutput => described::RUNS_READ_OUTPUT,
            Self::TimeNow => described::TIME_NOW,
            Self::WebFetch => described::WEB_FETCH,
            Self::WorkspaceList => described::WORKSPACE_LIST,
            Self::WorkspaceRead => described::WORKSPACE_READ,
            Self::WorkspaceWrite => described::WORKSPACE_WRITE,
        }
    }

    /// The category whose level a person needs to use it, or `None` when anyone may.
    pub const fn category(self) -> Option<&'static str> {
        match self {
            Self::Clock(_)
            | Self::Playbook(_)
            | Self::Skill(_)
            | Self::Text(_)
            | Self::CodeRun
            | Self::CommandRun
            | Self::MathCalculate
            | Self::MemoryEdit
            | Self::MemorySave
            | Self::MemorySearch
            | Self::MemorySuggest
            | Self::RunsList
            | Self::RunsReadOutput
            | Self::TimeNow
            | Self::WebFetch
            | Self::WorkspaceList
            | Self::WorkspaceRead
            | Self::WorkspaceWrite => None,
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
        Self::all().into_iter().find(|tool| tool.name() == name || tool.model_name() == name)
    }

    /// The JSON Schema its arguments follow.
    pub fn input_schema(self) -> Value {
        schema::input_schema(self)
    }
}

/// A string property described by `description`, as a tool's schema lists it.
pub(super) fn string(description: &str) -> Value {
    json!({ "type": "string", "description": description })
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
        "playbook": summary.playbook,
        "status": summary.status,
        "error": summary.error,
        "steps": steps,
        "truncated": truncated
    })
}

/// `web.fetch`. An error page, or a site that can't be found or reached, is an answer about
/// the site, so it comes back as one for the model to note. Only a fetch Synevyr refuses to
/// send fails. Dropping the future stops the fetch.
pub(super) async fn web_fetch(client: &WebClient, arguments: &Value) -> Result<String, String> {
    let Fetch { url, max_bytes } = arguments_of(Builtin::WebFetch, arguments)?;
    let request = FetchRequest { url: url.clone(), max_bytes };
    let fetched = match web_fetch::fetch(client, &request).await {
        Ok(fetched) => fetched,
        Err(error) if error.is_finding() => {
            let what_happened = error.to_string();
            let unreached = json!({ "url": url, "reached": false, "what_happened": what_happened });
            return Ok(unreached.to_string());
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut page = json!({
        "final_url": fetched.final_url,
        "status": fetched.status,
        "content_type": fetched.content_type,
        "title": fetched.title,
        "text": fetched.text,
        "description": fetched.description,
        "truncated": fetched.truncated,
        "bytes_read": fetched.bytes_read
    });
    if let Some(note) = web_fetch::status_note(fetched.status) {
        page["note"] = Value::String(note);
    }
    Ok(page.to_string())
}
