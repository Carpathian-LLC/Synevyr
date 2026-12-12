//! Claiming the socket, accepting connections, and shutting down cleanly.
//!
//! On Unix the socket is a file in the home folder, readable only by its owner. On Windows it
//! is a named pipe that refuses remote clients.

#[cfg(test)]
mod tests;

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use synevyr_protocol::Home;
use synevyr_protocol::home::ACCEPT_RETRY;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::account::Account;
use crate::carpathian::{Carpathian, Issuer};
use crate::connect::Connect;
use crate::content::Downloads;
use crate::context::Shared;
use crate::engine::{self, Engine};
use crate::model_log::ModelLog;
use crate::secrets::SecretStore;
use crate::session::Chats;
use crate::state::Store;
use crate::tools::{Gate, Registry};
use crate::workspaces::{PythonRuntime, Workspaces};
use crate::{DaemonError, connection, providers};

/// A daemon that has claimed its socket and opened its state store, ready to serve.
pub struct Daemon {
    listener: platform::Listener,
    shared: Arc<Shared>,
}

impl Daemon {
    /// [`Self::bind_with`] the Python runtime in the `python` folder beside this program, where
    /// the command-line tool's install puts it, signing in with Carpathian.
    ///
    /// # Errors
    ///
    /// Fails when [`Self::bind_with`] does.
    pub async fn bind(home: &Home, secrets: Arc<dyn SecretStore>) -> Result<Self, DaemonError> {
        let runtime = PythonRuntime::beside_this_program(home);
        Self::bind_with(home, secrets, runtime, Issuer::carpathian()).await
    }

    /// Creates the home folder, claims the socket, then opens and migrates the state store,
    /// deletes the workspaces of removed playbooks, and picks back up every run left waiting
    /// for approval. The socket comes first because opening the store repairs runs left going,
    /// which would fail the live runs of a daemon already serving `home`. Code models write
    /// runs on `runtime`, loaded the first time code runs. A person signs in with `issuer`,
    /// which is [`Issuer::carpathian`] everywhere but tests.
    ///
    /// # Errors
    ///
    /// Fails when another daemon already serves `home`, or a file, the socket or the state
    /// store can't be created.
    pub async fn bind_with(
        home: &Home,
        secrets: Arc<dyn SecretStore>,
        runtime: PythonRuntime,
        issuer: Issuer,
    ) -> Result<Self, DaemonError> {
        let endpoint = home.endpoint()?;
        platform::create_private_dir(home.root())?;
        let http = providers::http_client().map_err(DaemonError::Http)?;
        let listener = platform::Listener::bind(&endpoint).await?;
        let store = Store::open(&home.state_file()).inspect_err(|_| listener.remove())?;
        let background = TaskTracker::new();
        let workspaces = Workspaces::new(home.workspaces(), runtime);
        let tools = Registry::new(Arc::clone(&secrets), workspaces);
        let carpathian = Carpathian::new(http.clone(), issuer);
        let account = Account::new(carpathian.clone(), Arc::clone(&secrets));
        let connect = Connect::new(carpathian, Arc::clone(&secrets));
        let shared = Shared {
            store,
            account,
            downloads: Downloads::default(),
            connect,
            secrets,
            http,
            model_log: ModelLog::new(home.model_log(), background.clone()),
            started: Instant::now(),
            engine: Engine::default(),
            tools,
            gate: Gate::default(),
            chats: Chats::default(),
            stopping: CancellationToken::new(),
            background,
        };
        let shared = Arc::new(shared);
        // Integrations' tools come first, so a run that waited on one finds it again.
        let integrated = shared.tools.integrated().load(&shared.store).await;
        integrated.inspect_err(|_| listener.remove())?;
        let workspaces = shared.tools.workspaces().every(&shared.store).await;
        workspaces.inspect_err(|_| listener.remove())?;
        engine::resume(&shared).await.inspect_err(|_| listener.remove())?;
        Ok(Self { listener, shared })
    }

