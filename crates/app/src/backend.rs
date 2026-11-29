//! What the window's commands run against: the daemon for this user, reached the way every
//! client reaches it, and started inside the app when none is running.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Daemon, SecretStore};
use synevyr_protocol::Home;
use synevyr_protocol::methods::{
    AddProviderParams, CatalogEntry, CompleteParams, CompleteResult, ModelsResult, ProviderInfo,
    RunInfo, RunSummary, StatusResult, WorkflowInfo, WorkflowSpec,
};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::error::{AppError, CommandError};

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
    embedded: Mutex<Option<Embedded>>,
    /// Held while a lost daemon is replaced, so two commands never start two.
    reviving: tokio::sync::Mutex<()>,
    streams: Mutex<HashMap<String, oneshot::Sender<()>>>,
}

impl Backend {
    /// Uses the daemon already serving `home`, or starts one in this process with `secrets`
    /// as its key store.
    pub async fn start(home: Home, secrets: Arc<dyn SecretStore>) -> Result<Self, AppError> {
        let embedded = match Client::connect(&home, CLIENT).await {
            Ok(_) => None,
            Err(ClientError::NotRunning { .. }) => Some(embed(&home, Arc::clone(&secrets)).await?),
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            home,
            secrets,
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
        let embedded = embed(&self.home, Arc::clone(&self.secrets))
            .await
            .map_err(|error| CommandError { code: 0, message: error.to_string() })?;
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
    /// called with the same `request`.
    pub async fn ask(
        &self,
        request: String,
        params: &CompleteParams,
        on_piece: impl FnMut(&str),
    ) -> Result<CompleteResult, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let answer = client.complete(params, on_piece, stopped).await;
        self.forget_stream(&request);
        Ok(answer?)
    }

    /// Every workflow with its most recent run.
    pub async fn workflows(&self) -> Result<Vec<WorkflowInfo>, CommandError> {
        Ok(self.client().await?.workflows().await?.workflows)
    }

    pub async fn save_workflow(&self, spec: &WorkflowSpec) -> Result<WorkflowInfo, CommandError> {
        Ok(self.client().await?.save_workflow(spec).await?)
    }

    pub async fn remove_workflow(&self, name: &str) -> Result<(), CommandError> {
        Ok(self.client().await?.remove_workflow(name).await?)
    }

    /// Starts a run with this app as its controller.
    pub async fn run_workflow(&self, name: &str, input: &str) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.run_workflow(name, input).await?)
    }

    pub async fn runs(&self, workflow: Option<&str>) -> Result<Vec<RunSummary>, CommandError> {
        Ok(self.client().await?.runs(workflow).await?.runs)
    }

    pub async fn run(&self, run: u64) -> Result<RunInfo, CommandError> {
        Ok(self.client().await?.run(run).await?)
    }

    /// Passes run `run` to `on_change` now and on every change until it finishes or waits,
    /// or until [`Self::cancel`] is called with the same `request`.
    pub async fn watch_run(
        &self,
        request: String,
        run: u64,
        on_change: impl FnMut(&RunInfo),
    ) -> Result<RunInfo, CommandError> {
        let (mut client, stopped) = self.connect_stoppable(&request).await?;
        let last = client.watch_run(run, on_change, stopped).await;
        self.forget_stream(&request);
        Ok(last?)
    }

    pub async fn approve_run(&self, run: u64, approve: bool) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.approve_run(run, approve).await?)
    }

    pub async fn cancel_run(&self, run: u64) -> Result<RunSummary, CommandError> {
        Ok(self.client().await?.cancel_run(run).await?)
    }

    /// Stops the answer or watch streaming for `request`. Unknown or finished requests are
    /// ignored.
    pub fn cancel(&self, request: &str) {
        if let Some(stop) = lock(&self.streams).remove(request) {
            let _ = stop.send(());
        }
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
        let (stop, stopped) = oneshot::channel();
        lock(&self.streams).insert(request.to_owned(), stop);
        async {
            // A dropped sender also stops, so a stream nobody can stop never outlives its entry.
            let _ = stopped.await;
        }
    }

    /// Forgets `request` once its stream has ended, unless a newer stream has taken the same
    /// id: that one's stop is still listened for, and dropping it would stop it.
    fn forget_stream(&self, request: &str) {
        let mut streams = lock(&self.streams);
        if streams.get(request).is_some_and(oneshot::Sender::is_closed) {
            streams.remove(request);
        }
    }
}

async fn embed(home: &Home, secrets: Arc<dyn SecretStore>) -> Result<Embedded, AppError> {
    let daemon = Daemon::bind(home, secrets).await?;
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        // A daemon that stops on its own removes its socket, so the next command starts another.
        let _ = daemon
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
