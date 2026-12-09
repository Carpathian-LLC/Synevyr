//! The chats answering now, each with the call it waits on and the standing approvals a person
//! gave its answer, so `tool.decide` finds the chat a waiting call belongs to. Nothing here is
//! stored: a chat's approvals end with its answer, and all of them when the daemon stops.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Mutex;

use synevyr_protocol::methods::{CallStatus, ToolCallInfo};

use crate::context::lock;
use crate::standing::Grants;

/// Every chat answering now, by its id.
#[derive(Debug, Default)]
pub struct Chats {
    open: Mutex<HashMap<String, Open>>,
}

/// One chat answering now.
#[derive(Debug, Default)]
struct Open {
    /// The call waiting for a person, while one does. Calls settle one at a time, so it's the
    /// only one.
    waiting: Option<ToolCallInfo>,
    /// The standing approvals a person gave this answer.
    grants: Grants,
}

impl Chats {
    /// Starts keeping chat `chat`, as its answer starts.
    pub fn open(&self, chat: &str) {
        lock(&self.open).insert(chat.to_owned(), Open::default());
    }

    /// Forgets chat `chat` and its standing approvals, as its answer ends.
    pub fn close(&self, chat: &str) {
        lock(&self.open).remove(chat);
    }

    /// Notes that `call`, of chat `chat`, changed, so a call that waits can be found by its id
    /// and one that stopped waiting can't.
    pub fn changed(&self, chat: &str, call: &ToolCallInfo) {
        let mut open = lock(&self.open);
        let Some(open) = open.get_mut(chat) else {
            return;
        };
        if call.status == CallStatus::Waiting {
            open.waiting = Some(call.clone());
        } else if open.waiting.as_ref().is_some_and(|waiting| waiting.id == call.id) {
            open.waiting = None;
        }
    }

    /// The chat whose call `call` waits for a person, with the call, or `None` when no chat's
    /// call with that id waits.
    pub fn waiting(&self, call: &str) -> Option<(String, ToolCallInfo)> {
        lock(&self.open).iter().find_map(|(chat, open)| {
            let waiting = open.waiting.as_ref().filter(|waiting| waiting.id == call)?;
            Some((chat.clone(), waiting.clone()))
        })
    }

    /// Lets chat `chat`'s later G2 calls of `tool` run without asking, on the standing approval
    /// a person gave with call `call`. `false` when the chat's answer ended, or that call
    /// already gave one.
    pub fn grant(&self, chat: &str, tool: &str, call: &str) -> bool {
        lock(&self.open).get_mut(chat).is_some_and(|open| open.grants.give(tool, call))
    }

    /// Takes back the standing approval given with call `call` of chat `chat`.
    pub fn revoke(&self, chat: &str, call: &str) {
        if let Some(open) = lock(&self.open).get_mut(chat) {
            open.grants.revoke(call);
        }
    }

    /// The call whose standing approval lets a G2 call of `tool` in chat `chat` run without
    /// asking, counting the call toward that approval's limit, or `None` when none has room.
    pub fn standing(&self, chat: &str, tool: &str) -> Option<String> {
        lock(&self.open).get_mut(chat)?.grants.spend(tool)
    }
}
