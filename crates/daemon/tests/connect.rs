//! Conformance: remote connect. Turning it on signs in again for `synevyr.connect`, registers
//! this computer and holds the relay open; a browser pairs with a 6-digit code and calls
//! through sealed, signed envelopes; Carpathian's models join the model list.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use std::time::Duration;

use serde_json::{Value, json};
use synevyr_client::Client;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::ConnectResult;
use synevyr_testkit::{
    APP_ID, FakeBrowser, FakeCarpathian, TestDaemon, carpathian_daemon, refusal,
    refusal_with_message,
};

/// How long a test waits for the daemon to reach a state on its own.
const SETTLE: Duration = Duration::from_secs(10);

/// A daemon with remote connect on and its relay open, a client of it, and the fake.
async fn connected() -> (TestDaemon, Client, FakeCarpathian) {
    let (daemon, mut client, carpathian) = carpathian_daemon().await;
    let status = carpathian.turn_on_connect(&mut client).await.unwrap();
    assert!(status.on);
    carpathian.wait_for_relay(1).await;
    (daemon, client, carpathian)
}

/// [`connected`], with the browser `browser-1` paired as Laptop.
async fn paired() -> (TestDaemon, Client, FakeCarpathian, FakeBrowser) {
    let (daemon, mut client, carpathian) = connected().await;
    let browser = FakeBrowser::new("browser-1").unwrap();
    let code = browser.pair(&carpathian, "pairing-1", "Laptop").await.unwrap();
    let waiting = client.connect_status().await.unwrap().pairings;
    let shown: Vec<_> = waiting.iter().map(|p| (p.name.as_str(), p.code.as_deref())).collect();
    assert_eq!(shown, [("Laptop", Some(code.as_str()))]);
    client.connect_pair_decide("pairing-1", true).await.unwrap();
    assert_eq!(browser.decision(&carpathian).await.unwrap(), "accept");
    (daemon, client, carpathian, browser)
}

