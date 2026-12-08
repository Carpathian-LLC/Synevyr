use reqwest::Url;

use super::{BadPort, check_url_port};
use crate::tools::web_fetch::FetchError;

fn check(url: &str) -> Result<(), FetchError> {
    check_url_port(&Url::parse(url).unwrap())
}

#[test]
fn check_url_port_listed_ports_are_refused() {
    let cases = [
        ("http://example.com:25/", "example.com", 25, Some("smtp")),
        ("https://example.com:22/", "example.com", 22, Some("ssh")),
        ("http://example.com:0/", "example.com", 0, None),
        ("http://example.com:6697/", "example.com", 6697, Some("ircs-u")),
        ("http://example.com:10080/", "example.com", 10080, Some("amanda")),
        ("http://[2001:db8::1]:6000/", "[2001:db8::1]", 6000, Some("x11")),
    ];
    for (url, host, number, service) in cases {
        let refusal =
            FetchError::BlockedPort { host: host.to_owned(), port: BadPort { number, service } };
        assert_eq!(check(url), Err(refusal), "{url}");
    }
}

#[test]
fn check_url_port_web_ports_pass() {
    let urls = [
        "http://example.com/",
        "https://example.com/",
        "http://example.com:443/",
        "https://example.com:80/",
        "http://example.com:8080/",
        "https://example.com:8443/",
    ];
    for url in urls {
        assert_eq!(check(url), Ok(()), "{url}");
    }
}

#[test]
fn check_url_port_ports_beside_listed_ones_pass() {
    for port in [24, 26, 6664, 6670, 10079, 10081] {
        let url = format!("http://example.com:{port}/");
        assert_eq!(check(&url), Ok(()), "{url}");
    }
}

#[test]
fn blocked_port_message_says_which_port_and_why() {
    let error = check("http://example.com:25/").unwrap_err();
    let message = error.to_string();
    assert!(message.starts_with("Synevyr won't fetch from example.com on port 25 (smtp): "));
    assert!(message.contains("a service other than the web may listen there"), "{message}");
    let error = check("http://example.com:77/").unwrap_err();
    assert!(error.to_string().contains("example.com on port 77: browsers"), "{error}");
}