    /// Where clients connect.
    #[must_use]
    pub fn endpoint(&self) -> &Path {
        self.listener.endpoint()
    }

    /// Serves connections until `shutdown` resolves, then cancels every request and run in
    /// flight, waits for each connection and run to record how it ended, closes every
    /// integration's server, and removes the socket. A connection the system refuses, as when
    /// it runs out of file handles, is logged, and the daemon takes connections again a moment
    /// later, so nothing that happens while it serves stops it early.
    pub async fn run(mut self, shutdown: impl Future<Output = ()> + Send) {
        let stopping = self.shared.stopping.clone();
        let connections = TaskTracker::new();
        let shared = Arc::clone(&self.shared);
        crate::account::kept::restore(&shared).await;
        crate::account::kept::keep_confirmed(&shared);
        crate::content::keep_fresh(&shared);
        crate::connect::start(&shared);
        accept_until(&mut self.listener, shutdown, |stream| {
            let serving = connection::serve(stream, Arc::clone(&shared), stopping.child_token());
            connections.spawn(serving);
        })
        .await;
        stopping.cancel();
        connections.close();
        connections.wait().await;
        self.shared.background.close();
        self.shared.background.wait().await;
        self.shared.tools.integrated().close_all().await;
        self.listener.remove();
    }
}

/// Where the daemon takes connections from: its socket, or a scripted one in tests.
trait Accept {
    /// One connection.
    type Stream;

    /// Waits for the next connection.
    fn accept(&mut self) -> impl Future<Output = Result<Self::Stream, DaemonError>> + Send;
}

/// Hands each connection `listener` takes to `serve` until `shutdown` resolves. A connection the
/// system refuses is logged and the daemon takes connections again after `ACCEPT_RETRY`, so one
/// passing refusal never stops the runs and requests it serves.
async fn accept_until<L: Accept>(
    listener: &mut L,
    shutdown: impl Future<Output = ()>,
    mut serve: impl FnMut(L::Stream),
) {
    tokio::pin!(shutdown);
    loop {
        let accepted = tokio::select! {
            () = &mut shutdown => return,
            accepted = listener.accept() => accepted,
        };
        match accepted {
            Ok(stream) => serve(stream),
            Err(error) => {
                tracing::warn!(%error, "the daemon will take connections again shortly");
                tokio::select! {
                    () = &mut shutdown => return,
                    () = tokio::time::sleep(ACCEPT_RETRY) => {}
                }
            }
        }
    }
}

/// Puts a fresh pipe instance from `open` in place of `next`, and hands back the one it
/// replaced, or `connected`'s error when no client reached it. The fresh one opens before the
/// old one closes, as tokio's named pipe server example does, so a client always finds an
/// instance. An instance whose connection failed is replaced too, so the daemon never waits
/// on it again. When no fresh instance opens, `next` stays and the reason is returned.
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only Windows serves a pipe"))]
fn replace_instance<I>(
    next: &mut I,
    connected: std::io::Result<()>,
    open: impl FnOnce() -> std::io::Result<I>,
) -> std::io::Result<I> {
    let fresh = open()?;
    let taken = std::mem::replace(next, fresh);
    connected.map(|()| taken)
}

#[cfg(unix)]
mod platform {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use tokio::net::{UnixListener, UnixStream};

    use crate::DaemonError;
    use crate::error::IoAction;

    /// Only the owner may enter the home folder or open the socket.
    const PRIVATE_DIR: u32 = 0o700;
    const PRIVATE_SOCKET: u32 = 0o600;
    /// The permission bits of a mode, without the file type.
    const ALL_MODE_BITS: u32 = 0o777;

