use std::collections::BTreeMap;

use synevyr_protocol::methods::{ServerSpec, VariableNames, given_twice, not_a_variable};
use synevyr_protocol::{ErrorCode, RpcError};

use super::{COMMAND, URL, local, split};
use crate::state::ServerRow;

/// A full path on every platform, since a test machine's temporary folder always has one.
fn program() -> String {
    std::env::temp_dir().join("files-server").to_string_lossy().into_owned()
}

fn env(variables: &[(&str, &str)]) -> BTreeMap<String, String> {
    variables.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

fn stdio(command: &str, variables: &[(&str, &str)]) -> ServerSpec {
    ServerSpec::Stdio {
        command: command.to_owned(),
        args: vec!["--root".into()],
        env: env(variables),
    }
}

fn http(url: &str, key: Option<&str>) -> ServerSpec {
    ServerSpec::Http { url: url.to_owned(), key: key.map(str::to_owned) }
}

fn refused(spec: ServerSpec) -> RpcError {
    split(spec).err().unwrap()
}

#[test]
fn split_of_a_stdio_server_keeps_the_command_and_env_names_and_hands_the_values_to_the_keychain() {
    let spec = stdio(&program(), &[("TOKEN", "token-abcdefgh"), ("MODE", "dev")]);
    let (row, secrets) = split(spec).unwrap();
    let kept = ServerRow::Stdio {
        command: program(),
        args: vec!["--root".into()],
        env: vec!["MODE".into(), "TOKEN".into()],
    };
    assert_eq!(row, kept);
    let values: Vec<(&str, &str)> =
        secrets.env.iter().map(|(name, value)| (name.as_str(), value.expose())).collect();
    assert_eq!(values, [("MODE", "dev"), ("TOKEN", "token-abcdefgh")]);
    assert!(secrets.url.is_none() && secrets.key.is_none());
}

#[test]
fn split_of_a_program_that_isnt_a_full_path_is_refused_at_its_command() {
    let error = refused(stdio("files-server", &[]));
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some(COMMAND)));
    assert!(error.message.contains("\"files-server\""), "{}", error.message);
}

#[test]
fn split_of_an_env_name_a_program_cant_read_is_refused_at_that_variable_without_its_value() {
    for (name, pointer) in [
        ("FILES-TOKEN", "/server/env/FILES-TOKEN"),
        ("FILES/TOKEN", "/server/env/FILES~1TOKEN"),
        ("FILES=TOKEN", "/server/env/FILES=TOKEN"),
        ("FILES\0TOKEN", "/server/env/FILES\0TOKEN"),
        ("", "/server/env/"),
    ] {
        let error = refused(stdio(&program(), &[("MODE", "dev"), (name, "token-abcdefgh")]));
        assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some(pointer)));
        assert_eq!(error.message, not_a_variable(name));
    }
}

/// No program's variable can hold a NUL, so the server could never be started with it.
#[test]
fn split_of_an_env_value_holding_a_nul_is_refused_at_that_variable_without_its_value() {
    let error = refused(stdio(&program(), &[("MODE", "dev"), ("TOKEN", "token-\0abcdefgh")]));
    let at = Some("/server/env/TOKEN");
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, at));
    assert!(!error.message.contains("abcdefgh"), "{}", error.message);
    assert!(error.message.contains("TOKEN") && error.message.contains("NUL"), "{}", error.message);
}

/// A client that skips its own check could send both, and Windows would start the program
/// with one of the two values and no word of which.
#[test]
fn local_ignoring_case_refuses_names_that_differ_only_in_case_at_the_later_without_its_value() {
    let env = env(&[("TOKEN", "token-abcdefgh"), ("MODE", "dev"), ("token", "token-ijklmnop")]);
    let error = local(program(), vec![], env, VariableNames::IgnoringCase).err().unwrap();
    let at = Some("/server/env/token");
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, at));
    assert_eq!(error.message, given_twice("token"));
}

#[test]
fn local_exactly_keeps_names_that_differ_only_in_case_apart() {
    let env = env(&[("TOKEN", "token-abcdefgh"), ("token", "token-ijklmnop")]);
    let (row, _) = local(program(), vec![], env, VariableNames::Exact).unwrap();
    let names = vec!["TOKEN".into(), "token".into()];
    assert_eq!(row, ServerRow::Stdio { command: program(), args: vec![], env: names });
}

/// macOS and Linux tell `token` from `TOKEN`, and Windows doesn't.
#[test]
fn split_of_names_that_differ_only_in_case_is_refused_on_windows_alone() {
    let spec = stdio(&program(), &[("TOKEN", "token-abcdefgh"), ("token", "token-ijklmnop")]);
    assert_eq!(split(spec).is_err(), cfg!(windows));
}

#[test]
fn split_of_an_http_server_keeps_only_its_host_and_hands_the_url_and_key_to_the_keychain() {
    let url = "https://mcp.example.com/s/route-token-1234/mcp";
    let (row, secrets) = split(http(&format!(" {url} "), Some("key-0123456789"))).unwrap();
    assert_eq!(row, ServerRow::Http { host: "mcp.example.com".into() });
    assert_eq!(secrets.url.unwrap().expose(), url);
    assert_eq!(secrets.key.unwrap().expose(), "key-0123456789");
}

#[test]
fn split_of_an_empty_key_counts_as_none() {
    let (_, secrets) = split(http("http://mcp.example.com/mcp", Some(""))).unwrap();
    assert!(secrets.key.is_none());
}

#[test]
fn split_of_a_key_over_plain_http_to_another_machine_is_refused_at_the_url() {
    let error = refused(http("http://mcp.example.com/mcp", Some("key-0123456789")));
    assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some(URL)));
    assert!(error.message.starts_with("http://mcp.example.com would carry"), "{}", error.message);
}

#[test]
fn split_of_a_key_over_plain_http_to_this_machine_is_kept() {
    let (row, secrets) = split(http("http://127.0.0.1:9/mcp", Some("key-0123456789"))).unwrap();
    assert_eq!(row, ServerRow::Http { host: "127.0.0.1".into() });
    assert!(secrets.key.is_some());
}

#[test]
fn split_of_an_address_that_isnt_an_http_url_is_refused_at_the_url_without_repeating_it() {
    for url in ["mcp.example.com/route-token-1234", "ftp://mcp.example.com/route-token-1234"] {
        let error = refused(http(url, None));
        assert_eq!((error.code, error.field()), (ErrorCode::INVALID_PARAMS, Some(URL)), "{url}");
        assert!(!error.message.contains("route-token-1234"), "{}", error.message);
    }
}
