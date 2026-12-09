//! A conversation with the daemon: the reply streams in, each tool call the model makes is
//! shown as it changes, and a call that waits for a person is decided while the conversation
//! stays open.

#[cfg(test)]
mod tests;

use std::future::Future;
use std::pin::Pin;

use synevyr_protocol::message::decode;
use synevyr_protocol::methods::{
    self, CallStatus, CancelParams, CompleteParams, CompleteResult, DecideCallParams, DeltaParams,
    ToolCallInfo, ToolCallParams,
};
use synevyr_protocol::{Message, RequestId, Response};

use super::{Client, answers, outcome};
use crate::ClientError;

impl Client {
    /// Sends a conversation to be routed and answered. Each piece of the reply goes to
    /// `on_delta` as it arrives. Every tool call that waits for a person is declined, so the
    /// model goes on without it; use [`Client::converse`] to decide them. When `cancel`
    /// resolves first, the daemon is told to stop, and the call ends with its `CANCELLED`
    /// error.
    ///
    /// # Errors
    ///
    /// Fails when routing or the provider fails, the request is cancelled, or the connection
    /// breaks.
    pub async fn complete(
        &mut self,
        params: &CompleteParams,
        on_delta: impl FnMut(&str),
        cancel: impl Future<Output = ()>,
    ) -> Result<CompleteResult, ClientError> {
        let decline = |_: &ToolCallInfo| Some(std::future::ready(false));
        self.converse(params, on_delta, decline, cancel).await
    }

    /// Sends a conversation to be routed and answered, the way [`Client::complete`] does, and
    /// shows each tool call the model makes. `on_call` gets every call each time its status
    /// changes. For a call that is [`CallStatus::Waiting`], the future it returns is the
    /// person's decision: `true` runs the call and `false` declines it. The decision goes to
    /// the daemon with `tool.decide` on this connection while the conversation stays open. A
    /// decision still pending when its call stops waiting, or when `cancel` resolves, is
    /// dropped unsent. A future returned for any other status is dropped too.
    ///
    /// # Errors
    ///
    /// Fails when routing or the provider fails, the model calls tools for more rounds than
    /// the daemon allows, the request is cancelled, or the connection breaks.
    pub async fn converse<D: Future<Output = bool>>(
        &mut self,
        params: &CompleteParams,
        on_delta: impl FnMut(&str),
        on_call: impl FnMut(&ToolCallInfo) -> Option<D>,
        cancel: impl Future<Output = ()>,
    ) -> Result<CompleteResult, ClientError> {
        let id = self.send(methods::SESSION_COMPLETE, params).await?;
        let mut talk = Conversation { id, on_delta, on_call, deciding: None };
        tokio::pin!(cancel);
        let mut cancel_sent = false;
        loop {
            // Biased, so a decision the person made goes out before the next message is read.
            let event = tokio::select! {
                biased;
                () = &mut cancel, if !cancel_sent => Event::Cancel,
                approve = talk.decided() => Event::Decided(approve),
                message = self.next_message() => Event::Message(message),
            };
            match event {
                Event::Cancel => {
                    self.notify(methods::CANCEL, &CancelParams { id: talk.id.clone() }).await?;
                    cancel_sent = true;
                    talk.deciding = None;
                }
                Event::Decided(approve) => {
                    if let Some(Deciding { call, .. }) = talk.deciding.take() {
                        let decide = DecideCallParams { call, approve, standing: false };
                        self.send(methods::TOOL_DECIDE, &decide).await?;
                    }
                }
                Event::Message(message) => {
                    if let Some(response) = talk.take(message?)? {
                        return outcome(methods::SESSION_COMPLETE, response);
                    }
                }
            }
        }
    }
}

/// What woke the conversation.
enum Event {
    /// The caller asked to stop.
    Cancel,
    /// The person decided the waiting call.
    Decided(bool),
    /// A message arrived from the daemon.
    Message(Result<Message, ClientError>),
}

/// The decision a person is still making on one waiting call.
struct Deciding<D> {
    /// The call's id.
    call: String,
    /// Resolves to `true` to run the call, `false` to decline it.
    decision: Pin<Box<D>>,
}

/// One open `session.complete` request and what it reports to.
struct Conversation<T, C, D> {
    /// The request's id.
    id: RequestId,
    /// Gets each piece of the reply.
    on_delta: T,
    /// Gets each tool call as it changes.
    on_call: C,
    /// The waiting call's pending decision, if any.
    deciding: Option<Deciding<D>>,
}

impl<T, C, D> Conversation<T, C, D>
where
    T: FnMut(&str),
    C: FnMut(&ToolCallInfo) -> Option<D>,
    D: Future<Output = bool>,
{
    /// Resolves with the pending decision, or never when there is none.
    async fn decided(&mut self) -> bool {
        match self.deciding.as_mut() {
            Some(waiting) => waiting.decision.as_mut().await,
            None => std::future::pending().await,
        }
    }

    /// Takes in one message, returning the response that ends the conversation when this is
    /// it.
    fn take(&mut self, message: Message) -> Result<Option<Response>, ClientError> {
        match message {
            Message::Notification(note) if note.method == methods::SESSION_DELTA => {
                let delta: DeltaParams = decode(methods::SESSION_DELTA, note.params)?;
                if delta.request == self.id {
                    (self.on_delta)(&delta.text);
                }
            }
            Message::Notification(note) if note.method == methods::SESSION_TOOL => {
                let tool: ToolCallParams = decode(methods::SESSION_TOOL, note.params)?;
                if tool.request == self.id {
                    self.follow(&tool.call);
                }
            }
            Message::Response(response) if answers(&response, &self.id) => {
                return Ok(Some(response));
            }
            Message::Request(_) | Message::Notification(_) | Message::Response(_) => {}
        }
        Ok(None)
    }

    /// Shows `call` to the caller, and starts or drops the decision it waits on.
    fn follow(&mut self, call: &ToolCallInfo) {
        let waiting = call.status == CallStatus::Waiting;
        if !waiting && self.deciding.as_ref().is_some_and(|pending| pending.call == call.id) {
            self.deciding = None;
        }
        let decision = (self.on_call)(call);
        if waiting && let Some(decision) = decision {
            self.deciding = Some(Deciding { call: call.id.clone(), decision: Box::pin(decision) });
        }
    }
}
