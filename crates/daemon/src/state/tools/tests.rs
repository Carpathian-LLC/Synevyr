use serde_json::json;
use synevyr_protocol::methods::{
    CallGrant, CallStatus, Grade, RunStatus, StepKind, StepStatus, ToolCallInfo, Wire,
};

use super::{CallAt, StoredCall, StoredRound};
use crate::fixtures::spec;
use crate::providers::Echo;
use crate::state::{ProviderRow, Store};

/// A store with a run of one model step, started, and its number.
async fn running() -> (Store, u64) {
    let store = Store::in_memory().unwrap();
    let playbook = spec("w", &[("Count", StepKind::Model)]);
    let playbook = store.save_playbook(playbook, None).await.unwrap();
    let run = store.start_run(&playbook, "app", "six sevens").await.unwrap();
    store.begin_step(run.id, 0, StepStatus::Running).await.unwrap();
    (store, run.id)
}

fn call(at: CallAt, tool: &str, arguments: serde_json::Value) -> StoredCall {
    let info = ToolCallInfo {
        id: at.id(),
        tool: tool.into(),
        grade: Grade::G2,
        arguments,
        status: CallStatus::Pending,
        result: None,
        grant: None,
    };
    StoredCall { provider_id: format!("call_{}", at.seq), called: tool.replace('.', "_"), info }
}

/// Round 0 of `run`'s step: a fetch, then text the model sent as malformed arguments.
async fn recorded(store: &Store, run: u64) -> StoredRound {
    let at = |seq| CallAt { run, position: 0, round: 0, seq };
    let calls = vec![
        call(at(0), "web.fetch", json!({"url": "https://example.test"})),
        call(at(1), "math.calculate", json!("{not json")),
    ];
    let round = StoredRound {
        provider: "p".into(),
        model: "m1".into(),
        text: "Let me look.".into(),
        calls,
        echo: None,
        note: String::new(),
    };
    store.record_round(run, 0, 0, round.clone()).await.unwrap();
    round
}

#[tokio::test]
async fn record_round_echo_reads_back_whole_on_its_own_round() {
    let (store, run) = running().await;
    let plain = recorded(&store, run).await;
    let thought = json!({"text": "Weighing it.", "thought": true, "thoughtSignature": "sig"});
    let called =
        json!({"functionCall": {"name": "web_fetch", "args": {}}, "thoughtSignature": "s"});
    let echo = Echo { wire: Wire::Gemini, content: vec![thought, called] };
    let at = CallAt { run, position: 0, round: 1, seq: 0 };
    let calls = vec![call(at, "web.fetch", json!({}))];
    let echoed = StoredRound {
        provider: "q".into(),
        model: "m2".into(),
        text: String::new(),
        calls,
        echo: Some(echo),
        note: String::new(),
    };
    store.record_round(run, 0, 1, echoed.clone()).await.unwrap();
    assert_eq!(store.step_rounds(run, 0).await.unwrap(), [plain, echoed]);
}

#[tokio::test]
async fn record_round_note_reads_back_as_recorded_on_its_own_round() {
    let (store, run) = running().await;
    let first = recorded(&store, run).await;
    let at = CallAt { run, position: 0, round: 1, seq: 0 };
    let note = "You've used 1 of your 16 turns, so 15 are left. You've worked for 3 seconds.";
    let noted = StoredRound {
        provider: "p".into(),
        model: "m1".into(),
        text: String::new(),
        calls: vec![call(at, "web.fetch", json!({}))],
        echo: None,
        note: note.into(),
    };
    store.record_round(run, 0, 1, noted.clone()).await.unwrap();
    assert_eq!(store.step_rounds(run, 0).await.unwrap(), [first, noted]);
}

#[tokio::test]
async fn record_step_tools_reads_back_on_its_own_step_alone_and_once_each() {
    let (store, run) = running().await;
    assert_eq!(store.step_tools(run, 0).await.unwrap(), Vec::<String>::new());
    let tools = vec!["web.fetch".to_owned(), "math.calculate".to_owned()];
    store.record_step_tools(run, 0, tools.clone()).await.unwrap();
    store.record_step_tools(run, 0, tools).await.unwrap();
    assert_eq!(store.step_tools(run, 0).await.unwrap(), ["math.calculate", "web.fetch"]);
    assert_eq!(store.step_tools(run, 1).await.unwrap(), Vec::<String>::new());
}

#[tokio::test]
async fn set_tool_grade_keeps_the_grade_and_none_forgets_it() {
    let store = Store::in_memory().unwrap();
    store.set_tool_grade("time.now", Some(Grade::G1)).await.unwrap();
    store.set_tool_grade("time.now", Some(Grade::G3)).await.unwrap();
    assert_eq!(store.tool_grades().await.unwrap().get("time.now"), Some(&Grade::G3));
    store.set_tool_grade("time.now", None).await.unwrap();
    assert!(store.tool_grades().await.unwrap().is_empty());
}

#[tokio::test]
async fn mark_without_tools_holds_until_the_provider_is_removed() {
    let store = Store::in_memory().unwrap();
    store.mark_without_tools("gone", "m").await.unwrap();
    assert!(store.models_without_tools().await.unwrap().is_empty());
    let row = ProviderRow {
        name: "local".into(),
        catalog: "ollama".into(),
        base_url: "http://localhost:11434/v1".into(),
        models: vec!["m".into()],
    };
    store.insert_provider(row).await.unwrap();
    store.mark_without_tools("local", "m").await.unwrap();
    store.mark_without_tools("local", "m").await.unwrap();
    let marked = store.models_without_tools().await.unwrap();
    assert_eq!(marked.into_iter().collect::<Vec<_>>(), [("local".to_owned(), "m".to_owned())]);
    store.remove_provider("local").await.unwrap();
    assert!(store.models_without_tools().await.unwrap().is_empty());
}

