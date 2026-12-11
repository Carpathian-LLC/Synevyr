use std::sync::Arc;

use synevyr_protocol::methods::{ContentStatus, PlayKind, PlaySpec};

use super::{playbook, plays_of, refresh, start};
use crate::carpathian::{SentPlay, SentPlaybook};
use crate::fixtures::shared_in;

fn sent_play(name: &str, kind: &str, instructions: &str) -> SentPlay {
    let (name, kind, instructions) = (name.into(), kind.into(), instructions.into());
    SentPlay { name, kind, instructions, automatic: false }
}

/// A Defense Team playbook as Carpathian sends it, with `plays`.
fn sent_playbook(plays: Vec<SentPlay>) -> SentPlaybook {
    SentPlaybook {
        level: "defense-team".into(),
        name: "Firewall review".into(),
        description: "Reviews firewall rules.".into(),
        category: "Defense".into(),
        instructions: "Read the rules and list the risky ones.".into(),
        skills: Vec::new(),
        tools: Vec::new(),
        plays,
    }
}

#[test]
fn plays_of_model_and_approval_plays_keeps_them_in_order() {
    let sent = vec![
        sent_play("Read the rules", "model", "List every rule."),
        sent_play("Wait for my OK", "approval", ""),
    ];
    let plays = plays_of(sent).unwrap();
    let kinds: Vec<(&str, PlayKind)> =
        plays.iter().map(|play| (play.name.as_str(), play.kind)).collect();
    assert_eq!(
        kinds,
        [("Read the rules", PlayKind::Model), ("Wait for my OK", PlayKind::Approval)]
    );
    assert!(plays.iter().all(|play| !play.automatic));
}

#[test]
fn plays_of_a_play_sent_as_automatic_keeps_it_automatic() {
    let sent = SentPlay { automatic: true, ..sent_play("Wait for my OK", "approval", "") };
    let plays = plays_of(vec![sent]).unwrap();
    assert!(plays.first().is_some_and(|play| play.automatic));
}

#[test]
fn plays_of_a_kind_no_play_has_fails_at_that_play_s_kind() {
    let sent = vec![sent_play("Read", "model", "Read it."), sent_play("Scan", "script", "")];
    let error = plays_of(sent).unwrap_err();
    assert_eq!(error.data.unwrap()["field"], "/plays/1/kind");
}

#[test]
fn playbook_with_plays_from_carpathian_keeps_them_checked_as_a_save_does() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let sent = sent_playbook(vec![
        sent_play(" Read the rules ", "model", " List every rule. "),
        sent_play("Wait for my OK", "approval", ""),
    ]);
    let kept = playbook(&shared, sent).unwrap();
    assert_eq!(kept.level, "defense-team");
    let read = PlaySpec {
        name: "Read the rules".into(),
        kind: PlayKind::Model,
        instructions: "List every rule.".into(),
        automatic: false,
    };
    assert_eq!(kept.item.plays.first(), Some(&read));
    assert_eq!(kept.item.plays.len(), 2);
}

#[test]
fn playbook_with_no_plays_from_carpathian_is_kept_with_none() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let kept = playbook(&shared, sent_playbook(Vec::new())).unwrap();
    assert_eq!(kept.item.plays, []);
}

#[test]
fn playbook_with_a_play_of_another_kind_from_carpathian_is_left_out() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    for kind in ["playbook", "script", "Model"] {
        let sent = sent_playbook(vec![sent_play("Run another", kind, "")]);
        assert!(playbook(&shared, sent).is_none(), "{kind}");
    }
}

#[test]
fn playbook_with_a_model_play_and_no_instructions_from_carpathian_is_left_out() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let sent = sent_playbook(vec![sent_play("Read the rules", "model", " ")]);
    assert!(playbook(&shared, sent).is_none());
}

#[tokio::test]
async fn refresh_while_signed_out_notes_nothing_downloaded() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    shared.downloads.note(ContentStatus::Downloading);
    refresh(&shared).await;
    assert_eq!(shared.downloads.status(), ContentStatus::NotDownloaded);
}

#[tokio::test]
async fn start_while_a_download_runs_answers_its_status_and_starts_no_other() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let running = Arc::clone(&shared.downloads.running).try_lock_owned().unwrap();
    shared.downloads.note(ContentStatus::Downloading);
    assert_eq!(start(&shared), ContentStatus::Downloading);
    assert_eq!(shared.background.len(), 0);
    drop(running);
}

#[tokio::test]
async fn start_with_no_download_running_notes_one_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    assert_eq!(start(&shared), ContentStatus::Downloading);
    assert_eq!(shared.downloads.status(), ContentStatus::Downloading);
    shared.background.close();
    shared.background.wait().await;
    assert_eq!(shared.downloads.status(), ContentStatus::NotDownloaded);
}

#[test]
fn downloads_forget_notes_nothing_downloaded() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let up_to_date = ContentStatus::UpToDate { playbooks: 1, skills: 2, checked_at: 3 };
    shared.downloads.note(up_to_date);
    shared.downloads.forget();
    assert_eq!(shared.downloads.status(), ContentStatus::NotDownloaded);
}
