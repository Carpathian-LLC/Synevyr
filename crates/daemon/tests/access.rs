//! Conformance: `access.list` and `access.apply` against a fake Carpathian, and the gate a
//! level puts on playbooks. A gated playbook is refused without its level, in a chat and in a
//! workflow step, and when entitlements are too old and Carpathian can't confirm them.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::future::pending;
use std::time::Duration;

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_daemon::ENTITLEMENT_MAX_AGE;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    AccessResult, ApplyParams, ChatMessage, CompleteParams, CompleteResult, LevelStatus,
    PlaybookGate, Role, RunStatus, SaveWorkflowParams, StepKind, StepSpec, Wire, WorkflowSpec,
};
use synevyr_testkit::{
    FakeCarpathian, FakeProvider, Reply, TestDaemon, carpathian_daemon, code, refusal,
    refusal_with_message, watched,
};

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
    };
    client.complete(&params, |_| {}, pending()).await
}

/// The gate `playbook.list` shows on the playbook `name`.
async fn gate_of(client: &mut Client, name: &str) -> Option<PlaybookGate> {
    let listed = client.playbooks().await.unwrap().playbooks;
    listed.into_iter().find(|info| info.playbook.name == name).unwrap().gate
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

#[tokio::test]
async fn access_apply_with_carpathian_offline_fails_with_carpathian_unreachable() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    fake.sign_in(&mut client).await.unwrap();
    fake.configure(|settings| settings.offline = true);
    let result = client.apply_for_level(&application("red-team")).await;
    assert_eq!(code(result), ErrorCode::CARPATHIAN_UNREACHABLE);
}

#[tokio::test]
async fn playbook_list_carries_each_gated_playbook_s_level_and_whether_it_is_held() {
    let (_daemon, mut client, fake) = carpathian_daemon().await;
    let refused = PlaybookGate {
        level: "defense-team".into(),
        level_name: "Defense Team".into(),
        granted: false,
    };
    assert_eq!(gate_of(&mut client, "Blue team").await, Some(refused.clone()));
    assert_eq!(gate_of(&mut client, "Writer").await, None);
    fake.approve_level("defense-team");
    fake.sign_in(&mut client).await.unwrap();
    let granted = PlaybookGate { granted: true, ..refused };
    assert_eq!(gate_of(&mut client, "Blue team").await, Some(granted));
}

#[tokio::test]
async fn session_complete_with_a_gated_playbook_signed_out_is_refused_naming_the_level() {
    let (_daemon, mut client, _carpathian, provider) = gated_daemon().await;
    let error = chat(&mut client, "Blue team").await.unwrap_err();
    let error = error.rpc().unwrap();
    assert_eq!(error.code, ErrorCode::ACCESS_REQUIRED);
    assert_eq!(error.data, Some(json!({ "level": "defense-team" })));
    assert!(error.message.contains("the Defense Team level from Carpathian"), "{}", error.message);
    assert_eq!(provider.completions(), Vec::<Value>::new());
    chat(&mut client, "Writer").await.unwrap();
}

#[tokio::test]
async fn session_complete_with_a_gated_playbook_runs_once_the_level_is_approved() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    chat(&mut client, "Blue team").await.unwrap();
    assert_eq!(provider.completions().len(), 1);
}

#[tokio::test]
async fn session_complete_with_a_gated_playbook_is_refused_once_its_approval_has_ended() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    carpathian.approve_level_until("defense-team", "2026-01-01T00:00:00.000000Z");
    carpathian.sign_in(&mut client).await.unwrap();
    let (code, _) = refusal(chat(&mut client, "Blue team").await);
    assert_eq!(code, ErrorCode::ACCESS_REQUIRED);
    assert_eq!(provider.completions(), Vec::<Value>::new());
    let access = client.access().await.unwrap();
    let defense = access.levels.iter().find(|level| level.id == "defense-team").unwrap();
    assert_eq!(defense.status, LevelStatus::Denied);
    let reason = defense.reason.as_deref().unwrap_or_default();
    assert!(reason.starts_with("Your access ended on 2026-01-01."), "{reason}");
}

#[tokio::test]
async fn session_complete_with_a_gated_playbook_runs_while_its_approval_lasts() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    carpathian.approve_level_until("defense-team", "2999-01-01T00:00:00.000000Z");
    carpathian.sign_in(&mut client).await.unwrap();
    chat(&mut client, "Blue team").await.unwrap();
    assert_eq!(provider.completions().len(), 1);
}

#[tokio::test]
async fn workflow_run_step_with_a_gated_playbook_fails_the_step_naming_the_level() {
    let (_daemon, mut client, _carpathian, provider) = gated_daemon().await;
    let step = StepSpec {
        name: "Review".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Review the rules.".into(),
        playbook: Some("Blue team".into()),
    };
    let workflow =
        WorkflowSpec { name: "review".into(), description: String::new(), steps: vec![step] };
    client.save_workflow(&SaveWorkflowParams { workflow, replaces: None }).await.unwrap();
    let run = client.run_workflow("review", "the rules").await.unwrap();
    let failed = watched(&mut client, run.id).await;
    assert_eq!(failed.summary.status, RunStatus::Failed);
    let error = failed.steps[0].error.as_deref().unwrap_or_default();
    assert!(error.contains("the Defense Team level from Carpathian"), "{error}");
    assert_eq!(provider.completions(), Vec::<Value>::new());
}

#[tokio::test]
async fn session_complete_with_stale_entitlements_and_carpathian_offline_is_refused() {
    let (_daemon, mut client, carpathian, provider) = gated_daemon().await;
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    carpathian.configure(|settings| settings.offline = true);
    chat(&mut client, "Blue team").await.unwrap();
    tokio::time::pause();
    tokio::time::advance(ENTITLEMENT_MAX_AGE + Duration::from_secs(1)).await;
    tokio::time::resume();
    let (code, _, message) = refusal_with_message(chat(&mut client, "Blue team").await);
    assert_eq!(code, ErrorCode::CARPATHIAN_UNREACHABLE);
    assert!(message.starts_with("Synevyr's last check of your access is over 10 minutes old"));
    assert_eq!(provider.completions().len(), 1);
}
