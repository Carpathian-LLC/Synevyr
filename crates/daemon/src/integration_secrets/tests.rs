use std::path::PathBuf;
use std::sync::Arc;

use super::{KeychainError, ServerSecrets, delete, load, server, store};
use crate::integrations::McpServer;
use crate::secrets::{MemoryStore, Secret, SecretStore};
use crate::state::ServerRow;

const URL: &str =
    "https://user:hunter2-password@mcp.example.com/s/route-token-1234/mcp?auth=query-token-5678";

fn remote() -> (ServerRow, ServerSecrets) {
    let row = ServerRow::Http { host: "mcp.example.com".into() };
    let secrets = ServerSecrets {
        url: Some(Secret::new(URL.into())),
        key: Some(Secret::new("key-0123456789".into())),
        env: Vec::new(),
    };
    (row, secrets)
}

fn local() -> (ServerRow, ServerSecrets) {
    let row = ServerRow::Stdio {
        command: "/usr/local/bin/files-server".into(),
        args: vec!["--root".into()],
        env: vec!["FILES_TOKEN".into(), "MODE".into()],
    };
    let env = vec![
        ("FILES_TOKEN".to_owned(), Secret::new("token-abcdefgh".into())),
        ("MODE".to_owned(), Secret::new("dev".into())),
    ];
    (row, ServerSecrets { url: None, key: None, env })
}

#[test]
fn server_of_a_stdio_row_starts_its_command_with_the_env_values() {
    let (row, secrets) = local();
    let McpServer::Local { program, args, env, working_dir } = server(&row, &secrets).unwrap()
    else {
        panic!("a stdio row made a remote server");
    };
    assert_eq!(program, PathBuf::from("/usr/local/bin/files-server"));
    assert_eq!((args, working_dir), (vec!["--root".to_owned()], None));
    assert_eq!(env[0], ("FILES_TOKEN".to_owned(), "token-abcdefgh".to_owned()));
}

#[test]
fn server_of_an_http_row_without_its_url_says_the_keychain_lost_it() {
    let (row, mut secrets) = remote();
    secrets.url = None;
    assert!(matches!(server(&row, &secrets), Err(KeychainError::Missing(_))));
}

#[tokio::test]
async fn store_then_load_gives_back_every_secret_and_delete_leaves_none() {
    let keychain: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let (row, secrets) = remote();
    store(&keychain, "docs", &secrets).await.unwrap();
    let loaded = load(&keychain, "docs", &row).await.unwrap();
    assert_eq!(loaded.url.as_ref().map(Secret::expose), Some(URL));
    assert_eq!(loaded.key.as_ref().map(Secret::expose), Some("key-0123456789"));
    delete(&keychain, "docs", &row).await.unwrap();
    let emptied = load(&keychain, "docs", &row).await.unwrap();
    assert!(emptied.url.is_none() && emptied.key.is_none());
}

#[tokio::test]
async fn store_without_a_key_deletes_the_key_an_earlier_integration_of_that_name_left() {
    let keychain: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let (row, secrets) = remote();
    store(&keychain, "docs", &secrets).await.unwrap();
    let keyless = ServerSecrets { url: Some(Secret::new(URL.into())), key: None, env: Vec::new() };
    store(&keychain, "docs", &keyless).await.unwrap();
    assert!(load(&keychain, "docs", &row).await.unwrap().key.is_none());
}

#[tokio::test]
async fn load_of_a_stdio_row_reads_each_env_value_it_names() {
    let keychain: Arc<dyn SecretStore> = Arc::new(MemoryStore::default());
    let (row, secrets) = local();
    store(&keychain, "files", &secrets).await.unwrap();
    let loaded = load(&keychain, "files", &row).await.unwrap();
    let values: Vec<(&str, &str)> =
        loaded.env.iter().map(|(name, value)| (name.as_str(), value.expose())).collect();
    assert_eq!(values, [("FILES_TOKEN", "token-abcdefgh"), ("MODE", "dev")]);
}
