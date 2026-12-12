//! What the window's commands run against: the daemon for this user, reached the way every
//! client reaches it, and started inside the app when none is running.

mod accounts;
mod chats;
mod integrations;
mod runs;
mod streams;
mod suggestions;
#[cfg(test)]
mod tests;
mod workflows;
mod workspaces;

use std::sync::{Arc, Mutex, PoisonError};

use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Daemon, Issuer, PythonRuntime, SecretStore};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    AddProviderParams, CatalogEntry, CompleteParams, CompleteResult, CopyPlaybookParams,
    DecideCallParams, Grade, KeepMemoryParams, ListMemoriesParams, MemoryInfo, ModelsResult,
    PlaybookInfo, ProviderInfo, SavePlaybookParams, SaveSkillParams, SkillInfo, StatusResult,
    ToolCallInfo, ToolInfo, WriteMemoryParams,
};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::error::{AppError, CommandError, NOT_FROM_THE_DAEMON};
use streams::Streams;

/// How the app names itself to the daemon.
const CLIENT: &str = concat!("synevyr-app/", env!("CARGO_PKG_VERSION"));

/// The daemon this app started, and how to stop it.
struct Embedded {
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

/// The connection point for every command the window calls.
pub struct Backend {
    home: Home,
    secrets: Arc<dyn SecretStore>,
    /// The runtime code runs on in a daemon this app starts.
    python: PythonRuntime,
    embedded: Mutex<Option<Embedded>>,
    /// Held while a lost daemon is replaced, so two commands never start two.
    reviving: tokio::sync::Mutex<()>,
    streams: Mutex<Streams>,
}

impl Backend {
    /// Uses the daemon already serving `home`, or starts one in this process with `secrets`
    /// as its key store, running code on `python`.
    pub async fn start(
        home: Home,
        secrets: Arc<dyn SecretStore>,
        python: PythonRuntime,
    ) -> Result<Self, AppError> {
        let embedded = match Client::connect(&home, CLIENT).await {
            Ok(_) => None,
            Err(ClientError::NotRunning { .. }) => {
                Some(embed(&home, Arc::clone(&secrets), python.clone()).await?)
            }
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            home,
            secrets,
            python,
            embedded: Mutex::new(embedded),
            reviving: tokio::sync::Mutex::default(),
            streams: Mutex::default(),
        })
    }

    /// Whether this app started the daemon it uses.
    pub fn runs_its_own_daemon(&self) -> bool {
        lock(&self.embedded).is_some()
    }

    /// Stops the daemon this app started, if it started one, once its connections close.
    pub async fn shut_down(&self) {
        let embedded = lock(&self.embedded).take();
        if let Some(Embedded { stop, task }) = embedded {
            // Either failure means the daemon has already stopped, which is what this wants.
            let _ = stop.send(());
            let _ = task.await;
        }
    }

    /// A connection to the daemon. When the daemon the app was using has stopped, such as a
    /// `synevyr daemon` closed in its terminal, the app starts its own in its place.
    async fn client(&self) -> Result<Client, CommandError> {
        match Client::connect(&self.home, CLIENT).await {
            Err(ClientError::NotRunning { .. }) => self.revive().await,
            connected => Ok(connected?),
        }
    }

    async fn revive(&self) -> Result<Client, CommandError> {
        let _one_at_a_time = self.reviving.lock().await;
        // Another command may have started one while this one waited.
        if let Ok(client) = Client::connect(&self.home, CLIENT).await {
            return Ok(client);
        }
        let embedded = embed(&self.home, Arc::clone(&self.secrets), self.python.clone());
        let embedded = embedded.await.map_err(|error| CommandError {
            code: NOT_FROM_THE_DAEMON,
            message: error.to_string(),
            field: None,
        })?;
        *lock(&self.embedded) = Some(embedded);
        Ok(Client::connect(&self.home, CLIENT).await?)
    }

    pub async fn status(&self) -> Result<StatusResult, CommandError> {
        Ok(self.client().await?.status().await?)
    }

    pub async fn catalog(&self) -> Result<Vec<CatalogEntry>, CommandError> {
        Ok(self.client().await?.catalog().await?.entries)
    }

    pub async fn providers(&self) -> Result<Vec<ProviderInfo>, CommandError> {
        Ok(self.client().await?.providers().await?.providers)
    }

    pub async fn add_provider(
        &self,
        params: &AddProviderParams,
    ) -> Result<ProviderInfo, CommandError> {
        Ok(self.client().await?.add_provider(params).await?)
    }

