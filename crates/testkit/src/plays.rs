//! Playbooks made of Plays, workflows that chain them, and runs of them, for a test that
//! saves one and runs it.

use synevyr_protocol::methods::{
    BoxWork, PlayKind, PlaySpec, PlaybookSpec, RunPlaybookParams, SavePlaybookParams, WorkflowBox,
    WorkflowSpec,
};

use crate::WORKSPACE;

/// A Play of model work called `name`, told `instructions`.
#[must_use]
pub fn model_play(name: &str, instructions: &str) -> PlaySpec {
    PlaySpec {
        name: name.into(),
        kind: PlayKind::Model,
        instructions: instructions.into(),
        automatic: false,
    }
}

/// A Play called `name` that waits for a person's OK.
#[must_use]
pub fn wait_play(name: &str) -> PlaySpec {
    PlaySpec {
        name: name.into(),
        kind: PlayKind::Approval,
        instructions: String::new(),
        automatic: false,
    }
}

/// A save of a new playbook called `name`, told "You work on `name`.", that offers `tools`,
/// such as `web.fetch`, and holds `plays` in order.
#[must_use]
pub fn playbook_of(name: &str, tools: &[&str], plays: Vec<PlaySpec>) -> SavePlaybookParams {
    let playbook = PlaybookSpec {
        name: name.into(),
        description: String::new(),
        category: String::new(),
        instructions: format!("You work on {name}."),
        skills: vec![],
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        preauthorized: vec![],
        model: None,
        plays,
    };
    SavePlaybookParams { playbook, replaces: None, workspace: None }
}

/// A workflow called `name` with a box running each of `playbooks`, given ids from 0 in
/// order and placed at the canvas's corner, and no arrows.
#[must_use]
pub fn workflow_of(name: &str, playbooks: &[&str]) -> WorkflowSpec {
    let boxes = (0..)
        .zip(playbooks)
        .map(|(id, playbook)| WorkflowBox {
            id,
            work: BoxWork::Playbook { playbook: (*playbook).to_owned() },
            x: 0,
            y: 0,
        })
        .collect();
    WorkflowSpec { name: name.into(), description: String::new(), boxes, arrows: vec![] }
}

/// A run of every Play of `playbook` on `input`, with no turn limit, in the workspace
/// [`WORKSPACE`] that [`crate::make_workspace`] makes.
#[must_use]
pub fn run_of(playbook: &str, input: &str) -> RunPlaybookParams {
    RunPlaybookParams {
        playbook: playbook.into(),
        play: None,
        input: input.into(),
        max_turns: None,
        workspace: Some(WORKSPACE),
        automatic: vec![],
    }
}
