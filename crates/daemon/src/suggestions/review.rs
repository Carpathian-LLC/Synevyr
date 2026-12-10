//! What a model reviewing a playbook is asked, and how its reply is read. The reply may
//! change the description, the instructions and the skills only: any other part it names,
//! such as tools, pre-authorizations, grades or the model, makes it no suggestion at all.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use serde::Deserialize;
use synevyr_protocol::methods::{
    ChatMessage, GoalVerdict, PlaybookChange, PlaybookText, Role, RunInfo, RunStepInfo,
};

use crate::cut::cap_chars;

/// What the reviewing model is told, ahead of the playbook and the run.
const REVIEWER: &str = "You review a playbook: the instructions a model follows in a chat or a \
     workflow step. Suggest changes that would help the model do the work better, from the \
     playbook and, when one is given, the record of a run that used it. You may change only the \
     description, the instructions, and which of the saved skills it includes. You can't change \
     its tools, which tools run without asking, any grade, or its model, so never suggest that. \
     Answer with one JSON object and nothing else: {\"reason\": string, \"description\": string, \
     \"instructions\": string, \"skills\": [string]}. Leave out each part you would keep as it \
     is. Each skill must be one of the saved skills listed. The reason says what you would change \
     and why, in two or three sentences.";
/// How many characters of any one text from the run, such as an output or a call's result,
/// the model reads.
const MAX_RECORD_CHARS: usize = 2_000;
/// How many of a step's tool calls the model reads, from the first.
const MAX_CALLS_A_STEP: usize = 20;
/// Written in place of a list with nothing in it.
const NONE_LISTED: &str = "(none)";

/// A suggestion as the model writes it. A field the playbook can't take refuses the reply.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    reason: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    skills: Option<Vec<String>>,
}

/// The playbook to review, as the model reads it.
pub struct Reviewed<'a> {
    /// The playbook's name.
    pub name: &'a str,
    /// Its parts a suggestion may change.
    pub text: &'a PlaybookText,
    /// Every saved skill, by name.
    pub saved_skills: &'a [String],
    /// A finished run that used it, if the person picked one.
    pub run: Option<&'a RunInfo>,
}

/// The messages that ask a model to review `reviewed`.
pub fn review_request(reviewed: &Reviewed<'_>) -> Vec<ChatMessage> {
    let mut asked = String::new();
    let text = reviewed.text;
    let skills =
        |names: &[String]| if names.is_empty() { NONE_LISTED.to_owned() } else { names.join(", ") };
    let _ = write!(
        asked,
        "Playbook: {}\nDescription: {}\nInstructions:\n{}\n\nSkills it includes: {}\n\
         Saved skills: {}\n",
        reviewed.name,
        text.description,
        text.instructions,
        skills(&text.skills),
        skills(reviewed.saved_skills),
    );
    if let Some(run) = reviewed.run {
        write_run(&mut asked, run);
    }
    let said = |role, content: String| ChatMessage { role, content, echo: None };
    vec![said(Role::System, REVIEWER.to_owned()), said(Role::User, asked)]
}

/// The change and the reason the model's `reply` suggests, with each part that would stay as
/// `was` holds it left out. Fails with why when the reply isn't a suggestion the playbook can
/// take.
pub fn suggestion(reply: &str, was: &PlaybookText) -> Result<(PlaybookChange, String), String> {
    let body = reply.trim();
    let body = body.strip_prefix("```json").or_else(|| body.strip_prefix("```")).unwrap_or(body);
    let body = body.strip_suffix("```").unwrap_or(body).trim();
    let written: Written = serde_json::from_str(body).map_err(|error| error.to_string())?;
    let reason = written.reason.trim().to_owned();
    if reason.is_empty() {
        return Err("it gave no reason".to_owned());
    }
    let changed = |new: Option<String>, old: &str| new.filter(|new| new.trim() != old.trim());
    let skills = written.skills.filter(|skills| *skills != was.skills);
    let change = PlaybookChange {
        description: changed(written.description, &was.description),
        instructions: changed(written.instructions, &was.instructions),
        skills,
    };
    Ok((change, reason))
}

fn write_run(asked: &mut String, run: &RunInfo) {
    let summary = &run.summary;
    let _ = write!(
        asked,
        "\nRun {} of the workflow {}, which ended {:?}.\nIts input:\n{}\n",
        summary.id,
        summary.workflow,
        summary.status,
        capped(&run.input),
    );
    if let Some(error) = &summary.error {
        let _ = writeln!(asked, "Why it ended: {}", capped(error));
    }
    for (number, step) in (1_u32..).zip(&run.steps) {
        write_step(asked, number, step);
    }
}

fn write_step(asked: &mut String, number: u32, step: &RunStepInfo) {
    let playbook = step.playbook.as_deref().unwrap_or(NONE_LISTED);
    let _ = write!(
        asked,
        "\nStep {number}, {} (playbook {playbook}), {:?}.\nOutput:\n{}\n",
        step.name,
        step.status,
        capped(&step.output),
    );
    if let Some(error) = &step.error {
        let _ = writeln!(asked, "Error: {}", capped(error));
    }
    if let Some(check) = &step.goal_check {
        let verdict = match check.verdict {
            GoalVerdict::Met => "met",
            GoalVerdict::NotMet => "not met",
            GoalVerdict::Unchecked => "couldn't check",
        };
        let reason = capped(&check.reason);
        let _ = writeln!(asked, "A second model's goal check: {verdict}. {reason}");
    }
    for call in step.calls.iter().take(MAX_CALLS_A_STEP) {
        let result = call.result.as_deref().unwrap_or_default();
        let _ = writeln!(
            asked,
            "Called {} with {}: {:?}. {}",
            call.tool,
            capped(&call.arguments.to_string()),
            call.status,
            capped(result),
        );
    }
}

fn capped(text: &str) -> String {
    let (kept, cut) = cap_chars(text.to_owned(), MAX_RECORD_CHARS);
    if cut { format!("{kept} [cut]") } else { kept }
}
