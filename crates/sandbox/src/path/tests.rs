use proptest::prelude::*;

use super::*;

fn refused(path: &str) -> String {
    match split_path(path) {
        Err(SandboxError::Refused(why)) => why,
        other => panic!("{path} wasn't refused: {other:?}"),
    }
}

#[test]
fn split_path_relative_path_gives_each_name() {
    assert_eq!(split_path("reports/q3/notes.txt").unwrap(), ["reports", "q3", "notes.txt"]);
}

#[test]
fn split_path_dot_part_is_dropped() {
    assert_eq!(split_path("./notes.txt").unwrap(), ["notes.txt"]);
}

#[test]
fn split_path_absolute_path_is_refused() {
    assert!(refused("/etc/passwd").contains("top of the disk"));
}

#[test]
fn split_path_parent_part_is_refused() {
    assert!(refused("reports/../../secret").contains(".."));
}

#[test]
fn split_path_windows_drive_path_is_refused() {
    assert!(refused("C:/Windows/win.ini").contains(':'));
    assert!(refused("C:notes.txt").contains(':'));
}

#[test]
fn split_path_network_path_is_refused() {
    assert!(refused("\\\\server\\share\\file").contains("top of the disk"));
    assert!(refused("//server/share/file").contains("top of the disk"));
}

#[test]
fn split_path_backslash_says_to_use_a_slash() {
    assert!(refused("reports\\notes.txt").contains("Use / instead"));
}

#[test]
fn split_path_reserved_device_names_are_refused_in_any_case_and_with_any_extension() {
    for name in ["CON", "nul", "Aux.txt", "com1", "LPT9.log", "COM\u{b9}", "conin$"] {
        assert!(refused(name).contains("device"), "{name}");
    }
}

#[test]
fn split_path_names_that_only_start_like_a_device_are_kept() {
    for name in ["console.txt", "nullable.py", "com10", "lpt"] {
        assert!(split_path(name).is_ok(), "{name}");
    }
}

#[test]
fn split_path_trailing_dot_or_space_is_refused() {
    assert!(refused("notes.").contains("ends in a dot or a space"));
    assert!(refused("notes ").contains("ends in a dot or a space"));
}

#[test]
fn split_path_hidden_character_is_refused() {
    assert!(refused("notes\u{202e}txt.py").contains("hidden character"));
    assert!(refused("notes\n.txt").contains("hidden character"));
}

#[test]
fn split_path_empty_or_doubled_slash_is_refused() {
    assert!(refused("").contains("Name a file"));
    assert!(refused("reports//notes.txt").contains("two slashes"));
}

#[test]
fn split_path_too_long_or_too_deep_is_refused() {
    assert!(refused(&"a".repeat(MAX_PATH_CHARS + 1)).contains("longer than"));
    assert!(refused(&vec!["a"; MAX_DEPTH + 1].join("/")).contains("folders deep"));
}

#[test]
fn same_name_ignores_case_everywhere() {
    assert!(same_name("Notes.TXT", "notes.txt"));
    assert!(!same_name("notes.txt", "notes.md"));
}

proptest! {
    #[test]
    fn split_path_any_accepted_path_stays_inside(path in "[ -~]{0,40}") {
        if let Ok(parts) = split_path(&path) {
            prop_assert!(!parts.is_empty());
            for part in &parts {
                prop_assert!(!part.is_empty());
                prop_assert!(part != "..");
                prop_assert!(!part.contains(['/', '\\', ':']));
            }
        }
    }

    #[test]
    fn split_path_any_path_with_a_parent_part_is_refused(
        before in "[a-z]{1,8}",
        after in "[a-z]{1,8}",
    ) {
        let path = format!("{before}/../{after}");
        prop_assert!(split_path(&path).is_err());
    }
}
