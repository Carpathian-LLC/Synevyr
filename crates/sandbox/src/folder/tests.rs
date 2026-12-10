use std::fs;

use super::*;

/// A folder in a fresh temp folder, with small limits a test can reach.
fn folder() -> (tempfile::TempDir, Folder) {
    let temp = tempfile::tempdir().unwrap();
    let limits = Limits { file_bytes: 64, files: 4, bytes: 128 };
    let folder = Folder::at(temp.path().join("workspace")).with_limits(limits);
    (temp, folder)
}

fn paths(folder: &Folder) -> Vec<String> {
    folder.files().unwrap().files.into_iter().map(|file| file.path).collect()
}

#[test]
fn write_then_read_gives_the_text_back() {
    let (_temp, folder) = folder();
    let written = folder.write("notes.txt", "hello").unwrap();
    assert_eq!(written, Written { path: "notes.txt".to_owned(), bytes: 5 });
    let read = folder.read("notes.txt", 100).unwrap();
    assert_eq!(read.text.as_deref(), Some("hello"));
    assert_eq!((read.bytes, read.truncated), (5, false));
}

#[test]
fn write_creates_the_folders_a_path_names() {
    let (_temp, folder) = folder();
    folder.write("reports/q3/notes.txt", "x").unwrap();
    assert!(folder.root().join("reports/q3/notes.txt").is_file());
}

#[test]
fn write_same_name_in_another_case_replaces_the_file_on_every_system() {
    let (_temp, folder) = folder();
    folder.write("Reports/Notes.txt", "first").unwrap();
    let written = folder.write("reports/notes.TXT", "second").unwrap();
    assert_eq!(written.path, "Reports/Notes.txt");
    assert_eq!(paths(&folder), ["Reports/Notes.txt"]);
    assert_eq!(folder.read("REPORTS/notes.txt", 100).unwrap().text.as_deref(), Some("second"));
}

#[test]
fn read_in_another_case_names_the_file_as_it_is_on_disk() {
    let (_temp, folder) = folder();
    folder.write("Reports/Notes.txt", "kept").unwrap();
    assert_eq!(folder.read("reports/NOTES.txt", 100).unwrap().path, "Reports/Notes.txt");
}

#[test]
fn write_past_the_file_size_limit_is_refused() {
    let (_temp, folder) = folder();
    let error = folder.write("big.txt", &"a".repeat(65)).unwrap_err();
    assert!(error.to_string().contains("64 bytes"), "{error}");
    assert_eq!(paths(&folder), Vec::<String>::new());
}

#[test]
fn write_past_the_file_count_limit_is_refused_but_replacing_a_file_is_not() {
    let (_temp, folder) = folder();
    for n in 0..4 {
        folder.write(&format!("{n}.txt"), "x").unwrap();
    }
    let error = folder.write("4.txt", "x").unwrap_err();
    assert!(error.to_string().contains("4 files"), "{error}");
    folder.write("0.txt", "replaced").unwrap();
}

#[test]
fn write_past_the_folder_size_limit_is_refused() {
    let (_temp, folder) = folder();
    folder.write("a.txt", &"a".repeat(64)).unwrap();
    folder.write("b.txt", &"b".repeat(64)).unwrap();
    let error = folder.write("c.txt", "c").unwrap_err();
    assert!(error.to_string().contains("128 bytes"), "{error}");
    folder.write("b.txt", &"b".repeat(63)).unwrap();
}

#[test]
fn write_through_a_file_named_as_a_folder_is_refused() {
    let (_temp, folder) = folder();
    folder.write("notes.txt", "x").unwrap();
    let error = folder.write("notes.txt/inner.txt", "x").unwrap_err();
    assert!(error.to_string().contains("is a file, not a folder"), "{error}");
}

#[test]
fn write_onto_a_folder_is_refused() {
    let (_temp, folder) = folder();
    folder.write("reports/notes.txt", "x").unwrap();
    let error = folder.write("reports", "x").unwrap_err();
    assert!(error.to_string().contains("is a folder"), "{error}");
}

#[test]
fn write_refused_path_writes_nothing_outside() {
    let (temp, folder) = folder();
    assert!(matches!(folder.write("../outside.txt", "x"), Err(SandboxError::Refused(_))));
    assert!(!temp.path().join("outside.txt").exists());
}

#[test]
fn read_missing_file_is_not_found() {
    let (_temp, folder) = folder();
    let missing = folder.read("nothing.txt", 10);
    assert!(matches!(missing, Err(SandboxError::NotFound(path)) if path == "nothing.txt"));
    folder.write("reports/notes.txt", "x").unwrap();
    assert!(matches!(folder.read("reports/other.txt", 10), Err(SandboxError::NotFound(_))));
}

#[test]
fn read_past_max_bytes_is_cut_on_a_character_boundary() {
    let (_temp, folder) = folder();
    folder.write("accent.txt", "caf\u{e9}s").unwrap();
    let read = folder.read("accent.txt", 4).unwrap();
    assert_eq!(read.text.as_deref(), Some("caf"));
    assert_eq!((read.bytes, read.truncated), (6, true));
}

#[test]
fn read_file_that_is_not_text_has_no_text() {
    let (_temp, folder) = folder();
    folder.write("seed.txt", "x").unwrap();
    fs::write(folder.root().join("image.png"), [0x89, b'P', b'N', b'G', 0xff, 0xfe]).unwrap();
    let read = folder.read("image.png", 100).unwrap();
    assert_eq!((read.text, read.bytes), (None, 6));
}

#[test]
fn read_folder_is_refused() {
    let (_temp, folder) = folder();
    folder.write("reports/notes.txt", "x").unwrap();
    assert!(folder.read("reports", 10).unwrap_err().to_string().contains("is a folder"));
}

