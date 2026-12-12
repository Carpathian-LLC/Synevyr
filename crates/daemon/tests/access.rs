//! Conformance: `access.list` and `access.apply` against a fake Carpathian, and how a level
//! hides playbooks. A playbook in a gated category is hidden without its level: the list leaves
//! it out, and a chat, a run, a workflow's box, a save or a removal that names it fails as an
//! unknown name does. When Carpathian can't be reached, a gated playbook stays open through the
//! offline grace from its last answer, and a Basic one never waits on it.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::fmt::Debug;
use std::future::pending;
use std::time::Duration;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::ENTITLEMENT_MAX_AGE;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AccessResult, ApplyParams, ChatMessage, CompleteParams, CompleteResult, LevelStatus,
    PlaybookSpec, Role, RunStatus, RunWorkflowParams, SavePlaybookParams, SaveWorkflowParams, Wire,
};
use synevyr_testkit::{
    FakeCarpathian, FakeProvider, Reply, TestDaemon, WORKSPACE, at, carpathian_daemon, model_play,
    refusal, refusal_with_message, run_of, watched, workflow_of,
};

/// The one sentence a person reads whenever Carpathian can't be reached.
const UNREACHABLE: &str =
    "Synevyr couldn't reach Carpathian's servers. Check your connection and try again.";

/// A complete application for `level`.
fn application(level: &str) -> ApplyParams {
    ApplyParams {
        level: level.into(),
        organization: "Analytical Engines Ltd".into(),
        role: "Security engineer".into(),
        intended_use: "Assess our own staging network before each release.".into(),
        scope: "10.0.0.0/24, which we own.".into(),
        authorized_only: true,
        accepts_policy: true,
    }
}

/// Each level's id and status, in ladder order.
fn statuses(access: &AccessResult) -> Vec<(&str, LevelStatus)> {
    access.levels.iter().map(|level| (level.id.as_str(), level.status)).collect()
}

/// A daemon at a fake Carpathian with a fake provider added, a client of it, and both fakes.
async fn gated_daemon() -> (TestDaemon, Client, FakeCarpathian, FakeProvider) {
    let (daemon, mut client, carpathian) = carpathian_daemon().await;
    let provider = FakeProvider::start(Wire::OpenAi, &["m1"], Reply::Text(vec!["Hi.".into()]));
    let provider = provider.await.unwrap();
    provider.add_to(&mut client).await.unwrap();
    (daemon, client, carpathian, provider)
}

/// A chat with the playbook `playbook`.
async fn chat(client: &mut Client, playbook: &str) -> Result<CompleteResult, ClientError> {
    let message =
        ChatMessage { role: Role::User, content: "Check our firewall rules.".into(), echo: None };
    let params = CompleteParams {
        model: None,
        messages: vec![message],
        playbook: Some(playbook.to_owned()),
        conversation: None,
        workspace: Some(WORKSPACE),
    };
    client.complete(&params, |_| {}, pending()).await
}

/// A Defense playbook of the person's own.
fn firewall_review() -> PlaybookSpec {
    PlaybookSpec {
        name: "Firewall review".into(),
        description: "Reviews firewall rules.".into(),
        category: "Defense".into(),
        instructions: "Check each rule against the written policy.".into(),
        skills: vec![],
        tools: vec!["time.now".into()],
        preauthorized: vec![],
        model: None,
        plays: vec![model_play("Review", "Review the rules.")],
    }
}

/// A workflow called `review` in the test workspace whose one box runs `playbook`.
fn reviewing(playbook: &str) -> SaveWorkflowParams {
    let workflow = workflow_of("review", &[playbook]);
    SaveWorkflowParams { workspace: WORKSPACE, workflow, replaces: None }
}

/// Signs in holding Defense Team and saves [`firewall_review`].
async fn saved_while_held(client: &mut Client, carpathian: &FakeCarpathian) {
    carpathian.approve_level("defense-team");
    carpathian.sign_in(client).await.unwrap();
    let save = SavePlaybookParams { playbook: firewall_review(), replaces: None, workspace: None };
    client.save_playbook(&save).await.unwrap();
}

/// The names `playbook.list` shows.
async fn listed(client: &mut Client) -> Vec<String> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    playbooks.into_iter().map(|info| info.playbook.name).collect()
}

/// `result`'s refusal, with `name` in its message written as `NAME`, so the refusal of a hidden
/// playbook can be compared with that of a name nothing has.
fn refused_naming<T: Debug>(
    result: Result<T, ClientError>,
    name: &str,
) -> (ErrorCode, Option<String>, String) {
    let (code, field, message) = refusal_with_message(result);
    (code, field, message.replace(name, "NAME"))
}

