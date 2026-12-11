//! What the model is told before each round after its first: how many turns it has used and
//! has left, and how long it has worked, so it can plan the rest of its work instead of
//! running into a limit it never saw.
//!
//! The note joins the conversation as a user message after the last round's results, and a
//! run's step records it with the round it came before. A step picked back up after a restart
//! sends each note back as it was first sent, so the conversation only ever grows at its end
//! and any thinking a provider bound to it stays valid.

#[cfg(test)]
mod tests;

use std::time::Duration;

use synevyr_protocol::methods::{ChatMessage, Role};
use tokio::time::Instant;

use super::goal::CALLED;
use super::{Conversation, Host};

/// Seconds in a minute.
const MINUTE: u64 = 60;
/// Seconds in an hour.
const HOUR: u64 = 3_600;

/// What the note adds before the last turn of an answer.
const LAST: &str = "This is your last turn. Tools called in it won't run, so answer in it.";

/// When an answer began, and the note its model read before the current round. A step picked
/// back up after a restart counts its time from when it picked back up.
pub(super) struct Budget {
    began: Instant,
    /// The note, or empty before the first round's.
    pub(super) note: String,
}

impl Budget {
    /// The budget of an answer that begins now.
    pub(super) fn start() -> Self {
        Self { began: Instant::now(), note: String::new() }
    }
}

impl<H: Host> Conversation<'_, H> {
    /// Tells the model, before round `round`, how many turns it has used and has left and
    /// how long it has worked, and keeps the note for the round's record. The first round
    /// gets none.
    pub(super) fn budget(&mut self, round: usize) {
        if round == 0 {
            return;
        }
        let worked = self.budget.began.elapsed();
        let note = budget_note(round, self.limit(), worked, self.goal.is_some());
        self.add_message(ChatMessage { role: Role::User, content: note.clone(), echo: None });
        self.budget.note = note;
    }
}

/// The message that brings the model `note`, a note a round recorded, or `None` when the
/// round had none.
pub(super) fn note_message(note: &str) -> Option<ChatMessage> {
    let message = || ChatMessage { role: Role::User, content: note.to_owned(), echo: None };
    (!note.is_empty()).then(message)
}

/// The note before a round, once the model has used `used` of its `limit` turns over
/// `worked`. In its last turn, a step working toward a goal must report it met.
fn budget_note(used: usize, limit: usize, worked: Duration, goal: bool) -> String {
    let left = limit.saturating_sub(used);
    let verb = if left == 1 { "is" } else { "are" };
    let worked = words(worked);
    let note = format!(
        "You've used {used} of your {limit} turns, so {left} {verb} left. You've worked for \
         {worked}."
    );
    if left != 1 {
        return note;
    }
    let last = if goal {
        format!(
            "This is your last turn, so call {CALLED} in it, or the step ends without the goal \
             met."
        )
    } else {
        LAST.to_owned()
    };
    format!("{note} {last}")
}

/// `worked` in words, to the second under a minute, to the minute after that.
fn words(worked: Duration) -> String {
    let seconds = worked.as_secs();
    if seconds < MINUTE {
        return counted(seconds, "second");
    }
    if seconds < HOUR {
        return counted(seconds / MINUTE, "minute");
    }
    let (hours, minutes) = (counted(seconds / HOUR, "hour"), seconds % HOUR / MINUTE);
    if minutes == 0 { hours } else { format!("{hours} and {}", counted(minutes, "minute")) }
}

/// `count` of `unit`, plural unless it's one.
fn counted(count: u64, unit: &str) -> String {
    if count == 1 { format!("1 {unit}") } else { format!("{count} {unit}s") }
}
