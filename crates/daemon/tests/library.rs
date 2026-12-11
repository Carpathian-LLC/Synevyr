//! Conformance: the Playbook Library and the playbooks of each workspace. `playbook.copy` makes
//! a playbook of the person's own from one in the Library or a workspace, a workspace copy of a
//! Library playbook shows when that one changed, and `playbook.update` brings it level. A new
//! playbook may take the name of one from Carpathian the person can't see.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CopyPlaybookParams, PlaybookInfo, PlaybookSpec, SavePlaybookParams,
};
use synevyr_testkit::{
    FakeCarpathian, TestDaemon, WORKSPACE, at, carpathian_daemon, make_workspace, refusal,
};

/// The Library playbook each test starts from.
const ANALYST: &str = "Analyst";

/// The name its copy in the workspace [`WORKSPACE`] takes.
const COPY: &str = "Analyst for Project";

fn analyst() -> PlaybookSpec {
    PlaybookSpec {
        name: ANALYST.into(),
        description: "Works out sums".into(),
        category: "Data".into(),
        instructions: "Show your working.".into(),
        skills: vec![],
        tools: vec!["math.calculate".into()],
        preauthorized: vec!["math.calculate".into()],
        model: None,
        plays: vec![],
    }
}

/// A save of `playbook` as a new one in `workspace`, or in the Library for `None`.
fn new_in(playbook: PlaybookSpec, workspace: Option<u64>) -> SavePlaybookParams {
    SavePlaybookParams { playbook, replaces: None, workspace }
}

/// A copy of `name` called `copy` in `workspace`, or in the Library for `None`.
fn copy_of(name: &str, copy: &str, workspace: Option<u64>) -> CopyPlaybookParams {
    CopyPlaybookParams { name: name.into(), workspace, copy: copy.into() }
}

/// A daemon with the workspace [`WORKSPACE`] and [`analyst`] saved in the Library.
async fn library_daemon() -> (TestDaemon, Client) {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    make_workspace(&mut client).await;
    client.save_playbook(&new_in(analyst(), None)).await.unwrap();
    (daemon, client)
}

/// The playbook called `name` as `playbook.list` shows it.
async fn listed(client: &mut Client, name: &str) -> Option<PlaybookInfo> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    playbooks.into_iter().find(|info| info.playbook.name == name)
}

/// Every name `playbook.list` shows.
async fn names(client: &mut Client) -> Vec<String> {
    let playbooks = client.playbooks().await.unwrap().playbooks;
    playbooks.into_iter().map(|info| info.playbook.name).collect()
}

/// A daemon whose person signed in holding Defense Team, so Incident Response came from
/// Carpathian, a client of it, and the fake.
async fn defense_team() -> (TestDaemon, Client, FakeCarpathian) {
    let (daemon, mut client, carpathian) = carpathian_daemon().await;
    carpathian.approve_level("defense-team");
    carpathian.sign_in(&mut client).await.unwrap();
    (daemon, client, carpathian)
}

#[tokio::test]
async fn playbook_copy_of_a_library_playbook_into_a_workspace_follows_it_and_is_current() {
    let (_daemon, mut client) = library_daemon().await;
    let copied = client.copy_playbook(&copy_of(ANALYST, COPY, Some(WORKSPACE))).await.unwrap();
    assert_eq!(copied.playbook, PlaybookSpec { name: COPY.into(), ..analyst() });
    let place = (copied.workspace, copied.copied_from.as_deref(), copied.behind);
    assert_eq!(place, (Some(WORKSPACE), Some(ANALYST), false));
    assert_eq!(copied.carpathian_level, None);
    assert_eq!(listed(&mut client, COPY).await.unwrap(), copied);
    let library = listed(&mut client, ANALYST).await.unwrap();
    assert_eq!((library.workspace, library.copied_from), (None, None));
}

#[tokio::test]
async fn playbook_copy_is_behind_once_its_library_playbook_changes_and_update_brings_it_level() {
    let (_daemon, mut client) = library_daemon().await;
    client.copy_playbook(&copy_of(ANALYST, COPY, Some(WORKSPACE))).await.unwrap();
    let changed = PlaybookSpec { instructions: "Check every sum twice.".into(), ..analyst() };
    let edit = SavePlaybookParams { replaces: Some(ANALYST.into()), ..new_in(changed, None) };
    client.save_playbook(&edit).await.unwrap();
    assert!(listed(&mut client, COPY).await.unwrap().behind);
    let updated = client.update_playbook(COPY).await.unwrap();
    assert_eq!(updated.playbook.instructions, "Check every sum twice.");
    assert_eq!(updated.playbook.name, COPY);
    let place = (updated.workspace, updated.copied_from.as_deref(), updated.behind);
    assert_eq!(place, (Some(WORKSPACE), Some(ANALYST), false));
    assert_eq!(listed(&mut client, COPY).await.unwrap(), updated);
}

