//! Server-sent events: how every supported provider streams a reply. Fed bytes as they
//! arrive, it yields each event once its blank line has been seen.

#[cfg(test)]
mod tests;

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
#[derive(Debug, Default)]
pub struct Parser {
    pending: Vec<u8>,
    name: Option<String>,
    data: Vec<String>,
    /// The bytes in `data`, kept so the limit check never walks the event.
    data_len: usize,
}

impl Parser {
    /// Adds `bytes` and returns every event they complete.
    ///
    /// # Errors
    ///
    /// Fails when one event grows past [`MAX_LINE`], which no reply could be forwarded in.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Event>, ProviderError> {
        self.pending.extend_from_slice(bytes);
        let mut events = Vec::new();
        while let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line);
            if let Some(event) = self.line(text.trim_end_matches(['\n', '\r'])) {
                events.push(event);
            }
        }
        if self.pending.len().saturating_add(self.data_len) > MAX_LINE {
            return Err(ProviderError::Unexpected(format!(
                "the provider streamed an event longer than {MAX_LINE} bytes"
            )));
        }
        Ok(events)
    }

    fn line(&mut self, line: &str) -> Option<Event> {
        if line.is_empty() {
            if self.data.is_empty() {
                self.name = None;
                return None;
            }
            self.data_len = 0;
            let data = std::mem::take(&mut self.data).join("\n");
            return Some(Event { name: self.name.take(), data });
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => {
                self.data_len = self.data_len.saturating_add(value.len());
                self.data.push(value.to_owned());
            }
            "event" => self.name = Some(value.to_owned()),
            _ => {}
        }
        None
    }
}
