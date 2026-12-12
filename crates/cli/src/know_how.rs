//! The arguments `synevyr skill` and `synevyr memory` take, and the command each one runs:
//! the know-how a playbook carries, and the facts answers read in one workspace or in all.

use clap::{ArgGroup, Args, Subcommand};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    KeepMemoryParams, ListMemoriesParams, MemoryState, SaveSkillParams, SkillSpec,
    WriteMemoryParams,
};

use crate::commands;

#[derive(Subcommand)]
pub enum SkillCommand {
    /// List every skill by category, with what it's for.
    List {
        /// Only the skills in this category, such as Defense, in any case. `none` lists
        /// the ones with no category.
        #[arg(long)]
        category: Option<String>,
    },
    /// Show a skill in full: its description and category, then the know-how a model reads.
    Show {
        /// The skill's name, from `synevyr skill list`.
        name: String,
    },
    /// Save a new skill, or edit a saved one with --replaces. Give every field each time,
    /// since the save replaces the whole skill.
    Save(SaveSkill),
    /// Delete a skill, taking it out of every playbook that includes it.
    Remove {
        /// The skill's name, from `synevyr skill list`.
        name: String,
    },
}

/// A skill, as `synevyr skill save` takes it.
#[derive(Args)]
pub struct SaveSkill {
    /// Its name, such as "Log reading".
    #[arg(long)]
    name: String,
    /// One line on what it's for.
    #[arg(long, default_value = "")]
    description: String,
    /// The category it's listed under, such as Defense. Leave it out to list it with
    /// no category.
    #[arg(long, default_value = "")]
    category: String,
    /// The know-how a model reads after its playbook's instructions, such as the steps to
    /// triage a phishing report.
    #[arg(long)]
    text: String,
    /// The saved skill this edits. When --name differs, the save renames it, and the
    /// playbooks that include it follow.
    #[arg(long, value_name = "NAME")]
    replaces: Option<String>,
}

impl SaveSkill {
    fn into_params(self) -> SaveSkillParams {
        let skill = SkillSpec {
            name: self.name,
            description: self.description,
            category: self.category,
            text: self.text,
        };
        SaveSkillParams { skill, replaces: self.replaces }
    }
}

#[derive(Subcommand)]
pub enum MemoryCommand {
    /// List memories, newest first: every one, or only one workspace's or the platform's, or
    /// only those waiting for you or kept.
    List(ListMemories),
    /// Keep a memory a model suggested, so models read it. Edit a kept one's text the same
    /// way.
    Keep {
        /// The memory's id, from `synevyr memory list`.
        id: u64,
        /// The text to keep in place of the one written, such as a fix to a detail.
        #[arg(long)]
        text: Option<String>,
    },
    /// Write a fact. It's kept as soon as it's saved, as a platform memory every answer reads,
    /// or with --workspace as a workspace memory.
    Write {
        /// The workspace it belongs to, by its id from `synevyr workspace list`. Leave it out
        /// for a platform memory.
        #[arg(long)]
        workspace: Option<u64>,
        /// The fact, such as "Our VPN logs are in UTC."
        #[arg(long)]
        text: String,
    },
    /// Make a workspace memory a platform memory, so answers in every workspace read it.
    Promote {
        /// The memory's id, from `synevyr memory list`.
        id: u64,
    },
    /// Discard a memory a model suggested, or forget one you kept.
    Remove {
        /// The memory's id, from `synevyr memory list`.
        id: u64,
    },
}

/// Which memories `synevyr memory list` shows. Each flag left out shows more.
#[derive(Args)]
#[command(group(ArgGroup::new("state").args(["suggested", "kept"])))]
pub struct ListMemories {
    /// Only this workspace's workspace memories, by its id from `synevyr workspace list`. Add
    /// --platform for the platform memories as well.
    #[arg(long)]
    workspace: Option<u64>,
    /// Only platform memories, which every answer reads.
    #[arg(long)]
    platform: bool,
    /// Only memories a model suggested, which wait for you to keep them.
    #[arg(long)]
    suggested: bool,
    /// Only memories you kept or wrote.
    #[arg(long)]
    kept: bool,
}

impl ListMemories {
    fn into_params(self) -> ListMemoriesParams {
        let state = match (self.suggested, self.kept) {
            (true, _) => Some(MemoryState::Suggested),
            (false, true) => Some(MemoryState::Kept),
            (false, false) => None,
        };
        ListMemoriesParams { workspace: self.workspace, platform: self.platform, state }
    }
}

/// Runs `synevyr skill`.
pub async fn skill_command(home: &Home, command: SkillCommand) -> anyhow::Result<()> {
    match command {
        SkillCommand::List { category } => commands::skills(home, category.as_deref()).await,
        SkillCommand::Show { name } => commands::show_skill(home, &name).await,
        SkillCommand::Save(skill) => commands::save_skill(home, &skill.into_params()).await,
        SkillCommand::Remove { name } => commands::remove_skill(home, &name).await,
    }
}

/// Runs `synevyr memory`.
pub async fn memory_command(home: &Home, command: MemoryCommand) -> anyhow::Result<()> {
    match command {
        MemoryCommand::List(listed) => commands::memories(home, &listed.into_params()).await,
        MemoryCommand::Keep { id, text } => {
            commands::keep_memory(home, &KeepMemoryParams { id, text }).await
        }
        MemoryCommand::Write { workspace, text } => {
            commands::write_memory(home, &WriteMemoryParams { workspace, text }).await
        }
        MemoryCommand::Promote { id } => commands::promote_memory(home, id).await,
        MemoryCommand::Remove { id } => commands::remove_memory(home, id).await,
    }
}
