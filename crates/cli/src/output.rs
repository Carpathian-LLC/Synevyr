//! Everything `synevyr` prints, and the only place it prints.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::io::Write;

use synevyr_client::ClientError;
use synevyr_daemon::DaemonError;
use synevyr_protocol::hidden::hidden;
use synevyr_protocol::{ErrorCode, ProtocolError, RpcError};

/// How to give each `provider.add` and `integration.add` param at the command line, by the
/// JSON Pointer a daemon refusal names in its `data.field`, when its code has no hint of its
/// own. The daemon says what is wrong and what to give in words that read right in the app
/// too, so the flag that gives it is added here.
const FIELD_HINTS: [(&str, &str); 8] = [
    ("/catalog", "Run `synevyr provider catalog` to see every platform."),
    ("/name", "Choose the name with --name."),
    ("/base_url", "Give the address with --url."),
    ("/api_key", "Pipe the key in with --key-stdin."),
    ("/server/command", "Give the program and its arguments after --."),
    ("/server/env", "Give each variable as --env NAME=VALUE."),
    ("/server/url", "Give the address with --url."),
    (
        "/server/key",
        "Type the key at a hidden prompt with --ask-key, or pipe it in with --key-stdin.",
    ),
];

/// How to give each param only one command takes, by the JSON Pointer a daemon refusal names.
/// These go before a code's hint, which names the flags of the commands that share the code.
const OWN_FIELD_HINTS: [(&str, &str); 1] = [("/as", "Choose another name for the copy with --as.")];

/// How to save a playbook or skill whose name another one already has.
const NAME_TAKEN_HINT: &str =
    "Choose another name with --name, or edit the saved one with --replaces <name>.";

/// What to run for each refusal of routing, of a tool's grade, of a playbook, a skill, a
/// memory, an integration, a workspace file or a workflow, by its code. A code goes before the
/// param the refusal names, since one code points at a param that different commands give in
/// different ways, such as a playbook's name. The daemon says what to do in words that read
/// right in the app too, so the command that does it is added here.
const CODE_HINTS: [(ErrorCode, &str); 21] = [
    (
        ErrorCode::NO_PROVIDER,
        "Run `synevyr provider catalog` to see the platforms, then \
         `synevyr provider add <platform>`.",
    ),
    (
        ErrorCode::MODEL_NOT_FOUND,
        "Run `synevyr models` to see every model the providers offer now.",
    ),
    (
        ErrorCode::MODEL_REQUIRED,
        "Choose the model with --model, from the list `synevyr models` prints.",
    ),
    (ErrorCode::TOOL_NOT_FOUND, "Run `synevyr tool list` to see every tool."),
    (ErrorCode::GRADE_BELOW_FLOOR, "Run `synevyr tool list` to see each tool's floor."),
    (ErrorCode::PLAYBOOK_NOT_FOUND, "Run `synevyr playbook list` to see every playbook."),
    (ErrorCode::PLAYBOOK_EXISTS, NAME_TAKEN_HINT),
    (
        ErrorCode::PLAYBOOK_IN_USE,
        "Take it out of each workflow with `synevyr workflow save --replaces`, or on the \
         Workflows page.",
    ),
    (
        ErrorCode::PLAYBOOK_NEEDS_TOOLS,
        "Choose another with --model. `synevyr models` marks each one that can't call tools.",
    ),
    (ErrorCode::SKILL_NOT_FOUND, "Run `synevyr skill list` to see every skill."),
    (ErrorCode::SKILL_EXISTS, NAME_TAKEN_HINT),
    (
        ErrorCode::SKILL_IN_USE,
        "Run `synevyr playbook show <name>` for each one, then save it again with \
         `synevyr playbook save --replaces <name>`, leaving out this --skill.",
    ),
    (ErrorCode::MEMORY_NOT_FOUND, "Run `synevyr memory list` to see every memory and its id."),
    (ErrorCode::INTEGRATION_NOT_FOUND, "Run `synevyr integration list` to see every integration."),
    (
        ErrorCode::INTEGRATION_EXISTS,
        "Choose another name with --name, or run `synevyr integration remove <name>` first.",
    ),
    (
        ErrorCode::INTEGRATION_IN_USE,
        "Run `synevyr playbook show <name>` for each one, then save it again with \
         `synevyr playbook save --replaces <name>`, leaving out this integration's tools.",
    ),
    (
        ErrorCode::WORKSPACE_NOT_FOUND,
        "Run `synevyr workspace list` to see every workspace and its id, or make one with \
         `synevyr workspace create <name>`.",
    ),
    (ErrorCode::WORKSPACE_EXISTS, "Run `synevyr workspace list` to see the names in use."),
    (
        ErrorCode::WORKSPACE_FILE_NOT_FOUND,
        "Run `synevyr workspace files <workspace>` to see every file in it.",
    ),
    (
        ErrorCode::WORKFLOW_NOT_FOUND,
        "Run `synevyr workflow list -w <workspace>` to see every workflow in it.",
    ),
    (
        ErrorCode::WORKFLOW_EXISTS,
        "Change the name in what you save, or edit the saved one with --replaces <name>.",
    ),
];

