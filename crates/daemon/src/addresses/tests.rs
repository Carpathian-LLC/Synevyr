use super::is_this_machine;

fn this_machine(url: &str) -> bool {
    is_this_machine(&reqwest::Url::parse(url).unwrap())
}

#[test]
fn is_this_machine_holds_for_localhost_and_every_loopback_address() {
    for url in [
        "http://localhost:8080/mcp",
        "http://LOCALHOST",
        "http://127.0.0.1",
        "http://127.4.5.6",
        "http://[::1]:9/",
    ] {
        assert!(this_machine(url), "{url}");
    }
}

#[test]
fn is_this_machine_is_false_for_any_other_host() {
    for url in
        ["http://example.com", "http://10.0.0.1", "http://localhost.example.com", "http://[::2]"]
    {
        assert!(!this_machine(url), "{url}");
    }
}
