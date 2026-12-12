//! `session.complete`: answer a conversation through the tool loop, streaming the reply and
//! every change to a tool call to the client that asked, and honoring cancellation.

mod chats;

use std::future::{Future, ready};
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use synevyr_protocol::methods::{
    self, CallStatus, CompleteParams, DeltaParams, ToolCallInfo, ToolCallParams,
};
use synevyr_protocol::{RequestId, RpcError};
use tokio::sync::mpsc::UnboundedSender;

use crate::context::{Call, Shared, cancelled, result, send_notification};
use crate::model_log::Caller;
use crate::state::{StateError, StoredRound};
use crate::tool_loop::{self, Ask, Halt, Host, Place};

pub use chats::Chats;

/// How many chats this daemon has started, which keeps each chat's id apart.
static CHATS: AtomicU64 = AtomicU64::new(0);

/// Answers `request`, offering the model the tools, or only its playbook's, and streams the
/// reply as `session.delta` and each change to a call as `session.tool`. A call that needs a
/// person waits for `tool.decide`, unless the playbook pre-authorizes it below G3, or a
/// standing approval given with `tool.decide` in this answer, or in an earlier answer of the
/// conversation `request` names, covers its G2 tool. Cancelling
/// the request drops the provider connection or the running tool, and takes a waiting call
/// out of the gate. A call the request stops goes out once more as [`CallStatus::Stopped`].
///
/// # Errors
///
/// Fails when the conversation is empty, it names no workspace or one that isn't there, the
/// playbook isn't saved, routing fails, the model can't call the tools its playbook lists, the
/// provider fails, the model keeps calling tools past the round limit, or the request is
/// cancelled.
pub async fn complete(call: &Call, request: CompleteParams) -> Result<Value, RpcError> {
    if request.messages.is_empty() {
        return Err(RpcError::invalid_field("/messages", "The conversation has no messages."));
    }
    let Some(workspace) = request.workspace else {
        let why = "Pick a workspace for this chat, or create one first.";
        return Err(RpcError::invalid_field("/workspace", why));
    };
    crate::workspace_admin::known(&call.shared.store, workspace).await?;
    let mut host = Chat::start(call, request.conversation.as_deref());
    let ask = Ask {
        model: request.model.as_deref(),
        messages: &request.messages,
        caller: Caller { client: call.client.clone(), step: None },
        cancel: &call.cancel,
        playbook: request.playbook.as_deref(),
        max_turns: None,
        workspace: Some(workspace),
    };
    let answer = tool_loop::converse(&call.shared, ask, &mut host, None).await;
    if answer.is_err() {
        host.stop_open();
    }
    let answer = answer.map_err(|halt| match halt {
        Halt::Failed(error) => error,
        Halt::Interrupted | Halt::WhileWaiting => cancelled(),
        Halt::Store(error) => error.into(),
    })?;
    crate::chat_history::remember(call, &request, workspace, &answer).await;
    result(methods::SESSION_COMPLETE, &answer)
}

/// One chat's request, which hears the answer as it streams and every change to a call. It
/// stays in [`Shared::chats`] while it answers, so `tool.decide` finds its waiting call.
struct Chat {
    request: RequestId,
    out: UnboundedSender<String>,
    /// Sets this chat's call ids apart from every other chat's, before and after a restart.
    id: String,
    /// The call last passed on, while it hasn't finished. Calls settle one at a time, so it's
    /// the only one open.
    open: Option<ToolCallInfo>,
    /// The conversation it answers in, by the id its client sent, if it sent one.
    conversation: Option<String>,
    shared: Arc<Shared>,
}

impl Chat {
    /// Starts answering request `call` as a new chat, in `conversation` when the client named
    /// one.
    fn start(call: &Call, conversation: Option<&str>) -> Self {
        let id = chat_id();
        call.shared.chats.open(&id, conversation);
        let shared = Arc::clone(&call.shared);
        let (request, out) = (call.id.clone(), call.out.clone());
        let conversation = conversation.map(str::to_owned);
        Self { request, out, id, open: None, conversation, shared }
    }

    /// Tells the client the open call stopped, since the chat ended before it finished.
    fn stop_open(&mut self) {
        if let Some(mut call) = self.open.take() {
            call.status = CallStatus::Stopped;
            self.tell(call);
        }
    }

    /// Sends `call` to the client as a `session.tool` notification.
    fn tell(&self, call: ToolCallInfo) {
        let note = ToolCallParams { request: self.request.clone(), call };
        send_notification(&self.out, methods::SESSION_TOOL, &note);
    }
}

impl Host for Chat {
    fn text(&mut self, text: &str) {
        let delta = DeltaParams { request: self.request.clone(), text: text.to_owned() };
        send_notification(&self.out, methods::SESSION_DELTA, &delta);
    }

    fn call_id(&self, place: Place) -> String {
        format!("c-{}-{}-{}", self.id, place.round, place.seq)
    }

    fn run(&self) -> Option<u64> {
        None
    }

    fn conversation(&self) -> Option<&str> {
        self.conversation.as_deref()
    }

    /// A chat keeps nothing: its calls live as long as its request.
    fn round(
        &mut self,
        _: usize,
        _: &StoredRound,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        ready(Ok(()))
    }

    fn changed(
        &mut self,
        _: Place,
        call: &ToolCallInfo,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        self.open = (!tool_loop::finished(call.status)).then(|| call.clone());
        self.shared.chats.changed(&self.id, call);
        self.tell(call.clone());
        ready(Ok(()))
    }

    fn standing(&mut self, tool: &str) -> Option<String> {
        self.shared.chats.standing(&self.id, tool)
    }
}

/// The chat's answer ended, however it ended, so its standing approvals lapse.
impl Drop for Chat {
    fn drop(&mut self) {
        self.shared.chats.close(&self.id);
    }
}

/// A new chat's id: unpredictable, so an id held from before a restart never names a call of
/// a chat started after it.
fn chat_id() -> String {
    let started = CHATS.fetch_add(1, Ordering::Relaxed);
    format!("{:016x}", RandomState::new().hash_one(started))
}
