//! Conformance: the provider catalog, connecting and disconnecting providers, and listing
//! their models.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Secret, SecretStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{AddProviderParams, ProviderInfo, Wire};

use synevyr_testkit::{FakeProvider, Reply, TestDaemon};

const NO_PROVIDERS: [ProviderInfo; 0] = [];
/// Far longer than a cancellation takes to reach the provider, and far shorter than the read
/// timeout that would end a call nobody cancelled.
const HANG_UP_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

fn add(catalog: &str, url: Option<String>, key: Option<&str>) -> AddProviderParams {
    AddProviderParams {
        catalog: catalog.into(),
        name: None,
        base_url: url,
        api_key: key.map(str::to_owned),
    }
}

fn code(result: Result<impl std::fmt::Debug, ClientError>) -> ErrorCode {
    result.unwrap_err().rpc().map(|e| e.code).unwrap()
}

async fn fake(wire: Wire, models: &[&str]) -> FakeProvider {
    FakeProvider::start(wire, models, Reply::Text(vec!["ok".into()])).await.unwrap()
}

#[tokio::test]
async fn catalog_lists_every_wire_format_and_carpathian_among_many() {
    let daemon = TestDaemon::start().await.unwrap();
    let entries = daemon.client().await.unwrap().catalog().await.unwrap().entries;
    for id in ["openai", "anthropic", "gemini", "azure-openai", "ollama", "carpathian"] {
        assert!(entries.iter().any(|e| e.id == id), "{id} missing");
    }
}

#[tokio::test]
async fn provider_add_probes_models_stores_the_key_and_lists_the_provider() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["gpt-b", "gpt-a"]).await;
    let mut client = daemon.client().await.unwrap();
    let info =
        client.add_provider(&add("openai", Some(fake.base_url()), Some("sk-1"))).await.unwrap();
    assert_eq!(info.name, "openai");
    assert_eq!(info.models, ["gpt-a", "gpt-b"]);
    assert_eq!(daemon.secrets().get("provider/openai").unwrap().unwrap().expose(), "sk-1");
    assert_eq!(
        fake.requests()[0].headers.get("authorization").map(String::as_str),
        Some("Bearer sk-1")
    );
    assert_eq!(client.providers().await.unwrap().providers, [info]);
    assert_eq!(client.status().await.unwrap().providers, 1);
}

#[tokio::test]
async fn provider_add_local_runtime_needs_no_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["llama3.2:3b"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("ollama", Some(fake.base_url()), None)).await.unwrap();
    assert_eq!(daemon.secrets().get("provider/ollama").unwrap(), None);
}

#[tokio::test]
async fn provider_add_without_a_key_never_sends_a_key_left_under_that_name() {
    let daemon = TestDaemon::start().await.unwrap();
    daemon.secrets().set("provider/ollama", &Secret::new("sk-left-behind".into())).unwrap();
    let fake = fake(Wire::OpenAi, &["llama"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("ollama", Some(fake.base_url()), None)).await.unwrap();
    client.models().await.unwrap();
    assert_eq!(fake.requests().last().unwrap().headers.get("authorization"), None);
}

#[tokio::test]
async fn provider_add_unknown_platform_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(
        code(client.add_provider(&add("skynet", None, None)).await),
        ErrorCode::UNKNOWN_CATALOG_ENTRY
    );
}

#[tokio::test]
async fn provider_add_hosted_platform_without_a_key_is_refused_before_any_call() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::Anthropic, &["claude"]).await;
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("anthropic", Some(fake.base_url()), None)).await;
    assert_eq!(code(result), ErrorCode::KEY_REQUIRED);
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn provider_add_platform_without_a_fixed_address_needs_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("azure-openai", None, Some("k"))).await;
    assert_eq!(code(result), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn provider_add_address_that_is_not_http_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client
        .add_provider(&add("openai-compatible", Some("file:///etc/passwd".into()), None))
        .await;
    assert_eq!(code(result), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn provider_add_key_over_plain_http_to_another_host_is_refused_before_sending() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    // 192.0.2.0/24 is reserved for documentation, so nothing answers there.
    let remote = Some("http://192.0.2.10:8000/v1".to_owned());
    let error =
        client.add_provider(&add("openai-compatible", remote, Some("k"))).await.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::INVALID_PARAMS));
    assert!(error.to_string().contains("https://"), "{error}");
}

#[tokio::test]
async fn provider_add_key_over_plain_http_to_this_machine_is_allowed() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    for (name, host) in [("by-address", "127.0.0.1"), ("by-name", "localhost")] {
        let fake = fake(Wire::OpenAi, &["m"]).await;
        let url = fake.base_url().replace("127.0.0.1", host);
        assert!(url.starts_with(&format!("http://{host}:")), "{url}");
        let mut params = add("openai-compatible", Some(url), Some("k"));
        params.name = Some(name.to_owned());
        client.add_provider(&params).await.unwrap();
    }
}

