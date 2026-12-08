//! Conformance: the provider catalog, connecting and disconnecting providers, and listing
//! their models. Then completions with tools, every wire format against the fake: the model
//! calls tools, gets their results back and answers.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_daemon::providers::{
    self, Completion, Endpoint, ProviderError, Request, ToolCall, ToolOutcome, ToolSpec, Turn,
};
use synevyr_daemon::{Secret, SecretStore};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{AddProviderParams, ChatMessage, ProviderInfo, Role, Wire};

use synevyr_testkit::{
    FakeProvider, FakeSite, Page, Reply, TestDaemon, assert_names_no_command, at, code, refusal,
};

const NO_PROVIDERS: [ProviderInfo; 0] = [];
/// A key distinctive enough that finding it in any error means it leaked.
const KEY: &str = "sk-test-providers-echo-4d7a";
/// What OpenAI answers a key it doesn't accept with.
const KEY_REFUSED: u16 = 401;

/// OpenAI's refusal of a key, which repeats the key it was sent.
fn echoed_key() -> String {
    format!("Incorrect API key provided: {KEY}.")
}

fn add(catalog: &str, url: Option<String>, key: Option<&str>) -> AddProviderParams {
    AddProviderParams {
        catalog: catalog.into(),
        name: None,
        base_url: url,
        api_key: key.map(str::to_owned),
    }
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
async fn provider_add_unknown_platform_is_refused_pointing_at_the_platform() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(
        refusal(client.add_provider(&add("skynet", None, None)).await),
        at(ErrorCode::UNKNOWN_CATALOG_ENTRY, "/catalog")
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
async fn provider_add_hosted_platform_without_a_key_points_at_the_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("anthropic", None, Some("  "))).await;
    assert_eq!(refusal(result), at(ErrorCode::KEY_REQUIRED, "/api_key"));
}

#[tokio::test]
async fn provider_add_platform_without_a_fixed_address_needs_one_at_the_address() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("azure-openai", None, Some("k"))).await;
    assert_eq!(refusal(result), at(ErrorCode::INVALID_PARAMS, "/base_url"));
}

#[tokio::test]
async fn provider_add_address_that_does_not_parse_points_at_the_address() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result =
        client.add_provider(&add("openai-compatible", Some("not an address".into()), None)).await;
    assert_eq!(refusal(result), at(ErrorCode::INVALID_PARAMS, "/base_url"));
}

#[tokio::test]
async fn provider_add_address_that_is_not_http_is_refused_at_the_address() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client
        .add_provider(&add("openai-compatible", Some("file:///etc/passwd".into()), None))
        .await;
    assert_eq!(refusal(result), at(ErrorCode::INVALID_PARAMS, "/base_url"));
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
async fn provider_add_key_over_plain_http_to_another_host_points_at_the_address() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let remote = Some("http://192.0.2.10:8000/v1".to_owned());
    let result = client.add_provider(&add("openai-compatible", remote, Some("k"))).await;
    assert_eq!(refusal(result), at(ErrorCode::INVALID_PARAMS, "/base_url"));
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
async fn provider_add_name_with_a_slash_is_refused_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let mut params = add("ollama", None, None);
    params.name = Some("a/b".into());
    assert_eq!(refusal(client.add_provider(&params).await), at(ErrorCode::INVALID_PARAMS, "/name"));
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
async fn provider_add_same_name_twice_points_at_the_name() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["m"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("openai", Some(fake.base_url()), Some("k"))).await.unwrap();
    let again = client.add_provider(&add("openai", Some(fake.base_url()), Some("k"))).await;
    assert_eq!(refusal(again), at(ErrorCode::PROVIDER_EXISTS, "/name"));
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
async fn provider_add_unreachable_provider_points_at_the_address() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let gone = FakeProvider::closed_address().await.unwrap();
    let result = client.add_provider(&add("openai", Some(gone), Some("k"))).await;
    assert_eq!(refusal(result), at(ErrorCode::PROVIDER_FAILED, "/base_url"));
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
async fn provider_add_key_the_provider_rejects_points_at_the_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = FakeProvider::start(Wire::OpenAi, &["m"], Reply::RejectKey).await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("openai", Some(fake.base_url()), Some("wrong"))).await;
    assert_eq!(refusal(result), at(ErrorCode::PROVIDER_FAILED, "/api_key"));
}

