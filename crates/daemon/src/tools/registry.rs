//! Every tool models can call: finding the one a call names, the grade each runs at, how each
//! is offered to a model, and running a call.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;
use synevyr_protocol::methods::{Grade, MadeIn, ToolInfo};
use tokio::sync::OnceCell;

use super::builtin::{Builtin, math_calculate, runs_read_output, time_now, web_fetch};
use super::code::code_run;
use super::command::command_run;
use super::integrated::{self, Integrated, IntegratedTool};
use super::web_fetch::{FetchLimits, NetworkGuard, WebClient};
use super::workspace::workspace_of;
use super::{memory, playbook, runs, skill, workspace};
use crate::account::Account;
use crate::account_admin;
use crate::providers::ToolSpec;
use crate::secrets::SecretStore;
use crate::state::{StateError, Store};
use crate::workspaces::Workspaces;

/// A tool models can call: one built into the daemon, or one an integration's server offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tool {
    /// A tool built into the daemon.
    Builtin(Builtin),
    /// A tool an integration's server offers.
    Integrated(Arc<IntegratedTool>),
}

/// The tools, and what running them shares: the web client fetches go through, built on the
/// first fetch so a daemon whose models never fetch never builds one, each integration's
/// client, and the workspaces files are kept and code runs in.
#[derive(Debug)]
pub struct Registry {
    guard: NetworkGuard,
    web: OnceCell<WebClient>,
    integrated: Integrated,
    workspaces: Workspaces,
}

/// Where a call runs: the store, the person's account, whose levels gate some tools, the
/// playbook the answer is given in, or none, the workspace whose folder the file and code
/// tools reach, and where the answer is given, which a skill the model makes records.
pub struct Calling<'a> {
    /// The state store.
    pub store: &'a Store,
    /// The person's Carpathian account.
    pub account: &'a Account,
    /// The playbook the answer is given in, or `None` without one.
    pub playbook: Option<&'a str>,
    /// The workspace the chat or run works in, or `None` for a run started without one.
    pub workspace: Option<u64>,
    /// The run or chat the answer is given in.
    pub made_in: MadeIn,
}

/// A registry whose workspaces sit in a folder no test writes to. A test that runs a
/// workspace tool or code gives the registry its own folder with [`Registry::working_in`].
#[cfg(test)]
impl Default for Registry {
    fn default() -> Self {
        Self::working_in(&std::env::temp_dir().join("synevyr-unused-workspaces"))
    }
}

impl Registry {
    /// The built-in tools, with integrations' secrets read from `keychain` and files kept in
    /// `workspaces`. Integrations' tools join with [`Integrated::load`].
    #[must_use]
    pub fn new(keychain: Arc<dyn SecretStore>, workspaces: Workspaces) -> Self {
        Self::guarded(NetworkGuard::STRICT, keychain, workspaces)
    }

    fn guarded(
        guard: NetworkGuard,
        keychain: Arc<dyn SecretStore>,
        workspaces: Workspaces,
    ) -> Self {
        let integrated = Integrated::new(keychain);
        Self { guard, web: OnceCell::new(), integrated, workspaces }
    }

    /// A registry whose workspaces sit in `folder`, running code on the runtime this
    /// repository's build fetched.
    #[cfg(test)]
    pub(crate) fn working_in(folder: &std::path::Path) -> Self {
        let keychain = Arc::new(crate::secrets::MemoryStore::default());
        Self::new(keychain, Workspaces::testing(folder))
    }

    /// A registry whose fetches may reach this machine, so a test can fetch from a server on
    /// it.
    #[cfg(test)]
    pub(crate) fn allowing_loopback() -> Self {
        Self { guard: NetworkGuard::allowing_loopback(), ..Self::default() }
    }

    /// The integrations' tools and clients.
    #[must_use]
    pub fn integrated(&self) -> &Integrated {
        &self.integrated
    }