#[tokio::test]
async fn provider_add_name_with_a_slash_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut params = add("ollama", None, None);
    params.name = Some("a/b".into());
    assert_eq!(code(client.add_provider(&params).await), ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn provider_add_same_name_twice_is_refused_and_keeps_the_first_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["m"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("openai", Some(fake.base_url()), Some("first"))).await.unwrap();
    let again = client.add_provider(&add("openai", Some(fake.base_url()), Some("second"))).await;
    assert_eq!(code(again), ErrorCode::PROVIDER_EXISTS);
    assert_eq!(daemon.secrets().get("provider/openai").unwrap().unwrap().expose(), "first");
}

#[tokio::test]
async fn provider_add_unreachable_provider_stores_nothing() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let gone = FakeProvider::closed_address().await.unwrap();
    let result = client.add_provider(&add("openai", Some(gone), Some("k"))).await;
    assert_eq!(code(result), ErrorCode::PROVIDER_FAILED);
    assert_eq!(client.providers().await.unwrap().providers, NO_PROVIDERS);
    assert_eq!(daemon.secrets().get("provider/openai").unwrap(), None);
}

#[tokio::test]
async fn provider_add_key_the_provider_rejects_stores_nothing_and_says_why() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["m"], Reply::RejectKey).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let error = client.add_provider(&add("openai", Some(fake.base_url()), Some("wrong"))).await;
    let error = error.unwrap_err();
    assert_eq!(error.rpc().map(|e| e.code), Some(ErrorCode::PROVIDER_FAILED));
    assert!(error.to_string().contains("401") && error.to_string().contains("OpenAI"), "{error}");
    assert_eq!(client.providers().await.unwrap().providers, NO_PROVIDERS);
    assert_eq!(daemon.secrets().get("provider/openai").unwrap(), None);
}

#[tokio::test]
async fn provider_remove_disconnects_and_deletes_the_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::Gemini, &["gemini-flash"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("gemini", Some(fake.base_url()), Some("g"))).await.unwrap();
    client.remove_provider("gemini").await.unwrap();
    assert_eq!(client.providers().await.unwrap().providers, NO_PROVIDERS);
    assert_eq!(daemon.secrets().get("provider/gemini").unwrap(), None);
    assert_eq!(code(client.remove_provider("gemini").await), ErrorCode::PROVIDER_NOT_FOUND);
}

#[tokio::test]
async fn model_list_asks_every_provider_and_reports_the_unreachable_one() {
    let daemon = TestDaemon::start().await.unwrap();
    let anthropic = fake(Wire::Anthropic, &["claude"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("anthropic", Some(anthropic.base_url()), Some("a"))).await.unwrap();
    let local = fake(Wire::OpenAi, &["llama"]).await;
    client.add_provider(&add("ollama", Some(local.base_url()), None)).await.unwrap();
    drop(local);
    let listed = client.models().await.unwrap();
    let ids: Vec<(String, String)> =
        listed.models.into_iter().map(|m| (m.provider, m.id)).collect();
    assert_eq!(ids, [("anthropic".into(), "claude".into()), ("ollama".into(), "llama".into())]);
    assert_eq!(listed.unreachable.len(), 1);
    assert_eq!(listed.unreachable[0].provider, "ollama");
}

#[tokio::test]
async fn model_list_client_disconnecting_while_a_provider_hangs_stops_the_upstream_call() {
    let daemon = TestDaemon::start().await.unwrap();
    let hanging = fake(Wire::OpenAi, &["llama"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("ollama", Some(hanging.base_url()), None)).await.unwrap();
    hanging.hold_model_listings();
    let call = tokio::spawn(async move { client.models().await });
    hanging.listing_held().await;
    call.abort();
    let stopped = tokio::time::timeout(HANG_UP_LIMIT, hanging.hung_up()).await;
    assert!(stopped.is_ok(), "model.list kept asking a provider after its client left");
}

#[tokio::test]
async fn providers_and_keys_survive_a_restart_of_the_same_home() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["m"]).await;
    let mut client: Client = daemon.client().await.unwrap();
    let before =
        client.add_provider(&add("openai", Some(fake.base_url()), Some("k"))).await.unwrap();
    drop(client);
    let daemon = daemon.restart().await.unwrap();
    let after = daemon.client().await.unwrap().providers().await.unwrap().providers;
    assert_eq!(after, [before]);
    assert_eq!(daemon.secrets().get("provider/openai").unwrap().unwrap().expose(), "k");
}
