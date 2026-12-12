//! The role an answer is given in: a playbook, or none. A playbook's instructions go first,
//! with its skills, the model is offered only its tools and `skill.read`, so it can read any
//! other skill it picks, and the tools it pre-authorizes run without asking a person. With no
//! playbook the model is offered every tool, and every G2 and G3 call asks. Either way the
//! memories a person kept for the answer's workspace and for every answer follow, and a skill
//! the workspace turned off is left out.

use serde_json::json;
use synevyr_protocol::methods::{ChatMessage, Role as Speaker, SkillInfo, SkillSpec};
use synevyr_protocol::{ErrorCode, RpcError};

use super::briefing::{Readable, briefing};
use super::{Halt, blocked, goal, helper};
use crate::context::Shared;
use crate::providers::ToolSpec;
use crate::tools::{Builtin, Preauthorized, Registry, SkillTool, Tool};

/// The loop's own reports, by the names the model calls them by: tools no playbook lists.
const OWN: [&str; 3] = [goal::CALLED, blocked::CALLED, helper::CALLED];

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
    /// The role of the playbook `name` names, or of none when `name` is `None` or blank, in
    /// `workspace`, or in none, offering the tools `recorded` names, such as `web.fetch`, when
    /// it names any. A step picked back up after a restart passes the tools it started with, so
    /// it keeps them, and its system message points only at tools it's offered.
    ///
    /// # Errors
    ///
    /// Fails with `PLAYBOOK_NOT_FOUND` at `/playbook` when no playbook has that name or the
    /// person doesn't hold the level it needs, and with `CARPATHIAN_UNREACHABLE` when it's
    /// gated and Carpathian can't confirm the level.
    pub(super) async fn of(
        shared: &Shared,
        name: Option<&str>,
        workspace: Option<u64>,
        recorded: &[String],
    ) -> Result<Self, Halt> {
        let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
            let tools = offering(shared, recorded, |_| true);
            return Ok(Self {
                name: None,
                instructions: briefed(shared, None, "", workspace, &tools).await?,
                model: None,
                tools,
                preauthorized: Preauthorized::default(),
            });
        };
        let playbook = crate::playbooks::usable(shared, "/playbook", name).await?.playbook;
        let read = Builtin::Skill(SkillTool::Read).name();
        let listed = |tool: &Tool| {
            tool.name() == read || playbook.tools.iter().any(|listed| listed == tool.name())
        };
        let tools = offering(shared, recorded, listed);
        let (name, instructions) = (Some(playbook.name.as_str()), &playbook.instructions);
        let instructions = briefed(shared, name, instructions, workspace, &tools).await?;
        Ok(Self {
            preauthorized: Preauthorized::allowing(&playbook.preauthorized),
            name: Some(playbook.name),
            instructions,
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

    /// Offers the model the loop's own tools as well, each in place of any tool of the same
    /// name: the goal report when it works toward a `goal`, the problem report in a `run`'s
    /// step, and the helper tool when it `helps`.
    pub(super) fn offer_reports(&mut self, goal: bool, run: bool, helps: bool) {
        let reports = [goal.then(goal::spec), run.then(blocked::spec), helps.then(helper::spec)];
        for spec in reports.into_iter().flatten() {
            self.tools.retain(|offered| offered.name != spec.name);
            self.tools.push(spec);
        }
    }

    /// Whether the model is offered any tool but the loop's own reports.
    fn lists_tools(&self) -> bool {
        self.tools.iter().any(|spec| !OWN.contains(&spec.name.as_str()))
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
        let name = self.name.as_deref().filter(|_| self.lists_tools())?;
        let why = format!(
            "{model} can't call tools, and the {name} playbook works with tools. Pick a model \
             that can call tools."
        );
        Some(RpcError::with_field(ErrorCode::PLAYBOOK_NEEDS_TOOLS, "/model", why))
    }
}

/// How the model is offered `name`, one of the loop's own reports: as `description` says, with
/// each of `fields` a required text field, named and described.
pub(super) fn own_spec(name: &str, description: &str, fields: &[(&str, &str)]) -> ToolSpec {
    let properties = fields.iter().map(|(field, about)| {
        ((*field).to_owned(), json!({"type": "string", "description": about}))
    });
    let required: Vec<&str> = fields.iter().map(|(field, _)| *field).collect();
    ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": properties.collect::<serde_json::Map<_, _>>(),
            "required": required,
        }),
    }
}

/// The tools a model is offered: the ones `recorded` names, such as `web.fetch`, or every tool
/// `fits` takes when it names none, as for a step recorded before the daemon recorded them.
/// Either way, a tool whose level the person doesn't hold is left out.
fn offering(shared: &Shared, recorded: &[String], fits: impl Fn(&Tool) -> bool) -> Vec<ToolSpec> {
    let offered = |tool: &Tool| {
        let named = if recorded.is_empty() {
            fits(tool)
        } else {
            recorded.iter().any(|name| name == tool.name())
        };
        named && tool.held(&shared.account)
    };
    let tools = &shared.tools;
    let specs = tools.specs().into_iter();
    specs.filter(|spec| tools.find(&spec.name).is_some_and(|tool| offered(&tool))).collect()
}

/// The system message: the `instructions` of the playbook `name`, when there's one, the skills
/// it includes, every other skill the person may use when `tools` offers `skill.read`, and the
/// memories kept for `workspace` and for every answer, pointing at `memory.search` when `tools`
/// offers it. A skill `workspace` turned off is left out. `None` when it would be empty, as for
/// an answer with no playbook, no skills and no kept memories.
async fn briefed(
    shared: &Shared,
    name: Option<&str>,
    instructions: &str,
    workspace: Option<u64>,
    tools: &[ToolSpec],
) -> Result<Option<ChatMessage>, Halt> {
    let kept = shared.store.memories(crate::tools::kept_for(workspace)).await?;
    let off = shared.store.skills_off(workspace).await?;
    let included = match name {
        Some(name) => shared.store.included_skills(name).await?,
        None => Vec::new(),
    };
    let shown = |info: &SkillInfo| {
        !off.contains(&info.skill.name)
            && shared.account.admitted(&info.skill.category, info.carpathian_level.as_deref())
    };
    let skills: Vec<SkillSpec> =
        included.into_iter().filter(shown).map(|info| info.skill).collect();
    let read = Builtin::Skill(SkillTool::Read).model_name();
    let others: Vec<SkillSpec> = if tools.iter().any(|spec| spec.name == read) {
        let saved = shared.store.skills().await?.into_iter().filter(shown);
        let others = saved.filter(|info| !skills.iter().any(|skill| skill.name == info.skill.name));
        others.map(|info| info.skill).collect()
    } else {
        Vec::new()
    };
    let readable = Some(Readable { skills: &others, read: &read });
    let search = Builtin::MemorySearch.model_name();
    let search = tools.iter().any(|spec| spec.name == search).then_some(search.as_str());
    let content = briefing(instructions, &skills, readable, &kept, search);
    Ok((!content.is_empty()).then_some(ChatMessage { role: Speaker::System, content, echo: None }))
}

/// What goes back to the model for a call of `called`, a tool it wasn't offered.
pub(super) fn unknown(called: &str, offered: &[ToolSpec]) -> String {
    if offered.is_empty() {
        return format!("There's no tool named {called}. No tools are offered here.");
    }
    let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_str()).collect();
    format!("There's no tool named {called}. The tools are: {}.", names.join(", "))
}
