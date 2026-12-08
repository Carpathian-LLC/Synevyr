use tokio::sync::oneshot;

use super::{Decision, Gate};

/// A decision to approve, and where the call that takes it answers.
fn approval() -> (Decision, oneshot::Receiver<synevyr_protocol::methods::ToolCallInfo>) {
    let (taken, took) = oneshot::channel();
    (Decision { approve: true, taken }, took)
}

#[tokio::test]
async fn take_hands_the_decision_to_the_waiting_call_once() {
    let gate = Gate::default();
    let mut waiting = gate.wait("c-1-0-0", None);
    let (decision, _took) = approval();
    gate.take("c-1-0-0").unwrap().send(decision).unwrap();
    assert!(waiting.decision().await.unwrap().approve);
    assert!(gate.take("c-1-0-0").is_none());
}

#[test]
fn take_of_a_call_that_is_not_waiting_is_none() {
    assert!(Gate::default().take("c-1-0-0").is_none());
}

#[tokio::test]
async fn take_for_run_finds_the_call_that_run_waits_on_and_no_other() {
    let gate = Gate::default();
    let _chat = gate.wait("c-1-0-0", None);
    let _other = gate.wait("r8-0-0-0", Some(8));
    let mut waiting = gate.wait("r7-0-1-0", Some(7));
    let (decision, _took) = approval();
    gate.take_for_run(7).unwrap().send(decision).unwrap();
    assert!(waiting.decision().await.is_some());
    assert!(gate.take_for_run(7).is_none());
    assert!(gate.take("c-1-0-0").is_some() && gate.take("r8-0-0-0").is_some());
}

#[test]
fn waiting_dropped_takes_its_call_out_of_the_gate() {
    let gate = Gate::default();
    drop(gate.wait("r7-0-1-0", Some(7)));
    assert!(gate.take("r7-0-1-0").is_none());
    assert!(gate.take_for_run(7).is_none());
}
