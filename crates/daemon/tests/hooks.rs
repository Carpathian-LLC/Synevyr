//! Conformance: `hook.list`, `hook.save`, `hook.remove` and `hook.watch`. A hook notifies the
//! person or starts another workflow when a workflow's run finishes, fails or waits on a
//! person, and a run a hook starts asks for every call its grade says to.

#![expect(
    clippy::unwrap_used,
    reason = "test code may panic, because a panic is how a test fails (coding.md section 2)"
)]

use serde_json::{Value, json};
use synevyr_client::{Client, ClientError};
use synevyr_protocol::ErrorCode;
use synevyr_protocol::methods::{
    ApproveRunParams, CallStatus, Grade, HookAction, HookEvent, HookInfo, HookNotice, HookSpec,
    HookStart, MAX_HOOK_DEPTH, RunStatus, RunWorkflowParams, SaveHookParams, SaveWorkflowParams,
    StepKind, StepSpec, WorkflowSpec,
};
use synevyr_testkit::{
    FakeProvider, Reply, TestDaemon, at, call, code, connected_daemon, refusal, watched,
};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

/// The workflow whose runs fire the hooks.
const REPORT: &str = "report";

/// The workflow a hook starts.
const FOLLOW: &str = "follow";

/// What the model answers every step with.
const ANSWER: &str = "It is 42.";

fn model_step() -> StepSpec {
    StepSpec {
        name: "Work".into(),
        kind: StepKind::Model,
        model: None,
        instruction: "Work out six sevens.".into(),
        playbook: None,
    }
}

fn approval_step() -> StepSpec {
    StepSpec {
        name: "Check".into(),
        kind: StepKind::Approval,
        model: None,
        instruction: String::new(),
        playbook: None,
    }
}

/// Saves the workflow `name` with `steps`.
async fn saved(client: &mut Client, name: &str, steps: Vec<StepSpec>) {
    let workflow = WorkflowSpec { name: name.into(), description: String::new(), steps };
    client.save_workflow(&SaveWorkflowParams { workflow, replaces: None }).await.unwrap();
}

/// The model's call to work out six sevens.
fn six_sevens() -> (String, Value) {
    call("math_calculate", json!({ "expression": "6*7" }))
}

/// A daemon whose model answers every step with [`ANSWER`].
async fn answering() -> (TestDaemon, Client, FakeProvider) {
    connected_daemon(&["m1"], Reply::Text(vec![ANSWER.into()])).await
}

/// A new hook on `workflow` that fires on `event` and starts `starts`, or notifies when `None`.
fn hook(workflow: &str, event: HookEvent, starts: Option<&str>) -> SaveHookParams {
    let action = if starts.is_some() { HookAction::Run } else { HookAction::Notify };
    let starts = starts.map(str::to_owned);
    let hook = HookSpec { workflow: workflow.into(), event, action, starts };
    SaveHookParams { hook, id: None }
}

/// Saves `params` and returns the hook's id.
async fn hooked(client: &mut Client, params: &SaveHookParams) -> u64 {
    client.save_hook(params).await.unwrap().id
}

/// Starts a run of `workflow` on `input`.
async fn started(client: &mut Client, workflow: &str, input: &str) -> u64 {
    let (workflow, input) = (workflow.to_owned(), input.to_owned());
    let params = RunWorkflowParams { workflow, input, max_turns: None };
    client.start_run(&params).await.unwrap().id
}

/// A connection of its own watching hook notices, and the way to stop it.
struct Watcher {
    notices: mpsc::UnboundedReceiver<HookNotice>,
    stop: oneshot::Sender<()>,
    watch: JoinHandle<Result<(), ClientError>>,
}

impl Watcher {
    /// Starts watching, and returns once a round trip on `client` shows the daemon has read
    /// the watch, which it reads first.
    async fn start(daemon: &TestDaemon, client: &mut Client) -> Self {
        let mut watching = daemon.client().await.unwrap();
        let (sent, notices) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel::<()>();
        let watch = tokio::spawn(async move {
            let on_notice = |notice: &HookNotice| drop(sent.send(notice.clone()));
            let stopped = async {
                let _ = stopped.await;
            };
            watching.watch_hooks(on_notice, stopped).await
        });
        tokio::task::yield_now().await;
        client.status().await.unwrap();
        Self { notices, stop, watch }
    }

    /// The next notice.
    async fn next(&mut self) -> HookNotice {
        self.notices.recv().await.unwrap()
    }

