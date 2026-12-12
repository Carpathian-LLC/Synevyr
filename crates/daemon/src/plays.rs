//! The Plays of a playbook: the rules `playbook.save` holds them to, and `playbook.run`, which
//! runs a playbook's Plays in order, or one of them, as a run the engine drives.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::Value;
use synevyr_protocol::RpcError;
use synevyr_protocol::methods::{self, PlayKind, PlaySpec, RunPlaybookParams, RunSummary};

use crate::context::{Call, result};
use crate::engine;
use crate::names::named;
use crate::playbooks::{not_found, usable};
use crate::state::{MAX_PLAYS, PlayStart, RunPlan, RunSetup, StepSpec};

/// Starts a run of the playbook's Plays in order, or of the one Play `params` names, with the
/// calling client as its controller, and answers at once. Each Play saved as automatic, or
/// named in `params.automatic`, goes without stopping.
///
/// # Errors
///
/// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook by that name is one the
/// person may use, with `INVALID_PARAMS` at `/play` when it has no Play by that name, at
/// `/automatic/{index}` when a Play named there isn't one of its Plays, at `/playbook` when it
/// has no Plays, and as [`run_setup`] does for the input, turn limit and workspace.
pub async fn run(call: &Call, params: RunPlaybookParams) -> Result<Value, RpcError> {
    usable(&call.shared, "/playbook", &params.playbook).await?;
    let setup = run_setup(call, &params.input, params.max_turns, params.workspace).await?;
    let name = &params.playbook;
    let started = call.shared.store.start_playbook_run(&params, &call.client, setup).await?;
    let (run, steps) = match started {
        PlayStart::Started(run, steps) => (run, steps),
        PlayStart::NoPlaybook => return Err(not_found("/playbook", name)),
        PlayStart::NoPlay => {
            let play = params.play.as_deref().unwrap_or_default();
            return Err(no_play("/play", name, play));
        }
        PlayStart::NoAutomatic(at) => {
            let play = params.automatic.get(at).map(String::as_str).unwrap_or_default();
            return Err(no_play(&format!("/automatic/{at}"), name, play));
        }
        PlayStart::NoPlays => {
            let why = format!("{name} has no Plays to run. Add one first.");
            return Err(RpcError::invalid_field("/playbook", why));
        }
    };
    launch(call, &run, steps, params.input, setup);
    result(methods::PLAYBOOK_RUN, &*run)
}

/// Hands the run just recorded as `run`, with its `steps`, to the engine from its first step.
fn launch(call: &Call, run: &RunSummary, steps: Vec<StepSpec>, input: String, setup: RunSetup) {
    let controller = run.controller.clone();
    let plan = RunPlan { id: run.id, controller, steps, from: 0, input, setup };
    engine::start(&Arc::clone(&call.shared), plan);
}

/// `INVALID_PARAMS` at `field`, which names `play`, a Play the playbook `name` doesn't have.
fn no_play(field: &str, name: &str, play: &str) -> RpcError {
    RpcError::invalid_field(field, format!("{name} has no Play called {play}."))
}

/// The setup of a run with `input`, `max_turns` and `workspace`, or an error at `/input` when
/// the input is blank, at `/max_turns` when the limit is 0 or above [`methods::MAX_TURNS`], at
/// `/workspace` when it names none, since every run works in a workspace, or
/// `WORKSPACE_NOT_FOUND` at `/workspace` when no workspace has the id.
///
/// # Errors
///
/// As above, and when the store can't be read.
pub(crate) async fn run_setup(
    call: &Call,
    input: &str,
    max_turns: Option<u32>,
    workspace: Option<u64>,
) -> Result<RunSetup, RpcError> {
    if input.trim().is_empty() {
        let why = "The run needs an input for the first step to work on.";
        return Err(RpcError::invalid_field("/input", why));
    }
    if max_turns.is_some_and(|turns| turns == 0 || turns > methods::MAX_TURNS) {
        let why = format!("A run takes 1 to {} turns a step.", methods::MAX_TURNS);
        return Err(RpcError::invalid_field("/max_turns", why));
    }
    let Some(workspace) = workspace else {
        let why = "Pick a workspace for the run to work in.";
        return Err(RpcError::invalid_field("/workspace", why));
    };
    crate::workspace_admin::known(&call.shared.store, workspace).await?;
    Ok(RunSetup { max_turns, workspace: Some(workspace) })
}

/// `plays`, the Plays of the playbook `owner`, trimmed, or an error pointing at the first thing
/// wrong with them: more than [`MAX_PLAYS`], two with one name, or instructions a Play's kind
/// doesn't take or needs.
pub(crate) fn checked(owner: &str, plays: Vec<PlaySpec>) -> Result<Vec<PlaySpec>, RpcError> {
    if plays.len() > MAX_PLAYS {
        let why = format!("{owner} has {} Plays. The most is {MAX_PLAYS}.", plays.len());
        return Err(RpcError::invalid_field("/plays", why));
    }
    let mut names = HashSet::new();
    let mut checked = Vec::with_capacity(plays.len());
    for (at, play) in plays.into_iter().enumerate() {
        let play = checked_play(at, &play)?;
        if !names.insert(play.name.clone()) {
            let why = format!("Two Plays are called {}. Give each its own name.", play.name);
            return Err(RpcError::invalid_field(&format!("/plays/{at}/name"), why));
        }
        checked.push(play);
    }
    Ok(checked)
}

/// The Play at index `at`, trimmed, or an error pointing at its field under `/plays/{at}`.
fn checked_play(at: usize, play: &PlaySpec) -> Result<PlaySpec, RpcError> {
    let field = |key: &str| format!("/plays/{at}/{key}");
    let name = named(&play.name, "Every Play")
        .map_err(|why| RpcError::invalid_field(&field("name"), why))?;
    let instructions = play.instructions.trim().to_owned();
    let wrong = match (play.kind, instructions.is_empty()) {
        (PlayKind::Model, true) => Some("needs instructions for the model."),
        (PlayKind::Approval, false) => Some("takes no instructions."),
        (PlayKind::Model, false) | (PlayKind::Approval, true) | (PlayKind::Review, _) => None,
    };
    if let Some(why) = wrong {
        return Err(RpcError::invalid_field(&field("instructions"), format!("{name} {why}")));
    }
    Ok(PlaySpec { name, kind: play.kind, instructions, automatic: play.automatic })
}
