use synevyr_protocol::methods::{
    GoalCheck, GoalVerdict, PlayText, PlaybookText, Role, RunInfo, RunStatus, RunStepInfo,
    RunSummary, StepKind, StepStatus,
};

use super::{MAX_RECORD_CHARS, Reviewed, review_request, suggestion};

fn was() -> PlaybookText {
    PlaybookText {
        description: "Edits text.".into(),
        instructions: "Be an editor.".into(),
        skills: vec!["Plain language".into()],
        plays: vec![PlayText { name: "Draft".into(), instructions: "Write a draft.".into() }],
    }
}

fn run_with(step: RunStepInfo) -> RunInfo {
    let summary = RunSummary {
        id: 3,
        playbook: "Edit".into(),
        workflow: None,
        play: None,
        controller: "console".into(),
        status: RunStatus::Failed,
        error: Some("Draft: too long".into()),
        started_at: 0,
        finished_at: Some(1),
        steps_done: 0,
        steps_total: 1,
    };
    RunInfo { summary, input: "the input".into(), steps: vec![step] }
}

fn step() -> RunStepInfo {
    RunStepInfo {
        name: "Draft".into(),
        kind: StepKind::Model,
        requested_model: None,
        status: StepStatus::Failed,
        provider: None,
        model: None,
        output: "x".repeat(MAX_RECORD_CHARS + 50),
        error: Some("too long".into()),
        started_at: None,
        finished_at: None,
        calls: Vec::new(),
        playbook: Some("Editor".into()),
        goal_check: Some(GoalCheck { verdict: GoalVerdict::NotMet, reason: "It rambles.".into() }),
        automatic: false,
        run: None,
        workflow_box: None,
    }
}

#[test]
fn suggestion_of_a_fenced_reply_reads_the_changed_parts_and_the_reason() {
    let reply = "```json\n{\"reason\": \"Tighter.\", \"instructions\": \"Be brief.\"}\n```";
    let (change, reason) = suggestion(reply, &was()).unwrap();
    assert_eq!(change.instructions.as_deref(), Some("Be brief."));
    assert_eq!((change.description, change.skills), (None, None));
    assert_eq!(reason, "Tighter.");
}

#[test]
fn suggestion_naming_tools_or_a_grade_is_refused() {
    for widened in [
        "{\"reason\": \"More reach.\", \"tools\": [\"web.fetch\"]}",
        "{\"reason\": \"Faster.\", \"preauthorized\": [\"web.fetch\"]}",
        "{\"reason\": \"Lower.\", \"grade\": \"G0\"}",
        "{\"reason\": \"Smarter.\", \"model\": \"p/big\"}",
    ] {
        assert!(suggestion(widened, &was()).is_err(), "{widened}");
    }
}

#[test]
fn suggestion_repeating_a_part_as_it_is_leaves_it_out() {
    let reply = "{\"reason\": \"Same.\", \"description\": \"Edits text.\", \
                 \"skills\": [\"Plain language\"]}";
    let (change, _) = suggestion(reply, &was()).unwrap();
    assert_eq!((change.description, change.skills), (None, None));
}

#[test]
fn suggestion_of_new_play_instructions_keeps_each_changed_play_once() {
    let reply = "{\"reason\": \"Shorter drafts.\", \"plays\": [\
                 {\"name\": \"Draft\", \"instructions\": \"Write a draft.\"},\
                 {\"name\": \"Draft\", \"instructions\": \" Write a short draft. \"}]}";
    let (change, _) = suggestion(reply, &was()).unwrap();
    let draft = PlayText { name: "Draft".into(), instructions: "Write a short draft.".into() };
    assert_eq!(change.plays, vec![draft]);
}

#[test]
fn suggestion_naming_a_play_the_playbook_lacks_is_refused() {
    let reply = "{\"reason\": \"More.\", \
                 \"plays\": [{\"name\": \"Polish\", \"instructions\": \"Polish.\"}]}";
    let refused = suggestion(reply, &was()).unwrap_err();
    assert!(refused.contains("Polish"), "{refused}");
}

#[test]
fn suggestion_repeating_a_play_as_it_is_leaves_it_out() {
    let reply = "{\"reason\": \"Same.\", \
                 \"plays\": [{\"name\": \"Draft\", \"instructions\": \"Write a draft.\"}]}";
    assert_eq!(suggestion(reply, &was()).unwrap().0.plays, Vec::new());
}

#[test]
fn suggestion_without_a_reason_or_as_prose_is_refused() {
    assert!(suggestion("{\"reason\": \"  \", \"instructions\": \"Be brief.\"}", &was()).is_err());
    assert!(suggestion("I'd make it shorter.", &was()).is_err());
}

#[test]
fn review_request_holds_the_playbook_and_the_runs_record_cut_to_size() {
    let text = was();
    let saved_skills = vec!["Plain language".to_owned(), "Source checking".to_owned()];
    let run = run_with(step());
    let reviewed = Reviewed {
        name: "Editor",
        text: &text,
        saved_skills: &saved_skills,
        run: Some(&run),
        focus: "",
    };
    let request = review_request(&reviewed);
    let roles: Vec<Role> = request.iter().map(|said| said.role).collect();
    assert_eq!(roles, vec![Role::System, Role::User]);
    let asked = &request.last().unwrap().content;
    let parts = ["Be an editor.", "Source checking", "1. Draft:\nWrite a draft.", "the input"];
    for part in parts.into_iter().chain(["too long", "It rambles."]) {
        assert!(asked.contains(part), "{part} missing from {asked}");
    }
    assert!(asked.contains("[cut]"), "a long output is cut");
    assert!(!asked.contains(&"x".repeat(MAX_RECORD_CHARS + 1)));
}
