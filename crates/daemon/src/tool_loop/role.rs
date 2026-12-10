//! The role an answer is given in: a playbook, or none. A playbook's instructions go first,
//! with its skills and kept memories, the model is offered only its tools, and the tools it
//! pre-authorizes run without asking a person. With no playbook the model is offered every
//! tool but the memory tools, and every G2 and G3 call asks.

use synevyr_protocol::methods::{ChatMessage, MemoryState, Role as Speaker};
use synevyr_protocol::{ErrorCode, RpcError};

use super::briefing::briefing;
use super::{Halt, goal};
use crate::context::Shared;
use crate::providers::ToolSpec;
use crate::tools::{Builtin, Preauthorized, Registry, Tool};

/// The role an answer is given in.
pub(super) struct Role {
    /// The playbook's name, or `None` without one.
    name: Option<String>,
    /// The playbook's instructions, as the message that goes first.
    instructions: Option<ChatMessage>,
    /// The model the playbook picks when the ask names none.
    pub(super) model: Option<String>,
    /// The tools the model is offered, by the name it calls them by: the same in every round of
    /// an answer, and none for a model that takes no tools.
    pub(super) tools: Vec<ToolSpec>,
    /// The tools that run at G1 and G2 without asking a person.
    pub(super) preauthorized: Preauthorized,
}

impl Role {
    /// The role of the playbook `name` names, or of none when `name` is `None` or blank,
    /// offering the tools `recorded` names, such as `web.fetch`, when it names any. A step
    /// picked back up after a restart passes the tools it started with, so it keeps them, and
    /// its system message points only at tools it's offered.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has that name, and with
    /// `ACCESS_REQUIRED` or `CARPATHIAN_UNREACHABLE` when its category is gated and the person
    /// doesn't hold the level, or Carpathian can't confirm it.
    pub(super) async fn of(
        shared: &Shared,
        name: Option<&str>,
        recorded: &[String],
    ) -> Result<Self, Halt> {
        let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
            let free = |tool: &Tool| !tool.needs_playbook();
            return Ok(Self {
                name: None,
                instructions: None,
                model: None,
                tools: offering(&shared.tools, recorded, free),
                preauthorized: Preauthorized::default(),
            });
        };
        let found = shared.store.playbook(name).await?;
        let playbook =
            found.ok_or_else(|| crate::playbooks::not_found("/playbook", name))?.playbook;
        crate::account_admin::require(&shared.account, &playbook.category).await?;
        let listed = |tool: &Tool| playbook.tools.iter().any(|listed| listed == tool.name());
        let tools = offering(&shared.tools, recorded, listed);
        let content = briefed(shared, &playbook.name, &playbook.instructions, &tools).await?;
        let instructions = ChatMessage { role: Speaker::System, content, echo: None };
        Ok(Self {
            preauthorized: Preauthorized::allowing(&playbook.preauthorized),
            name: Some(playbook.name),
            instructions: Some(instructions),
            model: playbook.model,
            tools,
        })
    }

    /// The playbook's name, or `None` without one.
    pub(super) fn playbook(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The conversation as the model is sent it: the playbook's instructions, then `messages`.
    pub(super) fn opening(&self, messages: &[ChatMessage]) -> Vec<ChatMessage> {
        self.instructions.iter().chain(messages).cloned().collect()
    }

    /// The tool `called` names, when the model was offered it.
    pub(super) fn offered(&self, tools: &Registry, called: &str) -> Option<Tool> {
        let tool = tools.find(called)?;
        let name = tool.model_name();
        self.tools.iter().any(|spec| spec.name == name).then_some(tool)
    }

    /// The tools the model is offered, by the names clients use, such as `web.fetch`.
    pub(super) fn names(&self, tools: &Registry) -> Vec<String> {
        let named = self.tools.iter().filter_map(|spec| tools.find(&spec.name));
        named.map(|tool| tool.name().to_owned()).collect()
    }

    /// Offers the model the goal report as well, in place of any tool of the same name.
    pub(super) fn aim(&mut self) {
        self.tools.retain(|spec| spec.name != goal::CALLED);
        self.tools.push(goal::spec());
    }

    /// Why `model`, which can't call tools, can't answer in this role: `INVALID_PARAMS` at
    /// `/max_turns` when it works toward a goal, which it reports met with a call, or
    /// `PLAYBOOK_NEEDS_TOOLS` at `/model` when the role is a playbook that lists tools.
    pub(super) fn refuses(&self, model: &str, goal: bool) -> Option<RpcError> {
        if goal {
            let why = format!(
                "{model} can't call tools, so it can't report a goal met. Pick a model that can \
                 call tools, or run without a turn limit."
            );
            return Some(RpcError::invalid_field("/max_turns", why));
        }
        let name = self.name.as_deref().filter(|_| !self.tools.is_empty())?;
        let why = format!(
            "{model} can't call tools, and the {name} playbook works with tools. Pick a model \
             that can call tools."
        );
        Some(RpcError::with_field(ErrorCode::PLAYBOOK_NEEDS_TOOLS, "/model", why))
    }
}

/// The tools a model is offered: the ones `recorded` names, such as `web.fetch`, or every tool
/// `fits` takes when it names none, as for a step recorded before the daemon recorded them.
fn offering(tools: &Registry, recorded: &[String], fits: impl Fn(&Tool) -> bool) -> Vec<ToolSpec> {
    let offered = |tool: &Tool| {
        if recorded.is_empty() {
            fits(tool)
        } else {
            recorded.iter().any(|name| name == tool.name())
        }
    };
    let specs = tools.specs().into_iter();
    specs.filter(|spec| tools.find(&spec.name).is_some_and(|tool| offered(&tool))).collect()
}

/// The system message of the playbook `name`: its `instructions`, the skills it includes and
/// the memories a person kept for it, pointing at `memory.search` when `tools` offers it.
async fn briefed(
    shared: &Shared,
    name: &str,
    instructions: &str,
    tools: &[ToolSpec],
) -> Result<String, Halt> {
    let skills = shared.store.included_skills(name).await?;
    let kept = shared.store.memories(Some(name.to_owned()), Some(MemoryState::Kept)).await?;
    let search = Builtin::MemorySearch.model_name();
    let search = tools.iter().any(|spec| spec.name == search).then_some(search.as_str());
    Ok(briefing(instructions, &skills, &kept, search))
}

/// What goes back to the model for a call of `called`, a tool it wasn't offered.
pub(super) fn unknown(called: &str, offered: &[ToolSpec]) -> String {
    if offered.is_empty() {
        return format!("There's no tool named {called}. No tools are offered here.");
    }
    let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_str()).collect();
    format!("There's no tool named {called}. The tools are: {}.", names.join(", "))
}