/// How to start the daemon somewhere else, after it refuses a home other accounts can open.
const HOME_HINT: &str = "Or pass --home with a new or empty folder.";

/// How to choose a home, when Synevyr finds none or the one it has is too long for a socket.
const CHOOSE_HOME_HINT: &str = "Choose one with --home.";

/// How to start the daemon from the command line, when none is running.
const START_HINT: &str = "Or start one in a terminal of its own with `synevyr daemon`.";

/// Prints one line, as [`shown_line`] shows it.
#[expect(clippy::print_stdout, reason = "this module is the CLI's terminal output")]
pub fn line(text: &str) {
    print!("{}", shown_line(text));
}

/// What [`line`] prints for `text`: it, with any character that could hide text shown as its
/// escape, and a newline.
#[must_use]
pub fn shown_line(text: &str) -> String {
    format!("{}\n", visible(text))
}

/// Prints `text` with no newline, such as a question that waits on its line for the answer
/// typed after it, with any character that could hide text shown as its escape.
pub fn piece(text: &str) {
    shown_now(&visible(text));
}

/// Prints `text`, the next piece of a streamed answer, as it arrives, with no newline, and any
/// character that could hide text shown as its escape. `after_return` says the piece before
/// ended on a U+000D it held back, which this piece decides, and the result says whether this
/// one holds one back in turn. Once the answer ends or a call breaks into it, [`line`] of
/// `"\r"` shows a U+000D still held back, as its escape.
pub fn stream_piece(after_return: bool, text: &str) -> bool {
    let (shown, holds) = streamed(after_return, text);
    shown_now(&shown);
    holds
}

/// Prints `shown`, as it is, with no newline, and sends it to the terminal now.
#[expect(clippy::print_stdout, reason = "this module is the CLI's terminal output")]
fn shown_now(shown: &str) {
    print!("{shown}");
    // A terminal that can't be flushed has gone away; the next write reports it.
    let _ = std::io::stdout().flush();
}

/// Prints rows as aligned columns, the first row as the header, each cell as `line` shows it.
pub fn columns(rows: &[Vec<String>]) {
    let rows: Vec<Vec<Cow<'_, str>>> =
        rows.iter().map(|row| row.iter().map(|cell| visible(cell)).collect()).collect();
    let widths: Vec<usize> = (0..rows.first().map_or(0, Vec::len))
        .map(|i| {
            rows.iter()
                .filter_map(|row| row.get(i))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    for row in &rows {
        let cells: Vec<String> =
            row.iter().zip(&widths).map(|(cell, width)| format!("{cell:<width$}")).collect();
        line(cells.join("  ").trim_end());
    }
}

/// Reports the error that stopped the command, with any character that could hide text shown
/// as its escape, then the flag or command that fixes it, when the CLI has one for that error.
#[expect(clippy::print_stderr, reason = "this module is the CLI's terminal output")]
pub fn failure(error: &anyhow::Error) {
    eprintln!("error: {}", visible(&format!("{error:#}")));
    if let Some(hint) = hint(error) {
        eprintln!("{hint}");
    }
}

/// How to fix `error` at the command line: the flag or command for a daemon refusal, a daemon
/// that won't start, a home Synevyr can't use, or no daemon running.
fn hint(error: &anyhow::Error) -> Option<&'static str> {
    if let Some(error) = error.downcast_ref::<DaemonError>() {
        return daemon_hint(error);
    }
    if let Some(error) = error.downcast_ref::<ProtocolError>() {
        return home_hint(error);
    }
    match error.downcast_ref::<ClientError>()? {
        ClientError::Rpc(refusal) => refusal_hint(refusal),
        ClientError::Protocol(error) => home_hint(error),
        ClientError::NotRunning { .. } => Some(START_HINT),
        unprepared @ (ClientError::NoProgram
        | ClientError::ProgramNotFound { .. }
        | ClientError::RelativeProgram { .. }
        | ClientError::NoCurrentFolder(_)
        | ClientError::NotUnicode { .. }
        | ClientError::NotAVariableName { .. }
        | ClientError::VariableNotSet { .. }
        | ClientError::VariableNotText { .. }
        | ClientError::VariableTwice { .. }) => field_hint(&unprepared.field()?),
        ClientError::Impostor { .. } | ClientError::Io(_) | ClientError::Closed => None,
    }
}

/// For a daemon that won't start: the flag that picks another home.
fn daemon_hint(error: &DaemonError) -> Option<&'static str> {
    match error {
        DaemonError::HomeNotPrivate(_) => Some(HOME_HINT),
        DaemonError::Endpoint(error) => home_hint(error),
        DaemonError::AlreadyRunning(_)
        | DaemonError::Io { .. }
        | DaemonError::State(_)
        | DaemonError::Http(_) => None,
    }
}