/// Lets the entitlements the daemon holds grow older than the maximum age.
async fn outlive_entitlements() {
    tokio::time::pause();
    tokio::time::advance(ENTITLEMENT_MAX_AGE + Duration::from_secs(1)).await;
    tokio::time::resume();
}

#[tokio::test]
async fn access_list_signed_out_shows_carpathian_s_ladder_with_only_basic_included() {
    let (_daemon, mut client, _fake) = carpathian_daemon().await;
    let access = client.access().await.unwrap();
    assert!(!access.signed_in && !access.stale);
    let shown = [
        ("basic", LevelStatus::Included),
        ("defense-team", LevelStatus::NotRequested),
        ("red-team", LevelStatus::NotRequested),
    ];
    assert_eq!(statuses(&access), shown);
    assert_eq!(access.levels[2].description, "Red Team, as the fake Carpathian describes it.");
}

#[tokio::test]
async fn access_list_with_red_team_approved_includes_every_level_below_it() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.approve_level("red-team");
    fake.sign_in(&mut client).await.unwrap();
    let access = client.access().await.unwrap();
    assert!(access.signed_in);
    let shown = [
        ("basic", LevelStatus::Included),
        ("defense-team", LevelStatus::Included),
        ("red-team", LevelStatus::Approved),
    ];
    assert_eq!(statuses(&access), shown);
    fake.assert_no_token(&access);
}

#[tokio::test]
async fn access_list_with_a_level_denied_gives_carpathian_s_reason() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    let reason = "Name the systems you're authorized to test.";
    fake.deny_level("red-team", reason);
    fake.sign_in(&mut client).await.unwrap();
    let access = client.access().await.unwrap();
    let red_team = access.levels.iter().find(|level| level.id == "red-team").unwrap();
    assert_eq!((red_team.status, red_team.reason.as_deref()), (LevelStatus::Denied, Some(reason)));
}

/// An approval that ended is told apart from a denial, with the day it ended.
#[tokio::test]
async fn access_list_with_an_approval_that_ended_shows_it_ended_on_its_day() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.approve_level_until("defense-team", "2026-01-01T00:00:00.000000Z");
    fake.sign_in(&mut client).await.unwrap();
    let access = client.access().await.unwrap();
    let defense = access.levels.iter().find(|level| level.id == "defense-team").unwrap();
    assert_eq!(
        (defense.status, defense.reason.as_deref()),
        (LevelStatus::Ended, Some("2026-01-01"))
    );
}

#[tokio::test]
async fn access_list_with_carpathian_offline_answers_from_memory_marked_stale() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.configure(|settings| settings.offline = true);
    let access = client.access().await.unwrap();
    assert!(access.stale);
    let ids: Vec<_> = statuses(&access).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["basic", "defense-team", "red-team"]);
}

#[tokio::test]
async fn access_apply_sends_exactly_the_form_and_shows_the_level_pending() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    let level = client.apply_for_level(&application("red-team")).await.unwrap();
    assert_eq!((level.id.as_str(), level.status), ("red-team", LevelStatus::Pending));
    let sent = json!({
        "level": "red-team",
        "organization": "Analytical Engines Ltd",
        "role": "Security engineer",
        "intended_use": "Assess our own staging network before each release.",
        "scope": "10.0.0.0/24, which we own.",
        "authorized_only": true,
        "accepts_policy": true,
    });
    assert_eq!(fake.applications(), [sent]);
    let access = client.access().await.unwrap();
    assert_eq!(statuses(&access)[2], ("red-team", LevelStatus::Pending));
    fake.assert_no_token(&level);
}

#[tokio::test]
async fn access_apply_signed_out_fails_with_not_signed_in_pointing_to_settings() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    let result = client.apply_for_level(&application("red-team")).await;
    let (code, _, message) = refusal_with_message(result);
    assert_eq!(code, ErrorCode::NOT_SIGNED_IN);
    assert_eq!(message, "Sign in to Carpathian under Settings to apply for a level.");
    assert_eq!(fake.applications(), Vec::<Value>::new());
}