/// What `provider.add` for Gemini refuses with, and the param it points at, when the platform
/// answers its model listing with `status` and the JSON `body`.
async fn gemini_refusal(status: u16, body: &str) -> (ErrorCode, Option<String>) {
    let answer = Page::Complete {
        status,
        headers: vec![("content-type".into(), "application/json".into())],
        body: body.as_bytes().to_vec(),
    };
    let site = FakeSite::start(vec![("/v1beta/models?pageSize=1000", answer)]).await.unwrap();
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    refusal(client.add_provider(&add("gemini", Some(site.url("")), Some("k"))).await)
}

#[tokio::test]
async fn provider_add_key_gemini_answers_400_api_key_invalid_points_at_the_key() {
    // The body Google's APIs send for a key they don't accept: 400 INVALID_ARGUMENT, with the
    // reason in an ErrorInfo detail.
    let body = r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"API_KEY_INVALID","domain":"googleapis.com"}]}}"#;
    assert_eq!(gemini_refusal(400, body).await, at(ErrorCode::PROVIDER_FAILED, "/api_key"));
}

#[tokio::test]
async fn provider_add_gemini_400_for_another_reason_points_at_no_field() {
    let body = r#"{"error":{"code":400,"message":"Bad page size.","status":"INVALID_ARGUMENT"}}"#;
    assert_eq!(gemini_refusal(400, body).await, (ErrorCode::PROVIDER_FAILED, None));
}