    /// Stops watching and returns how the watch ended.
    async fn stop(self) -> Result<(), ClientError> {
        self.stop.send(()).unwrap();
        self.watch.await.unwrap()
    }
}

#[tokio::test]
async fn hook_save_lists_edits_in_place_and_removes_a_hook() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, REPORT, vec![model_step()]).await;
    saved(&mut client, FOLLOW, vec![model_step()]).await;
    let first = client.save_hook(&hook(REPORT, HookEvent::Finished, None)).await.unwrap();
    assert_eq!(client.hooks(Some(REPORT)).await.unwrap().hooks, std::slice::from_ref(&first));
    let mut edit = hook(REPORT, HookEvent::Failed, Some(FOLLOW));
    edit.id = Some(first.id);
    let edited: HookInfo = client.save_hook(&edit).await.unwrap();
    assert_eq!((edited.id, edited.hook.clone()), (first.id, edit.hook));
    assert_eq!(client.hooks(None).await.unwrap().hooks, [edited]);
    assert_eq!(client.hooks(Some(FOLLOW)).await.unwrap().hooks, []);
    client.remove_hook(first.id).await.unwrap();
    assert_eq!(client.hooks(None).await.unwrap().hooks, []);
}

#[tokio::test]
async fn hook_save_on_a_workflow_no_one_saved_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, REPORT, vec![model_step()]).await;
    let on_nothing = hook("nothing", HookEvent::Finished, None);
    assert_eq!(code(client.save_hook(&on_nothing).await), ErrorCode::WORKFLOW_NOT_FOUND);
    let starts_nothing = hook(REPORT, HookEvent::Finished, Some("nothing"));
    assert_eq!(code(client.save_hook(&starts_nothing).await), ErrorCode::WORKFLOW_NOT_FOUND);
    assert_eq!(client.hooks(None).await.unwrap().hooks, []);
}

#[tokio::test]
async fn hook_save_of_a_run_without_a_workflow_or_a_notify_with_one_points_at_starts() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, REPORT, vec![model_step()]).await;
    let mut run = hook(REPORT, HookEvent::Finished, Some(" "));
    assert_eq!(refusal(client.save_hook(&run).await), at(ErrorCode::INVALID_PARAMS, "/starts"));
    run.hook.action = HookAction::Notify;
    run.hook.starts = Some(REPORT.into());
    assert_eq!(refusal(client.save_hook(&run).await), at(ErrorCode::INVALID_PARAMS, "/starts"));
}

#[tokio::test]
async fn hook_save_or_remove_of_an_id_no_hook_has_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, REPORT, vec![model_step()]).await;
    let mut edit = hook(REPORT, HookEvent::Finished, None);
    edit.id = Some(9);
    assert_eq!(refusal(client.save_hook(&edit).await), at(ErrorCode::HOOK_NOT_FOUND, "/id"));
    assert_eq!(refusal(client.remove_hook(9).await), at(ErrorCode::HOOK_NOT_FOUND, "/id"));
}

#[tokio::test]
async fn hook_list_of_a_workflow_no_one_saved_is_refused() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    assert_eq!(code(client.hooks(Some("nothing")).await), ErrorCode::WORKFLOW_NOT_FOUND);
}

#[tokio::test]
async fn hook_watch_cancelled_ends_with_cancelled() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    let watcher = Watcher::start(&daemon, &mut client).await;
    assert_eq!(code(watcher.stop().await), ErrorCode::CANCELLED);
}

#[tokio::test]
async fn hook_notify_on_finish_sends_every_watcher_a_notice_of_the_run() {
    let (daemon, mut client, _fake) = answering().await;
    saved(&mut client, REPORT, vec![model_step()]).await;
    let id = hooked(&mut client, &hook(REPORT, HookEvent::Finished, None)).await;
    hooked(&mut client, &hook(REPORT, HookEvent::Failed, None)).await;
    let mut watcher = Watcher::start(&daemon, &mut client).await;
    let run = started(&mut client, REPORT, "six sevens").await;
    let notice = watcher.next().await;
    let (workflow, event) = (REPORT.to_owned(), HookEvent::Finished);
    let text = format!("{REPORT} run {run} finished.");
    assert_eq!(notice, HookNotice { hook: id, run, workflow, event, text });
    assert_eq!(code(watcher.stop().await), ErrorCode::CANCELLED);
}

