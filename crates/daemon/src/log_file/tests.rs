use std::path::Path;

use super::{append, previous};

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// A log at `name` whose previous file can't be replaced: a folder in its place fails the move
/// on every system, as a program holding the log open does on Windows.
fn held(folder: &Path, name: &str) -> std::path::PathBuf {
    let path = folder.join(name);
    std::fs::create_dir(previous(&path)).unwrap();
    std::fs::write(previous(&path).join("held"), "").unwrap();
    path
}

#[test]
fn append_within_the_limit_keeps_every_line_in_one_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("model-calls.jsonl");
    append(&path, "a\n", 100).unwrap();
    append(&path, "b\n", 100).unwrap();
    assert_eq!(read(&path), "a\nb\n");
    assert!(!previous(&path).exists());
}

#[test]
fn append_past_the_limit_moves_the_log_to_the_previous_file_and_starts_a_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("model-calls.jsonl");
    append(&path, "a\n", 4).unwrap();
    append(&path, "bb\n", 4).unwrap();
    assert_eq!((read(&path), read(&previous(&path))), ("bb\n".into(), "a\n".into()));
    append(&path, "c\n", 4).unwrap();
    assert_eq!((read(&path), read(&previous(&path))), ("c\n".into(), "bb\n".into()));
}

#[test]
fn append_past_the_limit_when_the_log_cannot_be_set_aside_still_writes_the_line() {
    let folder = tempfile::tempdir().unwrap();
    let path = held(folder.path(), "model-calls.jsonl");
    append(&path, "a\n", 4).unwrap();
    append(&path, "bb\n", 4).unwrap();
    assert_eq!(read(&path), "a\nbb\n");
}

#[test]
fn append_past_the_limit_when_the_log_cannot_be_set_aside_returns_why_without_failing() {
    let folder = tempfile::tempdir().unwrap();
    let path = held(folder.path(), "daemon.log");
    assert!(append(&path, "a\n", 4).unwrap().is_none());
    assert!(append(&path, "bb\n", 4).unwrap().is_some());
}

#[test]
fn append_line_longer_than_the_limit_to_an_empty_log_still_writes_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("model-calls.jsonl");
    append(&path, "too long\n", 4).unwrap();
    assert_eq!(read(&path), "too long\n");
}

#[test]
fn previous_keeps_each_log_kind_and_marks_it_previous() {
    let folder = Path::new("home");
    let named = |name: &str| previous(&folder.join(name));
    assert_eq!(named("model-calls.jsonl"), folder.join("model-calls.previous.jsonl"));
    assert_eq!(named("daemon.log"), folder.join("daemon.previous.log"));
}