    pub async fn remove_provider(&self, name: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_provider(name).await?)
    }

    pub async fn models(&self) -> Result<ModelsResult, CommandError> {
        Ok(self.client().await?.models().await?)
    }

    /// Streams the answer to `params` through `on_piece` until it ends or [`Self::cancel`] is
    /// called with the same `request`. Each tool call the model makes goes to `on_call` every
    /// time it changes. A call that waits stays waiting until [`Self::decide_call`] decides it
    /// from any connection; cancelling the answer takes it out of the wait unrun.
    pub async fn ask(
        &self,
        request: String,
        params: &CompleteParams,
        on_piece: impl FnMut(&str),
        mut on_call: impl FnMut(&ToolCallInfo),
    ) -> Result<CompleteResult, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let shown = |call: &ToolCallInfo| {
            on_call(call);
            None::<std::future::Ready<bool>>
        };
        let answer = client.converse(params, on_piece, shown, stopped).await;
        self.forget_stream(&request);
        Ok(answer?)
    }

    /// Every tool models can call, with the grade each runs at.
    pub async fn tools(&self) -> Result<Vec<ToolInfo>, CommandError> {
        Ok(self.client().await?.tools().await?.tools)
    }

    /// Sets the grade `tool` runs at, from its floor up to G3.
    pub async fn grade_tool(&self, tool: &str, grade: Grade) -> Result<ToolInfo, CommandError> {
        Ok(self.client().await?.grade_tool(tool, grade).await?)
    }

    /// Puts `tool` on Auto, so its calls run without asking at any grade, or takes it off.
    pub async fn auto_tool(&self, tool: &str, auto: bool) -> Result<ToolInfo, CommandError> {
        Ok(self.client().await?.auto_tool(tool, auto).await?)
    }

    /// Runs or declines a waiting tool call, from a chat or a run, as `params` asks.
    pub async fn decide_call(
        &self,
        params: &DecideCallParams,
    ) -> Result<ToolCallInfo, CommandError> {
        Ok(self.client().await?.decide_call_with(params).await?)
    }

    /// Every playbook, by name.
    pub async fn playbooks(&self) -> Result<Vec<PlaybookInfo>, CommandError> {
        Ok(self.client().await?.playbooks().await?.playbooks)
    }

    /// Saves a playbook, or edits the saved one `params.replaces` names.
    pub async fn save_playbook(
        &self,
        params: &SavePlaybookParams,
    ) -> Result<PlaybookInfo, CommandError> {
        Ok(self.client().await?.save_playbook(params).await?)
    }

    /// Copies a playbook into a workspace, or into the Playbook Library.
    pub async fn copy_playbook(
        &self,
        params: &CopyPlaybookParams,
    ) -> Result<PlaybookInfo, CommandError> {
        Ok(self.client().await?.copy_playbook(params).await?)
    }

    /// Brings a workspace playbook up to date with the Playbook Library playbook it copies.
    pub async fn update_playbook(&self, name: &str) -> Result<PlaybookInfo, CommandError> {
        Ok(self.client().await?.update_playbook(name).await?)
    }

    /// Deletes a playbook no workflow's box runs.
    pub async fn remove_playbook(&self, name: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_playbook(name).await?)
    }

    /// Every skill, by name.
    pub async fn skills(&self) -> Result<Vec<SkillInfo>, CommandError> {
        Ok(self.client().await?.skills().await?.skills)
    }

    /// Saves a skill, or edits the saved one `params.replaces` names.
    pub async fn save_skill(&self, params: &SaveSkillParams) -> Result<SkillInfo, CommandError> {
        Ok(self.client().await?.save_skill(params).await?)
    }

    /// Deletes a skill no playbook includes.
    pub async fn remove_skill(&self, name: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_skill(name).await?)
    }

    /// The memories `filter` picks, newest first.
    pub async fn memories(
        &self,
        filter: &ListMemoriesParams,
    ) -> Result<Vec<MemoryInfo>, CommandError> {
        Ok(self.client().await?.memories(filter).await?.memories)
    }

    /// Keeps a suggested memory, or edits a kept one, with the text `params` gives if any.
    pub async fn keep_memory(&self, params: &KeepMemoryParams) -> Result<MemoryInfo, CommandError> {
        Ok(self.client().await?.keep_memory(params).await?)
    }

    /// Saves a kept memory the user wrote, for one workspace or the platform.
    pub async fn write_memory(
        &self,
        params: &WriteMemoryParams,
    ) -> Result<MemoryInfo, CommandError> {
        Ok(self.client().await?.write_memory(params).await?)
    }

    /// Makes memory `id` a platform memory.
    pub async fn promote_memory(&self, id: u64) -> Result<MemoryInfo, CommandError> {
        Ok(self.client().await?.promote_memory(id).await?)
    }

    /// Discards a suggested memory or forgets a kept one.
    pub async fn remove_memory(&self, id: u64) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_memory(id).await?)
    }

    /// Stops the answer, watch, instruction or integration stream for `request`. The window's Stop can reach
    /// the app before the request it stops does, so a request with no stream yet is stopped as
    /// soon as its stream starts.
    pub fn cancel(&self, request: &str) {
        lock(&self.streams).stop(request);
    }

    /// A connection for a stream, and its stop. The stop is listened for before connecting,
    /// so a cancel sent while the app connects or starts a daemon still stops the stream.
    async fn connect_stoppable(
        &self,
        request: &str,
    ) -> Result<(Client, impl Future<Output = ()> + use<>), CommandError> {
        let stopped = self.stoppable(request);
        match self.client().await {
            Ok(client) => Ok((client, stopped)),
            Err(error) => {
                drop(stopped);
                self.forget_stream(request);
                Err(error)
            }
        }
    }

    /// A future that resolves when [`Self::cancel`] is called with `request`.
    fn stoppable(&self, request: &str) -> impl Future<Output = ()> + use<> {
        let stopped = lock(&self.streams).listen(request);
        async {
            // A dropped sender also stops, so a stream nobody can stop never outlives its entry.
            let _ = stopped.await;
        }
    }

    /// Forgets `request` once its stream has ended, unless a newer stream has taken the same
    /// id.
    fn forget_stream(&self, request: &str) {
        lock(&self.streams).forget(request);
    }
}

async fn embed(
    home: &Home,
    secrets: Arc<dyn SecretStore>,
    python: PythonRuntime,
) -> Result<Embedded, AppError> {
    let daemon = Daemon::bind_with(home, secrets, python, Issuer::carpathian()).await?;
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        // It serves until `stop` sends, since a connection the system refuses never stops it.
        daemon
            .run(async {
                // A dropped sender stops it too, so a replaced or dropped `Embedded` never leaks.
                let _ = stopped.await;
            })
            .await;
    });
    Ok(Embedded { stop, task })
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
