use std::borrow::Cow;
use std::path::PathBuf;

use proptest::prelude::*;
use synevyr_client::ClientError;
use synevyr_daemon::DaemonError;
use synevyr_protocol::hidden::hidden;
use synevyr_protocol::{ErrorCode, ProtocolError, RpcError};

use super::{hint, streamed, visible};

/// Pieces of text a model, a server or the store could send: letters, the start of a terminal
/// escape, layout, controls, bidi embeddings, overrides and isolates, tag characters and a
/// joiner.
const FOREIGN: &str = "[a-z \\[\\n\\r\\t\u{1b}\u{7f}\u{9b}\u{202a}-\u{202e}\u{2066}-\u{2069}\
                       \u{e0000}-\u{e007f}\u{200d}]{0,6}";

/// Pieces of a reply with Windows line endings, short enough that a U+000D often ends one
/// piece and the U+000A after it starts the next.
const LINE_ENDINGS: &str = "[a\\r\\n]{0,3}";

/// What the terminal gets of `pieces` streamed one at a time, then the end of the answer: a
/// U+000D still held back shows as its escape, as [`super::line`] shows it.
fn streamed_whole(pieces: &[String]) -> String {
    let mut after_return = false;
    let mut shown = String::new();
    for piece in pieces {
        let (piece, holds) = streamed(after_return, piece);
        shown.push_str(&piece);
        after_return = holds;
    }
    if after_return {
        shown.push_str(&visible("\r"));
    }
    shown
}

#[test]
fn visible_writes_each_control_bidi_and_tag_character_as_its_escape() {
    let sent = "Safe.\u{1b}[2J\u{9b}K\r\u{7f}\u{202e}gnp.exe\u{2066}x\u{2069}\u{e0041}\u{e007f}";
    assert_eq!(
        visible(sent),
        "Safe.\\u{1b}[2J\\u{9b}K\\u{d}\\u{7f}\\u{202e}gnp.exe\\u{2066}x\\u{2069}\\u{e0041}\\u{e007f}"
    );
}

/// What the CLI writes, and text in any script, reaches the terminal as it is: newlines and
/// tabs lay it out, and joiners and direction marks draw as part of the text.
#[test]
fn visible_leaves_layout_joiners_marks_and_every_script_as_they_are() {
    let written =
        "Kept memory 1 for Writer.\n\tשלום\u{200f} \u{1f469}\u{200d}\u{1f4bb} ภาษา\u{200b}ไทย";
    assert!(matches!(visible(written), Cow::Borrowed(same) if same == written));
}

/// A reply with Windows line endings prints as lines, not with an escape at the end of each,
/// while a U+000D alone, which can send the cursor back to overwrite a line, is still shown.
#[test]
fn visible_writes_a_return_before_a_newline_as_itself_and_a_lone_return_as_its_escape() {
    let lines = "One.\r\nTwo.\r\n";
    assert!(matches!(visible(lines), Cow::Borrowed(same) if same == lines));
    assert_eq!(visible("Paid.\rUnpaid.\r"), "Paid.\\u{d}Unpaid.\\u{d}");
    assert_eq!(visible("\r\r\n\n\r"), "\\u{d}\r\n\n\\u{d}");
}

#[test]
fn streamed_holds_back_a_return_that_ends_a_piece_until_the_next_piece_decides_it() {
    for (after_return, piece, shown, holds) in [
        (false, "One.\r", "One.", true),
        (true, "\nTwo.", "\r\nTwo.", false),
        (true, "Two.", "\\u{d}Two.", false),
        (true, "\r", "\\u{d}", true),
        (true, "", "", true),
        (false, "\r\n", "\r\n", false),
        (false, "", "", false),
    ] {
        let streamed = streamed(after_return, piece);
        assert_eq!(streamed, (Cow::Borrowed(shown), holds), "{after_return} {piece:?}");
    }
}

#[test]
fn streamed_whole_of_a_line_ending_split_across_pieces_is_the_line_ending() {
    let pieces = ["One.\r", "", "\nTwo.\r"].map(str::to_owned);
    assert_eq!(streamed_whole(&pieces), "One.\r\nTwo.\\u{d}");
}

proptest! {
    /// A streamed answer comes in pieces that can split an escape sequence or a line ending
    /// anywhere, so each piece shown as it comes, and the end of the answer, must add up to the
    /// whole shown at once.
    #[test]
    fn visible_of_each_piece_adds_up_to_visible_of_the_whole(
        pieces in prop::collection::vec(prop_oneof![FOREIGN, LINE_ENDINGS], 0..8)
    ) {
        let whole = pieces.concat();
        prop_assert_eq!(streamed_whole(&pieces), visible(&whole));
    }

    #[test]
    fn visible_leaves_no_hidden_character_but_line_endings_and_tabs(text in FOREIGN) {
        let shown = visible(&text);
        let laid_out = shown.replace("\r\n", "\n");
        let left = laid_out.chars().find(|c| !matches!(c, '\n' | '\t') && hidden(*c).is_some());
        prop_assert_eq!(left, None, "{:?}", shown);
    }
}

