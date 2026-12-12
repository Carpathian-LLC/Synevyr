//! Conformance: the tools models call in a chat, their grades, and the calls that wait for a
//! person's decision.

use std::future::{pending, ready};

use serde_json::json;
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    CallStatus, ChatMessage, CompleteParams, Grade, Role, ToolCallInfo,
};
use synevyr_testkit::{
    Reply, TestDaemon, WORKSPACE, call, connected_daemon, conversed, refusal, results_sent,
    tools_offered,
};

fn ask() -> CompleteParams {
    CompleteParams {
        model: None,
        messages: vec![ChatMessage {
            role: Role::User,
            content: "What is six sevens?".into(),
            echo: None,
        }],
        playbook: None,
        conversation: None,
        workspace: Some(WORKSPACE),
    }
}

fn statuses(calls: &[ToolCallInfo]) -> Vec<CallStatus> {
    calls.iter().map(|call| call.status).collect()
}

#[tokio::test]
async fn tool_list_names_every_built_in_tool_at_its_floor() {
    let daemon = TestDaemon::start().await.unwrap();
    let tools = daemon.client().await.unwrap().tools().await.unwrap().tools;
    let listed: Vec<(&str, Grade, Grade)> =
        tools.iter().map(|tool| (tool.name.as_str(), tool.grade, tool.floor)).collect();
    assert_eq!(
        listed,
        [
            ("code.run", Grade::G1, Grade::G1),
            ("command.run", Grade::G2, Grade::G2),
            ("math.calculate", Grade::G0, Grade::G0),
            ("memory.edit", Grade::G1, Grade::G1),
            ("memory.save", Grade::G1, Grade::G1),
            ("memory.search", Grade::G0, Grade::G0),
            ("memory.suggest", Grade::G1, Grade::G1),
            ("playbook.create", Grade::G1, Grade::G1),
            ("playbook.edit", Grade::G1, Grade::G1),
            ("playbook.list", Grade::G0, Grade::G0),
            ("playbook.read", Grade::G0, Grade::G0),
            ("runs.list", Grade::G0, Grade::G0),
            ("runs.read_output", Grade::G0, Grade::G0),
            ("skill.create", Grade::G1, Grade::G1),
            ("skill.edit", Grade::G1, Grade::G1),
            ("skill.list", Grade::G0, Grade::G0),
            ("skill.read", Grade::G0, Grade::G0),
            ("text.decode", Grade::G0, Grade::G0),
            ("text.diff", Grade::G0, Grade::G0),
            ("text.encode", Grade::G0, Grade::G0),
            ("text.hash", Grade::G0, Grade::G0),
            ("text.regex_find", Grade::G0, Grade::G0),
            ("text.regex_replace", Grade::G0, Grade::G0),
            ("text.stats", Grade::G0, Grade::G0),
            ("time.add", Grade::G0, Grade::G0),
            ("time.between", Grade::G0, Grade::G0),
            ("time.convert", Grade::G0, Grade::G0),
            ("time.now", Grade::G0, Grade::G0),
            ("units.convert", Grade::G0, Grade::G0),
            ("web.fetch", Grade::G2, Grade::G2),
            ("workspace.list", Grade::G0, Grade::G0),
            ("workspace.read", Grade::G0, Grade::G0),
            ("workspace.write", Grade::G1, Grade::G1),
        ]
    );
    assert!(tools.iter().all(|tool| tool.input_schema["type"] == "object"));
}

#[tokio::test]
async fn tool_grade_raises_a_tool_and_its_floor_puts_it_back() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(client.grade_tool("time.now", Grade::G2).await.unwrap().grade, Grade::G2);
    let listed = client.tools().await.unwrap().tools;
    let time = listed.iter().find(|tool| tool.name == "time.now").unwrap();
    assert_eq!((time.grade, time.floor), (Grade::G2, Grade::G0));
    assert_eq!(client.grade_tool("time.now", Grade::G0).await.unwrap().grade, Grade::G0);
}

#[tokio::test]
async fn tool_grade_of_a_tool_that_does_not_exist_is_refused_at_the_tool() {
    let daemon = TestDaemon::start().await.unwrap();
    let graded = daemon.client().await.unwrap().grade_tool("files.delete", Grade::G3).await;
    assert_eq!(refusal(graded), (ErrorCode::TOOL_NOT_FOUND, Some("/tool".into())));
}