#[tokio::test]
async fn record_round_reads_back_each_call_as_recorded_and_on_the_run() {
    let (store, run) = running().await;
    let round = recorded(&store, run).await;
    assert_eq!(store.step_rounds(run, 0).await.unwrap(), std::slice::from_ref(&round));
    let info = store.run_info(run).await.unwrap().unwrap();
    let infos: Vec<_> = round.calls.into_iter().map(|call| call.info).collect();
    assert_eq!(info.steps[0].calls, infos);
    assert_eq!(info.steps[0].calls[1].id, format!("r{run}-0-0-1"));
}

#[tokio::test]
async fn update_call_waiting_rests_the_step_and_run_and_any_other_status_resumes_them() {
    let (store, run) = running().await;
    recorded(&store, run).await;
    let at = CallAt { run, position: 0, round: 0, seq: 0 };
    store.update_call(at, CallStatus::Waiting, None, None).await.unwrap();
    let info = store.run_info(run).await.unwrap().unwrap();
    assert_eq!(
        (info.summary.status, info.steps[0].status),
        (RunStatus::Waiting, StepStatus::Waiting)
    );
    assert_eq!(store.waiting_runs().await.unwrap()[0].input, "six sevens");
    store.update_call(at, CallStatus::Done, Some("page".into()), None).await.unwrap();
    let info = store.run_info(run).await.unwrap().unwrap();
    assert_eq!(
        (info.summary.status, info.steps[0].status),
        (RunStatus::Running, StepStatus::Running)
    );
    assert_eq!(info.steps[0].calls[0].result.as_deref(), Some("page"));
}

#[tokio::test]
async fn finish_run_stops_every_call_that_never_finished() {
    let (store, run) = running().await;
    recorded(&store, run).await;
    let at = CallAt { run, position: 0, round: 0, seq: 0 };
    store.update_call(at, CallStatus::Done, Some("page".into()), None).await.unwrap();
    store.finish_run(run, RunStatus::Cancelled, None).await.unwrap();
    let calls = store.run_info(run).await.unwrap().unwrap().steps[0].calls.clone();
    let statuses: Vec<_> = calls.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Done, CallStatus::Stopped]);
}

/// The record says which grant let each call run unasked, on the run and after a restart.
#[tokio::test]
async fn update_call_grant_reads_back_on_the_run_and_in_the_steps_rounds() {
    let (store, run) = running().await;
    recorded(&store, run).await;
    let at = |seq| CallAt { run, position: 0, round: 0, seq };
    let standing = CallGrant::Standing { call: "r1-0-0-0".into() };
    let playbook = CallGrant::Playbook { playbook: "Counter".into() };
    store.update_call(at(0), CallStatus::Running, None, Some(standing.clone())).await.unwrap();
    store.update_call(at(1), CallStatus::Running, None, Some(playbook.clone())).await.unwrap();
    let calls = store.run_info(run).await.unwrap().unwrap().steps[0].calls.clone();
    let grants: Vec<_> = calls.into_iter().map(|call| call.grant).collect();
    assert_eq!(grants, [Some(standing.clone()), Some(playbook)]);
    let rounds = store.step_rounds(run, 0).await.unwrap();
    assert_eq!(rounds[0].calls[0].info.grant, Some(standing));
}

/// A call Auto let run says so, and one that asked after it says nothing.
#[tokio::test]
async fn update_call_grant_auto_reads_back_and_a_later_update_without_one_clears_it() {
    let (store, run) = running().await;
    recorded(&store, run).await;
    let at = |seq| CallAt { run, position: 0, round: 0, seq };
    store.update_call(at(0), CallStatus::Running, None, Some(CallGrant::Auto)).await.unwrap();
    store.update_call(at(1), CallStatus::Running, None, Some(CallGrant::Auto)).await.unwrap();
    store.update_call(at(1), CallStatus::Waiting, None, None).await.unwrap();
    let calls = store.run_info(run).await.unwrap().unwrap().steps[0].calls.clone();
    let grants: Vec<_> = calls.into_iter().map(|call| call.grant).collect();
    assert_eq!(grants, [Some(CallGrant::Auto), None]);
    let rounds = store.step_rounds(run, 0).await.unwrap();
    assert_eq!(rounds[0].calls[0].info.grant, Some(CallGrant::Auto));
}

/// A call its automatic Play let run says so, on the run and after a restart.
#[tokio::test]
async fn update_call_grant_automatic_reads_back_on_the_run_and_in_the_steps_rounds() {
    let (store, run) = running().await;
    recorded(&store, run).await;
    let at = CallAt { run, position: 0, round: 0, seq: 0 };
    let automatic = Some(CallGrant::Automatic);
    store.update_call(at, CallStatus::Running, None, automatic.clone()).await.unwrap();
    let calls = store.run_info(run).await.unwrap().unwrap().steps[0].calls.clone();
    assert_eq!(calls[0].grant, automatic);
    let rounds = store.step_rounds(run, 0).await.unwrap();
    assert_eq!(rounds[0].calls[0].info.grant, automatic);
}
