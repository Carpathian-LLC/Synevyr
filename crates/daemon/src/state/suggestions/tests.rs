use synevyr_protocol::methods::{PlayText, PlaybookChange, PlaybookSpec, StepKind};

use super::{Keep, SuggestionDraft, editable_text};
use crate::fixtures::{playbook, spec};
use crate::state::Store;

/// A store holding a playbook called Editor, which includes the starter skill Plain language.
async fn store_with_editor() -> (Store, PlaybookSpec) {
    let store = Store::in_memory().unwrap();
    let mut spec = playbook("Editor", &["time.now"], &["time.now"]);
    spec.skills = vec!["Plain language".into()];
    store.save_playbook(spec.clone(), None).await.unwrap();
    (store, spec)
}

/// A suggestion for the playbook `store` holds as `name`, as the model saw it now.
async fn draft(store: &Store, name: &str, change: PlaybookChange) -> SuggestionDraft {
    let seen = store.playbook(name).await.unwrap().unwrap();
    SuggestionDraft {
        playbook: name.into(),
        run: Some(7),
        reason: "Shorter is clearer.".into(),
        was: editable_text(&seen),
        saved_at: seen.updated_at,
        change,
    }
}

fn instructions(text: &str) -> PlaybookChange {
    PlaybookChange { instructions: Some(text.into()), ..PlaybookChange::default() }
}

#[tokio::test]
async fn record_suggestion_keeps_what_the_model_saw_and_the_change() {
    let (store, spec) = store_with_editor().await;
    let change = PlaybookChange { skills: Some(vec![]), ..instructions("Be brief.") };
    let recorded = store.record_suggestion(draft(&store, "Editor", change.clone()).await);
    let recorded = recorded.await.unwrap().unwrap();
    assert_eq!(recorded.was.instructions, spec.instructions);
    assert_eq!(recorded.was.skills, spec.skills);
    assert_eq!(recorded.change, change, "an empty skill list is a change, not none");
    assert_eq!(recorded.run, Some(7));
    let listed = store.suggestions(Some("Editor".into())).await.unwrap().unwrap();
    assert_eq!(listed, vec![recorded]);
}

#[tokio::test]
async fn record_suggestion_for_a_deleted_playbook_records_nothing() {
    let (store, _) = store_with_editor().await;
    let made = draft(&store, "Editor", instructions("Be brief.")).await;
    store.remove_playbook("Editor").await.unwrap();
    assert_eq!(store.record_suggestion(made).await.unwrap(), None);
    assert_eq!(store.suggestions(None).await.unwrap().unwrap(), vec![]);
}

#[tokio::test]
async fn suggestions_of_a_playbook_no_one_saved_is_none() {
    let store = Store::in_memory().unwrap();
    assert_eq!(store.suggestions(Some("Nobody".into())).await.unwrap(), None);
}

#[tokio::test]
async fn keep_suggestion_changes_only_the_parts_it_names_and_deletes_it() {
    let (store, spec) = store_with_editor().await;
    let made = draft(&store, "Editor", instructions("Be brief.")).await;
    let id = store.record_suggestion(made).await.unwrap().unwrap().id;
    let Keep::Kept(kept) = store.keep_suggestion(id).await.unwrap() else {
        panic!("the keep was refused");
    };
    assert_eq!(kept.playbook.instructions, "Be brief.");
    assert_eq!(kept.playbook.description, spec.description);
    assert_eq!(kept.playbook.skills, spec.skills);
    assert_eq!(kept.playbook.tools, spec.tools, "a suggestion never touches the tools");
    assert_eq!(kept.playbook.preauthorized, spec.preauthorized);
    assert_eq!(store.keep_suggestion(id).await.unwrap(), Keep::NotFound);
}

#[tokio::test]
async fn keep_suggestion_after_the_playbook_was_saved_again_is_stale_and_changes_nothing() {
    let (store, mut spec) = store_with_editor().await;
    let made = draft(&store, "Editor", instructions("Be brief.")).await;
    let id = store.record_suggestion(made).await.unwrap().unwrap().id;
    spec.instructions = "Edited by a person.".into();
    store.save_playbook(spec, Some("Editor")).await.unwrap();
    assert_eq!(store.keep_suggestion(id).await.unwrap(), Keep::Stale);
    let held = store.playbook("Editor").await.unwrap().unwrap();
    assert_eq!(held.playbook.instructions, "Edited by a person.");
}

#[tokio::test]
async fn keep_suggestion_of_play_instructions_changes_only_that_play() {
    let store = Store::in_memory().unwrap();
    let plays = [("Draft", StepKind::Model), ("Check", StepKind::Approval)];
    let plays = [plays.as_slice(), &[("Look back", StepKind::Review)]].concat();
    store.save_playbook(spec("Writer", &plays), None).await.unwrap();
    let draft_play =
        PlayText { name: "Draft".into(), instructions: "Draft in short lines.".into() };
    let change = PlaybookChange { plays: vec![draft_play], ..PlaybookChange::default() };
    let recorded = store.record_suggestion(draft(&store, "Writer", change).await).await;
    let recorded = recorded.unwrap().unwrap();
    let seen: Vec<&str> = recorded.was.plays.iter().map(|play| play.name.as_str()).collect();
    assert_eq!(seen, ["Draft", "Look back"], "an approval has no instructions to change");
    let Keep::Kept(kept) = store.keep_suggestion(recorded.id).await.unwrap() else {
        panic!("the keep was refused");
    };
    let held: Vec<&str> =
        kept.playbook.plays.iter().map(|play| play.instructions.as_str()).collect();
    assert_eq!(held, ["Draft in short lines.", "", ""]);
}

#[tokio::test]
async fn keep_suggestion_naming_an_unsaved_skill_is_refused() {
    let (store, _) = store_with_editor().await;
    let change = PlaybookChange { skills: Some(vec!["Nope".into()]), ..PlaybookChange::default() };
    let id = store.record_suggestion(draft(&store, "Editor", change).await).await;
    let id = id.unwrap().unwrap().id;
    assert_eq!(store.keep_suggestion(id).await.unwrap(), Keep::NoSkill("Nope".into()));
}

#[tokio::test]
async fn suggestion_follows_its_playbooks_rename_and_goes_with_its_deletion() {
    let (store, mut spec) = store_with_editor().await;
    let made = draft(&store, "Editor", instructions("Be brief.")).await;
    let id = store.record_suggestion(made).await.unwrap().unwrap().id;
    spec.name = "Copy editor".into();
    store.save_playbook(spec, Some("Editor")).await.unwrap();
    let listed = store.suggestions(Some("Copy editor".into())).await.unwrap().unwrap();
    assert_eq!(listed.iter().map(|found| found.id).collect::<Vec<_>>(), vec![id]);
    store.remove_playbook("Copy editor").await.unwrap();
    assert!(!store.discard_suggestion(id).await.unwrap());
}

#[tokio::test]
async fn discard_suggestion_deletes_it_and_leaves_the_playbook() {
    let (store, spec) = store_with_editor().await;
    let made = draft(&store, "Editor", instructions("Be brief.")).await;
    let id = store.record_suggestion(made).await.unwrap().unwrap().id;
    assert!(store.discard_suggestion(id).await.unwrap());
    assert!(!store.discard_suggestion(id).await.unwrap());
    let held = store.playbook("Editor").await.unwrap().unwrap();
    assert_eq!(held.playbook.instructions, spec.instructions);
}
