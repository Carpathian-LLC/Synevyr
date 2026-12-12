//! Conformance: `playbook.suggest`, `suggestion.list`, `suggestion.keep` and
//! `suggestion.discard`. A model reviews a playbook, and a finished run that used it, and its
//! suggestion waits until a person keeps or discards it.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    PlayKind, PlaySpec, PlaybookChange, PlaybookInfo, PlaybookSpec, RunStatus, SavePlaybookParams,
    SaveSkillParams, SkillSpec, StepKind, SuggestParams, SuggestionInfo,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, at, code, connected_daemon, model_play, playbook_of, refusal,
    run_of, tools_offered, watched,
};

/// The playbook every test reviews.
const PLAYBOOK: &str = "Analyst";

/// The instructions it starts with.
const INSTRUCTIONS: &str = "Show your working.";

/// The instructions the model suggests.
const BETTER: &str = "Show your working, then check the sum a second way.";

/// What the model says the run's step wrote.
const DRAFT: &str = "The total is 42.";

fn analyst() -> PlaybookSpec {
    PlaybookSpec {
        name: PLAYBOOK.into(),
        description: "Works out sums".into(),
        category: "Data".into(),
        instructions: INSTRUCTIONS.into(),
        skills: vec![],
        tools: vec!["math.calculate".into()],
        preauthorized: vec!["math.calculate".into()],
        model: None,
        plays: vec![sum()],
    }
}

/// A reply the reviewing model writes.
fn written(suggestion: &Value) -> Reply {
    Reply::Text(vec![suggestion.to_string()])
}

/// Asks for a suggestion on the playbook, with run `run` when there is one.
fn asked(run: Option<u64>) -> SuggestParams {
    SuggestParams { playbook: PLAYBOOK.into(), run, model: None }
}

/// A daemon with the playbook saved, whose model answers a review with `review`.
async fn reviewing(review: &Value) -> (TestDaemon, Client, FakeProvider) {
    let draft = Reply::Text(vec![DRAFT.into()]);
    let (daemon, mut client, fake) = connected_daemon(&["m1"], draft).await;
    client
        .save_playbook(&SavePlaybookParams { playbook: analyst(), replaces: None, workspace: None })
        .await
        .unwrap();
    fake.without_tools(written(review));
    (daemon, client, fake)
}

/// The playbook as the daemon holds it.
async fn saved(client: &mut Client) -> PlaybookInfo {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    playbooks.into_iter().find(|info| info.playbook.name == PLAYBOOK).unwrap()
}

/// The one Play each playbook here holds.
fn sum() -> PlaySpec {
    model_play("Sum", "Add them up.")
}

/// Starts a run of the playbook, or of a playbook called sums that doesn't use it when
/// `of_the_playbook` is false.
async fn started_run(client: &mut Client, of_the_playbook: bool) -> u64 {
    let playbook = if of_the_playbook {
        PLAYBOOK
    } else {
        client.save_playbook(&playbook_of("sums", &[], vec![sum()])).await.unwrap();
        "sums"
    };
    client.run_playbook(&run_of(playbook, "6 * 7")).await.unwrap().id
}

/// [`started_run`], watched until it finishes.
async fn finished_run(client: &mut Client, of_the_playbook: bool) -> u64 {
    let run = started_run(client, of_the_playbook).await;
    watched(client, run).await.summary.id
}

/// A suggestion recorded for the playbook as it stands now.
async fn suggested(client: &mut Client) -> SuggestionInfo {
    client.suggest(&asked(None), pending()).await.unwrap()
}

#[tokio::test]
async fn playbook_suggest_records_a_change_that_waits_and_keep_applies_only_that_change() {
    let review = json!({ "reason": "It never checks its sums.", "instructions": BETTER });
    let (_daemon, mut client, fake) = reviewing(&review).await;
    let suggestion = suggested(&mut client).await;
    let change = PlaybookChange { instructions: Some(BETTER.into()), ..PlaybookChange::default() };
    assert_eq!(suggestion.change, change);
    assert_eq!(suggestion.was.instructions, INSTRUCTIONS);
    assert_eq!(suggestion.reason, "It never checks its sums.");
    let asked = fake.completions().pop().unwrap();
    assert!(tools_offered(&asked).is_empty(), "the review offered tools: {asked}");
    assert_eq!(saved(&mut client).await.playbook.instructions, INSTRUCTIONS, "applied unasked");
    let listed = client.suggestions(Some(PLAYBOOK)).await.unwrap().suggestions;
    assert_eq!(listed, std::slice::from_ref(&suggestion));
    let kept = client.keep_suggestion(suggestion.id).await.unwrap();
    assert_eq!(kept.playbook.instructions, BETTER);
    assert_eq!(kept.playbook.tools, analyst().tools);
    assert_eq!(kept.playbook.preauthorized, analyst().preauthorized);
    assert_eq!(saved(&mut client).await, kept);
    assert_eq!(client.suggestions(None).await.unwrap().suggestions, []);
}