#[cfg(unix)]
#[test]
fn link_leading_out_is_refused_and_left_out_of_the_list() {
    let (temp, folder) = folder();
    fs::write(temp.path().join("secret.txt"), "secret").unwrap();
    folder.write("notes.txt", "x").unwrap();
    std::os::unix::fs::symlink(temp.path().join("secret.txt"), folder.root().join("link.txt"))
        .unwrap();
    std::os::unix::fs::symlink(temp.path(), folder.root().join("out")).unwrap();
    let error = folder.read("link.txt", 100).unwrap_err();
    assert!(error.to_string().contains("link"), "{error}");
    assert!(folder.read("out/secret.txt", 100).unwrap_err().to_string().contains("link"));
    assert!(folder.write("out/new.txt", "x").unwrap_err().to_string().contains("link"));
    assert!(!temp.path().join("new.txt").exists());
    assert_eq!(paths(&folder), ["notes.txt"]);
}

#[test]
fn files_lists_each_file_by_path_with_its_size_and_skips_folders() {
    let (_temp, folder) = folder();
    folder.write("b.txt", "bb").unwrap();
    folder.write("a/z.txt", "z").unwrap();
    fs::create_dir(folder.root().join("empty")).unwrap();
    let listing = folder.files().unwrap();
    let shown: Vec<(&str, u64)> =
        listing.files.iter().map(|file| (file.path.as_str(), file.bytes)).collect();
    assert_eq!(shown, [("a/z.txt", 1), ("b.txt", 2)]);
    assert!(!listing.truncated);
    assert!(listing.files.iter().all(|file| file.modified_at > 0));
}

#[test]
fn files_of_a_folder_never_made_is_empty() {
    let (_temp, folder) = folder();
    assert_eq!(folder.files().unwrap(), Listing::default());
    assert_eq!(folder.usage().unwrap(), Usage::default());
}

#[test]
fn files_past_the_list_limit_says_more_were_left_out() {
    let temp = tempfile::tempdir().unwrap();
    let folder = Folder::at(temp.path());
    for n in 0..=MAX_LISTED {
        fs::write(temp.path().join(format!("{n}.txt")), "").unwrap();
    }
    let listing = folder.files().unwrap();
    assert_eq!(listing.files.len(), MAX_LISTED);
    assert!(listing.truncated);
}

#[test]
fn files_past_the_walk_limit_says_more_were_left_out_with_fewer_files_than_the_list_limit() {
    let temp = tempfile::tempdir().unwrap();
    let folder = Folder::at(temp.path());
    for n in 0..lookup::MAX_WALKED {
        fs::create_dir(temp.path().join(format!("{n}"))).unwrap();
    }
    fs::write(temp.path().join("only.txt"), "").unwrap();
    assert!(folder.files().unwrap().truncated);
    assert!(folder.usage().unwrap().more);
}

#[test]
fn usage_counts_files_and_bytes() {
    let (_temp, folder) = folder();
    folder.write("a.txt", "aaa").unwrap();
    folder.write("b/c.txt", "cc").unwrap();
    assert_eq!(folder.usage().unwrap(), Usage { files: 2, bytes: 5, more: false });
}

#[test]
fn over_limits_names_what_is_over() {
    let (_temp, folder) = folder();
    assert_eq!(folder.over_limits().unwrap(), None);
    for n in 0..5 {
        fs::create_dir_all(folder.root()).unwrap();
        fs::write(folder.root().join(format!("{n}.txt")), "x").unwrap();
    }
    assert!(folder.over_limits().unwrap().unwrap().contains("4 files"));
}

#[test]
fn over_limits_past_the_walk_limit_names_the_entries_walked_not_the_file_limit() {
    let temp = tempfile::tempdir().unwrap();
    let folder = Folder::at(temp.path());
    for n in 0..lookup::MAX_WALKED {
        fs::create_dir(temp.path().join(format!("{n}"))).unwrap();
    }
    fs::write(temp.path().join("only.txt"), "").unwrap();
    let over = folder.over_limits().unwrap().unwrap();
    assert!(over.contains(&format!("{} files and folders", lookup::MAX_WALKED)), "{over}");
    let refused = folder.write("more.txt", "x").unwrap_err().to_string();
    assert!(refused.contains(&format!("{} files and folders", lookup::MAX_WALKED)), "{refused}");
}

#[test]
fn delete_removes_the_file_and_the_folders_it_left_empty() {
    let (_temp, folder) = folder();
    folder.write("reports/q3/notes.txt", "x").unwrap();
    folder.write("reports/keep.txt", "x").unwrap();
    folder.delete("Reports/Q3/notes.txt").unwrap();
    assert!(!folder.root().join("reports/q3").exists());
    assert_eq!(paths(&folder), ["reports/keep.txt"]);
}

#[test]
fn delete_folder_or_missing_file_is_refused() {
    let (_temp, folder) = folder();
    folder.write("reports/notes.txt", "x").unwrap();
    assert!(folder.delete("reports").unwrap_err().to_string().contains("is a folder"));
    assert!(matches!(folder.delete("gone.txt"), Err(SandboxError::NotFound(_))));
}

#[test]
fn clear_removes_every_file_and_folder_but_keeps_the_workspace() {
    let (_temp, folder) = folder();
    folder.write("a.txt", "x").unwrap();
    folder.write("b/c/d.txt", "x").unwrap();
    folder.clear().unwrap();
    assert!(folder.root().is_dir());
    assert_eq!(fs::read_dir(folder.root()).unwrap().count(), 0);
}

#[test]
fn clear_of_a_folder_never_made_does_nothing() {
    let (_temp, folder) = folder();
    folder.clear().unwrap();
}