#[tokio::test]
async fn access_apply_refuses_a_bad_application_at_its_field_before_sending_it() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    let open = client.apply_for_level(&application("basic")).await;
    assert_eq!(refusal(open), (ErrorCode::INVALID_PARAMS, Some("/level".into())));
    let unknown = client.apply_for_level(&application("blue-team")).await;
    assert_eq!(refusal(unknown), (ErrorCode::LEVEL_NOT_FOUND, Some("/level".into())));
    let unconfirmed = ApplyParams { authorized_only: false, ..application("red-team") };
    let unconfirmed = client.apply_for_level(&unconfirmed).await;
    assert_eq!(refusal(unconfirmed), (ErrorCode::INVALID_PARAMS, Some("/authorized_only".into())));
    let unaccepted = ApplyParams { accepts_policy: false, ..application("red-team") };
    let unaccepted = client.apply_for_level(&unaccepted).await;
    assert_eq!(refusal(unaccepted), (ErrorCode::INVALID_PARAMS, Some("/accepts_policy".into())));
    let blank = ApplyParams { scope: "  ".into(), ..application("red-team") };
    let blank = client.apply_for_level(&blank).await;
    assert_eq!(refusal(blank), (ErrorCode::INVALID_PARAMS, Some("/scope".into())));
    assert_eq!(fake.applications(), Vec::<Value>::new());
}

#[tokio::test]
async fn access_apply_a_second_time_gives_carpathian_s_refusal() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    client.apply_for_level(&application("red-team")).await.unwrap();
    let again = client.apply_for_level(&application("red-team")).await;
    fake.assert_no_token(&again);
    let (code, _, message) = refusal_with_message(again);
    assert_eq!(code, ErrorCode::APPLICATION_REFUSED);
    assert!(message.contains("pending, or you already hold it"), "{message}");
}

/// The person reads one plain sentence, whatever went wrong on the way to Carpathian.
#[tokio::test]
async fn access_apply_with_carpathian_offline_fails_with_the_one_unreachable_sentence() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    fake.configure(|settings| settings.offline = true);
    let (code, _, message) =
        refusal_with_message(client.apply_for_level(&application("red-team")).await);
    assert_eq!((code, message.as_str()), (ErrorCode::CARPATHIAN_UNREACHABLE, UNREACHABLE));
}

#[tokio::test]
async fn playbook_list_hides_a_gated_playbook_until_its_level_is_held() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    assert!(listed(&mut client).await.contains(&"Firewall review".to_owned()));
    client.sign_out().await.unwrap();
    let signed_out = listed(&mut client).await;
    assert!(!signed_out.contains(&"Firewall review".to_owned()), "{signed_out:?}");
    assert!(signed_out.contains(&"Writer".to_owned()), "{signed_out:?}");
    carpathian.sign_in(&mut client).await.unwrap();
    assert!(listed(&mut client).await.contains(&"Firewall review".to_owned()));
}

/// Without its level, a gated playbook can't be told from a name nothing has.
#[tokio::test]
async fn session_complete_with_a_hidden_playbook_fails_as_an_unknown_name_does() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    client.sign_out().await.unwrap();
    let hidden = refused_naming(chat(&mut client, "Firewall review").await, "Firewall review");
    let unknown = refused_naming(chat(&mut client, "Gone").await, "Gone");
    assert_eq!(hidden, unknown);
    assert_eq!(hidden.0, ErrorCode::PLAYBOOK_NOT_FOUND);
    assert_eq!(provider.completions(), Vec::<Value>::new());
    chat(&mut client, "Writer").await.unwrap();
}

#[tokio::test]
async fn playbook_save_and_remove_of_a_hidden_playbook_fail_as_an_unknown_name_does() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    client.sign_out().await.unwrap();
    let edit = |replaces: &str| SavePlaybookParams {
        playbook: PlaybookSpec { category: "Writing".into(), ..firewall_review() },
        replaces: Some(replaces.to_owned()),
        workspace: None,
    };
    let hidden =
        refused_naming(client.save_playbook(&edit("Firewall review")).await, "Firewall review");
    let unknown = refused_naming(client.save_playbook(&edit("Gone")).await, "Gone");
    assert_eq!(hidden, unknown);
    assert_eq!((hidden.0, hidden.1.as_deref()), (ErrorCode::PLAYBOOK_NOT_FOUND, Some("/replaces")));
    let hidden = refused_naming(client.remove_playbook("Firewall review").await, "Firewall review");
    let unknown = refused_naming(client.remove_playbook("Gone").await, "Gone");
    assert_eq!(hidden, unknown);
    carpathian.sign_in(&mut client).await.unwrap();
    let kept = client.playbooks().await.unwrap().playbooks;
    let kept = kept.into_iter().find(|info| info.playbook.name == "Firewall review").unwrap();
    assert_eq!(kept.playbook, firewall_review());
}