#[tokio::test]
async fn playbook_suggest_with_a_finished_run_shows_the_model_that_runs_record() {
    let review = json!({ "reason": "The run gave no working.", "description": "Sums, checked" });
    let (_daemon, mut client, fake) = reviewing(&review).await;
    let run = finished_run(&mut client, true).await;
    let suggestion = client.suggest(&asked(Some(run)), pending()).await.unwrap();
    assert_eq!(suggestion.run, Some(run));
    assert_eq!(suggestion.change.description.as_deref(), Some("Sums, checked"));
    let asked = fake.completions().pop().unwrap().to_string();
    for part in [INSTRUCTIONS, DRAFT, "6 * 7"] {
        assert!(asked.contains(part), "the review left out {part}: {asked}");
    }
}

#[tokio::test]
async fn suggestion_discard_deletes_it_and_leaves_the_playbook_as_it_was() {
    let review = json!({ "reason": "Shorter.", "description": "Sums" });
    let (_daemon, mut client, _fake) = reviewing(&review).await;
    let suggestion = suggested(&mut client).await;
    client.discard_suggestion(suggestion.id).await.unwrap();
    assert_eq!(client.suggestions(Some(PLAYBOOK)).await.unwrap().suggestions, []);
    assert_eq!(saved(&mut client).await.playbook, analyst());
}

#[tokio::test]
async fn playbook_suggest_for_a_playbook_no_one_saved_is_refused() {
    let (_daemon, mut client, _fake) = reviewing(&json!({ "reason": "unused" })).await;
    let params = SuggestParams { playbook: "Nobody".into(), run: None, model: None };
    let refused = refusal(client.suggest(&params, pending()).await);
    assert_eq!(refused, at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook"));
}

#[tokio::test]
async fn playbook_suggest_naming_a_run_no_one_started_is_refused() {
    let (_daemon, mut client, _fake) = reviewing(&json!({ "reason": "unused" })).await;
    let refused = code(client.suggest(&asked(Some(99)), pending()).await);
    assert_eq!(refused, ErrorCode::RUN_NOT_FOUND);
}

#[tokio::test]
async fn playbook_suggest_naming_a_run_that_didnt_use_the_playbook_is_refused() {
    let (_daemon, mut client, fake) = reviewing(&json!({ "reason": "unused" })).await;
    let run = finished_run(&mut client, false).await;
    let refused = refusal(client.suggest(&asked(Some(run)), pending()).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/run"));
    assert_eq!(fake.completions().len(), 1, "only the run's step asked the model");
}

#[tokio::test]
async fn playbook_suggest_naming_a_run_still_going_is_refused() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::Hold(Vec::new())).await;
    client
        .save_playbook(&SavePlaybookParams { playbook: analyst(), replaces: None, workspace: None })
        .await
        .unwrap();
    let run = started_run(&mut client, true).await;
    fake.reply_held().await;
    let refused = refusal(client.suggest(&asked(Some(run)), pending()).await);
    assert_eq!(refused, at(ErrorCode::INVALID_PARAMS, "/run"));
}

#[tokio::test]
async fn playbook_suggest_naming_tools_or_a_grade_is_refused_and_records_nothing() {
    let review = json!({ "reason": "It needs the web.", "tools": ["web.fetch"] });
    let (_daemon, mut client, _fake) = reviewing(&review).await;
    let refused = code(client.suggest(&asked(None), pending()).await);
    assert_eq!(refused, ErrorCode::PROVIDER_FAILED);
    assert_eq!(client.suggestions(None).await.unwrap().suggestions, []);
    assert_eq!(saved(&mut client).await.playbook, analyst());
}

#[tokio::test]
async fn playbook_suggest_naming_a_skill_no_one_saved_is_refused() {
    let review = json!({ "reason": "It needs a checklist.", "skills": ["Checklist"] });
    let (_daemon, mut client, _fake) = reviewing(&review).await;
    let refused = code(client.suggest(&asked(None), pending()).await);
    assert_eq!(refused, ErrorCode::PROVIDER_FAILED);
}

#[tokio::test]
async fn playbook_suggest_without_a_model_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    client
        .save_playbook(&SavePlaybookParams { playbook: analyst(), replaces: None, workspace: None })
        .await
        .unwrap();
    let refused = code(client.suggest(&asked(None), pending()).await);
    assert_eq!(refused, ErrorCode::NO_PROVIDER);
}

#[tokio::test]
async fn playbook_suggest_cancelled_while_the_model_answers_stops_and_records_nothing() {
    let (_daemon, mut client, fake) = reviewing(&json!({ "reason": "unused" })).await;
    fake.without_tools(Reply::Hold(Vec::new()));
    let refused = code(client.suggest(&asked(None), fake.reply_held()).await);
    assert_eq!(refused, ErrorCode::CANCELLED);
    fake.hung_up().await;
    assert_eq!(client.suggestions(None).await.unwrap().suggestions, []);
}