#[tokio::test]
async fn provider_add_refusals_say_what_to_give_without_a_command_line_flag() {
    let daemon = TestDaemon::start().await.unwrap();
    let fake = fake(Wire::OpenAi, &["m"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("ollama", Some(fake.base_url()), None)).await.unwrap();
    for params in [
        add("skynet", None, None),
        add("anthropic", None, None),
        add("azure-openai", None, Some("k")),
        add("ollama", Some(fake.base_url()), None),
    ] {
        assert_names_no_command(&client.add_provider(&params).await.unwrap_err().to_string());
    }
}

#[tokio::test]
async fn provider_add_reply_the_daemon_cannot_read_points_at_no_field() {
    let daemon = TestDaemon::start().await.unwrap();
    // A Gemini listing is not the shape the OpenAI format documents.
    let fake = fake(Wire::Gemini, &["g"]).await;
    let mut client = daemon.client().await.unwrap();
    let result = client.add_provider(&add("openai", Some(fake.base_url()), Some("k"))).await;
    assert_eq!(refusal(result), (ErrorCode::PROVIDER_FAILED, None));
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
async fn provider_add_refusal_that_echoes_the_key_holds_no_key() {
    let daemon = TestDaemon::start().await.unwrap();
    let echoing = fake(Wire::OpenAi, &["m"]).await;
    echoing.refuse_model_listings(KEY_REFUSED, &echoed_key());
    let mut client = daemon.client().await.unwrap();
    let error = client.add_provider(&add("openai", Some(echoing.base_url()), Some(KEY))).await;
    let error = error.unwrap_err();
    assert!(!error.to_string().contains(KEY), "the refusal leaked the key");
    assert!(error.to_string().contains("Incorrect API key provided"), "{error}");
    assert_eq!(error.rpc().unwrap().field(), Some("/api_key"));
}

#[tokio::test]
async fn model_list_provider_that_echoes_the_key_holds_no_key_in_its_reason() {
    let daemon = TestDaemon::start().await.unwrap();
    let echoing = fake(Wire::OpenAi, &["m"]).await;
    let mut client = daemon.client().await.unwrap();
    client.add_provider(&add("openai", Some(echoing.base_url()), Some(KEY))).await.unwrap();
    echoing.refuse_model_listings(KEY_REFUSED, &echoed_key());
    let listed = client.models().await.unwrap();
    assert_eq!(listed.unreachable.len(), 1);
    let reason = &listed.unreachable[0].reason;
    assert!(!reason.contains(KEY), "the reason leaked the key");
    assert!(reason.contains("Incorrect API key provided"), "{reason}");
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
    hanging.hung_up().await;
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

/// The tools a model is offered in the tool tests. Only their names reach the fake's replies.
fn tools() -> Vec<ToolSpec> {
    let tool = |name: &str, field: &str| ToolSpec {
        name: name.into(),
        description: format!("Looks up {field}."),
        input_schema: json!({ "type": "object", "properties": { field: { "type": "string" } } }),
    };
    vec![tool("get_weather", "city"), tool("get_time", "zone")]
}

/// A fake speaking `wire` whose model calls both of [`tools`], then answers "Sunny" once the
/// results come back.
async fn calling(wire: Wire) -> FakeProvider {
    let calls = vec![
        ("get_weather".into(), json!({ "city": "Kyiv" })),
        ("get_time".into(), json!({ "zone": "EET" })),
    ];
    let reply = Reply::Calls { said: vec![], calls, answer: vec!["Sun".into(), "ny".into()] };
    FakeProvider::start(wire, &["m"], reply).await.unwrap()
}

fn endpoint(fake: &FakeProvider, wire: Wire) -> Endpoint {
    Endpoint { wire, base_url: fake.base_url(), key: Some(Secret::new(KEY.into())) }
}

/// Both rounds of a tool call against `fake`: the model's calls, then its answer to their
/// results, each result naming the tool that ran.
async fn two_rounds(fake: &FakeProvider, wire: Wire) -> (Vec<ToolCall>, Completion) {
    let http = providers::http_client().unwrap();
    let endpoint = endpoint(fake, wire);
    let tools = tools();
    let content = "Weather and time in Kyiv?".into();
    let ask = ChatMessage { role: Role::User, content, echo: None };
    let mut turns = vec![Turn::Message(ask)];
    let request = Request { model: "m", turns: &turns, tools: &tools };
    let called = providers::complete(&http, &endpoint, &request, &mut |_| {}).await.unwrap();
    let calls = called.calls.clone();
    let results = calls
        .iter()
        .map(|call| ToolOutcome {
            call_id: call.id.clone(),
            name: call.name.clone(),
            content: format!("{} ran", call.name),
            is_error: false,
        })
        .collect();
    turns.extend(called.into_turn());
    turns.push(Turn::Results(results));
    let request = Request { model: "m", turns: &turns, tools: &tools };
    let mut pieces = Vec::new();
    let mut on_text = |piece: &str| pieces.push(piece.to_owned());
    let answer = providers::complete(&http, &endpoint, &request, &mut on_text).await.unwrap();
    assert_eq!(pieces, ["Sun", "ny"], "{wire:?}");
    (calls, answer)
}

#[tokio::test]
async fn complete_every_wire_model_calls_two_tools_then_answers_from_their_results() {
    let ids = [
        (Wire::OpenAi, ["call_0", "call_1"]),
        (Wire::AzureOpenAi, ["call_0", "call_1"]),
        (Wire::Anthropic, ["toolu_0", "toolu_1"]),
        // The fake's Gemini calls come without ids, as before Gemini 3, so they're numbered.
        (Wire::Gemini, ["call_0", "call_1"]),
    ];
    for (wire, [weather, time]) in ids {
        let fake = calling(wire).await;
        let (calls, answer) = two_rounds(&fake, wire).await;
        let call = |id: &str, name: &str, arguments: Value| ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        };
        let expected = [
            call(weather, "get_weather", json!({ "city": "Kyiv" })),
            call(time, "get_time", json!({ "zone": "EET" })),
        ];
        assert_eq!(calls, expected, "{wire:?}");
        assert_eq!((answer.text.as_str(), answer.calls.as_slice()), ("Sunny", &[][..]), "{wire:?}");
        assert_eq!(fake.requests().len(), 2, "{wire:?}");
    }
}

#[tokio::test]
async fn complete_every_wire_second_round_sends_the_calls_and_each_result_by_its_call() {
    // Where the second request holds the reply's first call, and the first call's result, in
    // each wire format: OpenAI's assistant message and tool message, Anthropic's tool_use and
    // tool_result blocks, Gemini's model and user parts.
    let openai_call = ("/messages/1/tool_calls/0/id", json!("call_0"));
    let openai_result = (
        "/messages/2",
        json!({ "role": "tool", "tool_call_id": "call_0", "content": "get_weather ran" }),
    );
    let anthropic_call = (
        "/messages/1/content/0",
        json!({ "type": "tool_use", "id": "toolu_0", "name": "get_weather",
                "input": { "city": "Kyiv" } }),
    );
    let anthropic_result = (
        "/messages/2/content/0",
        json!({ "type": "tool_result", "tool_use_id": "toolu_0", "content": "get_weather ran" }),
    );
    // Gemini's thought signature goes back on the part it came on, and a result carries no id
    // the model never issued.
    let gemini_call = ("/contents/1/parts/0/thoughtSignature", json!("sig_0"));
    let gemini_result = (
        "/contents/2/parts/0",
        json!({ "functionResponse": { "name": "get_weather",
                "response": { "output": "get_weather ran" } } }),
    );
    let cases = [
        (Wire::OpenAi, openai_call.clone(), openai_result.clone()),
        (Wire::AzureOpenAi, openai_call, openai_result),
        (Wire::Anthropic, anthropic_call, anthropic_result),
        (Wire::Gemini, gemini_call, gemini_result),
    ];
    for (wire, (call_at, call), (result_at, result)) in cases {
        let fake = calling(wire).await;
        two_rounds(&fake, wire).await;
        let sent = fake.requests().last().unwrap().body.clone();
        assert_eq!(sent.pointer(call_at), Some(&call), "{wire:?}: {sent}");
        assert_eq!(sent.pointer(result_at), Some(&result), "{wire:?}: {sent}");
    }
}

#[tokio::test]
async fn complete_every_wire_thinking_goes_back_with_the_calls_and_never_into_the_text() {
    // Where the second request holds the first reply's thinking, as each wire format streamed
    // it: DeepSeek's `reasoning_content` on the assistant message, Anthropic's signed thinking
    // block before the tool_use blocks, Gemini's thought part before the calls.
    let openai = ("/messages/1/reasoning_content", json!("Weighing it."));
    let anthropic = (
        "/messages/1/content/0",
        json!({ "type": "thinking", "thinking": "Weighing it.", "signature": "sig_thought" }),
    );
    let gemini = ("/contents/1/parts/0", json!({ "text": "Weighing it.", "thought": true }));
    let cases = [
        (Wire::OpenAi, openai.clone()),
        (Wire::AzureOpenAi, openai),
        (Wire::Anthropic, anthropic),
        (Wire::Gemini, gemini),
    ];
    for (wire, (at, thinking)) in cases {
        let fake = calling(wire).await;
        fake.thinks("Weighing it.");
        // The answer streams only "Sun" and "ny", though the fake thinks before it too.
        let (calls, answer) = two_rounds(&fake, wire).await;
        assert_eq!((calls.len(), answer.text.as_str()), (2, "Sunny"), "{wire:?}");
        let sent = fake.requests().last().unwrap().body.clone();
        assert_eq!(sent.pointer(at), Some(&thinking), "{wire:?}: {sent}");
    }
}

#[tokio::test]
async fn complete_model_that_refuses_tools_is_no_tools_and_without_tools_a_plain_refusal() {
    // Ollama's reply, on its OpenAI-compatible wire, to tools offered to a model that takes
    // none.
    let refusal = "registry.ollama.ai/library/gemma:2b does not support tools";
    let body = json!({ "error": { "message": refusal } }).to_string();
    let fake =
        FakeProvider::start(Wire::OpenAi, &["m"], Reply::Status(400, body.clone())).await.unwrap();
    let http = providers::http_client().unwrap();
    let endpoint = endpoint(&fake, Wire::OpenAi);
    let hello = ChatMessage { role: Role::User, content: "hello".into(), echo: None };
    let turns = [Turn::Message(hello)];
    let tools = tools();
    let offered = Request { model: "m", turns: &turns, tools: &tools };
    let error = providers::complete(&http, &endpoint, &offered, &mut |_| {}).await;
    assert_eq!(error, Err(ProviderError::NoTools(body.clone())));
    let plain = Request { tools: &[], ..offered };
    let error = providers::complete(&http, &endpoint, &plain, &mut |_| {}).await;
    assert_eq!(error, Err(ProviderError::Refused { status: 400, body }));
}
