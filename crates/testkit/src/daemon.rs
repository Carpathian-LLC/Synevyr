//! The shipped daemon, run in-process on a temp home.

use std::io;
use std::path::Path;
use std::sync::Arc;

use synevyr_client::{Client, ClientError};
use synevyr_daemon::{Daemon, Issuer, MemoryStore, PythonRuntime, SecretStore};
use synevyr_protocol::Home;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// The loopback port a daemon started without a fake Carpathian signs in at. Nothing serves
/// it, so a call that reaches Carpathian finds it unreachable instead of reaching the network.
const NO_CARPATHIAN: u16 = 1;

/// A daemon serving a temp home until the fixture is dropped or [`TestDaemon::stop`] is
/// called. Keys live in a [`MemoryStore`], so no test touches the OS keychain.
pub struct TestDaemon {
    home: Home,
    secrets: Arc<MemoryStore>,
    issuer: Issuer,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
    folder: tempfile::TempDir,
}

impl TestDaemon {
    /// Starts a daemon on a fresh temp home, with no Carpathian to sign in at. It is accepting
    /// connections when this returns.
    ///
    /// # Errors
    ///
    /// Fails when the temp folder, state store or socket can't be created.
    pub async fn start() -> io::Result<Self> {
        Self::start_with_carpathian(Issuer::on_this_machine(NO_CARPATHIAN)).await
    }

    /// Starts a daemon on a fresh temp home that signs in at `issuer`, such as a
    /// [`crate::FakeCarpathian`]'s.
    ///
    /// # Errors
    ///
    /// Fails when the temp folder, state store or socket can't be created.
    pub async fn start_with_carpathian(issuer: Issuer) -> io::Result<Self> {
        let folder = tempfile::Builder::new().prefix("synevyr-").tempdir()?;
        let home = Home::at(folder.path().join("home"));
        Self::serve(folder, home, Arc::new(MemoryStore::default()), issuer).await
    }

    async fn serve(
        folder: tempfile::TempDir,
        home: Home,
        secrets: Arc<MemoryStore>,
        issuer: Issuer,
    ) -> io::Result<Self> {
        let store: Arc<dyn SecretStore> = Arc::<MemoryStore>::clone(&secrets);
        let daemon = Daemon::bind_with(&home, store, fetched_python(), issuer.clone()).await;
        let daemon = daemon.map_err(io::Error::other)?;
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(daemon.run(async {
            // A dropped sender means the fixture is gone, which is also a reason to stop.
            let _ = stopped.await;
        }));
        Ok(Self { home, secrets, issuer, stop: Some(stop), task: Some(task), folder })
    }

    /// The home the daemon serves.
    #[must_use]
    pub fn home(&self) -> &Home {
        &self.home
    }

    /// The in-memory key store the daemon writes to.
    #[must_use]
    pub fn secrets(&self) -> &MemoryStore {
        &self.secrets
    }

    /// A fresh, negotiated connection.
    ///
    /// # Errors
    ///
    /// Fails when the daemon can't be reached.
    pub async fn client(&self) -> Result<Client, ClientError> {
        self.client_named("synevyr-testkit/0").await
    }

    /// A fresh, negotiated connection that names itself `client`, such as `synevyr-app/test`
    /// for a method only a person's client may send.
    ///
    /// # Errors
    ///
    /// Fails when the daemon can't be reached.
    pub async fn client_named(&self, client: &str) -> Result<Client, ClientError> {
        Client::connect(&self.home, client).await
    }

    /// Stops the daemon and starts a new one on the same home and keys, as a reboot would.
    ///
    /// # Errors
    ///
    /// Fails when the old daemon's task panicked or the new one can't start.
    pub async fn restart(mut self) -> io::Result<Self> {
        self.halt().await?;
        let Self { folder, home, secrets, issuer, .. } = self;
        Self::serve(folder, home, secrets, issuer).await
    }

    /// Stops the daemon and waits for it to finish.
    ///
    /// # Errors
    ///
    /// Fails when the daemon's task panicked.
    pub async fn stop(mut self) -> io::Result<()> {
        self.halt().await
    }

    /// Stops the daemon, so every pending line of its model log is written, and returns the
    /// log's text, read before the temp home goes.
    ///
    /// # Errors
    ///
    /// Fails when the daemon's task panicked or the log can't be read.
    pub async fn model_log(mut self) -> io::Result<String> {
        self.halt().await?;
        std::fs::read_to_string(self.home.model_log())
    }

    async fn halt(&mut self) -> io::Result<()> {
        if let Some(stop) = self.stop.take() {
            // The receiver only drops if the daemon already stopped, which is the goal.
            let _ = stop.send(());
        }
        match self.task.take() {
            Some(task) => task.await.map_err(io::Error::other),
            None => Ok(()),
        }
    }
}

/// The Python runtime `cargo xtask python` fetched into this repository's build folder, which
/// every test daemon runs code on.
#[must_use]
pub fn fetched_python() -> PythonRuntime {
    PythonRuntime::fetched_into(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}
