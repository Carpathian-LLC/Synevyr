//! One event as one line of plain text: the time, the level, the target, the message, then
//! each field as `name=value`.

use std::fmt;

use synevyr_protocol::hidden::hidden;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tracing::field::{Field, Visit};
use tracing::{Event, Level};

/// The field `tracing` keeps an event's message in.
const MESSAGE: &str = "message";

/// `event` as one line, stamped `now`.
pub(super) fn of_event(event: &Event<'_>, now: OffsetDateTime) -> String {
    let metadata = event.metadata();
    let mut text = Text::default();
    event.record(&mut text);
    text.line(now, *metadata.level(), metadata.target())
}

/// The line that says the log left out `count` lines while it fell behind, stamped `now`.
pub(super) fn dropped(count: usize, now: OffsetDateTime) -> String {
    let lines = if count == 1 { "line" } else { "lines" };
    let message = format!("left out {count} {lines} while the log fell behind");
    Text { message, fields: String::new() }.line(now, Level::WARN, module_path!())
}

/// An event's message and fields as they're recorded, each escaped onto one line.
#[derive(Default)]
struct Text {
    message: String,
    /// Each field as ` name=value`, in the order the event gave them.
    fields: String,
}

impl Text {
    fn line(&self, now: OffsetDateTime, level: Level, target: &str) -> String {
        // RFC 3339 can't write a year past 9999, which the clock won't reach.
        let time = now.format(&Rfc3339).unwrap_or_default();
        let fields = if self.message.is_empty() { self.fields.trim_start() } else { &self.fields };
        format!("{time} {level} {target}: {}{fields}\n", self.message)
    }

    fn put(&mut self, field: &Field, value: &dyn fmt::Display) {
        let into = if field.name() == MESSAGE {
            &mut self.message
        } else {
            self.fields.push(' ');
            self.fields.push_str(field.name());
            self.fields.push('=');
            &mut self.fields
        };
        escape_into(into, &value.to_string());
    }
}

impl Visit for Text {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, &value);
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.put(field, &format_args!("{value:?}"));
    }
}

/// Appends `text` to `into` with each character written as its escape, such as `\n`, when it
/// would break the line, as a Unicode line or paragraph separator does, or hide or reorder
/// text, as [`hidden`] decides for the CLI too.
fn escape_into(into: &mut String, text: &str) {
    for character in text.chars() {
        if hidden(character).is_some() || matches!(character, '\u{2028}' | '\u{2029}') {
            into.extend(character.escape_default());
        } else {
            into.push(character);
        }
    }
}
