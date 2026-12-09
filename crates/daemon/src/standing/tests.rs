use std::cell::Cell;
use std::sync::Arc;

use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, ToolCallInfo};
use synevyr_protocol::{ErrorCode, RequestId};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Grants, approve};
use crate::context::{Call, Shared};
use crate::fixtures::shared_in;
use crate::tools::MAX_PREAUTHORIZED_CALLS;

/// The id of the call the tests decide.
const CALL: &str = "c-0-0-0";

/// The call the tests decide, at `grade`, with `status`.
fn web_fetch(grade: Grade, status: CallStatus) -> ToolCallInfo {
    ToolCallInfo {
        id: CALL.into(),
        tool: "web.fetch".into(),
        grade,
        arguments: json!({"url": "https://example.com"}),
        status,
        result: None,
        grant: None,
    }
}

/// A request over `shared`, which `cancel` stops.
fn request(shared: &Arc<Shared>, cancel: CancellationToken) -> Call {
    let (out, _lines) = mpsc::unbounded_channel();
    Call { shared: Arc::clone(shared), id: RequestId::Number(1), client: "t".into(), out, cancel }
}

#[test]
fn grants_spend_lets_the_granted_tool_run_up_to_the_limit_and_no_other() {
    let mut grants = Grants::default();
    assert!(grants.give("web.fetch", CALL));
    assert_eq!(grants.spend("math.calculate"), None);
    for _ in 0..MAX_PREAUTHORIZED_CALLS {
        assert_eq!(grants.spend("web.fetch").as_deref(), Some(CALL));
    }
    assert_eq!(grants.spend("web.fetch"), None);
}

#[test]
fn grants_give_refuses_a_second_approval_from_the_same_call() {
    let mut grants = Grants::default();
    assert!(grants.give("web.fetch", CALL));
    assert!(!grants.give("web.fetch", CALL));
    // The one approval keeps its own limit, rather than a second one doubling it.
    for _ in 0..MAX_PREAUTHORIZED_CALLS {
        grants.spend("web.fetch");
    }
    assert_eq!(grants.spend("web.fetch"), None);
}

#[test]
fn grants_revoke_takes_back_only_the_approval_given_with_that_call() {
    let mut grants = Grants::default();
    grants.give("web.fetch", "c-0-0-0");
    grants.give("web.fetch", "c-0-1-0");
    grants.revoke("c-0-0-0");
    assert_eq!(grants.spend("web.fetch").as_deref(), Some("c-0-1-0"));
    grants.revoke("c-0-1-0");
    assert_eq!(grants.spend("web.fetch"), None);
}

#[tokio::test]
async fn approve_of_a_g3_call_is_refused_at_standing_and_gives_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let _held = shared.gate.wait(CALL, None);
    let granted = Cell::new(false);
    let call = request(&shared, CancellationToken::new());
    let waiting = web_fetch(Grade::G3, CallStatus::Waiting);
    let grant = || {
        granted.set(true);
        true
    };
    let refused = approve(&call, &waiting, grant, || {}).await;
    let refused = refused.unwrap_err();
    assert_eq!((refused.code, refused.field()), (ErrorCode::INVALID_PARAMS, Some("/standing")));
    assert!(!granted.get());
    assert!(shared.gate.take(CALL).is_some(), "the call still waits");
}

#[tokio::test]
async fn approve_whose_chat_or_run_is_gone_answers_none_and_leaves_the_call_waiting() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let _held = shared.gate.wait(CALL, None);
    let call = request(&shared, CancellationToken::new());
    let waiting = web_fetch(Grade::G2, CallStatus::Waiting);
    assert_eq!(approve(&call, &waiting, || false, || {}).await.unwrap(), None);
    assert!(shared.gate.take(CALL).is_some(), "the call still waits");
}

#[tokio::test]
async fn approve_of_a_call_no_longer_waiting_answers_none_and_takes_the_approval_back() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let revoked = Cell::new(false);
    let call = request(&shared, CancellationToken::new());
    let waiting = web_fetch(Grade::G2, CallStatus::Waiting);
    let decided = approve(&call, &waiting, || true, || revoked.set(true)).await;
    assert_eq!(decided.unwrap(), None);
    assert!(revoked.get());
}

#[tokio::test]
async fn approve_cancelled_before_the_call_takes_it_takes_the_approval_back() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let mut held = shared.gate.wait(CALL, None);
    let revoked = Cell::new(false);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let call = request(&shared, cancel);
    let waiting = web_fetch(Grade::G2, CallStatus::Waiting);
    let decided = approve(&call, &waiting, || true, || revoked.set(true)).await;
    assert_eq!(decided.unwrap_err().code, ErrorCode::CANCELLED);
    assert!(revoked.get());
    // Cancelling stops the wait, not the decision, so the call still runs.
    assert!(held.decision().await.unwrap().approve);
}

#[tokio::test]
async fn approve_the_call_takes_answers_with_it_and_keeps_the_approval() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let mut held = shared.gate.wait(CALL, None);
    let taker = tokio::spawn(async move {
        let decision = held.decision().await.unwrap();
        decision.taken.send(web_fetch(Grade::G2, CallStatus::Running)).unwrap();
        decision.approve
    });
    let revoked = Cell::new(false);
    let call = request(&shared, CancellationToken::new());
    let waiting = web_fetch(Grade::G2, CallStatus::Waiting);
    let decided = approve(&call, &waiting, || true, || revoked.set(true)).await.unwrap();
    assert_eq!(decided.map(|call| call.status), Some(CallStatus::Running));
    assert!(taker.await.unwrap());
    assert!(!revoked.get());
}
