use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::Poll;

use serde_json::json;
use synevyr_protocol::methods::{CallStatus, Grade, GradeToolParams, ToolCallInfo};
use synevyr_protocol::{ErrorCode, RequestId};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use super::{deliver, grade};
use crate::context::Call;
use crate::fixtures::shared_in;
use crate::state::{IntegrationRow, Removal, ServerRow, ToolRow};
use crate::tools::{Decision, named};

/// How many ties the test sets up. A `select!` that isn't biased picks the branch it polls first
/// at random on every poll, so it lets the decision win about every other tie, and one of these
/// would answer with the call.
const TIES: usize = 32;

/// A call that took its decision and is running.
fn running() -> ToolCallInfo {
    ToolCallInfo {
        id: "c-0-0-0".into(),
        tool: "web.fetch".into(),
        grade: Grade::G2,
        arguments: json!({"url": "https://example.com"}),
        status: CallStatus::Running,
        result: None,
        grant: None,
    }
}

/// Polls `future` once, and answers whether it finished.
async fn poll_once(future: Pin<&mut impl Future>) -> bool {
    let mut future = Some(future);
    std::future::poll_fn(|context| {
        let ready = future.take().is_some_and(|future| future.poll(context).is_ready());
        Poll::Ready(ready)
    })
    .await
}

#[tokio::test]
async fn deliver_cancelled_as_the_call_takes_the_decision_answers_cancelled() {
    for _ in 0..TIES {
        let (decide, mut decision) = oneshot::channel::<Decision>();
        let cancel = CancellationToken::new();
        let mut delivered = pin!(deliver(&cancel, decide, true));
        assert!(!poll_once(delivered.as_mut()).await, "nothing has answered yet");
        // Both arrive before `deliver` looks again, so its next poll finds them ready together.
        decision.try_recv().unwrap().taken.send(running()).unwrap();
        cancel.cancel();
        assert_eq!(delivered.await.unwrap_err().code, ErrorCode::CANCELLED);
    }
}

#[tokio::test]
async fn deliver_cancelled_while_the_call_has_not_taken_the_decision_answers_cancelled() {
    let (decide, mut decision) = oneshot::channel::<Decision>();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let delivered = deliver(&cancel, decide, true).await;
    assert_eq!(delivered.unwrap_err().code, ErrorCode::CANCELLED);
    // The decision was sent all the same: cancelling stops the wait, not the decision.
    assert!(decision.try_recv().unwrap().approve);
}

#[tokio::test]
async fn deliver_to_a_call_whose_chat_stopped_answers_none() {
    let (decide, decision) = oneshot::channel::<Decision>();
    drop(decision);
    let delivered = deliver(&CancellationToken::new(), decide, true).await;
    assert_eq!(delivered.unwrap(), None);
}

#[tokio::test]
async fn deliver_to_a_call_that_stops_before_taking_the_decision_answers_none() {
    let (decide, decision) = oneshot::channel::<Decision>();
    let cancel = CancellationToken::new();
    let delivered = tokio::spawn(async move { deliver(&cancel, decide, false).await });
    // The call stops while it holds the decision, so it never says it took.
    drop(decision.await.unwrap());
    assert_eq!(delivered.await.unwrap().unwrap(), None);
}

/// A grade that lands after a remove deleted the integration's grades would stay behind, and
/// the next integration of that name would offer the tool at it instead of at G3.
#[tokio::test]
async fn grade_while_its_integration_is_removed_leaves_no_grade_behind() {
    let folder = tempfile::tempdir().unwrap();
    let shared = shared_in(folder.path()).unwrap();
    let search = ToolRow {
        name: "search".into(),
        description: "Searches the docs.".into(),
        input_schema: json!({ "type": "object" }),
    };
    let server = ServerRow::Http { host: "docs.example.com".into() };
    let tools = vec![search.clone()];
    let row = IntegrationRow { name: "docs".into(), server, tools, last_error: None };
    assert!(shared.store.insert_integration(row).await.unwrap());
    let integrated = shared.tools.integrated();
    drop(integrated.install("docs", named("docs", &[search]).unwrap(), None));
    let (out, _lines) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let call = Call {
        shared: Arc::clone(&shared),
        id: RequestId::Number(1),
        client: "t".into(),
        out,
        cancel,
    };
    // A remove under way: its rows and grades are gone, and its tools are still in place.
    let changing = integrated.changing().await;
    assert_eq!(shared.store.remove_integration("docs").await.unwrap(), Removal::Removed);

    let params = GradeToolParams { tool: "docs.search".into(), grade: Grade::G1 };
    let mut grading = pin!(grade(&call, params));
    assert!(!poll_once(grading.as_mut()).await, "the grade didn't wait for the remove");
    drop(integrated.uninstall("docs"));
    drop(changing);

    assert_eq!(grading.await.unwrap_err().code, ErrorCode::TOOL_NOT_FOUND);
    assert!(shared.store.tool_grades().await.unwrap().is_empty());
}