#[tokio::test]
async fn hook_notify_on_waiting_tells_the_person_a_run_waits_at_an_approval_step() {
    let daemon = TestDaemon::start().await.unwrap();
    let mut client = daemon.client().await.unwrap();
    saved(&mut client, REPORT, vec![approval_step()]).await;
    let id = hooked(&mut client, &hook(REPORT, HookEvent::Waiting, None)).await;
    let mut watcher = Watcher::start(&daemon, &mut client).await;
    let run = started(&mut client, REPORT, "draft").await;
    let notice = watcher.next().await;
    assert_eq!((notice.hook, notice.run, notice.event), (id, run, HookEvent::Waiting));
    assert_eq!(notice.text, format!("{REPORT} run {run} is waiting on you."));
}

#[tokio::test]
async fn hook_run_on_finish_starts_the_next_workflow_on_the_runs_final_output() {
    let (daemon, mut client, _fake) = answering().await;
    saved(&mut client, REPORT, vec![model_step()]).await;
    saved(&mut client, FOLLOW, vec![model_step()]).await;
    let id = hooked(&mut client, &hook(REPORT, HookEvent::Finished, Some(FOLLOW))).await;
    hooked(&mut client, &hook(FOLLOW, HookEvent::Finished, None)).await;
    let mut watcher = Watcher::start(&daemon, &mut client).await;
    let run = started(&mut client, REPORT, "six sevens").await;
    let notice = watcher.next().await;
    assert_eq!(notice.workflow, FOLLOW);
    let next = client.run(notice.run).await.unwrap();
    assert_eq!(next.input, ANSWER);
    assert_eq!(next.summary.started_by, Some(HookStart { hook: id, run }));
    assert_eq!(next.summary.status, RunStatus::Succeeded);
    assert_eq!(client.run(run).await.unwrap().summary.started_by, None);
}

#[tokio::test]
async fn hook_chain_of_a_workflow_that_starts_itself_stops_at_the_depth_limit() {
    let (daemon, mut client, _fake) = answering().await;
    saved(&mut client, REPORT, vec![model_step()]).await;
    hooked(&mut client, &hook(REPORT, HookEvent::Finished, Some(REPORT))).await;
    hooked(&mut client, &hook(REPORT, HookEvent::Finished, None)).await;
    let mut watcher = Watcher::start(&daemon, &mut client).await;
    started(&mut client, REPORT, "six sevens").await;
    let chain = MAX_HOOK_DEPTH + 1;
    for _ in 0..chain {
        watcher.next().await;
    }
    let runs = client.runs(Some(REPORT)).await.unwrap().runs;
    assert_eq!(runs.len(), usize::try_from(chain).unwrap(), "the first run and one per depth");
    assert!(runs.iter().all(|run| run.status == RunStatus::Succeeded));
}

#[tokio::test]
async fn hook_started_run_still_waits_on_a_g2_call_its_parent_approved_standing() {
    let reply = Reply::calls_then_answers(vec![six_sevens()], ANSWER);
    let (daemon, mut client, _fake) = connected_daemon(&["m1"], reply).await;
    client.grade_tool("math.calculate", Grade::G2).await.unwrap();
    saved(&mut client, REPORT, vec![model_step()]).await;
    saved(&mut client, FOLLOW, vec![model_step()]).await;
    hooked(&mut client, &hook(REPORT, HookEvent::Finished, Some(FOLLOW))).await;
    hooked(&mut client, &hook(FOLLOW, HookEvent::Waiting, None)).await;
    let mut watcher = Watcher::start(&daemon, &mut client).await;
    let run = started(&mut client, REPORT, "six sevens").await;
    assert_eq!(watched(&mut client, run).await.summary.status, RunStatus::Waiting);
    let standing = ApproveRunParams { run, approve: true, standing: true };
    client.decide_run(&standing).await.unwrap();
    let notice = watcher.next().await;
    assert_eq!((notice.workflow.as_str(), notice.event), (FOLLOW, HookEvent::Waiting));
    let next = client.run(notice.run).await.unwrap();
    assert_eq!(next.summary.status, RunStatus::Waiting);
    let statuses: Vec<CallStatus> = next.steps[0].calls.iter().map(|call| call.status).collect();
    assert_eq!(statuses, [CallStatus::Waiting]);
    assert_eq!(client.run(run).await.unwrap().summary.status, RunStatus::Succeeded);
}
