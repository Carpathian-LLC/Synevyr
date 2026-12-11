use std::fs;

use super::super::{Folder, Limits};
use crate::SandboxError;

/// A folder in a fresh temp folder, with small limits a test can reach.
fn folder() -> (tempfile::TempDir, Folder) {
    let temp = tempfile::tempdir().unwrap();
    let limits = Limits { file_bytes: 64, files: 4, bytes: 128 };
    let folder = Folder::at(temp.path().join("workspace")).with_limits(limits);
    (temp, folder)
}

fn paths(folder: &Folder) -> (Vec<String>, Vec<String>) {
    let listing = folder.files().unwrap();
    (listing.files.into_iter().map(|file| file.path).collect(), listing.folders)
}

fn refusal(result: Result<impl std::fmt::Debug, SandboxError>) -> String {
    let error = result.unwrap_err();
    let SandboxError::Refused(why) = error else { panic!("expected a refusal, got {error}") };
    why
}

/// Why a move refused the path it was given to move to.
fn target_refusal(result: Result<impl std::fmt::Debug, SandboxError>) -> String {
    let error = result.unwrap_err();
    let SandboxError::TargetRefused(why) = error else {
        panic!("expected a refusal of the new path, got {error}")
    };
    why
}

#[test]
fn make_file_adds_an_empty_file_and_the_folders_above_it() {
    let (_temp, folder) = folder();
    assert_eq!(folder.make("notes/today.md", false).unwrap(), "notes/today.md");
    assert_eq!(folder.read("notes/today.md", 10).unwrap().bytes, 0);
    assert_eq!(paths(&folder), (vec!["notes/today.md".to_owned()], vec!["notes".to_owned()]));
}

#[test]
fn make_folder_is_listed_while_it_is_empty() {
    let (_temp, folder) = folder();
    folder.make("drafts/old", true).unwrap();
    assert!(folder.root().join("drafts/old").is_dir());
    assert_eq!(paths(&folder), (vec![], vec!["drafts".to_owned(), "drafts/old".to_owned()]));
}

#[test]
fn make_where_something_is_already_there_in_any_case_is_refused() {
    let (_temp, folder) = folder();
    folder.write("Notes.md", "kept").unwrap();
    folder.make("drafts", true).unwrap();
    assert!(refusal(folder.make("notes.md", false)).contains("already"));
    assert!(refusal(folder.make("Drafts", true)).contains("already"));
    assert!(refusal(folder.make("notes.md", true)).contains("already"));
    assert_eq!(folder.read("Notes.md", 10).unwrap().text.as_deref(), Some("kept"));
}

#[test]
fn make_file_past_the_file_count_limit_is_refused() {
    let (_temp, folder) = folder();
    for n in 0..4 {
        folder.write(&format!("{n}.txt"), "x").unwrap();
    }
    assert!(refusal(folder.make("more.txt", false)).contains("4 files"));
    folder.make("room", true).unwrap();
}

#[test]
fn make_climbing_out_is_refused_and_makes_nothing_outside() {
    let (temp, folder) = folder();
    folder.create().unwrap();
    assert!(refusal(folder.make("../out.txt", false)).contains(".."));
    assert!(refusal(folder.make("/tmp/out", true)).contains("top of the disk"));
    assert!(!temp.path().join("out.txt").exists());
}

#[test]
fn rename_file_moves_it_into_a_folder_it_makes() {
    let (_temp, folder) = folder();
    folder.write("notes.md", "kept").unwrap();
    assert_eq!(
        folder.rename("notes.md", "archive/2026/notes.md").unwrap(),
        "archive/2026/notes.md"
    );
    assert_eq!(folder.read("archive/2026/notes.md", 10).unwrap().text.as_deref(), Some("kept"));
    assert!(matches!(folder.read("notes.md", 10), Err(SandboxError::NotFound(_))));
}

#[test]
fn rename_folder_moves_everything_in_it() {
    let (_temp, folder) = folder();
    folder.write("reports/q3/notes.md", "x").unwrap();
    folder.make("reports/empty", true).unwrap();
    folder.rename("Reports", "old").unwrap();
    let (files, folders) = paths(&folder);
    assert_eq!(files, ["old/q3/notes.md"]);
    assert_eq!(folders, ["old", "old/empty", "old/q3"]);
}

