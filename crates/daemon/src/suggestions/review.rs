//! What a model reviewing a playbook is asked, and how its reply is read. The reply may
//! change the description, the instructions, the skills and the instructions of the Plays
//! already there only: any other part it names, such as tools, pre-authorizations, grades, the
//! model or a Play it doesn't have, makes it no suggestion at all.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use serde::Deserialize;
use synevyr_protocol::methods::{
    ChatMessage, GoalVerdict, PlayText, PlaybookChange, PlaybookText, Role, RunInfo, RunStepInfo,
};

use crate::cut::cap_chars;

/// What the reviewing model is told, ahead of the playbook and the run.
const REVIEWER: &str = "You review a playbook: the instructions a model follows in a chat or a \
     Play. Suggest changes that would help the model do the work better, from the \
     playbook and, when one is given, the record of a run that used it. You may change only the \
     description, the instructions, which of the saved skills it includes, and the instructions \
     of its Plays. You can't change its tools, which tools run without asking, any grade, its \
     model, or which Plays it has, so never suggest that. Answer with one JSON object and nothing \
     else: {\"reason\": string, \"description\": string, \"instructions\": string, \
     \"skills\": [string], \"plays\": [{\"name\": string, \"instructions\": string}]}. Leave out \
     each part you would keep as it is, and each Play you would keep. Each skill must be one of \
     the saved skills listed, and each Play one of the Plays listed, by its name. The reason says \
     what you would change and why, in two or three sentences.";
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
    #[serde(default)]
    plays: Vec<PlayText>,
}

/// The playbook to review, as the model reads it.
pub struct Reviewed<'a> {
    /// The playbook's name.
    pub name: &'a str,
    /// Its parts a suggestion may change.
    pub text: &'a PlaybookText,
    /// Every saved skill, by name.
    pub saved_skills: &'a [String],
    /// A run that used it: a finished one the person picked, or the run a review step is in.
    pub run: Option<&'a RunInfo>,
    /// What the person asked the review to look at. Empty when they didn't say.
    pub focus: &'a str,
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
    write_plays(&mut asked, &text.plays);
    if let Some(run) = reviewed.run {
        write_run(&mut asked, run);
    }
    let focus = reviewed.focus.trim();
    if !focus.is_empty() {
        let _ = write!(asked, "\nWhat the person wants you to look at:\n{focus}\n");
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
        plays: changed_plays(written.plays, &was.plays)?,
    };
    Ok((change, reason))
}

/// The Plays in `written` whose instructions differ from `was`, each once. Fails with why when
/// one names a Play `was` doesn't hold, such as an approval or one the model made up.
fn changed_plays(written: Vec<PlayText>, was: &[PlayText]) -> Result<Vec<PlayText>, String> {
    let mut plays: Vec<PlayText> = Vec::new();
    for play in written {
        let Some(old) = was.iter().find(|old| old.name == play.name) else {
            return Err(format!("it names no Play called {}", play.name));
        };
        let new = play.instructions.trim();
        if new.is_empty() || new == old.instructions.trim() {
            continue;
        }
        plays.retain(|kept| kept.name != play.name);
        plays.push(PlayText { name: play.name, instructions: new.to_owned() });
    }
    Ok(plays)
}

/// The playbook's model and review Plays, in order, with their instructions.
fn write_plays(asked: &mut String, plays: &[PlayText]) {
    if plays.is_empty() {
        return;
    }
    let _ = write!(asked, "\nPlays, in order:\n");
    for (number, play) in (1_u32..).zip(plays) {
        let _ = write!(asked, "{number}. {}:\n{}\n", play.name, capped(&play.instructions));
    }
}

fn write_run(asked: &mut String, run: &RunInfo) {
    let summary = &run.summary;
    let state = if summary.finished_at.is_some() {
        format!("which ended {:?}", summary.status)
    } else {
        "which is still going".to_owned()
    };
    let _ = write!(
        asked,
        "\nRun {} of the playbook {}, {state}.\nIts input:\n{}\n",
        summary.id,
        summary.playbook,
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
