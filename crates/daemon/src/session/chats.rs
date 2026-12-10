//! The chats answering now, each with the call it waits on and the standing approvals a person
//! gave it, so `tool.decide` finds the chat a waiting call belongs to. Nothing here is stored:
//! a chat's approvals end with its answer, or, when the client names the conversation the
//! answer belongs to, last into that conversation's later answers. All of them end when the
//! daemon stops.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Mutex;

use synevyr_protocol::methods::{CallStatus, ToolCallInfo};

use crate::context::lock;
use crate::standing::Grants;

/// How many conversations' standing approvals the daemon keeps. A person keeps a few
/// conversations going at once, so past this the one used longest ago lapses and asks again,
/// and a client that names a new conversation for every answer can't grow the daemon's memory.
const MAX_CONVERSATIONS: usize = 64;

/// Every chat answering now, by its id, and the standing approvals of the conversations they
/// belong to.
#[derive(Debug, Default)]
pub struct Chats {
    kept: Mutex<Kept>,
}

/// What [`Chats`] holds, under one lock.
#[derive(Debug, Default)]
struct Kept {
    open: HashMap<String, Open>,
    /// Each conversation's standing approvals, the conversation used last at the end.
    conversations: Vec<(String, Grants)>,
}

/// One chat answering now.
#[derive(Debug, Default)]
struct Open {
    /// The call waiting for a person, while one does. Calls settle one at a time, so it's the
    /// only one.
    waiting: Option<ToolCallInfo>,
    /// The conversation the answer belongs to, whose standing approvals it shares.
    conversation: Option<String>,
    /// The standing approvals a person gave this answer, when it names no conversation.
    grants: Grants,
}

impl Chats {
    /// Starts keeping chat `chat`, as its answer starts, in `conversation` when the client
    /// named one.
    pub fn open(&self, chat: &str, conversation: Option<&str>) {
        let conversation = conversation.map(str::to_owned);
        let open = Open { conversation, ..Open::default() };
        lock(&self.kept).open.insert(chat.to_owned(), open);
    }

    /// Forgets chat `chat` and its own standing approvals, as its answer ends. Its
    /// conversation's approvals stay for the conversation's next answer.
    pub fn close(&self, chat: &str) {
        lock(&self.kept).open.remove(chat);
    }

    /// Notes that `call`, of chat `chat`, changed, so a call that waits can be found by its id
    /// and one that stopped waiting can't.
    pub fn changed(&self, chat: &str, call: &ToolCallInfo) {
        let mut kept = lock(&self.kept);
        let Some(open) = kept.open.get_mut(chat) else {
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
        lock(&self.kept).open.iter().find_map(|(chat, open)| {
            let waiting = open.waiting.as_ref().filter(|waiting| waiting.id == call)?;
            Some((chat.clone(), waiting.clone()))
        })
    }

    /// Lets chat `chat`'s later G2 calls of `tool` run without asking, on the standing approval
    /// a person gave with call `call`, and the later answers' calls too when the chat belongs to
    /// a conversation. `false` when the chat's answer ended, or that call already gave one.
    pub fn grant(&self, chat: &str, tool: &str, call: &str) -> bool {
        lock(&self.kept).grants(chat, true).is_some_and(|grants| grants.give(tool, call))
    }

    /// Takes back the standing approval given with call `call` of chat `chat`.
    pub fn revoke(&self, chat: &str, call: &str) {
        if let Some(grants) = lock(&self.kept).grants(chat, false) {
            grants.revoke(call);
        }
    }

    /// The call whose standing approval lets a G2 call of `tool` in chat `chat` run without
    /// asking, counting the call toward that approval's limit, or `None` when none has room.
    pub fn standing(&self, chat: &str, tool: &str) -> Option<String> {
        lock(&self.kept).grants(chat, false)?.spend(tool)
    }
}

impl Kept {
    /// The standing approvals that cover chat `chat`: its conversation's, which become the
    /// conversation used last, when it names one, else its own. `None` when the chat's answer
    /// ended, or its conversation has none kept and `start` is `false`.
    fn grants(&mut self, chat: &str, start: bool) -> Option<&mut Grants> {
        let open = self.open.get_mut(chat)?;
        let Some(conversation) = &open.conversation else {
            return Some(&mut open.grants);
        };
        let kept = match self.conversations.iter().position(|(id, _)| id == conversation) {
            Some(at) => self.conversations.remove(at),
            None if start => (conversation.clone(), Grants::default()),
            None => return None,
        };
        self.conversations.push(kept);
        if self.conversations.len() > MAX_CONVERSATIONS {
            self.conversations.remove(0);
        }
        self.conversations.last_mut().map(|(_, grants)| grants)
    }
}
