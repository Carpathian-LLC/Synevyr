use aws_lc_rs::aead;
use aws_lc_rs::agreement::{PrivateKey, X25519};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Map, Value, json};

use super::ConnectError;
use super::canonical::canonical;
use super::envelope::{Kind, MAX_ENVELOPE, Outer, open_envelope, seal_envelope, signed_by};
use super::keys::{Keys, decode, encode, is_public_key, verify};
use super::pairing::{PairKeys, code, commit, decision};
use super::remote::allowed;
use super::seal::{AES_256, Suite, open, open_with, seal, seal_from};
use crate::tools::text::codec::hex as text;
use synevyr_protocol::ErrorCode;

/// RFC 9180 appendix A.1.1: DHKEM(X25519, HKDF-SHA256), HKDF-SHA256, AES-128-GCM.
const RFC_SUITE: Suite =
    Suite { id: 0x0001, aead: &aead::AES_128_GCM, info: b"Ode on a Grecian Urn" };

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

fn body(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect()
}

#[test]
fn canonical_sorts_keys_by_utf16_and_writes_numbers_plainly() {
    let value = json!({ "b": 1, "a": [true, null, "x"], "\u{e000}": 2.0, "\u{1f600}": 0.5 });
    let written = String::from_utf8(canonical(&value).unwrap()).unwrap();
    assert_eq!(written, "{\"a\":[true,null,\"x\"],\"b\":1,\"\u{1f600}\":0.5,\"\u{e000}\":2}");
}

#[test]
fn canonical_huge_float_is_refused() {
    assert!(matches!(canonical(&json!({ "n": 1e300 })), Err(ConnectError::Malformed(_))));
}

#[test]
fn seal_matches_rfc_9180_known_answer() {
    let ephemeral = PrivateKey::from_private_key(
        &X25519,
        &hex("52c4a758a802cd8b936eceea314432798d5baf2d7e9235dc084ab1b9cfa2f736"),
    )
    .unwrap();
    let receiver = hex("3948cfe0ad1ddb695d780e59077195da6c56506b027329794ab02bca80815c4d");
    let (aad, plaintext) =
        (hex("436f756e742d30"), hex("4265617574792069732074727574682c20747275746820626561757479"));
    let sealed = seal_from(&RFC_SUITE, &ephemeral, &receiver, &aad, &plaintext).unwrap();
    assert_eq!(
        text(&sealed.enc),
        "37fda3567bdbd628e88668c3c8d7e97d1d1253b6d4ea6d44c150f741f1bf4431"
    );
    assert_eq!(
        text(&sealed.ct),
        "f938558b5d72f1a23810b4be2ab4f84331acc02fc97babc53a52ae8218a355a96d8770ac83d07bea87e13c512a"
    );
    let private = hex("4612c550263fc8ad58375df3f557aac531d26850903e55a9f23f21d8534e8ac8");
    let private = PrivateKey::from_private_key(&X25519, &private).unwrap();
    assert_eq!(open_with(&RFC_SUITE, &private, &sealed.enc, &aad, &sealed.ct).unwrap(), plaintext);
}

#[test]
fn seal_round_trip_opens_and_refuses_tampering() {
    let keys = Keys::generate().unwrap();
    let receiver = decode(&keys.box_key().unwrap()).unwrap();
    let sealed = seal(&receiver, b"outer", b"inner").unwrap();
    assert_eq!(open(keys.sealing(), &sealed.enc, b"outer", &sealed.ct).unwrap(), b"inner");
    assert!(open(keys.sealing(), &sealed.enc, b"other", &sealed.ct).is_err());
    let mut bent = sealed.ct.clone();
    bent[0] ^= 1;
    assert!(open(keys.sealing(), &sealed.enc, b"outer", &bent).is_err());
    let stranger = Keys::generate().unwrap();
    assert!(open(stranger.sealing(), &sealed.enc, b"outer", &sealed.ct).is_err());
    let _ = AES_256;
}

#[test]
fn keys_kept_and_read_back_are_the_same_keys() {
    let keys = Keys::generate().unwrap();
    let again = Keys::from_secret(&keys.to_secret().unwrap()).unwrap();
    assert_eq!(again.sign_key(), keys.sign_key());
    assert_eq!(again.box_key().unwrap(), keys.box_key().unwrap());
    let sig = again.sign(b"hello");
    assert!(verify(&keys.sign_key(), b"hello", &sig));
    assert!(!verify(&keys.sign_key(), b"hullo", &sig));
    assert!(is_public_key(&keys.sign_key()));
    assert!(!is_public_key(&encode(&[0; 16])));
}

