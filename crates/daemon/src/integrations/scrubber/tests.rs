use std::path::PathBuf;

use serde_json::json;

use super::Scrubber;
use crate::integrations::McpServer;
use crate::secrets::Secret;

const URL: &str =
    "https://user:hunter2-password@mcp.example.com/s/route-token-1234/mcp?auth=query-token-5678";

fn remote(key: Option<&str>) -> McpServer {
    let bearer = key.map(|key| Secret::new(key.to_owned()));
    McpServer::Remote { url: URL.to_owned(), bearer }
}

/// A local server started with `env`.
fn local(env: &[(&str, &str)]) -> McpServer {
    McpServer::Local {
        program: PathBuf::from("/usr/local/bin/files-server"),
        args: vec!["--root".to_owned()],
        env: env.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect(),
        working_dir: None,
    }
}

#[test]
fn scrubber_blanks_the_key_and_every_part_of_the_url_that_can_hold_a_token() {
    let scrubber = Scrubber::new(&remote(Some("key-0123456789")));
    let said = format!(
        "{URL} said: bad key key-0123456789 for /s/route-token-1234/mcp, token query-token-5678, \
         login hunter2-password"
    );
    let shown = scrubber.scrub(&said);
    for secret in ["key-0123456789", "route-token-1234", "query-token-5678", "hunter2-password"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.starts_with("mcp.example.com said"), "{shown}");
    assert!(shown.contains("[API key]"), "{shown}");
}

#[test]
fn scrubber_blanks_each_env_value_by_its_name_and_keeps_a_short_placeholder() {
    let server = local(&[("FILES_TOKEN", "token-abcdefgh"), ("MODE", "dev")]);
    let shown = Scrubber::new(&server).scrub("token-abcdefgh refused in dev mode");
    assert_eq!(shown, "[FILES_TOKEN] refused in dev mode");
}

#[test]
fn scrubber_blanks_the_longest_secret_first_so_none_is_left_half_shown() {
    let scrubber = Scrubber::new(&local(&[("SHORT", "abcdefgh"), ("LONG", "abcdefgh-and-more")]));
    assert_eq!(scrubber.scrub("saw abcdefgh-and-more"), "saw [LONG]");
}

#[test]
fn scrub_value_blanks_secrets_in_every_string_and_field_name_and_keeps_the_rest() {
    let scrubber = Scrubber::new(&local(&[("FILES_TOKEN", "token-abcdefgh")]));
    let value = json!({ "token-abcdefgh": ["a token-abcdefgh b", 3, true, null] });
    let expected = json!({ "[FILES_TOKEN]": ["a [FILES_TOKEN] b", 3, true, null] });
    assert_eq!(scrubber.scrub_value(value), expected);
}

#[test]
fn scrubber_blanks_a_key_as_a_providers_errors_do_whatever_its_length() {
    for key in ["key-0123456789", "ollama"] {
        let said = format!("{key} was refused");
        let expected = Secret::excerpt(&said, Some(&Secret::new(key.to_owned())));
        assert_eq!(Scrubber::new(&remote(Some(key))).scrub(&said), expected);
    }
}

#[test]
fn excerpt_blanks_a_secret_the_cut_would_go_through_before_cutting() {
    let token = format!("long-{}", "5d".repeat(200));
    let scrubber = Scrubber::new(&local(&[("LONG", token.as_str())]));
    let said = format!("{} {token} was refused", "x".repeat(280));
    assert_eq!(scrubber.excerpt(&said), format!("{} [LONG] was refused", "x".repeat(280)));
}

#[test]
fn excerpt_cuts_what_is_still_too_long_once_blanked() {
    let scrubber = Scrubber::new(&local(&[("TOKEN", "token-abcdefgh")]));
    let said = format!("token-abcdefgh {}", "x".repeat(400));
    assert_eq!(scrubber.excerpt(&said), format!("[TOKEN] {}", "x".repeat(292)));
}

#[test]
fn scrub_start_drops_an_ending_that_starts_a_secret_and_blanks_whole_ones() {
    let scrubber = Scrubber::new(&local(&[("TOKEN", "token-abcdefgh"), ("CODE", "code-12345678")]));
    let shown = scrubber.scrub_start("code-12345678 then token-abc");
    assert_eq!(shown, "[CODE] then ");
}

#[test]
fn scrub_start_keeps_an_ending_that_starts_no_secret() {
    let scrubber = Scrubber::new(&local(&[("TOKEN", "token-abcdefgh")]));
    assert_eq!(scrubber.scrub_start("token-abcdefgh, then more"), "[TOKEN], then more");
}

/// A secret that holds a shorter one: the ending starts the longer, though the shorter one
/// sits whole inside it.
#[test]
fn scrub_start_drops_the_start_of_a_secret_that_holds_a_shorter_one() {
    let server = local(&[("SHORT", "abcdefgh"), ("LONG", "abcdefgh-and-more")]);
    assert_eq!(Scrubber::new(&server).scrub_start("saw abcdefgh-an"), "saw ");
}
