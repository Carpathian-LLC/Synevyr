//! The JSON Schema each built-in tool's arguments follow, as a model is offered it.

use serde_json::{Value, json};
use synevyr_protocol::methods::MAX_MEMORY_CHARS;

use super::Builtin;
use crate::tools::code::MAX_SECONDS;
use crate::tools::command;

/// `tool`'s schema: a closed object with its properties and the ones it requires.
pub(super) fn input_schema(tool: Builtin) -> Value {
    let (properties, required) = match tool {
        Builtin::Clock(clock) => clock.schema(),
        Builtin::Playbook(playbook) => playbook.schema(),
        Builtin::Skill(skill) => skill.schema(),
        Builtin::Text(text) => text.schema(),
        Builtin::CodeRun => code_run_properties(),
        Builtin::CommandRun => command_run_properties(),
        Builtin::MathCalculate => one_text("expression", "The expression, such as (2 + 3) * 4."),
        Builtin::MemorySearch => {
            one_text("query", "The words to look for, such as reader audience.")
        }
        Builtin::MemorySave | Builtin::MemorySuggest => (
            json!({ "text": {
                "type": "string",
                "maxLength": MAX_MEMORY_CHARS,
                "description": "The fact, in one or two sentences."
            }}),
            json!(["text"]),
        ),
        Builtin::MemoryEdit => (
            json!({
                "old": {
                    "type": "string",
                    "description": "The memory's text as memory_search returned it."
                },
                "text": {
                    "type": "string",
                    "maxLength": MAX_MEMORY_CHARS,
                    "description": "The new text, in one or two sentences."
                }
            }),
            json!(["old", "text"]),
        ),
        Builtin::RunsList => (
            json!({ "playbook": {
                "type": "string",
                "description": "Only this playbook's runs. Leave it out for every run."
            }}),
            json!([]),
        ),
        Builtin::RunsReadOutput => (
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
        Builtin::TimeNow | Builtin::WorkspaceList => (json!({}), json!([])),
        Builtin::WebFetch => (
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
        Builtin::WorkspaceRead => (json!({ "path": workspace_path() }), json!(["path"])),
        Builtin::WorkspaceWrite => workspace_write_properties(),
    };
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

/// The properties and required list of a tool that takes one text, `name`, said by `described`.
fn one_text(name: &str, described: &str) -> (Value, Value) {
    (json!({ name: { "type": "string", "description": described } }), json!([name]))
}

/// `code.run`'s properties, of which a call gives `code` or `path`.
fn code_run_properties() -> (Value, Value) {
    let properties = json!({
        "code": {
            "type": "string",
            "description": "Python source to run, as with python -c. Leave it out when giving path."
        },
        "path": {
            "type": "string",
            "description": "A .py file in the workspace to run, such as scripts/report.py. Leave it out when giving code."
        },
        "timeout_seconds": {
            "type": "integer",
            "minimum": 1,
            "maximum": MAX_SECONDS,
            "description": "Stop the run after this many seconds. 30 unless given."
        }
    });
    (properties, json!([]))
}

/// `command.run`'s properties, of which only `program` is required.
fn command_run_properties() -> (Value, Value) {
    let properties = json!({
        "program": {
            "type": "string",
            "description": "The program to run, by name or path, such as nmap."
        },
        "args": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Its arguments, one per item, such as [\"-sV\", \"scanme.nmap.org\"]."
        },
        "timeout_seconds": {
            "type": "integer",
            "minimum": 1,
            "maximum": command::MAX_SECONDS,
            "description": "Stop it after this many seconds. 60 unless given."
        }
    });
    (properties, json!(["program"]))
}

/// `workspace.write`'s properties, both required.
fn workspace_write_properties() -> (Value, Value) {
    let properties = json!({
        "path": workspace_path(),
        "text": { "type": "string", "description": "What the file holds once written." }
    });
    (properties, json!(["path", "text"]))
}

/// A path in the workspace.
fn workspace_path() -> Value {
    json!({
        "type": "string",
        "description": "The file's path in the workspace, with / between folders, such as notes/plan.md."
    })
}
