use synevyr_protocol::methods::{ChatMessage, Role};
use tokio_util::task::TaskTracker;

use super::{Caller, ModelLog};

#[tokio::test]
async fn model_log_that_cannot_be_written_drops_the_line_without_failing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("missing").join("model-calls.jsonl");
    let tracker = TaskTracker::new();
    let log = ModelLog::new(path.clone(), tracker.clone());
    let messages = [ChatMessage { role: Role::User, content: "hi".into(), echo: None }];
    let caller = Caller { client: "test/0".into(), step: None };
    log.begin("p", "m", caller, &messages).finish(&Err(crate::context::internal("boom")));
    tracker.close();
    tracker.wait().await;
    assert!(!path.exists());
}
