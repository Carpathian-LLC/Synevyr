use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{SHELL_LIMIT, Shell, Unread, login_shell, marker, parsed, started_as, through_markers};

/// No limit at all: tokio sets no timer for a wait this long. A stand-in shell that answers
/// can take seconds to start on a loaded machine, where macOS checks each new script the first
/// time it runs, so a test of one that answers waits for it however long that takes.
pub(crate) const NO_LIMIT: Duration = Duration::MAX;

/// Writes a shell script called `name` in `folder` that this account may run, such as a
/// stand-in login shell.
#[cfg(unix)]
pub(crate) fn script(folder: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = folder.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// The marker the parsing tests' output carries.
const M: &str = "__SYNEVYR_SHELL_ENV__0123456789abcdef";

fn vars(pairs: &[(&str, &str)]) -> HashMap<String, OsString> {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).into())).collect()
}

/// The output of a login shell: `before` from its startup files, the marker, `variables`,
/// each ended by a NUL as `env -0` ends it, the marker again, and `after`.
fn shell_output(before: &str, variables: &[&[u8]], after: &str) -> Vec<u8> {
    let mut output = format!("{before}{M}\n").into_bytes();
    for variable in variables {
        output.extend_from_slice(variable);
        output.push(0);
    }
    output.extend_from_slice(format!("{M}\n{after}").as_bytes());
    output
}

#[test]
fn marker_is_new_for_each_read() {
    assert_ne!(marker(), marker());
}

#[test]
fn parsed_takes_the_variables_between_the_markers_and_skips_what_the_startup_files_print() {
    let variables: [&[u8]; 3] = [b"PATH=/opt/bin:/usr/bin", b"NOTE=one\ntwo", b"QUERY=a=b"];
    let output = shell_output("Welcome back\n", &variables, "Goodbye\n");
    let expected = vars(&[("PATH", "/opt/bin:/usr/bin"), ("NOTE", "one\ntwo"), ("QUERY", "a=b")]);
    assert_eq!(parsed(&output, M), Some(expected));
}

/// Kept as the system holds it, so an add that needs it can say it isn't valid text.
#[cfg(unix)]
#[test]
fn parsed_keeps_a_value_that_isnt_unicode() {
    use std::os::unix::ffi::OsStringExt;
    let output = shell_output("", &[b"GOOD=yes", b"BAD=\xff"], "");
    let mut expected = vars(&[("GOOD", "yes")]);
    expected.insert("BAD".to_owned(), OsString::from_vec(b"\xff".to_vec()));
    assert_eq!(parsed(&output, M), Some(expected));
}

/// No one can give a name that isn't Unicode, so no add needs one.
#[test]
fn parsed_passes_over_a_variable_whose_name_isnt_unicode() {
    let output = shell_output("", &[b"GOOD=yes", b"\xff=bad"], "");
    assert_eq!(parsed(&output, M), Some(vars(&[("GOOD", "yes")])));
}

#[test]
fn parsed_without_both_markers_or_with_nothing_between_them_is_none() {
    assert_eq!(parsed(b"PATH=/usr/bin\0", M), None);
    assert_eq!(parsed(format!("{M}\nPATH=/usr/bin\0").as_bytes(), M), None);
    assert_eq!(parsed(&shell_output("", &[], ""), M), None);
}

#[test]
fn parsed_stops_at_the_marker_after_the_first() {
    let output = shell_output("", &[b"GOOD=yes"], &format!("LATE=no\0{M}\n"));
    assert_eq!(parsed(&output, M), Some(vars(&[("GOOD", "yes")])));
}

/// The variables end at the marker right after a NUL, and no value can hold a NUL.
#[test]
fn parsed_reads_past_a_value_holding_the_marker() {
    let trap = format!("TRAP=before {M}\nafter");
    let output = shell_output("", &[trap.as_bytes(), b"GOOD=yes"], "");
    let expected = vars(&[("TRAP", &format!("before {M}\nafter")), ("GOOD", "yes")]);
    assert_eq!(parsed(&output, M), Some(expected));
}

