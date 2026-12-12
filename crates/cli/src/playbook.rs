//! The arguments `synevyr playbook` takes, and the command each one runs: books on one topic,
//! each with its instructions, the tools its model may call and its Plays in order.

use clap::{Args, Subcommand};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    CopyPlaybookParams, PlayKind, PlaySpec, PlaybookSpec, RunPlaybookParams, SavePlaybookParams,
};

use crate::commands;

#[derive(Subcommand)]
pub enum PlaybookCommand {
    /// List every playbook by category, with how many tools and Plays each has.
    List {
        /// Only the playbooks in this category, such as Defense, in any case. `none`
        /// lists the ones with no category.
        #[arg(long)]
        category: Option<String>,
    },
    /// Show a playbook in full: its skills, its tools, which run without asking, its model,
    /// its Plays and its instructions.
    Show {
        /// The playbook's name, from `synevyr playbook list`.
        name: String,
    },
    /// Save a new playbook, or edit a saved one with --replaces. Give every field each time,
    /// since the save replaces the whole playbook.
    Save(SavePlaybook),
    /// Run a playbook's Plays in order, or one of them with --play. A Play that waits for
    /// your OK waits on the Runs page in the app, unless it runs automatically.
    Run {
        /// The playbook's name, from `synevyr playbook list`.
        name: String,
        /// Run only this Play, by its name from `synevyr playbook show`.
        #[arg(long, value_name = "PLAY")]
        play: Option<String>,
        /// Run every Play automatically this time: none stops for your OK, and every tool
        /// call runs without asking.
        #[arg(long)]
        automatic: bool,
        /// Run this Play automatically this time, by its name from `synevyr playbook show`.
        /// Repeat it for each Play. Plays saved to run automatically do so without it.
        #[arg(long = "automatic-play", value_name = "PLAY")]
        automatic_plays: Vec<String>,
        /// The workspace to work in, by its id from `synevyr workspace list`. Files the model
        /// writes and code it runs stay in that workspace's folder.
        #[arg(long, short)]
        workspace: u64,
        /// What the first Play works on.
        #[arg(required = true)]
        input: Vec<String>,
    },
    /// Delete a playbook no workflow uses.
    Remove {
        /// The playbook's name, from `synevyr playbook list`.
        name: String,
    },
    /// Copy a playbook into a workspace, or into the Playbook Library without --workspace. The
    /// copy is yours to change.
    Copy {
        /// The playbook's name, from `synevyr playbook list`.
        name: String,
        /// The copy's name, which no other playbook may have.
        #[arg(long = "as", value_name = "NAME")]
        copy: String,
        /// The workspace the copy goes in, by its id from `synevyr workspace list`.
        #[arg(long, short)]
        workspace: Option<u64>,
    },
    /// Bring a workspace playbook up to date with the Playbook Library playbook it's a copy of.
    Update {
        /// The copy's name, from `synevyr playbook list`.
        name: String,
    },
}

/// A playbook, as `synevyr playbook save` takes it.
#[derive(Args)]
pub struct SavePlaybook {
    /// Its name, such as "Port Testing".
    #[arg(long)]
    name: String,
    /// One line on what it's for.
    #[arg(long, default_value = "")]
    description: String,
    /// The category it's listed under, such as Defense. Leave it out to list it with
    /// no category.
    #[arg(long, default_value = "")]
    category: String,
    /// What the model is told first: the role, and how to work in it.
    #[arg(long)]
    instructions: String,
    /// A skill whose know-how follows the instructions, from `synevyr skill list`. Repeat it
    /// for each skill, in the order the model reads them.
    #[arg(long = "skill", value_name = "SKILL")]
    skills: Vec<String>,
    /// A tool the model may call, from `synevyr tool list`. Repeat it for each tool. With
    /// none, the model is offered no tools.
    #[arg(long = "tool", value_name = "TOOL")]
    tools: Vec<String>,
    /// One of its tools whose calls run without waiting for you. Repeat it for each tool. A
    /// call at G3 waits all the same.
    #[arg(long = "preauthorize", value_name = "TOOL")]
    preauthorized: Vec<String>,
    /// The model to ask when the chat or step names none, as its id or provider/id.
    #[arg(long)]
    model: Option<String>,
    /// A Play, repeated for each one in the order they run. Write model:NAME:INSTRUCTIONS
    /// for model work, approval:NAME to wait for your OK, or review:NAME[:WHAT TO LOOK AT]
    /// to have a model read the run so far and suggest changes to the playbook.
    #[arg(long = "play", value_name = "PLAY", value_parser = parse_play)]
    plays: Vec<PlaySpec>,
    /// One of the Plays, by name, that runs automatically every run: it doesn't stop for your
    /// OK, and its tool calls run without asking. Repeat it for each one.
    #[arg(long = "automatic-play", value_name = "PLAY")]
    automatic_plays: Vec<String>,
    /// The saved playbook this edits. When --name differs, the save renames it, and the
    /// workflows that use it follow.
    #[arg(long, value_name = "NAME")]
    replaces: Option<String>,
    /// The workspace a new playbook goes in, by its id from `synevyr workspace list`. Leave it
    /// out to save it in the Playbook Library. An edit leaves the playbook where it is.
    #[arg(long, short)]
    workspace: Option<u64>,
}

