//! The tools models call themselves. The daemon runs every tool, never the model, so each one
//! is held to the daemon's limits and policy whoever asked for it.
//!
//! [`Registry`] names the tools to a model and runs its calls: the ones built into the daemon,
//! then each integration's. Each tool has a floor grade from G0 to G3, the lowest a person can
//! set it to. A built-in tool starts at its floor; an integration's tool starts at G3 with a
//! floor of G1, since only the person knows what a server's tool does. A call at G2 or G3
//! waits in the [`Gate`] for a person to approve or decline it, unless [`Preauthorized`] lets
//! a G2 call run unasked, which it does for at most [`MAX_PREAUTHORIZED_CALLS`] calls of each
//! tool in one answer.

mod builtin;
mod clock;
mod code;
mod command;
mod gate;
mod integrated;
mod math;
mod memory;
mod playbook;
mod registry;
mod runs;
mod skill;
#[cfg(test)]
mod tests;
pub(crate) mod text;
pub mod web_fetch;
mod workspace;

pub(crate) use builtin::Builtin;
pub(crate) use gate::{Decision, Gate, Waiting};
pub(crate) use integrated::{
    Conflict, Connection, Integrated, IntegratedTool, close_client, named,
};
pub(crate) use memory::kept_for;
pub(crate) use registry::{Calling, Registry, Tool};
pub(crate) use skill::SkillTool;
use synevyr_protocol::methods::Grade;

use crate::account::Account;

/// The most rounds one answer may take: each round asks the model once and runs the tools it
/// called. Room for a long task done one call at a time, while a model that never stops
/// calling can't run forever.
pub const MAX_ROUNDS: usize = 16;

/// The most calls of one pre-authorized tool that run without asking a person in one answer.
/// As many as the rounds an answer may take, so a model that calls the tool once a round, the
/// pace [`MAX_ROUNDS`] leaves room for, never stops to ask, while one that calls it more often,
/// such as many times in one round, waits for a person from the call past it on. A
/// pre-authorization stays bounded, as `action-classification.md` section 3.1 requires.
pub const MAX_PREAUTHORIZED_CALLS: usize = MAX_ROUNDS;

/// The tools a playbook lets run without asking a person each time, each for at most
/// [`MAX_PREAUTHORIZED_CALLS`] calls in one answer. A playbook never covers a G3 call, which
/// waits for a person unless its tool is on Auto, as `action-classification.md` section 1.1
/// requires.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preauthorized {
    /// Each tool, with how many of its calls at G2 ran without asking so far.
    tools: Vec<(String, usize)>,
}

impl Preauthorized {
    /// Pre-authorizes the tools named in `tools`, such as `web.fetch`.
    #[must_use]
    pub fn allowing<S: AsRef<str>>(tools: &[S]) -> Self {
        Self { tools: tools.iter().map(|tool| (tool.as_ref().to_owned(), 0)).collect() }
    }

    /// Whether a call of `tool` at `grade` runs without asking a person: every call below G2,
    /// and a G2 call of a listed tool while fewer than [`MAX_PREAUTHORIZED_CALLS`] of its calls
    /// ran so far. A G2 call that runs this way counts toward the limit.
    pub fn runs_unasked(&mut self, tool: &str, grade: Grade) -> bool {
        if !grade.needs_approval() {
            return true;
        }
        if grade >= Grade::G3 {
            return false;
        }
        let Some((_, ran)) = self.tools.iter_mut().find(|(allowed, _)| allowed == tool) else {
            return false;
        };
        if *ran >= MAX_PREAUTHORIZED_CALLS {
            return false;
        }
        *ran = ran.saturating_add(1);
        true
    }
}

/// Whether the person holds the level `category` needs, from what the daemon holds, never
/// fetching: a tool or skill in a category they don't hold stays out of a model's reach.
pub(crate) fn holds(account: &Account, category: &str) -> bool {
    account.admitted(category, None)
}