/// The person already knows the name of their own playbook, so a new one under it says why
/// the name is taken.
#[tokio::test]
async fn playbook_save_under_the_name_of_one_s_own_hidden_playbook_says_it_s_hidden() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    client.sign_out().await.unwrap();
    let new = SavePlaybookParams {
        playbook: PlaybookSpec { category: "Writing".into(), ..firewall_review() },
        replaces: None,
        workspace: None,
    };
    let (code, field, message) = refusal_with_message(client.save_playbook(&new).await);
    assert_eq!((code, field.as_deref()), (ErrorCode::PLAYBOOK_EXISTS, Some("/name")));
    let why = "A playbook called Firewall review is already saved, hidden until you hold its \
               access level again. Choose another name.";
    assert_eq!(message, why);
}

#[tokio::test]
async fn playbook_save_in_a_gated_category_without_its_level_is_refused_at_the_category() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    let save = SavePlaybookParams { playbook: firewall_review(), replaces: None, workspace: None };
    assert_eq!(
        refusal(client.save_playbook(&save).await),
        at(ErrorCode::INVALID_PARAMS, "/category")
    );
    assert!(!listed(&mut client).await.contains(&"Firewall review".to_owned()));
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    client.save_playbook(&save).await.unwrap();
}

#[tokio::test]
async fn session_complete_with_a_gated_playbook_runs_while_its_approval_lasts() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    carpathian.approve_level_until("defense-team", "2999-01-01T00:00:00.000000Z");
    carpathian.sign_in(&mut client).await.unwrap();
    chat(&mut client, "Incident Response").await.unwrap();
    assert_eq!(provider.completions().len(), 1);
}

/// An approval that ends while the person works hides the playbook at the next check.
#[tokio::test]
async fn session_complete_with_a_gated_playbook_is_hidden_once_its_approval_has_ended() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    carpathian.approve_level_until("defense-team", "2026-01-01T00:00:00.000000Z");
    outlive_entitlements().await;
    client.access().await.unwrap();
    let (code, field) = refusal(chat(&mut client, "Firewall review").await);
    assert_eq!((code, field.as_deref()), (ErrorCode::PLAYBOOK_NOT_FOUND, Some("/playbook")));
    assert_eq!(provider.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn workflow_run_of_a_box_running_a_hidden_playbook_fails_as_an_unknown_name_would() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    client.save_workflow(&reviewing("Firewall review")).await.unwrap();
    client.sign_out().await.unwrap();
    let params = RunWorkflowParams {
        workspace: WORKSPACE,
        workflow: "review".into(),
        input: "the rules".into(),
        automatic: false,
        max_turns: None,
    };
    let run = client.run_workflow(&params).await.unwrap();
    let failed = watched(&mut client, run.id).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    let error = failed.steps[0].error.as_deref().unwrap_or_default();
    assert!(error.contains("No playbook is called Firewall review."), "{error}");
    assert_eq!(provider.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn workflow_save_or_playbook_run_naming_a_hidden_playbook_fails_as_an_unknown_name_does() {
    let (_daemon, mut client, carpathian) = carpathian_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    client.sign_out().await.unwrap();
    let hidden = refused_naming(
        client.save_workflow(&reviewing("Firewall review")).await,
        "Firewall review",
    );
    let unknown = refused_naming(client.save_workflow(&reviewing("Gone")).await, "Gone");
    assert_eq!(hidden, unknown);
    assert_eq!(
        (hidden.0, hidden.1.as_deref()),
        (ErrorCode::PLAYBOOK_NOT_FOUND, Some("/boxes/0/playbook"))
    );
    let run = |name: &str| run_of(name, "the rules");
    let hidden =
        refused_naming(client.run_playbook(&run("Firewall review")).await, "Firewall review");
    let unknown = refused_naming(client.run_playbook(&run("Gone")).await, "Gone");
    assert_eq!(hidden, unknown);
}

/// Offline, a level Carpathian confirmed stays open past the maximum age, and the access list
/// says when it closes.
#[tokio::test]
async fn session_complete_with_stale_entitlements_and_carpathian_offline_keeps_gated_open() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    saved_while_held(&mut client, &carpathian).await;
    carpathian.configure(|settings| settings.offline = true);
    outlive_entitlements().await;
    chat(&mut client, "Firewall review").await.unwrap();
    let shown = listed(&mut client).await;
    assert!(shown.contains(&"Firewall review".to_owned()), "{shown:?}");
    chat(&mut client, "Writer").await.unwrap();
    assert_eq!(provider.completions().len(), 2);
    let access = client.access().await.unwrap();
    assert!(access.stale);
    assert!(access.closes_at.is_some());
}