/// For a home Synevyr can't find or can't listen in: the flag that chooses one.
fn home_hint(error: &ProtocolError) -> Option<&'static str> {
    match error {
        ProtocolError::NoHome | ProtocolError::SocketPathTooLong { .. } => Some(CHOOSE_HOME_HINT),
        ProtocolError::Malformed(_) | ProtocolError::Shape { .. } => None,
    }
}

/// For a daemon refusal: the flag for a param only one command takes, else the command for its
/// code, else the flag that gives the param it names.
fn refusal_hint(refusal: &RpcError) -> Option<&'static str> {
    let field = refusal.field();
    let own = OWN_FIELD_HINTS.iter().find(|(param, _)| Some(*param) == field);
    let for_code = || CODE_HINTS.iter().find(|(code, _)| *code == refusal.code);
    let hint = own.map(|(_, hint)| *hint).or_else(|| for_code().map(|(_, hint)| *hint));
    hint.or_else(|| field_hint(field?))
}

/// The flag that gives the param at `field`, or the param it sits inside, such as
/// `/server/env` for `/server/env/TOKEN`, for a refusal or a param the CLI couldn't prepare.
fn field_hint(field: &str) -> Option<&'static str> {
    let inside = |param: &str| field.strip_prefix(param).is_some_and(|rest| rest.starts_with('/'));
    FIELD_HINTS.iter().find(|(param, _)| *param == field || inside(param)).map(|(_, hint)| *hint)
}

/// `text` as the terminal gets it, each character that could hide text there written as its
/// escape, such as `\u{1b}`: a terminal escape could clear the screen or hide the rest of a
/// line, a U+000D alone could send the cursor back to overwrite one, and a bidi override or a
/// tag character could show a person other text than a model or a program reads. The check
/// goes one character at a time, looking only at the one after a U+000D, so [`streamed`]
/// pieces of an answer shown one by one come out as the whole answer shown at once.
fn visible(text: &str) -> Cow<'_, str> {
    let escaped = |(at, c): (usize, char)| {
        let line_ending = c == '\r' && text.as_bytes().get(at + 1) == Some(&b'\n');
        !line_ending && hides_text(c)
    };
    if !text.char_indices().any(escaped) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        if escaped((at, c)) {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
    }
    Cow::Owned(shown)
}

/// `text`, the next piece of a streamed answer, as the terminal gets it now, and whether it
/// holds back the U+000D it ends on, since only what follows says whether that is half a
/// Windows line ending or a U+000D alone. `after_return` says the piece before held one back,
/// which `text` decides unless it's empty.
fn streamed(after_return: bool, text: &str) -> (Cow<'_, str>, bool) {
    if text.is_empty() {
        return (Cow::Borrowed(text), after_return);
    }
    let (text, holds) = text.strip_suffix('\r').map_or((text, false), |rest| (rest, true));
    let shown = if after_return {
        Cow::Owned(visible(&format!("\r{text}")).into_owned())
    } else {
        visible(text)
    };
    (shown, holds)
}

/// Whether `c` hides text on screen and isn't a newline or a tab, which lay text out. The one
/// other character that lays text out, a U+000D directly before a U+000A, depends on the
/// character after it, so [`visible`] decides it.
fn hides_text(c: char) -> bool {
    !matches!(c, '\n' | '\t') && hidden(c).is_some()
}