#[tokio::test]
async fn playbook_copy_of_a_workspace_playbook_into_the_library_makes_it_follow_the_copy() {
    let (_daemon, mut client) = library_daemon().await;
    let draft = PlaybookSpec { name: "Draft".into(), ..analyst() };
    client.save_playbook(&new_in(draft, Some(WORKSPACE))).await.unwrap();
    let shared = client.copy_playbook(&copy_of("Draft", "Shared draft", None)).await.unwrap();
    assert_eq!((shared.workspace, shared.copied_from), (None, None));
    let draft = listed(&mut client, "Draft").await.unwrap();
    let place = (draft.workspace, draft.copied_from.as_deref(), draft.behind);
    assert_eq!(place, (Some(WORKSPACE), Some("Shared draft"), false));
}

#[tokio::test]
async fn playbook_copy_refusals_point_at_the_param_and_change_nothing() {
    let (_daemon, mut client) = library_daemon().await;
    let before = names(&mut client).await;
    let unknown = client.copy_playbook(&copy_of("Gone", COPY, Some(WORKSPACE))).await;
    assert_eq!(refusal(unknown), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/name"));
    let blank = client.copy_playbook(&copy_of(ANALYST, "  ", Some(WORKSPACE))).await;
    assert_eq!(refusal(blank), at(ErrorCode::INVALID_PARAMS, "/as"));
    let taken = client.copy_playbook(&copy_of(ANALYST, "Writer", Some(WORKSPACE))).await;
    assert_eq!(refusal(taken), at(ErrorCode::PLAYBOOK_EXISTS, "/as"));
    let nowhere = client.copy_playbook(&copy_of(ANALYST, COPY, Some(99))).await;
    assert_eq!(refusal(nowhere), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
    assert_eq!(names(&mut client).await, before);
}

#[tokio::test]
async fn playbook_update_of_a_playbook_that_is_no_copy_or_isnt_there_is_refused() {
    let (_daemon, mut client) = library_daemon().await;
    let library = refusal(client.update_playbook(ANALYST).await);
    assert_eq!(library, at(ErrorCode::PLAYBOOK_NOT_FOUND, "/name"));
    let unknown = refusal(client.update_playbook("Gone").await);
    assert_eq!(unknown, at(ErrorCode::PLAYBOOK_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn playbook_save_puts_a_new_playbook_in_its_workspace_and_an_edit_leaves_it_there() {
    let (_daemon, mut client) = library_daemon().await;
    let draft = PlaybookSpec { name: "Draft".into(), ..analyst() };
    let nowhere = client.save_playbook(&new_in(draft.clone(), Some(99))).await;
    assert_eq!(refusal(nowhere), at(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"));
    assert_eq!(listed(&mut client, "Draft").await, None);
    let saved = client.save_playbook(&new_in(draft.clone(), Some(WORKSPACE))).await.unwrap();
    assert_eq!(saved.workspace, Some(WORKSPACE));
    let moved = SavePlaybookParams { replaces: Some("Draft".into()), ..new_in(draft, None) };
    assert_eq!(client.save_playbook(&moved).await.unwrap().workspace, Some(WORKSPACE));
}

#[tokio::test]
async fn playbook_copy_of_a_playbook_from_carpathian_is_the_persons_own_to_change() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    let params = copy_of("Incident Response", "Our incidents", Some(WORKSPACE));
    let copied = client.copy_playbook(&params).await.unwrap();
    assert_eq!(copied.carpathian_level, None);
    assert_eq!(copied.copied_from.as_deref(), Some("Incident Response"));
    let edited = PlaybookSpec { description: "Ours now.".into(), ..copied.playbook };
    let edit =
        SavePlaybookParams { replaces: Some("Our incidents".into()), ..new_in(edited, None) };
    assert_eq!(client.save_playbook(&edit).await.unwrap().playbook.description, "Ours now.");
}

#[tokio::test]
async fn playbook_copy_of_a_hidden_playbook_from_carpathian_fails_as_an_unknown_name_does() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    client.sign_out().await.unwrap();
    let hidden = client.copy_playbook(&copy_of("Incident Response", "Ours", None)).await;
    assert_eq!(refusal(hidden), at(ErrorCode::PLAYBOOK_NOT_FOUND, "/name"));
}

#[tokio::test]
async fn playbook_save_named_like_a_hidden_playbook_from_carpathian_takes_the_name() {
    let (_daemon, mut client, _carpathian) = defense_team().await;
    client.sign_out().await.unwrap();
    let mine =
        PlaybookSpec { name: "Incident Response".into(), category: String::new(), ..analyst() };
    let saved = client.save_playbook(&new_in(mine.clone(), Some(WORKSPACE))).await.unwrap();
    assert_eq!((&saved.playbook, saved.carpathian_level.as_deref()), (&mine, None));
    assert_eq!(listed(&mut client, "Incident Response").await.unwrap(), saved);
}