fn pair_keys() -> PairKeys {
    let (app, peer) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    PairKeys {
        pairing_id: "p1".to_owned(),
        app_sign_key: app.sign_key(),
        app_box_key: app.box_key().unwrap(),
        peer_sign_key: peer.sign_key(),
        peer_box_key: peer.box_key().unwrap(),
    }
}

#[test]
fn pairing_code_is_six_digits_and_follows_every_key() {
    let keys = pair_keys();
    let shown = code(&keys, "app", "peer").unwrap();
    assert_eq!(shown.len(), 6);
    assert!(shown.bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(code(&keys, "app", "peer").unwrap(), shown);
    let swapped = PairKeys { peer_box_key: pair_keys().peer_box_key, ..keys.clone() };
    let commitment = commit(&keys, "app").unwrap();
    assert_ne!(commit(&swapped, "app").unwrap(), commitment);
    assert_ne!(commit(&keys, "other").unwrap(), commitment);
    assert_ne!(decision(&keys, "accept").unwrap(), decision(&keys, "decline").unwrap());
}

#[test]
fn envelope_sealed_to_a_receiver_opens_signed_by_its_sender() {
    let (sender, receiver) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let outer = Outer::new("browser", "app", Kind::Call, Timestamp::now()).unwrap();
    let call = body(&[("method", json!("run.list")), ("params", json!({}))]);
    let frame = seal_envelope(&sender, &receiver.box_key().unwrap(), &outer, call).unwrap();
    let frame: Value = serde_json::from_str(&frame).unwrap();
    let opened = open_envelope(&receiver, &frame).unwrap();
    assert_eq!(opened.body.get("method"), Some(&json!("run.list")));
    assert_eq!(opened.body.get("to"), Some(&json!("app")));
    assert!(signed_by(&sender.sign_key(), &opened.body));
    assert!(!signed_by(&receiver.sign_key(), &opened.body));
    assert!(open_envelope(&sender, &frame).is_err());
}

#[test]
fn envelope_with_changed_outer_fields_does_not_open() {
    let (sender, receiver) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let outer = Outer::new("browser", "app", Kind::Call, Timestamp::now()).unwrap();
    let frame = seal_envelope(&sender, &receiver.box_key().unwrap(), &outer, Map::new()).unwrap();
    let mut frame: Value = serde_json::from_str(&frame).unwrap();
    frame["kind"] = json!("event");
    assert!(open_envelope(&receiver, &frame).is_err());
}

#[test]
fn envelope_past_the_size_limit_is_refused() {
    let (sender, receiver) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let outer = Outer::new("app", "browser", Kind::Result, Timestamp::now()).unwrap();
    let big = body(&[("result", json!("x".repeat(MAX_ENVELOPE)))]);
    let sealed = seal_envelope(&sender, &receiver.box_key().unwrap(), &outer, big);
    assert!(matches!(sealed, Err(ConnectError::TooLarge)));
}

#[test]
fn envelope_timely_refuses_expired_and_too_far_ahead() {
    let now = Timestamp::now();
    let outer = Outer::new("browser", "app", Kind::Call, now).unwrap();
    assert!(outer.timely(now).is_some());
    assert!(outer.timely(now + SignedDuration::from_secs(3 * 60)).is_none());
    let early =
        Outer { expires_at: (now + SignedDuration::from_secs(10 * 60)).to_string(), ..outer };
    assert!(early.timely(now).is_none());
}

#[test]
fn allowed_refuses_methods_off_the_remote_list_and_standing_approvals() {
    assert!(allowed("model.list", &json!({})).is_ok());
    assert!(allowed("workspace.list", &json!({})).is_ok());
    assert!(allowed("workspace.create", &json!({})).is_err());
    assert!(allowed("run.approve", &json!({ "standing": false })).is_ok());
    let refused = allowed("provider.add", &json!({})).unwrap_err();
    assert_eq!(refused.code, ErrorCode::METHOD_NOT_FOUND);
    let standing = allowed("tool.decide", &json!({ "standing": true })).unwrap_err();
    assert_eq!(standing.code, ErrorCode::INVALID_PARAMS);
    assert!(allowed("tool.auto", &json!({})).is_err());
}
