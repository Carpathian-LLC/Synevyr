use serde_json::{Map, json};
use synevyr_protocol::ErrorCode;

use super::*;
use crate::integrations::McpServer;
use crate::secrets::Secret;

const KEY: &str = "sk-test-0123456789";
const SERVER: &str = "remote.example";
/// The path of the server's address, which holds a token.
const PATH: &str = "/s/route-token-1234/mcp";

/// Words a server sends back: the key and the path it was given, then a long page.
fn echoed() -> String {
    format!("bad key {KEY} for {PATH}, {}", "x".repeat(400))
}

fn server() -> String {
    SERVER.to_owned()
}

/// The scrubber for the server at `SERVER`, given `KEY`.
fn scrubber() -> Scrubber {
    let url = format!("https://{SERVER}{PATH}");
    Scrubber::new(&McpServer::Remote { url, bearer: Some(Secret::new(KEY.to_owned())) })
}

#[test]
fn scrubbed_blanks_and_cuts_every_text_a_server_wrote() {
    let mut data = Map::new();
    data.insert(KEY.to_owned(), json!({ "sent": [echoed()] }));
    let error = RpcError { code: ErrorCode(-32_000), message: echoed(), data: Some(data.into()) };
    let method = "tools/call".to_owned();
    let errors = [
        McpError::Exited {
            server: server(),
            status: "exit status: 1".to_owned(),
            stderr: vec![echoed()],
        },
        McpError::UnsupportedVersion { server: server(), offered: vec![echoed()] },
        McpError::Http { server: server(), status: 500, body: echoed() },
        McpError::Unreachable { server: server(), reason: echoed() },
        McpError::Malformed { server: server(), reason: echoed() },
        McpError::Rpc { server: server(), method: method.clone(), error },
        McpError::InputRequired { server: server(), method, asks: vec![echoed()] },
    ];

    for error in errors {
        let shown = error.scrubbed(&scrubber());

        let printed = format!("{shown} {shown:?}");
        assert!(!printed.contains(KEY) && !printed.contains("route-token"), "{printed}");
        assert!(printed.contains("bad key [API key] for [URL path]"), "{printed}");
        assert!(!printed.contains(&"x".repeat(300)), "{printed}");
    }
}

#[test]
fn scrubbed_with_no_secrets_still_cuts_a_long_rpc_message() {
    let error = RpcError::new(ErrorCode(-32_000), echoed());
    let refused = McpError::Rpc { server: server(), method: "tools/list".to_owned(), error };
    let program = std::path::PathBuf::from("/usr/local/bin/files-server");
    let local = McpServer::Local { program, args: vec![], env: vec![], working_dir: None };

    let McpError::Rpc { error, .. } = refused.scrubbed(&Scrubber::new(&local)) else {
        panic!("not an rpc error");
    };

    assert_eq!(error.message.chars().count(), 300);
    assert!(error.message.starts_with("bad key sk-test"), "{}", error.message);
}

#[test]
fn scrubbed_leaves_an_error_with_no_server_words_alone() {
    let error = McpError::TimedOut {
        server: server(),
        method: "tools/call".to_owned(),
        after: Duration::from_secs(5),
    };

    assert_eq!(error.clone().scrubbed(&scrubber()), error);
}

#[test]
fn http_redirect_points_at_the_address() {
    let error = McpError::Http { server: server(), status: 307, body: String::new() };

    let shown = error.to_string();

    assert!(shown.contains("doesn't follow"), "{shown}");
    assert!(shown.contains("/mcp/ for /mcp"), "{shown}");
}

#[test]
fn http_not_found_no_longer_asks_to_connect_again() {
    let error = McpError::Http { server: server(), status: 404, body: String::new() };

    let shown = error.to_string();

    assert!(!shown.contains("connect again"), "{shown}");
    assert!(shown.contains("Check the URL"), "{shown}");
}

#[test]
fn exited_with_no_error_output_points_at_the_settings_the_app_shows() {
    let error =
        McpError::Exited { server: server(), status: "exit status: 1".into(), stderr: vec![] };

    let shown = error.to_string();

    assert!(!shown.contains("by hand"), "{shown}");
    assert!(shown.contains("Check its program, arguments and variables"), "{shown}");
}
