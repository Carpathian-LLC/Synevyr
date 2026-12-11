//! Conformance: a run's model step handing a task to a helper, a run of its own whose answer
//! comes back as the call's result.

use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, HELPER_TOOL, RunStatus};
use synevyr_testkit::{
    Reply, call, connected_daemon, model_play, playbook_of, results_sent, run_of, tools_offered,
    watched,
};

/// What the step asks its helper to do.
const TASK: &str = "Work out six sevens and say the number.";

#[tokio::test]
async fn a_model_step_hands_a_task_to_a_helper_whose_answer_comes_back_as_the_call_result() {
    let reply =
        Reply::calls_then_answers(vec![call("run_start_helper", json!({"task": TASK}))], "42");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let sum = playbook_of("sum", &["math.calculate"], vec![model_play("Count", "Work it out.")]);
    client.save_playbook(&sum).await.unwrap();
    let started = client.run_playbook(&run_of("sum", "six sevens")).await.unwrap();
    let run = watched(&mut client, started.id).await;
    assert_eq!(run.summary.status, RunStatus::Succeeded);
    let asked = &run.steps[0].calls[0];
    let recorded = (asked.tool.as_str(), asked.grade, asked.status, asked.result.as_deref());
    assert_eq!(recorded, (HELPER_TOOL, Grade::G0, CallStatus::Done, Some("42")));
    // The step asks, the helper calls the tool it isn't offered and then answers, and the step
    // reads the answer.
    let bodies = fake.completions();
    assert_eq!(bodies.len(), 4);
    assert!(tools_offered(&bodies[0]).iter().any(|tool| tool == "run_start_helper"));
    assert!(!tools_offered(&bodies[1]).iter().any(|tool| tool == "run_start_helper"));
    assert!(bodies[1].to_string().contains(TASK));
    assert_eq!(results_sent(&bodies[3]), ["42"]);
    let listed = client.runs(None, None).await.unwrap().runs;
    let helper = listed.iter().find(|summary| summary.id != started.id).unwrap();
    let shown = (helper.playbook.as_str(), helper.play.as_deref(), helper.status);
    assert_eq!(shown, ("sum", Some("Helper"), RunStatus::Succeeded));
}

#[tokio::test]
async fn a_helper_call_that_leaves_out_the_task_fails_and_starts_no_helper() {
    let reply = Reply::calls_then_answers(vec![call("run_start_helper", json!({}))], "Done.");
    let (_daemon, mut client, fake) = connected_daemon(&["m1"], reply).await;
    let sum = playbook_of("sum", &[], vec![model_play("Count", "Work it out.")]);
    client.save_playbook(&sum).await.unwrap();
    let started = client.run_playbook(&run_of("sum", "six sevens")).await.unwrap();
    let run = watched(&mut client, started.id).await;
    assert_eq!(run.steps[0].calls[0].status, CallStatus::Failed);
    let said = results_sent(&fake.completions()[1]);
    assert_eq!(said, ["Say what the helper should do, then call run_start_helper again."]);
    assert_eq!(client.runs(None, None).await.unwrap().runs.len(), 1);
}