/// A daemon refusal that names the param at `field`, as the CLI receives it.
fn refused_at(field: &str) -> anyhow::Error {
    ClientError::Rpc(RpcError::with_field(ErrorCode::INVALID_PARAMS, field, "Wrong.")).into()
}

/// A home whose socket path is longer than a Unix socket allows.
fn too_long() -> ProtocolError {
    ProtocolError::SocketPathTooLong { path: PathBuf::from("/long/synevyr.sock"), limit: 103 }
}

#[test]
fn hint_names_the_flag_or_command_for_each_provider_add_param() {
    for (field, flag) in [
        ("/catalog", "synevyr provider catalog"),
        ("/name", "--name"),
        ("/base_url", "--url"),
        ("/api_key", "--key-stdin"),
    ] {
        let hint = hint(&refused_at(field));
        assert!(hint.is_some_and(|hint| hint.contains(flag)), "{field}: {hint:?}");
    }
}

#[test]
fn hint_names_the_command_for_each_routing_refusal() {
    for (code, command) in [
        (ErrorCode::NO_PROVIDER, "synevyr provider add"),
        (ErrorCode::MODEL_NOT_FOUND, "synevyr models"),
        (ErrorCode::MODEL_REQUIRED, "--model"),
    ] {
        let hint = hint(&ClientError::Rpc(RpcError::new(code, "Wrong.")).into());
        assert!(hint.is_some_and(|hint| hint.contains(command)), "{code:?}: {hint:?}");
    }
}