#[tokio::test]
async fn through_markers_of_output_that_never_ends_stops_at_the_read_limit() {
    let endless = tokio::io::repeat(b'x');
    assert_eq!(through_markers(endless, M).await, Err(Unread::TooLong));
}

#[tokio::test]
async fn through_markers_of_output_that_ends_before_the_second_marker_has_ended() {
    let cut = format!("{M}\nGOOD=yes\0");
    assert_eq!(through_markers(cut.as_bytes(), M).await, Err(Unread::Ended));
}

#[tokio::test]
async fn through_markers_stops_at_the_second_marker_without_waiting_for_the_end() {
    let output = shell_output("Welcome back\n", &[b"GOOD=yes"], "");
    let (mut held, reader) = tokio::io::duplex(output.len() + 1);
    tokio::io::AsyncWriteExt::write_all(&mut held, &output).await.unwrap();
    assert_eq!(through_markers(reader, M).await, Ok(output));
}

#[test]
fn started_as_a_shell_is_interactive_and_a_login_shell_under_its_own_name() {
    for shell in ["/bin/zsh", "/bin/bash", "/usr/bin/fish"] {
        assert_eq!(started_as(Path::new(shell)), (["-i", "-l", "-c"].as_slice(), None), "{shell}");
    }
}

/// csh and tcsh refuse `-l` beside any other flag, and a leading dash on the name they're
/// started under makes them login shells instead, which read `.login` too.
#[test]
fn started_as_csh_or_tcsh_is_interactive_under_its_name_with_a_dash() {
    for name in ["csh", "tcsh"] {
        let shell = PathBuf::from("/bin").join(name);
        let expected = (["-i", "-c"].as_slice(), Some(format!("-{name}")));
        assert_eq!(started_as(&shell), expected, "{name}");
    }
}

#[test]
fn login_shell_is_the_users_shell_only_when_no_terminal_started_the_app() {
    let zsh = Some(OsString::from("/bin/zsh"));
    let expected = (!cfg!(windows)).then(|| PathBuf::from("/bin/zsh"));
    assert_eq!(login_shell(zsh.clone(), false), expected);
    assert_eq!(login_shell(zsh, true), None);
    assert_eq!(login_shell(None, false), None);
    assert_eq!(login_shell(Some(OsString::new()), false), None);
}

#[tokio::test]
async fn vars_of_given_values_are_those_values() {
    let shell = Shell::with(vars(&[("TOKEN", "token-abcdefgh")]));
    assert_eq!(shell.vars().await.get("TOKEN"), Some("token-abcdefgh".into()));
    assert_eq!(shell.vars().await.get("PATH"), None);
}

#[tokio::test]
async fn vars_of_a_shell_that_cant_start_are_this_processs_own() {
    let shell = Shell::login(PathBuf::from("/no/such/folder/sh"), NO_LIMIT);
    assert_eq!(shell.vars().await.get("PATH"), std::env::var_os("PATH"));
}

