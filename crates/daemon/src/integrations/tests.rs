use super::*;

const TOKEN: &str = "sk-test-0123456789";

#[test]
fn mcp_server_debug_local_shows_env_names_and_never_values_or_args() {
    let server = McpServer::Local {
        program: PathBuf::from("/usr/local/bin/github-mcp"),
        args: vec!["--token".to_owned(), TOKEN.to_owned()],
        env: vec![("GITHUB_TOKEN".to_owned(), TOKEN.to_owned())],
        working_dir: None,
    };

    let printed = format!("{server:?}");

    assert!(!printed.contains(TOKEN), "{printed}");
    assert!(printed.contains("GITHUB_TOKEN"), "{printed}");
    assert!(printed.contains("github-mcp"), "{printed}");
}

#[test]
fn mcp_server_debug_remote_shows_the_host_and_never_the_url_or_key() {
    let server = McpServer::Remote {
        url: format!("https://mcp.example.com/mcp?token={TOKEN}"),
        bearer: Some(Secret::new(TOKEN.to_owned())),
    };

    let printed = format!("{server:?}");

    assert!(!printed.contains(TOKEN), "{printed}");
    assert!(!printed.contains("/mcp?"), "{printed}");
    assert!(printed.contains("mcp.example.com"), "{printed}");
}