#[test]
fn hint_for_each_tool_grade_refusal_at_its_param_names_the_tool_list_command() {
    for (code, field) in
        [(ErrorCode::TOOL_NOT_FOUND, "/tool"), (ErrorCode::GRADE_BELOW_FLOOR, "/grade")]
    {
        let refusal = RpcError::with_field(code, field, "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        assert!(hint.is_some_and(|hint| hint.contains("synevyr tool list")), "{code:?}: {hint:?}");
    }
}

#[test]
fn hint_for_each_playbook_refusal_at_the_name_goes_by_its_code_not_the_name_flag() {
    for (code, says) in [
        (ErrorCode::PLAYBOOK_NOT_FOUND, "synevyr playbook list"),
        (ErrorCode::PLAYBOOK_EXISTS, "--replaces"),
        (ErrorCode::PLAYBOOK_IN_USE, "synevyr workflow save --replaces"),
    ] {
        let refusal = RpcError::with_field(code, "/name", "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        assert!(hint.is_some_and(|hint| hint.contains(says)), "{code:?}: {hint:?}");
    }
}

#[test]
fn hint_for_a_model_that_cannot_call_a_playbooks_tools_names_the_model_flag_and_the_models_list() {
    let refusal = RpcError::with_field(ErrorCode::PLAYBOOK_NEEDS_TOOLS, "/model", "Wrong.");
    let hint = hint(&ClientError::Rpc(refusal).into());
    let names = |hint: &str| hint.contains("--model") && hint.contains("synevyr models");
    assert!(hint.is_some_and(names), "{hint:?}");
}

#[test]
fn hint_for_a_call_that_is_not_waiting_is_none() {
    let refusal = RpcError::with_field(ErrorCode::CALL_NOT_WAITING, "/call", "Wrong.");
    assert_eq!(hint(&ClientError::Rpc(refusal).into()), None);
}

#[test]
fn hint_for_a_home_other_accounts_can_open_names_the_home_flag() {
    let hint = hint(&DaemonError::HomeNotPrivate(PathBuf::from("/shared")).into());
    assert!(hint.is_some_and(|hint| hint.contains("--home")), "{hint:?}");
}

#[test]
fn hint_for_a_home_synevyr_cant_find_or_listen_in_names_the_home_flag() {
    for error in [
        anyhow::Error::from(ProtocolError::NoHome),
        ClientError::Protocol(too_long()).into(),
        DaemonError::Endpoint(too_long()).into(),
    ] {
        let hint = hint(&error);
        assert!(hint.is_some_and(|hint| hint.contains("--home")), "{error}: {hint:?}");
    }
}

#[test]
fn hint_for_no_daemon_running_names_the_daemon_command() {
    let reason = std::io::Error::from(std::io::ErrorKind::NotFound);
    let error = ClientError::NotRunning { endpoint: PathBuf::from("/home/synevyr.sock"), reason };
    let hint = hint(&error.into());
    assert!(hint.is_some_and(|hint| hint.contains("synevyr daemon")), "{hint:?}");
}

#[test]
fn hint_for_a_param_no_flag_gives_is_none() {
    assert_eq!(hint(&refused_at("/messages")), None);
    assert_eq!(hint(&refused_at("/server/envelope")), None);
}

#[test]
fn hint_for_an_error_from_outside_the_daemon_is_none() {
    assert_eq!(hint(&anyhow::anyhow!("could not read the key from standard input")), None);
}

#[test]
fn hint_names_the_flag_for_each_integration_add_param() {
    for (field, flag) in [
        ("/server/command", "after --"),
        ("/server/env", "--env NAME=VALUE"),
        ("/server/env/FILES-TOKEN", "--env NAME=VALUE"),
        ("/server/url", "--url"),
        ("/server/key", "--ask-key"),
        ("/server/key", "--key-stdin"),
    ] {
        let refusal = RpcError::with_field(ErrorCode::INTEGRATION_FAILED, field, "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        assert!(hint.is_some_and(|hint| hint.contains(flag)), "{field}: {hint:?}");
    }
}

#[test]
fn hint_for_a_program_or_variable_the_cli_could_not_prepare_names_the_flag_that_gives_it() {
    let variable = || "TOKEN".to_owned();
    for (error, flag) in [
        (ClientError::ProgramNotFound { program: "files-server".to_owned() }, "after --"),
        (ClientError::NotAVariableName { variable: "MY-TOKEN".to_owned() }, "--env NAME=VALUE"),
        (ClientError::VariableNotSet { variable: variable() }, "--env NAME=VALUE"),
        (ClientError::VariableNotText { variable: variable() }, "--env NAME=VALUE"),
        (ClientError::VariableTwice { variable: variable() }, "--env NAME=VALUE"),
    ] {
        let hint = hint(&error.into());
        assert!(hint.is_some_and(|hint| hint.contains(flag)), "{flag}: {hint:?}");
    }
}

#[test]
fn hint_for_each_integration_refusal_at_the_name_goes_by_its_code() {
    for (code, says) in [
        (ErrorCode::INTEGRATION_NOT_FOUND, "synevyr integration list"),
        (ErrorCode::INTEGRATION_EXISTS, "synevyr integration remove"),
        (ErrorCode::INTEGRATION_IN_USE, "synevyr playbook save --replaces"),
    ] {
        let refusal = RpcError::with_field(code, "/name", "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        assert!(hint.is_some_and(|hint| hint.contains(says)), "{code:?}: {hint:?}");
    }
}

#[test]
fn hint_for_a_server_that_failed_with_no_param_to_fix_is_none() {
    let refusal = RpcError::new(ErrorCode::INTEGRATION_FAILED, "Wrong.");
    assert_eq!(hint(&ClientError::Rpc(refusal).into()), None);
}

#[test]
fn hint_for_each_skill_and_memory_refusal_goes_by_its_code_not_the_param() {
    for (code, field, says) in [
        (ErrorCode::SKILL_NOT_FOUND, "/name", "synevyr skill list"),
        (ErrorCode::SKILL_NOT_FOUND, "/skills/1", "synevyr skill list"),
        (ErrorCode::SKILL_EXISTS, "/name", "--replaces"),
        (ErrorCode::SKILL_IN_USE, "/name", "synevyr playbook save --replaces"),
        (ErrorCode::MEMORY_NOT_FOUND, "/id", "synevyr memory list"),
    ] {
        let refusal = RpcError::with_field(code, field, "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        assert!(hint.is_some_and(|hint| hint.contains(says)), "{code:?} at {field}: {hint:?}");
    }
}

#[test]
fn hint_for_a_workspace_file_not_found_names_the_files_command() {
    let refusal = RpcError::with_field(ErrorCode::WORKSPACE_FILE_NOT_FOUND, "/path", "Wrong.");
    let hint = hint(&ClientError::Rpc(refusal).into());
    assert!(hint.is_some_and(|hint| hint.contains("synevyr workspace files")), "{hint:?}");
}

#[test]
fn hint_for_each_workspace_refusal_names_the_list_command() {
    for (code, field) in
        [(ErrorCode::WORKSPACE_NOT_FOUND, "/workspace"), (ErrorCode::WORKSPACE_EXISTS, "/name")]
    {
        let refusal = RpcError::with_field(code, field, "Wrong.");
        let hint = hint(&ClientError::Rpc(refusal).into());
        let names = |hint: &str| hint.contains("synevyr workspace list");
        assert!(hint.is_some_and(names), "{code:?}: {hint:?}");
    }
}