impl SavePlaybook {
    /// The params of `playbook.save`, or an error naming an --automatic-play no --play has.
    fn into_params(mut self) -> anyhow::Result<SavePlaybookParams> {
        for name in &self.automatic_plays {
            let Some(play) = self.plays.iter_mut().find(|play| play.name == *name) else {
                anyhow::bail!("No --play is called {name}. Name one of the Plays you gave.");
            };
            play.automatic = true;
        }
        let playbook = PlaybookSpec {
            name: self.name,
            description: self.description,
            category: self.category,
            instructions: self.instructions,
            skills: self.skills,
            tools: self.tools,
            preauthorized: self.preauthorized,
            model: self.model,
            plays: self.plays,
        };
        Ok(SavePlaybookParams { playbook, replaces: self.replaces, workspace: self.workspace })
    }
}

/// Runs `command` against the daemon in `home`.
pub async fn playbook_command(home: &Home, command: PlaybookCommand) -> anyhow::Result<()> {
    match command {
        PlaybookCommand::List { category } => commands::playbooks(home, category.as_deref()).await,
        PlaybookCommand::Show { name } => commands::show_playbook(home, &name).await,
        PlaybookCommand::Save(playbook) => {
            commands::save_playbook(home, &playbook.into_params()?).await
        }
        PlaybookCommand::Run { name, play, automatic, automatic_plays, workspace, input } => {
            let input = input.join(" ");
            let params = RunPlaybookParams {
                playbook: name,
                play,
                input,
                max_turns: None,
                workspace: Some(workspace),
                automatic: automatic_plays,
            };
            commands::run_playbook(home, &params, automatic).await
        }
        PlaybookCommand::Remove { name } => commands::remove_playbook(home, &name).await,
        PlaybookCommand::Copy { name, copy, workspace } => {
            commands::copy_playbook(home, &CopyPlaybookParams { name, workspace, copy }).await
        }
        PlaybookCommand::Update { name } => commands::update_playbook(home, &name).await,
    }
}

/// A Play written as `--play` takes it: model:NAME:INSTRUCTIONS, approval:NAME, or
/// review:NAME with an optional :WHAT TO LOOK AT.
fn parse_play(text: &str) -> Result<PlaySpec, String> {
    let mut parts = text.splitn(3, ':');
    let (kind, name, rest) = (parts.next().unwrap_or_default(), parts.next(), parts.next());
    let (kind, instructions) = match (kind, rest) {
        ("model", Some(instructions)) => (PlayKind::Model, instructions),
        ("approval", None) => (PlayKind::Approval, ""),
        ("review", focus) => (PlayKind::Review, focus.unwrap_or_default()),
        _ => {
            let forms = "model:NAME:INSTRUCTIONS, approval:NAME or review:NAME";
            return Err(format!("Write a Play as {forms}."));
        }
    };
    let name = name.unwrap_or_default().to_owned();
    Ok(PlaySpec { name, kind, instructions: instructions.to_owned(), automatic: false })
}