/// The status once `reached` holds for it.
async fn status_once(
    client: &mut Client,
    reached: impl Fn(&ConnectResult) -> bool,
) -> ConnectResult {
    let polling = async {
        loop {
            let status = client.connect_status().await.unwrap();
            if reached(&status) {
                return status;
            }
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(SETTLE, polling).await.unwrap()
}

/// Sends `frame` and returns the body of the result envelope the browser gets back.
async fn answer(carpathian: &FakeCarpathian, browser: &FakeBrowser, frame: &Value) -> Value {
    carpathian.relay_send(frame);
    let (kind, body) = browser.open(carpathian, &carpathian.relay_next().await).unwrap();
    assert_eq!(kind, "result");
    Value::Object(body)
}

#[tokio::test]
async fn connect_status_while_off_shows_nothing_on() {
    let (_daemon, mut client, _carpathian) = carpathian_daemon().await;
    assert_eq!(client.connect_status().await.unwrap(), ConnectResult::default());
}

#[tokio::test]
async fn connect_methods_while_off_fail_with_connect_off() {
    let (_daemon, mut client, _carpathian) = carpathian_daemon().await;
    let off = (ErrorCode::CONNECT_OFF, None);
    assert_eq!(refusal(client.connect_pair_decide("pairing-1", true).await), off);
    assert_eq!(refusal(client.connect_unpair("browser-1").await), off);
    assert_eq!(refusal(client.connect_models(true).await), off);
}

#[tokio::test]
async fn connect_turn_on_registers_the_computer_with_both_keys_and_opens_the_relay() {
    let (_daemon, mut client, carpathian) = connected().await;
    let app = carpathian.app().unwrap();
    for field in ["name", "protocol", "box_key", "sign_key"] {
        assert!(app[field].as_str().is_some_and(|value| !value.is_empty()), "{field}");
    }
    let status = client.connect_status().await.unwrap();
    assert_eq!((status.on, status.organization.as_deref()), (true, Some("Analytical Engines")));
    assert!(!status.models && status.peers.is_empty());
    carpathian.assert_no_token(&status);
}

#[tokio::test]
async fn connect_turn_off_removes_the_computer_and_revokes_the_sign_in() {
    let (_daemon, mut client, carpathian) = connected().await;
    let status = client.connect_turn_off().await.unwrap();
    assert_eq!(status, ConnectResult::default());
    assert!(carpathian.app().is_none());
    assert_ne!(carpathian.revoked(), Vec::<String>::new());
}

#[tokio::test]
async fn connect_pairing_accepted_shows_matching_codes_and_lists_the_browser() {
    let (_daemon, mut client, _carpathian, _browser) = paired().await;
    let status = client.connect_status().await.unwrap();
    let peers: Vec<_> = status.peers.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
    assert_eq!(peers, [("browser-1", "Laptop")]);
    assert!(status.pairings.is_empty() && status.online);
}

#[tokio::test]
async fn connect_pairing_declined_sends_decline_and_pairs_nothing() {
    let (_daemon, mut client, carpathian) = connected().await;
    let browser = FakeBrowser::new("browser-1").unwrap();
    browser.pair(&carpathian, "pairing-1", "Laptop").await.unwrap();
    let status = client.connect_pair_decide("pairing-1", false).await.unwrap();
    assert_eq!(browser.decision(&carpathian).await.unwrap(), "decline");
    assert!(status.peers.is_empty() && status.pairings.is_empty());
}

#[tokio::test]
async fn connect_pair_decide_unknown_pairing_fails_with_pairing_not_found() {
    let (_daemon, mut client, _carpathian) = connected().await;
    let refused = refusal(client.connect_pair_decide("pairing-9", true).await);
    assert_eq!(refused, (ErrorCode::PAIRING_NOT_FOUND, None));
}

#[tokio::test]
async fn connect_unpair_forgets_the_browser_and_unknown_fails_with_peer_not_found() {
    let (_daemon, mut client, _carpathian, _browser) = paired().await;
    assert_eq!(client.connect_unpair("browser-1").await.unwrap().peers, []);
    let refused = refusal(client.connect_unpair("browser-1").await);
    assert_eq!(refused, (ErrorCode::PEER_NOT_FOUND, None));
}

#[tokio::test]
async fn connect_models_on_lists_carpathian_models_and_a_paired_browser_sees_them() {
    let (_daemon, mut client, carpathian, browser) = paired().await;
    assert!(client.connect_models(true).await.unwrap().models);
    let listed = client.models().await.unwrap().models;
    let carpathian_models: Vec<_> = listed
        .iter()
        .filter(|m| m.provider == "carpathian-connect")
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(carpathian_models, ["carpathian-large"]);
    let (id, frame) = browser.call(&carpathian, "model.list", json!({})).unwrap();
    let body = answer(&carpathian, &browser, &frame).await;
    assert_eq!(body["call"], json!(id));
    let remote: Vec<_> =
        body["result"]["models"].as_array().unwrap().iter().map(|m| m["id"].clone()).collect();
    assert!(remote.contains(&json!("carpathian-large")), "{body}");
}

#[tokio::test]
async fn connect_models_off_revokes_the_key_and_takes_the_models_out() {
    let (_daemon, mut client, carpathian) = connected().await;
    client.connect_models(true).await.unwrap();
    assert!(carpathian.ai_key().is_some());
    assert!(!client.connect_models(false).await.unwrap().models);
    assert!(carpathian.ai_key().is_none());
    let listed = client.models().await.unwrap().models;
    assert!(listed.iter().all(|model| model.provider != "carpathian-connect"));
}

#[tokio::test]
async fn connect_models_without_an_ai_plan_fails_with_ai_not_active() {
    let (_daemon, mut client, carpathian) = connected().await;
    carpathian.configure(|settings| settings.ai_refusal = Some((409, "ai_not_active".to_owned())));
    assert_eq!(refusal(client.connect_models(true).await), (ErrorCode::AI_NOT_ACTIVE, None));
    assert!(!client.connect_status().await.unwrap().models);
}

#[tokio::test]
async fn connect_models_without_permission_fails_with_ai_key_not_allowed() {
    let (_daemon, mut client, carpathian) = connected().await;
    carpathian.configure(|settings| settings.ai_refusal = Some((403, "access_denied".to_owned())));
    let (code, _, message) = refusal_with_message(client.connect_models(true).await);
    assert_eq!(code, ErrorCode::AI_KEY_NOT_ALLOWED);
    assert!(message.contains("permission to create AI keys"), "{message}");
    assert!(!client.connect_status().await.unwrap().models);
}

#[tokio::test]
async fn connect_call_off_the_remote_list_fails_with_method_not_found() {
    let (_daemon, _client, carpathian, browser) = paired().await;
    let (_, frame) = browser.call(&carpathian, "provider.add", json!({})).unwrap();
    let body = answer(&carpathian, &browser, &frame).await;
    assert_eq!(body["error"]["code"], json!(ErrorCode::METHOD_NOT_FOUND.0));
}

#[tokio::test]
async fn connect_calls_unpaired_badly_signed_or_replayed_are_dropped() {
    let (_daemon, _client, carpathian, browser) = paired().await;
    let stranger = FakeBrowser::new("browser-2").unwrap();
    carpathian.relay_send(&stranger.call(&carpathian, "model.list", json!({})).unwrap().1);
    let impostor = FakeBrowser::new("browser-1").unwrap();
    carpathian.relay_send(&impostor.call(&carpathian, "model.list", json!({})).unwrap().1);
    let (first, frame) = browser.call(&carpathian, "model.list", json!({})).unwrap();
    assert_eq!(answer(&carpathian, &browser, &frame).await["call"], json!(first));
    carpathian.relay_send(&frame);
    let (fresh, frame) = browser.call(&carpathian, "model.list", json!({})).unwrap();
    assert_eq!(answer(&carpathian, &browser, &frame).await["call"], json!(fresh));
}

#[tokio::test]
async fn connect_relay_closed_with_4003_turns_connect_off_as_removed() {
    let (_daemon, mut client, carpathian) = connected().await;
    carpathian.relay_close(4003);
    let status = status_once(&mut client, |status| status.removed).await;
    assert!(!status.on && status.organization.is_none());
}

#[tokio::test]
async fn connect_relay_closed_for_other_reasons_reconnects_and_stays_on() {
    let (_daemon, mut client, carpathian) = connected().await;
    carpathian.relay_close(1000);
    carpathian.wait_for_relay(2).await;
    carpathian.relay_close(4001);
    carpathian.wait_for_relay(3).await;
    let status = status_once(&mut client, |status| status.online).await;
    assert!(status.on && !status.removed);
    assert_eq!(carpathian.app().unwrap()["app_id"], json!(APP_ID));
}
