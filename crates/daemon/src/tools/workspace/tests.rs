use serde_json::{Value, json};
use synevyr_sandbox::Folder;
use synevyr_sandbox::folder::FileEntry;

use super::{MAX_OUTPUT_CHARS, list, listed, read, write};

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn folder() -> (tempfile::TempDir, Folder) {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::at(dir.path().join("workspace"));
    (dir, folder)
}

#[tokio::test]
async fn list_of_an_empty_workspace_is_no_files() {
    let (_dir, folder) = folder();
    let listed = parsed(&list(&folder, &json!({})).await.unwrap());
    assert_eq!(listed, json!({ "files": [], "truncated": false }));
}

#[tokio::test]
async fn write_then_list_and_read_show_the_file_by_its_path() {
    let (_dir, folder) = folder();
    let written = write(&folder, &json!({ "path": "notes/plan.md", "text": "Step one." })).await;
    assert_eq!(parsed(&written.unwrap()), json!({ "path": "notes/plan.md", "bytes": 9 }));
    let listed = parsed(&list(&folder, &json!({})).await.unwrap());
    assert_eq!(
        (&listed["files"][0]["path"], &listed["files"][0]["bytes"]),
        (&json!("notes/plan.md"), &json!(9))
    );
    let read = parsed(&read(&folder, &json!({ "path": "notes/plan.md" })).await.unwrap());
    assert_eq!((&read["text"], &read["truncated"]), (&json!("Step one."), &json!(false)));
}

#[tokio::test]
async fn read_of_no_file_says_none_is_there() {
    let (_dir, folder) = folder();
    let why = read(&folder, &json!({ "path": "missing.txt" })).await.unwrap_err();
    assert!(why.contains("No file is at missing.txt"), "{why}");
}

#[tokio::test]
async fn read_of_a_file_that_is_not_text_says_so() {
    let (_dir, folder) = folder();
    std::fs::create_dir_all(folder.root()).unwrap();
    std::fs::write(folder.root().join("image.bin"), [0xff, 0xfe, 0x00]).unwrap();
    let why = read(&folder, &json!({ "path": "image.bin" })).await.unwrap_err();
    assert!(why.contains("isn't text"), "{why}");
}

#[tokio::test]
async fn read_of_a_long_file_is_cut_to_the_output_limit() {
    let (_dir, folder) = folder();
    folder.write("long.txt", &"a".repeat(MAX_OUTPUT_CHARS + 10)).unwrap();
    let read = parsed(&read(&folder, &json!({ "path": "long.txt" })).await.unwrap());
    assert_eq!(read["text"].as_str().unwrap().len(), MAX_OUTPUT_CHARS);
    assert_eq!(read["truncated"], json!(true));
}

#[tokio::test]
async fn write_of_a_path_outside_the_workspace_is_refused_and_writes_nothing() {
    let (dir, folder) = folder();
    let why = write(&folder, &json!({ "path": "../escaped.txt", "text": "out" })).await;
    assert!(why.is_err());
    assert!(!dir.path().join("escaped.txt").exists());
}

#[tokio::test]
async fn write_with_an_argument_it_does_not_take_is_refused_naming_the_tool() {
    let (_dir, folder) = folder();
    let why = write(&folder, &json!({ "path": "a.txt", "text": "a", "mode": "append" })).await;
    let why = why.unwrap_err();
    assert!(why.contains("workspace_write") && why.contains("mode"), "{why}");
}

#[test]
fn listed_stops_before_the_files_pass_the_budget_and_says_it_stopped() {
    let entry = |n: usize| FileEntry { path: format!("file-{n}.txt"), bytes: 1, modified_at: 0 };
    let files: Vec<FileEntry> = (0..10).map(entry).collect();
    let one = json!({ "path": "file-0.txt", "bytes": 1, "modified_at": 0 }).to_string().len();
    let shown = parsed(&listed(&files, false, one * 3 + 2));
    assert_eq!(shown["files"].as_array().unwrap().len(), 3);
    assert_eq!(shown["truncated"], json!(true));
    let all = parsed(&listed(&files, false, usize::MAX));
    assert_eq!((all["files"].as_array().unwrap().len(), &all["truncated"]), (10, &json!(false)));
}