#[tokio::test]
async fn tool_grade_below_the_tools_floor_is_refused_at_the_grade() {
    let daemon = TestDaemon::start().await.unwrap();
    let graded = daemon.client().await.unwrap().grade_tool("web.fetch", Grade::G1).await;
    assert_eq!(refusal(graded), (ErrorCode::GRADE_BELOW_FLOOR, Some("/grade".into())));
}

#[tokio::test]
async fn tool_decide_for_a_call_that_is_not_waiting_is_refused_at_the_call() {
    let daemon = TestDaemon::start().await.unwrap();
    let decided = daemon.client().await.unwrap().decide_call("c-0000", true).await;
    assert_eq!(refusal(decided), (ErrorCode::CALL_NOT_WAITING, Some("/call".into())));
}

#[tokio::test]
async fn session_complete_offers_the_tools_and_runs_a_g0_call_without_asking() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    let (result, seen) = conversed(&mut client, &ask(), false, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Running, CallStatus::Done]);
    let done = seen.last().unwrap();
    assert_eq!(
        (done.tool.as_str(), done.grade, done.result.as_deref()),
        ("math.calculate", Grade::G0, Some("42"))
    );
    let bodies = fake.completions();
    let offered = tools_offered(&bodies[0]);
    let every = [
        "code_run",
        "command_run",
        "math_calculate",
        "memory_edit",
        "memory_save",
        "memory_search",
        "memory_suggest",
        "playbook_create",
        "playbook_edit",
        "playbook_list",
        "playbook_read",
        "runs_list",
        "runs_read_output",
        "skill_create",
        "skill_edit",
        "skill_list",
        "skill_read",
        "text_decode",
        "text_diff",
        "text_encode",
        "text_hash",
        "text_regex_find",
        "text_regex_replace",
        "text_stats",
        "time_add",
        "time_between",
        "time_convert",
        "time_now",
        "units_convert",
        "web_fetch",
        "workspace_list",
        "workspace_read",
        "workspace_write",
    ];
    assert_eq!(offered, every);
    assert_eq!(results_sent(&bodies[1]), ["42"]);
}

#[tokio::test]
async fn session_complete_tells_the_model_its_turns_used_and_left_before_its_next_round() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    conversed(&mut client, &ask(), false, pending()).await.0.unwrap();
    let bodies = fake.completions();
    let told = |body: &serde_json::Value| body["messages"].as_array().unwrap().clone();
    let last = told(&bodies[1]).last().unwrap().clone();
    assert_eq!(last["role"], "user");
    let note = last["content"].as_str().unwrap();
    assert!(note.starts_with("You've used 1 of your 16 turns, so 15 are left. "), "{note}");
    assert!(note.contains("You've worked for "), "{note}");
    assert!(!told(&bodies[0]).iter().any(|message| message["content"] == note));
}

#[tokio::test]
async fn session_complete_g2_call_waits_and_runs_once_a_person_approves() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let (result, seen) = conversed(&mut client, &ask(), true, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Waiting, CallStatus::Running, CallStatus::Done]);
    assert_eq!(seen[0].grade, Grade::G2);
    assert_eq!(results_sent(&fake.completions()[1]), ["42"]);
}

#[tokio::test]
async fn session_complete_declined_call_tells_the_model_and_the_answer_goes_on() {
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G3).await.unwrap();
    let (result, seen) = conversed(&mut client, &ask(), false, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Waiting, CallStatus::Declined]);
    let declined = results_sent(&fake.completions()[1]);
    assert!(declined[0].contains("declined"), "{declined:?}");
    assert_eq!(seen[1].result.as_ref(), declined.first());
}

#[tokio::test]
async fn tool_decide_from_another_connection_runs_the_waiting_call() {
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let (waiting_id, waiting) = tokio::sync::oneshot::channel::<String>();
    let mut waiting_id = Some(waiting_id);
    let chat = tokio::spawn(async move {
        let on_call = move |call: &ToolCallInfo| {
            if let Some(id) = waiting_id.take() {
                id.send(call.id.clone()).unwrap();
            }
            Some(pending::<bool>())
        };
        client.converse(&ask(), |_| {}, on_call, pending()).await
    });
    let id = waiting.await.unwrap();
    let mut other = daemon.client().await.unwrap();
    let decided = other.decide_call(&id, true).await.unwrap();
    assert_eq!((decided.id.as_str(), decided.status), (id.as_str(), CallStatus::Running));
    assert_eq!(chat.await.unwrap().unwrap().text, "It is 42.");
    assert_eq!(refusal(other.decide_call(&id, true).await).0, ErrorCode::CALL_NOT_WAITING);
}