    pub fn create_private_dir(path: &Path) -> Result<(), DaemonError> {
        if let Ok(metadata) = std::fs::metadata(path)
            && metadata.permissions().mode() & ALL_MODE_BITS != PRIVATE_DIR
        {
            let read = std::fs::read_dir(path).map_err(DaemonError::io(IoAction::Read, path));
            if read?.next().is_some() {
                return Err(DaemonError::HomeNotPrivate(path.to_path_buf()));
            }
        }
        std::fs::create_dir_all(path).map_err(DaemonError::io(IoAction::Create, path))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(PRIVATE_DIR))
            .map_err(DaemonError::io(IoAction::Restrict, path))
    }

    pub struct Listener {
        inner: UnixListener,
        path: PathBuf,
    }

    impl Listener {
        pub async fn bind(path: &Path) -> Result<Self, DaemonError> {
            if path.exists() {
                if UnixStream::connect(path).await.is_ok() {
                    return Err(DaemonError::AlreadyRunning(path.to_path_buf()));
                }
                // Nobody answers, so the file is left over from a daemon that didn't stop cleanly.
                std::fs::remove_file(path)
                    .map_err(DaemonError::io(IoAction::RemoveStaleSocket, path))?;
            }
            let inner =
                UnixListener::bind(path).map_err(DaemonError::io(IoAction::Listen, path))?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(PRIVATE_SOCKET))
                .map_err(DaemonError::io(IoAction::Restrict, path))?;
            Ok(Self { inner, path: path.to_path_buf() })
        }

        pub fn endpoint(&self) -> &Path {
            &self.path
        }

        pub fn remove(&self) {
            // Removal is tidiness: the next daemon clears a stale socket file itself.
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl super::Accept for Listener {
        type Stream = UnixStream;

        async fn accept(&mut self) -> Result<UnixStream, DaemonError> {
            let accepted = self.inner.accept().await;
            let (stream, _) = accepted.map_err(DaemonError::io(IoAction::Accept, &self.path))?;
            Ok(stream)
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::path::{Path, PathBuf};

    use synevyr_protocol::pipe::OwnerOnly;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

    use crate::DaemonError;
    use crate::error::IoAction;

    /// The win32 error a pipe name already in use reports.
    const ERROR_ACCESS_DENIED: i32 = 5;

    pub fn create_private_dir(path: &Path) -> Result<(), DaemonError> {
        std::fs::create_dir_all(path).map_err(DaemonError::io(IoAction::Create, path))
    }

    pub struct Listener {
        next: NamedPipeServer,
        name: PathBuf,
    }

    #[expect(unsafe_code, reason = "tokio takes the pipe's security attributes as a raw pointer")]
    fn create(name: &Path, first: bool) -> std::io::Result<NamedPipeServer> {
        let mut owner_only = OwnerOnly::new()?;
        let mut options = ServerOptions::new();
        options.first_pipe_instance(first).reject_remote_clients(true);
        // SAFETY: `owner_only` holds valid SECURITY_ATTRIBUTES and outlives the call.
        unsafe { options.create_with_security_attributes_raw(name, owner_only.as_raw()) }
    }

    impl Listener {
        pub async fn bind(name: &Path) -> Result<Self, DaemonError> {
            let next = create(name, true).map_err(|error| {
                if error.raw_os_error() == Some(ERROR_ACCESS_DENIED) {
                    DaemonError::AlreadyRunning(name.to_path_buf())
                } else {
                    DaemonError::io(IoAction::Listen, name)(error)
                }
            })?;
            Ok(Self { next, name: name.to_path_buf() })
        }

        pub fn endpoint(&self) -> &Path {
            &self.name
        }

        pub fn remove(&self) {}
    }

    impl super::Accept for Listener {
        type Stream = NamedPipeServer;

        async fn accept(&mut self) -> Result<NamedPipeServer, DaemonError> {
            let connected = self.next.connect().await;
            // The next instance opens while the daemon serves, so its failure takes the same
            // next step as a connection that couldn't be taken.
            let name = &self.name;
            let taken = super::replace_instance(&mut self.next, connected, || create(name, false));
            taken.map_err(DaemonError::io(IoAction::Accept, &self.name))
        }
    }
}
