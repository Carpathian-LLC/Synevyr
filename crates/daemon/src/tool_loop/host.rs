//! Where the loop reports as it goes, and what a person sends it while it works.

use std::future::Future;

use synevyr_protocol::methods::{GoalCheck, MadeIn, ToolCallInfo};

use crate::state::{StateError, StoredRound};

/// Where one call sits in an answer: its round, and its place in that round, both counting
/// from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The round.
    pub round: usize,
    /// The call's place in the round.
    pub seq: usize,
}

/// Where the loop reports as it goes. A chat sends each change to its client; a run
/// records it in the store, where watchers read it. Both pass on the standing approvals a
/// person gives their calls, and a run also passes on the instructions a person sends the model.
pub trait Host: Send {
    /// Passes on a piece of the answer as it streams.
    fn text(&mut self, text: &str);

    /// The id of the call at `place`, unique on this machine.
    fn call_id(&self, place: Place) -> String;

    /// The run the calls belong to, or `None` for a chat.
    fn run(&self) -> Option<u64>;

    /// The conversation a chat belongs to, by the id its client sent, or `None` for a run or a
    /// chat whose client sent none.
    fn conversation(&self) -> Option<&str> {
        None
    }

    /// Where the answer is given, which a skill the model makes records.
    fn made_in(&self) -> MadeIn {
        let chat = || MadeIn::Chat(self.conversation().map(str::to_owned));
        self.run().map_or_else(chat, MadeIn::Run)
    }

    /// Records `tools`, by the names clients use, as the tools the answer offers in every
    /// round, before its first round's calls are recorded. Only an answer that can be picked
    /// back up after a restart keeps them.
    fn fixed_tools(
        &mut self,
        tools: Vec<String>,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        drop(tools);
        std::future::ready(Ok(()))
    }

    /// Records round `round`'s calls as the model made them, before any of them runs.
    fn round(
        &mut self,
        round: usize,
        stored: &StoredRound,
    ) -> impl Future<Output = Result<(), StateError>> + Send;

    /// Passes on the call at `place` each time it changes.
    fn changed(
        &mut self,
        place: Place,
        call: &ToolCallInfo,
    ) -> impl Future<Output = Result<(), StateError>> + Send;

    /// Takes the instructions a person sent since the model last read any, in the order they
    /// came, and records them as read in round `round`. A chat takes none.
    fn steers(
        &mut self,
        round: usize,
    ) -> impl Future<Output = Result<Vec<String>, StateError>> + Send {
        let _ = round;
        std::future::ready(Ok(Vec::new()))
    }

    /// Records `check`, what a second model found of the model's report that its goal is met.
    /// Only a run's step keeps it.
    fn goal_checked(
        &mut self,
        check: &GoalCheck,
    ) -> impl Future<Output = Result<(), StateError>> + Send {
        let _ = check;
        std::future::ready(Ok(()))
    }

    /// Whether an instruction waits for the model's next turn.
    fn steered(&self) -> bool {
        false
    }

    /// The id of the call whose standing approval lets a G2 call of `tool` run without asking,
    /// counting the call toward that approval's limit, or `None` when no approval covers it.
    fn standing(&mut self, tool: &str) -> Option<String> {
        let _ = tool;
        None
    }

    /// Whether every call runs without asking, at any grade, since a person set the run's
    /// Play to run automatically. Only a run's step can be.
    fn automatic(&self) -> bool {
        false
    }

    /// Whether the model may hand a task to a helper. Only a run's step that isn't a helper's
    /// own can.
    fn helps(&self) -> bool {
        false
    }

    /// Starts a helper on `task`, waits for it to end, and says how it went.
    fn helper(&mut self, task: &str) -> impl Future<Output = Result<Helped, StateError>> + Send {
        let _ = task;
        std::future::ready(Ok(Helped::Failed("Only a run's step can start a helper.".to_owned())))
    }
}

/// How a helper the model started ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Helped {
    /// It finished, and answered this.
    Answered(String),
    /// It couldn't start, or didn't finish, for this reason.
    Failed(String),
    /// The step that started it was stopped first, so the helper stopped too.
    Stopped,
}
