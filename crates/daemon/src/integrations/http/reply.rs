//! Reading what a server sends back to a POST: one JSON body, or a stream of events, either of
//! which may hold a batch of messages. A stream that ends before the answer, after an event
//! id, is resumed from that id with a GET.

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Response;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use synevyr_protocol::message::Outcome;
use synevyr_protocol::{Message, Request, RequestId};

use super::{ACCEPTS, EVENT_STREAM, Exchange, JSON, Link, TYPE_SHOWN};
use crate::cut::cap_chars;
use crate::error::http_cause;
use crate::integrations::{McpError, batch, peer};
use crate::providers::sse;

/// Names the last event a client saw, on the GET that resumes a stream after it.
const LAST_EVENT_ID: &str = "last-event-id";

/// How long to wait before resuming a stream whose server named no wait. The HTML standard
/// that defines server-sent events leaves the default to the client and suggests a few
/// seconds.
const DEFAULT_RETRY: Duration = Duration::from_secs(3);

impl Link {
    /// The answer to `id` in a successful reply, answering any request the server makes on
    /// the way.
    pub(super) async fn reply(
        &self,
        response: Response,
        id: &RequestId,
        version: Option<&str>,
    ) -> Result<Exchange, McpError> {
        match kind(&response).as_str() {
            JSON => {
                let body = self.read(response).await?;
                match self.handle(&String::from_utf8_lossy(&body), id, version).await {
                    Some(outcome) => Ok(Exchange::Answered(outcome)),
                    None => {
                        Err(McpError::malformed(&self.inner.label, "a reply that isn't the answer"))
                    }
                }
            }
            EVENT_STREAM => self.stream(response, id, version).await,
            other => {
                Err(McpError::malformed(&self.inner.label, format!("a reply of type '{other}'")))
            }
        }
    }

    /// Reads events until the one that answers `id`. When the stream ends first after an
    /// event id, waits as long as the server asked, or [`DEFAULT_RETRY`], and resumes from the
    /// id. The call's own limit bounds how long this goes on. A resume the server refuses is
    /// the server's error, even a `404` that ends the session.
    async fn stream(
        &self,
        response: Response,
        id: &RequestId,
        version: Option<&str>,
    ) -> Result<Exchange, McpError> {
        let mut parser = sse::Parser::with_limit(self.inner.max);
        let mut response = response;
        loop {
            if let Some(outcome) = self.events(response, &mut parser, id, version).await? {
                return Ok(Exchange::Answered(outcome));
            }
            let Some(last) = parser.last_event_id().map(str::to_owned) else {
                let reason = "an event stream that ended before the answer";
                return Err(McpError::malformed(&self.inner.label, reason));
            };
            tokio::time::sleep(parser.retry().unwrap_or(DEFAULT_RETRY)).await;
            parser.restart();
            let session = self.session();
            let resume = self.inner.client.get(self.inner.url.clone());
            let resume = resume.header(ACCEPT, EVENT_STREAM).header(LAST_EVENT_ID, last);
            response =
                self.authorize(resume, version, session.as_deref()).send().await.map_err(|e| {
                    McpError::Unreachable { server: self.label(), reason: http_cause(e) }
                })?;
            if !response.status().is_success() {
                // The server took the request before it ended any session, so a new session
                // doesn't send the request again, which would run a tool twice.
                let refusal = self.refusal(response).await;
                return refusal.map(|error| Exchange::Answered(Outcome::Error(error)));
            }
            let resumed = kind(&response);
            if resumed != EVENT_STREAM {
                let reason = format!("a resumed stream of type '{resumed}'");
                return Err(McpError::malformed(&self.inner.label, reason));
            }
        }
    }

    /// Reads `response`'s events until the answer to `id`, or `None` once the stream ends.
    /// A stream cut off after an event id ends like one the server closed, since it can be
    /// resumed.
    async fn events(
        &self,
        response: Response,
        parser: &mut sse::Parser,
        id: &RequestId,
        version: Option<&str>,
    ) -> Result<Option<Outcome>, McpError> {
        let mut body = response.bytes_stream();
        while let Some(chunk) = body.next().await {
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(_) if parser.last_event_id().is_some() => return Ok(None),
                Err(e) => {
                    return Err(McpError::Unreachable {
                        server: self.label(),
                        reason: http_cause(e),
                    });
                }
            };
            let events = parser.feed(&chunk).map_err(|_| {
                let reason = format!("an event longer than {} bytes", self.inner.max);
                McpError::malformed(&self.inner.label, reason)
            })?;
            for event in events.iter().filter(|event| !event.data.is_empty()) {
                if let Some(outcome) = self.handle(&event.data, id, version).await {
                    return Ok(Some(outcome));
                }
            }
        }
        Ok(None)
    }

    /// Reads the messages in `text`, one or a batch, answers each request the server makes,
    /// and returns the answer to `id` when it's among them.
    async fn handle(&self, text: &str, id: &RequestId, version: Option<&str>) -> Option<Outcome> {
        let mut answer = None;
        for message in batch::messages(text.trim()) {
            match message {
                Ok(Message::Response(response)) if response.id.as_ref() == Some(id) => {
                    answer = Some(response.outcome);
                }
                Ok(Message::Request(request)) => self.answer(&request, version).await,
                Ok(Message::Notification(_) | Message::Response(_)) | Err(_) => {
                    tracing::debug!(server = %self.inner.label, "skipped an MCP message");
                }
            }
        }
        answer
    }

    /// Posts Synevyr's answer to a request the server sent.
    async fn answer(&self, request: &Request, version: Option<&str>) {
        let body = peer::answer(request, &self.inner.scrubber);
        let post = self.inner.client.post(self.inner.url.clone());
        let post = post.header(ACCEPT, ACCEPTS).header(CONTENT_TYPE, JSON).body(body.to_string());
        let sent = self.authorize(post, version, self.session().as_deref()).send().await;
        if let Err(e) = sent {
            tracing::debug!(server = %self.inner.label, "couldn't answer the MCP server: {}", e.without_url());
        }
    }
}

/// The media type of `response`, lowercased and without parameters such as `charset`, cut to
/// [`TYPE_SHOWN`] characters, since a reason that refuses it repeats it.
fn kind(response: &Response) -> String {
    let kind = response.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok());
    let kind = kind.and_then(|kind| kind.split(';').next()).unwrap_or_default().trim();
    cap_chars(kind.to_ascii_lowercase(), TYPE_SHOWN).0
}