    /// The workspaces files are kept and code runs in.
    #[must_use]
    pub fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    /// The tool `name` names: the name a model calls it by, or the one clients use.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<Tool> {
        let builtin = Builtin::called(name).map(Tool::Builtin);
        builtin.or_else(|| self.integrated.find(name).map(Tool::Integrated))
    }

    /// Every tool: the built-in ones, then each integration's.
    fn tools(&self) -> Vec<Tool> {
        let builtin = Builtin::all().into_iter().map(Tool::Builtin);
        builtin.chain(self.integrated.tools().into_iter().map(Tool::Integrated)).collect()
    }

    /// Every tool, by name, at the grade it runs at now, each on Auto or not.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be read.
    pub async fn infos(&self, store: &Store) -> Result<Vec<ToolInfo>, StateError> {
        let (raised, auto) = (store.tool_grades().await?, store.auto_tools().await?);
        let info = |tool: &Tool| tool.info(tool.graded(&raised), auto.contains(tool.name()));
        Ok(self.tools().iter().map(info).collect())
    }

    /// Every tool as a model is offered it, by the name the model calls it by.
    #[must_use]
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools().iter().map(Tool::spec).collect()
    }

    /// Runs a call of `tool` with `arguments`, where `at` says, and returns what goes back to
    /// the model: the tool's output, or why it failed. A tool whose category needs a level the
    /// person doesn't hold is refused, through the same check a playbook's run takes. Dropping
    /// the future stops the call.
    pub async fn run(
        &self,
        at: &Calling<'_>,
        tool: Tool,
        arguments: &Value,
    ) -> Result<String, String> {
        if let Some(category) = tool.category() {
            account_admin::require(at.account, category).await.map_err(|e| e.message)?;
        }
        match tool {
            Tool::Builtin(builtin) => self.run_builtin(at, builtin, arguments).await,
            Tool::Integrated(tool) => self.integrated.run(at.store, &tool, arguments).await,
        }
    }

    /// Runs a call of the built-in `tool`, for [`Self::run`].
    async fn run_builtin(
        &self,
        at: &Calling<'_>,
        tool: Builtin,
        arguments: &Value,
    ) -> Result<String, String> {
        let store = at.store;
        match tool {
            Builtin::Skill(skill) => skill::run(skill, at, arguments).await,
            Builtin::Playbook(playbook) => playbook::run(playbook, at, self, arguments).await,
            Builtin::Clock(clock) => clock.run(arguments),
            Builtin::Text(text) => text.run(arguments),
            Builtin::CodeRun
            | Builtin::CommandRun
            | Builtin::WorkspaceList
            | Builtin::WorkspaceRead
            | Builtin::WorkspaceWrite => self.run_in_folder(at, tool, arguments).await,
            Builtin::MathCalculate => math_calculate(arguments),
            Builtin::MemoryEdit => memory::edit(store, at.workspace, arguments).await,
            Builtin::MemorySave => memory::save(store, at.workspace, arguments).await,
            Builtin::MemorySearch => memory::search(store, at.workspace, arguments).await,
            Builtin::MemorySuggest => memory::suggest(store, at.workspace, arguments).await,
            Builtin::RunsList => runs::list(store, at.workspace, arguments).await,
            Builtin::RunsReadOutput => runs_read_output(store, arguments).await,
            Builtin::TimeNow => time_now(arguments),
            Builtin::WebFetch => self.run_web_fetch(arguments).await,
        }
    }

    /// Runs a call of the built-in `tool` that works in the workspace's folder, for
    /// [`Self::run_builtin`].
    async fn run_in_folder(
        &self,
        at: &Calling<'_>,
        tool: Builtin,
        arguments: &Value,
    ) -> Result<String, String> {
        let folder = workspace_of(&self.workspaces, at.store, at.workspace).await?;
        match tool {
            Builtin::CodeRun => code_run(&self.workspaces, &folder, arguments).await,
            Builtin::CommandRun => command_run(&folder, arguments).await,
            Builtin::WorkspaceList => workspace::list(&folder, arguments).await,
            Builtin::WorkspaceRead => workspace::read(&folder, arguments).await,
            Builtin::WorkspaceWrite => workspace::write(&folder, arguments).await,
            Builtin::Skill(_)
            | Builtin::Playbook(_)
            | Builtin::Clock(_)
            | Builtin::Text(_)
            | Builtin::MathCalculate
            | Builtin::MemoryEdit
            | Builtin::MemorySave
            | Builtin::MemorySearch
            | Builtin::MemorySuggest
            | Builtin::RunsList
            | Builtin::RunsReadOutput
            | Builtin::TimeNow
            | Builtin::WebFetch => {
                Err(format!("`{}` doesn't work in a workspace folder.", tool.name()))
            }
        }
    }

    /// Runs a `web.fetch` call through the one web client.
    async fn run_web_fetch(&self, arguments: &Value) -> Result<String, String> {
        web_fetch(self.web().await?, arguments).await
    }

    /// The one web client, built on the first call that needs it.
    async fn web(&self) -> Result<&WebClient, String> {
        let build = || async { WebClient::new(self.guard, FetchLimits::default()) };
        self.web.get_or_try_init(build).await.map_err(|e| e.to_string())
    }
}

