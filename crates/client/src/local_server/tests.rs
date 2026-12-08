use std::ffi::OsString;
use std::path::{Path, PathBuf};

use synevyr_protocol::methods::{VariableNames, not_a_variable};
use synevyr_testkit::not_unicode;

use super::{Relative, Variable, candidates, located, variables, variables_compared};
use crate::ClientError;

/// The variable `name`, given `value`, or the shell's when it's `None`.
fn variable(name: &str, value: Option<&str>) -> Variable {
    Variable { name: name.to_owned(), value: value.map(str::to_owned) }
}

/// The value a shell that sets `TOKEN` alone has for `name`.
fn token_only(name: &str) -> Option<OsString> {
    (name == "TOKEN").then(|| OsString::from("token-abcdefgh"))
}

/// Writes a file called `name` in `folder` that this account may run.
fn program(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

#[test]
fn located_of_a_full_path_keeps_it() {
    let full = std::env::temp_dir().join("files-server");
    let found = located(&text(&full), None, &[], Relative::Refused).unwrap();
    assert_eq!(found, text(&full));
}

#[test]
fn located_of_a_full_path_without_an_extension_tries_each_extension_the_platform_adds() {
    let folder = tempfile::tempdir().unwrap();
    let wanted = program(folder.path(), "files-server.CMD");
    let full = folder.path().join("files-server");
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let found = located(&text(&full), None, &extensions, Relative::Refused);
    assert_eq!(found.unwrap(), text(&wanted));
}

/// The daemon then says the program can't be started, naming the path the user gave.
#[test]
fn located_of_a_full_path_no_extension_finds_keeps_it_as_given() {
    let folder = tempfile::tempdir().unwrap();
    let full = folder.path().join("files-server");
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let found = located(&text(&full), None, &extensions, Relative::Refused);
    assert_eq!(found.unwrap(), text(&full));
}

/// The folder sits inside the current one, so the relative path reaches it from whichever drive
/// the tests run on, on Windows too.
#[test]
fn located_of_a_relative_path_without_an_extension_tries_each_extension_the_platform_adds() {
    let folder = tempfile::tempdir_in(".").unwrap();
    program(folder.path(), "files-server.CMD");
    let inside = Path::new(folder.path().file_name().unwrap());
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let relative = inside.join("files-server");
    let found = located(&text(&relative), None, &extensions, Relative::FromCurrentFolder);
    let wanted = std::path::absolute(inside.join("files-server.CMD")).unwrap();
    assert_eq!(found.unwrap(), text(&wanted));
}

#[test]
fn located_of_a_bare_name_finds_it_in_the_first_folder_of_the_path_that_has_it() {
    let (empty, first, second) =
        (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let wanted = program(first.path(), "files-server");
    program(second.path(), "files-server");
    let path = std::env::join_paths([empty.path(), first.path(), second.path()]).unwrap();
    let found = located("files-server", Some(path), &[], Relative::FromCurrentFolder).unwrap();
    assert_eq!(found, text(&wanted));
}

#[test]
fn located_of_a_bare_name_tries_each_extension_the_platform_adds() {
    let folder = tempfile::tempdir().unwrap();
    let wanted = program(folder.path(), "files-server.CMD");
    let path = std::env::join_paths([folder.path()]).unwrap();
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let found = located("files-server", Some(path), &extensions, Relative::FromCurrentFolder);
    assert_eq!(found.unwrap(), text(&wanted));
}

#[cfg(unix)]
#[test]
fn located_passes_over_a_file_this_account_cant_run() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(first.path().join("files-server"), "").unwrap();
    let wanted = program(second.path(), "files-server");
    let path = std::env::join_paths([first.path(), second.path()]).unwrap();
    let found = located("files-server", Some(path), &[], Relative::FromCurrentFolder).unwrap();
    assert_eq!(found, text(&wanted));
}

#[test]
fn located_of_a_name_no_folder_of_the_path_has_fails_at_the_command_and_says_to_give_the_full_path()
{
    let folder = tempfile::tempdir().unwrap();
    let path = std::env::join_paths([folder.path()]).unwrap();
    let error = located("files-server", Some(path), &[], Relative::FromCurrentFolder).unwrap_err();
    assert!(
        matches!(&error, ClientError::ProgramNotFound { program } if program == "files-server")
    );
    assert_eq!(error.field().as_deref(), Some("/server/command"));
    let why = error.to_string();
    assert!(why.contains("files-server") && why.contains("full path"), "{why}");
}

#[test]
fn located_of_a_blank_name_fails_at_the_command_and_asks_for_the_program() {
    let folder = tempfile::tempdir().unwrap();
    let path = std::env::join_paths([folder.path()]).unwrap();
    let error = located(" ", Some(path), &[], Relative::FromCurrentFolder).unwrap_err();
    assert_eq!(error.field().as_deref(), Some("/server/command"));
    assert_eq!(error.to_string(), "Give the program that starts the server.");
}

#[test]
fn located_of_a_relative_path_resolves_it_from_this_folder() {
    let relative = Path::new(".").join("bin").join("files-server");
    let found = located(&text(&relative), None, &[], Relative::FromCurrentFolder).unwrap();
    let found = PathBuf::from(found);
    assert!(found.is_absolute(), "{}", found.display());
    assert!(found.ends_with(Path::new("bin").join("files-server")), "{}", found.display());
}

#[test]
fn located_of_a_relative_path_when_refused_fails_at_the_command_and_says_to_choose_it() {
    let relative = Path::new("bin").join("files-server");
    let error = located(&text(&relative), None, &[], Relative::Refused).unwrap_err();
    assert!(
        matches!(&error, ClientError::RelativeProgram { program } if *program == text(&relative))
    );
    assert_eq!(error.field().as_deref(), Some("/server/command"));
    let why = error.to_string();
    assert!(why.contains("Choose File") && why.contains("full path"), "{why}");
}

#[test]
fn located_of_a_bare_name_when_relative_paths_are_refused_still_searches_the_path() {
    let folder = tempfile::tempdir().unwrap();
    let wanted = program(folder.path(), "files-server");
    let path = std::env::join_paths([folder.path()]).unwrap();
    let found = located("files-server", Some(path), &[], Relative::Refused).unwrap();
    assert_eq!(found, text(&wanted));
}

/// A shell searches a `PATH` folder that isn't a full path, such as `node_modules/.bin`, from
/// the current folder, and the daemon takes only a full path.
#[test]
fn located_of_a_bare_name_in_a_relative_folder_of_the_path_gives_its_full_path() {
    let folder = tempfile::tempdir_in(".").unwrap();
    program(folder.path(), "files-server");
    let inside = Path::new(folder.path().file_name().unwrap());
    let path = std::env::join_paths([inside]).unwrap();
    let found = located("files-server", Some(path), &[], Relative::FromCurrentFolder).unwrap();
    assert_eq!(found, text(&std::path::absolute(inside.join("files-server")).unwrap()));
}

/// A shell reads an empty `PATH` entry, as in `/usr/bin::/bin`, as the current folder.
#[test]
fn located_of_a_bare_name_in_the_current_folder_an_empty_path_entry_names_gives_its_full_path() {
    let here = tempfile::Builder::new().prefix("files-server").tempfile_in(".").unwrap();
    let name = here.path().file_name().unwrap().to_str().unwrap().to_owned();
    program(Path::new("."), &name);
    let found = located(&name, Some(OsString::new()), &[], Relative::FromCurrentFolder).unwrap();
    assert_eq!(found, text(&std::path::absolute(&name).unwrap()));
}

/// The app's current folder is none its user chose, so a `PATH` folder that isn't a full path
/// could be any folder, and the search passes over it to the next.
#[test]
fn located_of_a_bare_name_when_relative_paths_are_refused_passes_over_a_relative_path_folder() {
    let (relative, full) = (tempfile::tempdir_in(".").unwrap(), tempfile::tempdir().unwrap());
    program(relative.path(), "files-server");
    let wanted = program(full.path(), "files-server");
    let inside = Path::new(relative.path().file_name().unwrap());
    let path = std::env::join_paths([Path::new(""), inside, full.path()]).unwrap();
    let found = located("files-server", Some(path), &[], Relative::Refused).unwrap();
    assert_eq!(found, text(&wanted));
}

#[test]
fn candidates_add_each_extension_to_a_name_without_one_and_none_to_one_pathext_lists() {
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let bare = Path::new("bin").join("npx");
    let added: Vec<PathBuf> = ["npx.EXE", "npx.CMD"].map(|name| Path::new("bin").join(name)).into();
    assert_eq!(candidates(&bare, &extensions), added);
    let named = Path::new("bin").join("node.exe");
    assert_eq!(candidates(&named, &extensions), std::slice::from_ref(&named));
    assert_eq!(candidates(&bare, &[]), std::slice::from_ref(&bare));
}

/// As cmd.exe does: `python3.11` is tried as given, then as `python3.11.EXE` and so on.
#[test]
fn candidates_of_a_name_whose_extension_pathext_lacks_are_the_name_then_each_extension_added() {
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let dotted = Path::new("bin").join("python3.11");
    let expected: Vec<PathBuf> = ["python3.11", "python3.11.EXE", "python3.11.CMD"]
        .map(|name| Path::new("bin").join(name))
        .into();
    assert_eq!(candidates(&dotted, &extensions), expected);
}

/// As `CreateProcess` does: a trailing period says the name has no extension to add.
#[test]
fn candidates_of_a_name_ending_in_a_period_are_the_name_alone() {
    let extensions = [".EXE".to_owned(), ".CMD".to_owned()];
    let ended = Path::new("tools").join("server.");
    assert_eq!(candidates(&ended, &extensions), std::slice::from_ref(&ended));
}

#[test]
fn variables_take_each_value_as_given_or_the_shells_for_a_name_without_one() {
    let given =
        vec![variable("QUERY", Some("a=b")), variable("TOKEN", None), variable("EMPTY", Some(""))];
    let env: Vec<(String, String)> = variables(given, token_only).unwrap().into_iter().collect();
    let expected = [("EMPTY", ""), ("QUERY", "a=b"), ("TOKEN", "token-abcdefgh")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(env, expected);
}

/// Checked as typed, with the daemon's own rule and reason, and before the shell is asked, so
/// even a name the shell has is refused for what it is. Joined into `A=B=c` and split again,
/// the name `A=B` would have been `A`.
#[test]
fn variables_of_a_name_no_program_can_read_fail_at_it_with_the_daemons_reason() {
    for (name, value, pointer) in [
        ("MY-TOKEN", None, "/server/env/MY-TOKEN"),
        ("A=B", Some("c"), "/server/env/A=B"),
        ("a/b", None, "/server/env/a~1b"),
        ("", Some("c"), "/server/env/"),
    ] {
        let given = vec![variable("TOKEN", None), variable(name, value)];
        let error = variables(given, |_| Some("set".into())).unwrap_err();
        assert!(matches!(&error, ClientError::NotAVariableName { variable } if variable == name));
        assert_eq!(error.field().as_deref(), Some(pointer));
        assert_eq!(error.to_string(), not_a_variable(name));
    }
}

#[test]
fn variables_of_a_name_the_shell_lacks_fail_at_that_variable_and_say_to_give_its_value() {
    let error = variables(vec![variable("TOKEN", None)], |_| None).unwrap_err();
    assert!(matches!(&error, ClientError::VariableNotSet { variable } if variable == "TOKEN"));
    assert_eq!(error.field().as_deref(), Some("/server/env/TOKEN"));
    let why = error.to_string();
    assert!(why.contains("TOKEN") && why.contains("give its value"), "{why}");
}

#[test]
fn variables_of_a_name_the_shell_sets_to_invalid_text_fail_at_that_variable_and_say_so() {
    let error = variables(vec![variable("TOKEN", None)], |_| Some(not_unicode())).unwrap_err();
    assert!(matches!(&error, ClientError::VariableNotText { variable } if variable == "TOKEN"));
    assert_eq!(error.field().as_deref(), Some("/server/env/TOKEN"));
    assert_eq!(
        error.to_string(),
        "TOKEN is set in your shell, but not to valid text. Change it there, or give its value."
    );
}

#[test]
fn variables_of_a_name_given_twice_fail_at_it_and_say_to_keep_one() {
    let given = vec![variable("TOKEN", Some("a")), variable("TOKEN", None)];
    let error = variables(given, token_only).unwrap_err();
    assert!(matches!(&error, ClientError::VariableTwice { variable } if variable == "TOKEN"));
    assert_eq!(error.field().as_deref(), Some("/server/env/TOKEN"));
    assert_eq!(error.to_string(), "TOKEN is given more than once. Keep one.");
}

/// macOS and Linux tell `token` from `TOKEN`, and Windows doesn't.
#[test]
fn variables_of_names_that_differ_only_in_case_are_one_name_on_windows_alone() {
    let given = vec![variable("token", Some("a")), variable("TOKEN", Some("b"))];
    assert_eq!(variables(given, token_only).is_err(), cfg!(windows));
}

#[test]
fn variables_compared_exactly_keep_names_that_differ_in_case_apart() {
    let given = vec![variable("token", Some("a")), variable("TOKEN", Some("b"))];
    let env = variables_compared(given, token_only, VariableNames::Exact).unwrap();
    let expected = [("TOKEN", "b"), ("token", "a")].map(|(n, v)| (n.to_owned(), v.to_owned()));
    assert_eq!(env.into_iter().collect::<Vec<_>>(), expected);
}

#[test]
fn variables_compared_ignoring_case_fail_at_the_later_of_two_names_as_it_was_typed() {
    let given = vec![variable("token", Some("a")), variable("Token", Some("b"))];
    let error = variables_compared(given, token_only, VariableNames::IgnoringCase).unwrap_err();
    assert!(matches!(&error, ClientError::VariableTwice { variable } if variable == "Token"));
    assert_eq!(error.field().as_deref(), Some("/server/env/Token"));
}

#[test]
fn variable_debug_shows_the_name_and_no_value() {
    let shown = format!("{:?}", variable("TOKEN", Some("token-abcdefgh")));
    assert!(shown.contains("TOKEN") && !shown.contains("token-abcdefgh"), "{shown}");
}