#[tokio::test]
async fn session_complete_cancelled_while_a_call_waits_stops_it_and_its_decision_is_refused() {
    let (daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let (waiting_id, waiting) = tokio::sync::oneshot::channel::<String>();
    let mut waiting_id = Some(waiting_id);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut stop = Some(stop);
    let mut seen = Vec::new();
    let on_call = |call: &ToolCallInfo| {
        seen.push(call.clone());
        if let (Some(id), Some(stop)) = (waiting_id.take(), stop.take()) {
            id.send(call.id.clone()).unwrap();
            stop.send(()).unwrap();
        }
        Some(pending::<bool>())
    };
    let cancel = async { stopped.await.unwrap_or(()) };
    let result = client.converse(&ask(), |_| {}, on_call, cancel).await;
    assert_eq!(refusal(result).0, ErrorCode::CANCELLED);
    let id = waiting.await.unwrap();
    assert_eq!(statuses(&seen), [CallStatus::Waiting, CallStatus::Stopped]);
    assert!(seen.iter().all(|call| call.id == id), "{seen:?}");
    let decided = daemon.client().await.unwrap().decide_call(&id, true).await;
    assert_eq!(refusal(decided).0, ErrorCode::CALL_NOT_WAITING);
    assert_eq!(fake.completions().len(), 1, "the model was asked again after the cancel");
}

#[tokio::test]
async fn session_complete_call_of_a_tool_that_does_not_exist_fails_and_the_model_hears_why() {
    let calls = vec![call("files_delete", json!({"path": "/"}))];
    let reply = Reply::calls_then_answers(calls, "It is 42.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let (result, seen) = conversed(&mut client, &ask(), true, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Failed]);
    let told = results_sent(&fake.completions()[1]);
    assert!(told[0].contains("files_delete") && told[0].contains("time_now"), "{told:?}");
}

#[tokio::test]
async fn session_complete_call_with_arguments_off_the_schema_fails_and_the_model_hears_why() {
    let calls = vec![call("math_calculate", json!({"expr": "6*7"}))];
    let reply = Reply::calls_then_answers(calls, "It is 42.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let (result, seen) = conversed(&mut client, &ask(), true, pending()).await;
    assert_eq!(result.unwrap().text, "It is 42.");
    assert_eq!(statuses(&seen), [CallStatus::Running, CallStatus::Failed]);
    let told = results_sent(&fake.completions()[1]);
    assert!(told[0].contains("expr"), "{told:?}");
}

#[tokio::test]
async fn session_complete_model_that_never_stops_calling_fails_with_round_limit() {
    let reply = Reply::CallsEveryTime(vec![call("time_now", json!({}))]);
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let (result, seen) = conversed(&mut client, &ask(), true, pending()).await;
    assert_eq!(refusal(result).0, ErrorCode::ROUND_LIMIT);
    // Every call that ran finished, so none goes out again as stopped.
    assert_eq!(seen.last().map(|call| call.status), Some(CallStatus::Done));
    assert_eq!(fake.completions().len(), synevyr_daemon::tools::MAX_ROUNDS);
}

#[tokio::test]
async fn session_complete_model_that_refuses_tools_answers_without_them_from_then_on() {
    let reply = Reply::RefusesTools(vec!["Hi.".into()]);
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let first = client.complete(&ask(), |_| {}, pending()).await.unwrap();
    assert_eq!((first.text.as_str(), first.no_tools), ("Hi.", true));
    let models = client.models().await.unwrap().models;
    assert!(models.iter().all(|model| model.no_tools), "{models:?}");
    client.complete(&ask(), |_| {}, pending()).await.unwrap();
    let offered: Vec<bool> =
        fake.completions().iter().map(|body| body.get("tools").is_some()).collect();
    assert_eq!(offered, [true, false, false]);
}

#[tokio::test]
async fn session_complete_model_that_refuses_tools_after_calling_one_fails_and_keeps_its_tools() {
    // The tools an answer starts with stay for every round, so a model is never sent a
    // call's result in a round that offers no tools.
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], Reply::six_sevens()).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    let on_call = |_: &ToolCallInfo| {
        fake.refuse_tools();
        Some(ready(true))
    };
    let result = client.converse(&ask(), |_| {}, on_call, pending()).await;
    assert_eq!(refusal(result).0, ErrorCode::PROVIDER_FAILED);
    let offered: Vec<bool> =
        fake.completions().iter().map(|body| body.get("tools").is_some()).collect();
    assert_eq!(offered, [true, true]);
    let models = client.models().await.unwrap().models;
    assert!(models.iter().all(|model| model.no_tools), "{models:?}");
}