#[test]
fn rename_onto_something_already_there_is_refused() {
    let (_temp, folder) = folder();
    folder.write("a.md", "a").unwrap();
    folder.write("b.md", "b").unwrap();
    assert!(target_refusal(folder.rename("a.md", "B.md")).contains("already"));
    assert_eq!(folder.read("b.md", 10).unwrap().text.as_deref(), Some("b"));
}

#[test]
fn rename_changing_only_case_renames_the_file() {
    let (_temp, folder) = folder();
    folder.write("notes.md", "x").unwrap();
    assert_eq!(folder.rename("notes.md", "Notes.md").unwrap(), "Notes.md");
    assert_eq!(paths(&folder).0, ["Notes.md"]);
}

#[test]
fn rename_folder_into_itself_is_refused() {
    let (_temp, folder) = folder();
    folder.write("reports/notes.md", "x").unwrap();
    assert!(target_refusal(folder.rename("reports", "Reports/inner")).contains("inside itself"));
    assert_eq!(paths(&folder).0, ["reports/notes.md"]);
}

#[test]
fn rename_missing_is_not_found() {
    let (_temp, folder) = folder();
    folder.create().unwrap();
    assert!(matches!(folder.rename("gone.md", "here.md"), Err(SandboxError::NotFound(_))));
}

#[test]
fn rename_climbing_out_is_refused_and_moves_nothing() {
    let (temp, folder) = folder();
    folder.write("notes.md", "x").unwrap();
    assert!(target_refusal(folder.rename("notes.md", "../notes.md")).contains(".."));
    assert!(refusal(folder.rename("../workspace/notes.md", "kept.md")).contains(".."));
    assert!(!temp.path().join("notes.md").exists());
    assert_eq!(paths(&folder).0, ["notes.md"]);
}

#[test]
fn delete_file_keeps_the_folder_it_leaves_empty() {
    let (_temp, folder) = folder();
    folder.write("reports/q3/notes.txt", "x").unwrap();
    folder.delete("Reports/Q3/notes.txt").unwrap();
    assert_eq!(paths(&folder), (vec![], vec!["reports".to_owned(), "reports/q3".to_owned()]));
}

#[test]
fn delete_folder_removes_everything_in_it() {
    let (_temp, folder) = folder();
    folder.write("reports/q3/notes.txt", "x").unwrap();
    folder.write("keep.txt", "x").unwrap();
    folder.delete("reports").unwrap();
    assert_eq!(paths(&folder), (vec!["keep.txt".to_owned()], vec![]));
}

#[test]
fn delete_missing_is_not_found_and_climbing_out_is_refused() {
    let (temp, folder) = folder();
    fs::write(temp.path().join("outside.txt"), "x").unwrap();
    folder.create().unwrap();
    assert!(matches!(folder.delete("gone.txt"), Err(SandboxError::NotFound(_))));
    assert!(refusal(folder.delete("../outside.txt")).contains(".."));
    assert!(temp.path().join("outside.txt").exists());
}

#[cfg(unix)]
#[test]
fn links_leading_out_are_never_followed_by_make_rename_or_delete() {
    let (temp, folder) = folder();
    let outside = temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("secret.txt"), "secret").unwrap();
    folder.write("notes.md", "x").unwrap();
    std::os::unix::fs::symlink(&outside, folder.root().join("out")).unwrap();
    std::os::unix::fs::symlink(outside.join("secret.txt"), folder.root().join("link.txt")).unwrap();
    assert!(refusal(folder.make("out/new.txt", false)).contains("link"));
    assert!(refusal(folder.make("out/new", true)).contains("link"));
    assert!(target_refusal(folder.rename("notes.md", "out/notes.md")).contains("link"));
    assert!(refusal(folder.rename("out/secret.txt", "taken.txt")).contains("link"));
    assert!(refusal(folder.delete("out/secret.txt")).contains("link"));
    assert!(refusal(folder.delete("out")).contains("link"));
    assert!(refusal(folder.delete("link.txt")).contains("link"));
    let mut left: Vec<String> = fs::read_dir(&outside)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["secret.txt"]);
    assert_eq!(fs::read_to_string(outside.join("secret.txt")).unwrap(), "secret");
}