impl Tool {
    /// The name clients and the protocol use.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Builtin(builtin) => builtin.name(),
            Self::Integrated(tool) => &tool.name,
        }
    }

    /// The name a model calls it by, which only takes letters, digits, `_` and `-`.
    #[must_use]
    pub fn model_name(&self) -> String {
        match self {
            Self::Builtin(builtin) => builtin.model_name(),
            Self::Integrated(tool) => tool.model_name.clone(),
        }
    }

    /// The lowest grade it can be set to.
    #[must_use]
    pub fn floor(&self) -> Grade {
        match self {
            Self::Builtin(builtin) => builtin.floor(),
            Self::Integrated(_) => integrated::FLOOR,
        }
    }

    /// The category whose level a person needs to use it, such as Security Testing, or `None`
    /// when anyone may.
    #[must_use]
    pub fn category(&self) -> Option<&'static str> {
        match self {
            Self::Builtin(builtin) => builtin.category(),
            Self::Integrated(_) => None,
        }
    }

    /// Whether the person holds the level its category needs, from what the daemon holds,
    /// never fetching. A tool they don't hold is left out of the Toolkit and never offered to
    /// a model.
    #[must_use]
    pub fn held(&self, account: &Account) -> bool {
        self.category().is_none_or(|category| super::holds(account, category))
    }

    /// The grade it runs at until a person sets another: a built-in tool's floor, and G3 for
    /// an integration's.
    #[must_use]
    pub fn start(&self) -> Grade {
        match self {
            Self::Builtin(builtin) => builtin.floor(),
            Self::Integrated(_) => integrated::START,
        }
    }

    /// The grade its calls run at, given every grade a person set: the one set for it, never
    /// below its floor, or else the grade it starts at.
    #[must_use]
    pub fn graded(&self, set: &HashMap<String, Grade>) -> Grade {
        set.get(self.name()).map_or(self.start(), |grade| self.floor().max(*grade))
    }

    /// The tool as `tool.list` shows it, at `grade`, and on Auto when `auto` is `true`.
    #[must_use]
    pub fn info(&self, grade: Grade, auto: bool) -> ToolInfo {
        let (description, input_schema, integration) = match self {
            Self::Builtin(builtin) => {
                (builtin.description().to_owned(), builtin.input_schema(), None)
            }
            Self::Integrated(tool) => (
                tool.description.clone(),
                tool.input_schema.clone(),
                Some(tool.integration.clone()),
            ),
        };
        let name = self.name().to_owned();
        let floor = self.floor();
        ToolInfo { name, description, grade, floor, input_schema, integration, auto }
    }

    /// The tool as a model is offered it.
    #[must_use]
    pub fn spec(&self) -> ToolSpec {
        let (description, input_schema) = match self {
            Self::Builtin(builtin) => (builtin.description().to_owned(), builtin.input_schema()),
            Self::Integrated(tool) => (tool.description.clone(), tool.input_schema.clone()),
        };
        ToolSpec { name: self.model_name(), description, input_schema }
    }
}