#[tokio::test]
async fn suggestion_list_for_a_playbook_no_one_saved_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let refused = refusal(client.suggestions(Some("Nobody")).await);
    assert_eq!(refused, at(ErrorCode::PLAYBOOK_NOT_FOUND, "/playbook"));
}

#[tokio::test]
async fn suggestion_keep_or_discard_of_an_id_no_suggestion_has_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let kept = refusal(client.keep_suggestion(7).await);
    assert_eq!(kept, at(ErrorCode::SUGGESTION_NOT_FOUND, "/id"));
    let discarded = refusal(client.discard_suggestion(7).await);
    assert_eq!(discarded, at(ErrorCode::SUGGESTION_NOT_FOUND, "/id"));
}

#[tokio::test]
async fn suggestion_keep_after_the_playbook_was_saved_again_is_stale_and_changes_nothing() {
    let review = json!({ "reason": "r", "instructions": BETTER });
    let (_daemon, mut client, _fake) = reviewing(&review).await;
    let suggestion = suggested(&mut client).await;
    let mut edited = analyst();
    edited.instructions = "Work it out by hand.".into();
    let replaces = Some(PLAYBOOK.into());
    let params = SavePlaybookParams { playbook: edited.clone(), replaces, workspace: None };
    client.save_playbook(&params).await.unwrap();
    let refused = refusal(client.keep_suggestion(suggestion.id).await);
    assert_eq!(refused, at(ErrorCode::SUGGESTION_STALE, "/id"));
    assert_eq!(saved(&mut client).await.playbook, edited);
    assert_eq!(client.suggestions(None).await.unwrap().suggestions, [suggestion]);
}

#[tokio::test]
async fn suggestion_keep_including_a_skill_deleted_since_is_refused() {
    let review = json!({ "reason": "It needs a checklist.", "skills": ["Checklist"] });
    let (_daemon, mut client, _fake) = reviewing(&review).await;
    let skill = SkillSpec {
        name: "Checklist".into(),
        description: String::new(),
        category: String::new(),
        text: "Check twice.".into(),
    };
    client.save_skill(&SaveSkillParams { skill, replaces: None }).await.unwrap();
    let suggestion = suggested(&mut client).await;
    client.remove_skill("Checklist").await.unwrap();
    let refused = code(client.keep_suggestion(suggestion.id).await);
    assert_eq!(refused, ErrorCode::SKILL_NOT_FOUND);
    assert_eq!(saved(&mut client).await.playbook.skills, Vec::<String>::new());
}

/// A Review Play with `instructions`.
fn review_play(instructions: &str) -> PlaySpec {
    PlaySpec {
        name: "Review".into(),
        kind: PlayKind::Review,
        instructions: instructions.into(),
        automatic: false,
    }
}

/// Saves the playbook again with a Review Play after its own.
async fn with_review(client: &mut Client, instructions: &str) {
    let mut playbook = analyst();
    playbook.plays.push(review_play(instructions));
    let params = SavePlaybookParams { playbook, replaces: Some(PLAYBOOK.into()), workspace: None };
    client.save_playbook(&params).await.unwrap();
}

#[tokio::test]
async fn review_play_suggests_from_the_run_so_far_and_passes_its_input_on() {
    let review = json!({ "reason": "The run gave no working.", "instructions": BETTER });
    let (_daemon, mut client, fake) = reviewing(&review).await;
    with_review(&mut client, "Look hard at the sums.").await;
    let id = started_run(&mut client, true).await;
    let run = watched(&mut client, id).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded, "{run:?}");
    let step = &run.steps[1];
    assert_eq!((step.kind, step.output.as_str()), (StepKind::Review, "The run gave no working."));
    let listed = client.suggestions(Some(PLAYBOOK)).await.unwrap().suggestions;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].run, Some(id));
    assert_eq!(listed[0].change.instructions.as_deref(), Some(BETTER));
    let asked = fake.completions().pop().unwrap().to_string();
    for part in [DRAFT, "6 * 7", "which is still going", "Look hard at the sums."] {
        assert!(asked.contains(part), "the review left out {part}: {asked}");
    }
}

#[tokio::test]
async fn review_play_without_instructions_saves_and_a_reply_it_cant_read_fails_the_run() {
    let (_daemon, mut client, _fake) = reviewing(&json!({ "tools": ["web.fetch"] })).await;
    with_review(&mut client, "").await;
    let saved_plays = saved(&mut client).await.playbook.plays;
    assert_eq!(saved_plays.last().map(|play| play.kind), Some(PlayKind::Review));
    let id = started_run(&mut client, true).await;
    let run = watched(&mut client, id).await;
    assert_eq!(run.summary.status, RunStatus::Failed, "{run:?}");
    assert!(run.steps[1].error.is_some(), "{run:?}");
    assert_eq!(client.suggestions(None).await.unwrap().suggestions, []);
}