#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::future::{Future, poll_fn};
    use std::io::{BufRead, BufReader, Read};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{self, Receiver};
    use std::task::Poll;
    use std::thread;
    use std::time::Duration;

    use super::super::Shell;
    use super::{NO_LIMIT, SHELL_LIMIT, script};

    /// How long a test waits for a killed program to end. It ends at once; the limit only
    /// keeps a kill that never came from hanging the run.
    const ENDED_LIMIT: Duration = Duration::from_secs(10);

    /// A named pipe in `folder`. Its reader reaches the end only once every process holding it
    /// for writing has ended, so a stand-in shell's child that holds it shows when that child
    /// is gone.
    fn named_pipe(folder: &Path) -> PathBuf {
        let path = folder.join("held");
        let made = std::process::Command::new("mkfifo").arg(&path).status().unwrap();
        assert!(made.success(), "mkfifo: {made}");
        path
    }

    /// Reads what `held` gives to its end on another thread, and says so on the receiver.
    /// Opening a named pipe waits for a writer, so the thread opens it too.
    fn ended<R: Read>(held: impl FnOnce() -> R + Send + 'static) -> Receiver<()> {
        let (sent, received) = mpsc::channel();
        thread::spawn(move || {
            let _ = held().read_to_end(&mut Vec::new());
            let _ = sent.send(());
        });
        received
    }

    /// A program the startup files leave running may hold the shell's output open, so the
    /// variables are taken at the closing marker, without waiting for the output to end.
    #[tokio::test]
    async fn vars_of_a_login_shell_that_leaves_a_program_holding_its_output_arrive_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let body = "sleep 600 &\nshift 3\nGREETING=hello exec /bin/sh -c \"$1\"";
        let shell = Shell::login(script(folder.path(), "sh", body), NO_LIMIT);
        assert_eq!(shell.vars().await.get("GREETING"), Some("hello".into()));
    }

    /// Once the variables are read, the shell ends, and so does every program it started.
    #[tokio::test]
    async fn vars_of_a_login_shell_leave_no_program_it_started_running() {
        let folder = tempfile::tempdir().unwrap();
        let held = named_pipe(folder.path());
        let body = format!(
            "exec 3>\"{}\"\nsleep 600 >&3 &\nexec 3>&-\nshift 3\nGREETING=hello exec /bin/sh -c \
             \"$1\"",
            held.display()
        );
        let shell = Shell::login(script(folder.path(), "sh", &body), NO_LIMIT);
        let child = ended(move || File::open(held).unwrap());
        assert_eq!(shell.vars().await.get("GREETING"), Some("hello".into()));
        child.recv_timeout(ENDED_LIMIT).unwrap();
    }

    /// A shell given up on at [`super::super::SHELL_LIMIT`] ends, and so does every program it
    /// started. The test reads the child's first line before the clock can move, so the child
    /// is known to be running when the limit comes.
    #[tokio::test(start_paused = true)]
    async fn vars_of_a_shell_that_never_answers_leave_no_program_it_started_running() {
        let folder = tempfile::tempdir().unwrap();
        let held = named_pipe(folder.path());
        let body =
            format!("(echo started; exec sleep 600) >\"{}\" &\nexec sleep 600", held.display());
        let shell = Shell::login(script(folder.path(), "sh", &body), SHELL_LIMIT);
        let mut reading = std::pin::pin!(shell.vars());
        poll_fn(|context| {
            let _ = reading.as_mut().poll(context);
            Poll::Ready(())
        })
        .await;
        let mut child = BufReader::new(File::open(held).unwrap());
        let mut line = String::new();
        child.read_line(&mut line).unwrap();
        assert_eq!(line, "started\n");
        let child = ended(move || child);
        reading.await;
        child.recv_timeout(ENDED_LIMIT).unwrap();
    }

    /// A shell that prints more than the read holds is given up on at once, as one that takes
    /// too long is: its variables are this process's own, and every program it started ends.
    #[tokio::test]
    async fn vars_of_a_shell_that_prints_without_end_leave_no_program_it_started_running() {
        let folder = tempfile::tempdir().unwrap();
        let held = named_pipe(folder.path());
        let body = format!(
            "exec 3>\"{}\"\nsleep 600 >&3 &\nexec 3>&-\nexec cat /dev/zero",
            held.display()
        );
        let shell = Shell::login(script(folder.path(), "sh", &body), NO_LIMIT);
        let child = ended(move || File::open(held).unwrap());
        assert_eq!(shell.vars().await.get("PATH"), std::env::var_os("PATH"));
        child.recv_timeout(ENDED_LIMIT).unwrap();
    }

    /// A login shell is started interactive, so it reads the files a terminal's shell reads,
    /// and what those files print around the variables is passed over.
    #[tokio::test]
    async fn vars_of_a_login_shell_are_the_ones_it_prints_when_started_as_a_terminal_would() {
        let folder = tempfile::tempdir().unwrap();
        let body = "[ \"$1 $2 $3\" = \"-i -l -c\" ] || exit 1\necho Welcome back\nshift 3\n\
                    GREETING=hello exec /bin/sh -c \"$1\"";
        let shell = Shell::login(script(folder.path(), "sh", body), NO_LIMIT);
        assert_eq!(shell.vars().await.get("GREETING"), Some("hello".into()));
    }

    /// No value ends the read early, even one holding the marker this read prints, which the
    /// stand-in takes from its own command.
    #[tokio::test]
    async fn vars_of_a_login_shell_with_a_value_holding_the_marker_are_read_whole() {
        let folder = tempfile::tempdir().unwrap();
        let body = "shift 3\nmarker=${1#echo }\nmarker=${marker%%;*}\n\
                    TRAP=\"before $marker after\" GREETING=hello exec /bin/sh -c \"$1\"";
        let shell = Shell::login(script(folder.path(), "sh", body), NO_LIMIT);
        let vars = shell.vars().await;
        let trap = vars.get("TRAP").and_then(|trap| trap.into_string().ok()).unwrap_or_default();
        assert!(
            trap.starts_with("before __SYNEVYR_SHELL_ENV__") && trap.ends_with(" after"),
            "{trap}"
        );
        assert_eq!(vars.get("GREETING"), Some("hello".into()));
    }

    /// csh and tcsh refuse `-l` beside any other flag, so they're asked as interactive shells.
    #[tokio::test]
    async fn vars_of_a_csh_or_tcsh_login_shell_are_the_ones_it_prints() {
        let body = "[ \"$1 $2\" = \"-i -c\" ] || exit 1\nshift 2\n\
                    GREETING=hello exec /bin/sh -c \"$1\"";
        for name in ["csh", "tcsh"] {
            let folder = tempfile::tempdir().unwrap();
            let shell = Shell::login(script(folder.path(), name, body), NO_LIMIT);
            assert_eq!(shell.vars().await.get("GREETING"), Some("hello".into()), "{name}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn vars_of_a_shell_that_never_answers_are_this_processs_own() {
        let folder = tempfile::tempdir().unwrap();
        let shell = Shell::login(script(folder.path(), "sh", "exec sleep 600"), SHELL_LIMIT);
        assert_eq!(shell.vars().await.get("PATH"), std::env::var_os("PATH"));
    }

    /// Two uses at once share one read, and a later use takes the same one. The stand-in adds a
    /// line to `reads` each time it's started.
    #[tokio::test]
    async fn vars_of_a_login_shell_read_once_are_kept_for_every_later_use() {
        let folder = tempfile::tempdir().unwrap();
        let reads = folder.path().join("reads");
        let body = format!(
            "echo read >>\"{}\"\nshift 3\nGREETING=hello exec /bin/sh -c \"$1\"",
            reads.display()
        );
        let shell = Shell::login(script(folder.path(), "sh", &body), NO_LIMIT);
        let (first, second) = tokio::join!(shell.vars(), shell.vars());
        let later = shell.vars().await;
        for vars in [first, second, later] {
            assert_eq!(vars.get("GREETING"), Some("hello".into()));
        }
        assert_eq!(std::fs::read_to_string(reads).unwrap(), "read\n");
    }

    /// A read that fails or prints without end leaves this process's own variables for that
    /// use alone, so a shell fixed since is read at the next one. The stand-in fails the first
    /// time it's started and answers after.
    #[tokio::test]
    async fn vars_after_a_read_that_failed_are_read_again_at_the_next_use() {
        for failing in ["exit 1", "exec cat /dev/zero"] {
            let folder = tempfile::tempdir().unwrap();
            let tried = folder.path().join("tried");
            let body = format!(
                "[ -e \"{0}\" ] || {{ : >\"{0}\"; {failing}; }}\nshift 3\n\
                 LATE_GREETING=hello exec /bin/sh -c \"$1\"",
                tried.display()
            );
            let shell = Shell::login(script(folder.path(), "sh", &body), NO_LIMIT);
            assert_eq!(shell.vars().await.get("LATE_GREETING"), None, "{failing}");
            assert_eq!(shell.vars().await.get("LATE_GREETING"), Some("hello".into()), "{failing}");
        }
    }
}
