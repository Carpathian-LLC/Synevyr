//! Server-sent events: how every supported provider streams a reply, and how a remote MCP
//! server streams its answer. Fed bytes as they arrive, it yields each event once its blank
//! line has been seen, and keeps the last event id and the `retry` wait a stream that closes
//! early is resumed with.

#[cfg(test)]
mod tests;

use std::time::Duration;

use synevyr_protocol::message::MAX_LINE;

use super::ProviderError;

/// One event: its `event:` name, if any, and its `data:` lines joined with newlines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The event's type, for streams that name them, such as Anthropic's.
    pub name: Option<String>,
    /// The event's payload.
    pub data: String,
}

/// Collects bytes until events are complete.
#[derive(Debug)]
pub struct Parser {
    /// The most bytes one event may hold.
    limit: usize,
    /// The start of a line whose end hasn't come yet. It never holds a line end.
    pending: Vec<u8>,
    name: Option<String>,
    /// The event's `data:` lines joined with newlines, or `None` before its first one. One
    /// buffer, so the limit counts every byte the event holds, the newlines included.
    data: Option<String>,
    /// The id the event being read carries, or the last one when it names none.
    id: String,
    /// The id of the last event dispatched, empty when the stream named none.
    last_id: String,
    /// How long the server asked a client to wait before reconnecting.
    retry: Option<Duration>,
}

impl Default for Parser {
    /// A parser for events up to [`MAX_LINE`] bytes, the bound every provider reply is read
    /// within.
    fn default() -> Self {
        Self::with_limit(MAX_LINE)
    }
}

impl Parser {
    /// A parser that refuses an event longer than `limit` bytes.
    #[must_use]
    pub fn with_limit(limit: usize) -> Self {
        Self {
            limit,
            pending: Vec::new(),
            name: None,
            data: None,
            id: String::new(),
            last_id: String::new(),
            retry: None,
        }
    }

    /// Adds `bytes` and returns every event they complete.
    ///
    /// # Errors
    ///
    /// Fails when one event grows past the parser's limit.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Event>, ProviderError> {
        // What's pending holds no line end, so every one is in `bytes`. Splitting only them
        // reads each byte once, however a server cuts its lines into chunks.
        let mut lines = bytes.split(|&b| b == b'\n');
        let unended = lines.next_back().unwrap_or_default();
        let mut events = Vec::new();
        for piece in lines {
            self.pending.extend_from_slice(piece);
            let line = std::mem::take(&mut self.pending);
            let text = String::from_utf8_lossy(&line);
            if let Some(event) = self.line(text.trim_end_matches('\r'))? {
                events.push(event);
            }
        }
        self.pending.extend_from_slice(unended);
        self.within_limit(self.pending.len())?;
        Ok(events)
    }

    /// The id of the last event the stream dispatched, which resuming it names in
    /// `Last-Event-ID`. `None` when the stream named none, or reset it with an empty id.
    #[must_use]
    pub fn last_event_id(&self) -> Option<&str> {
        Some(self.last_id.as_str()).filter(|id| !id.is_empty())
    }

    /// How long the server asked a client to wait before reconnecting, if it said.
    #[must_use]
    pub fn retry(&self) -> Option<Duration> {
        self.retry
    }

    /// Readies the parser for the stream that resumes this one: drops the bytes and the event
    /// the closed connection cut off, and keeps the last event id and the `retry` wait.
    pub fn restart(&mut self) {
        self.pending.clear();
        self.name = None;
        self.data = None;
        self.id.clone_from(&self.last_id);
    }

    fn line(&mut self, line: &str) -> Result<Option<Event>, ProviderError> {
        if line.is_empty() {
            // Every blank line dispatches, an event with no data included, so an id sent
            // alone still marks where the stream got to.
            self.last_id.clone_from(&self.id);
            let name = self.name.take();
            return Ok(self.data.take().map(|data| Event { name, data }));
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => {
                let newline = usize::from(self.data.is_some());
                self.within_limit(newline.saturating_add(value.len()))?;
                match &mut self.data {
                    Some(data) => {
                        data.push('\n');
                        data.push_str(value);
                    }
                    None => self.data = Some(value.to_owned()),
                }
            }
            "event" => self.name = Some(value.to_owned()),
            // The standard ignores an id holding NUL, and a retry that isn't all digits.
            "id" if !value.contains('\0') => value.clone_into(&mut self.id),
            "retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                if let Ok(millis) = value.parse() {
                    self.retry = Some(Duration::from_millis(millis));
                }
            }
            _ => {}
        }
        Ok(None)
    }

    /// Refuses the event once its data and `more` bytes still to come pass the limit.
    fn within_limit(&self, more: usize) -> Result<(), ProviderError> {
        if more.saturating_add(self.data.as_ref().map_or(0, String::len)) > self.limit {
            return Err(ProviderError::Unexpected(format!(
                "the provider streamed an event longer than {} bytes",
                self.limit
            )));
        }
        Ok(())
    }
}
