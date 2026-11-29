//! Claiming the socket, accepting connections, and shutting down cleanly.
//!
//! On Unix the socket is a file in the home folder, readable only by its owner. On Windows it
//! is a named pipe that refuses remote clients.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use synevyr_protocol::Home;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::context::Shared;
use crate::engine::Engine;
use crate::secrets::SecretStore;
use crate::state::Store;
use crate::{DaemonError, connection, providers};

/// A daemon that has claimed its socket and opened its state store, ready to serve.
pub struct Daemon {
    listener: platform::Listener,
    shared: Arc<Shared>,
}

impl Daemon {
    /// Creates the home folder, claims the socket, then opens and migrates the state store.
    /// The socket comes first because opening the store repairs runs left going, which would
    /// fail the live runs of a daemon already serving `home`.
    ///
    /// # Errors
    ///
    /// Fails when another daemon already serves `home`, or a file, the socket or the state
    /// store can't be created.
    pub async fn bind(home: &Home, secrets: Arc<dyn SecretStore>) -> Result<Self, DaemonError> {
        let endpoint = home.endpoint()?;
        platform::create_private_dir(home.root())?;
        let http = providers::http_client()?;
        let listener = platform::Listener::bind(&endpoint).await?;
        let store = Store::open(&home.state_file()).inspect_err(|_| listener.remove())?;
        let shared = Shared {
            store,
            secrets,
            http,
            started: Instant::now(),
            engine: Engine::default(),
            stopping: CancellationToken::new(),
            background: TaskTracker::new(),
        };
        Ok(Self { listener, shared: Arc::new(shared) })
    }

    /// Where clients connect.
    #[must_use]
    pub fn endpoint(&self) -> &Path {
        self.listener.endpoint()
    }

    /// Serves connections until `shutdown` resolves, then cancels every request and run in
    /// flight, waits for each connection and run to record how it ended, and removes the
    /// socket.
    ///
    /// # Errors
    ///
    /// Fails when the operating system stops accepting connections on the socket.
    pub async fn run(
        mut self,
        shutdown: impl Future<Output = ()> + Send,
    ) -> Result<(), DaemonError> {
        let stopping = self.shared.stopping.clone();
        let connections = TaskTracker::new();
        tokio::pin!(shutdown);
        let outcome = loop {
            let accepted = tokio::select! {
                () = &mut shutdown => break Ok(()),
                accepted = self.listener.accept() => accepted,
            };
            match accepted {
                Ok(stream) => {
                    let shared = Arc::clone(&self.shared);
                    connections.spawn(connection::serve(stream, shared, stopping.child_token()));
                }
                Err(error) => break Err(error),
            }
        };
        stopping.cancel();
        connections.close();
        connections.wait().await;
        self.shared.background.close();
        self.shared.background.wait().await;
        self.listener.remove();
        outcome
    }
}

#[cfg(unix)]
mod platform {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use tokio::net::{UnixListener, UnixStream};

    use crate::DaemonError;

    /// Only the owner may enter the home folder or open the socket.
    const PRIVATE_DIR: u32 = 0o700;
    const PRIVATE_SOCKET: u32 = 0o600;
    /// The permission bits of a mode, without the file type.
    const ALL_MODE_BITS: u32 = 0o777;

    pub fn create_private_dir(path: &Path) -> Result<(), DaemonError> {
        if let Ok(metadata) = std::fs::metadata(path)
            && metadata.permissions().mode() & ALL_MODE_BITS != PRIVATE_DIR
        {
            let mut entries = std::fs::read_dir(path).map_err(DaemonError::io("read", path))?;
            if entries.next().is_some() {
                return Err(DaemonError::HomeNotPrivate(path.to_path_buf()));
            }
        }
        std::fs::create_dir_all(path).map_err(DaemonError::io("create", path))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(PRIVATE_DIR))
            .map_err(DaemonError::io("restrict", path))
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
                std::fs::remove_file(path).map_err(DaemonError::io("remove stale socket", path))?;
            }
            let inner = UnixListener::bind(path).map_err(DaemonError::io("listen on", path))?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(PRIVATE_SOCKET))
                .map_err(DaemonError::io("restrict", path))?;
            Ok(Self { inner, path: path.to_path_buf() })
        }

        pub fn endpoint(&self) -> &Path {
            &self.path
        }

        pub async fn accept(&mut self) -> Result<UnixStream, DaemonError> {
            let (stream, _) =
                self.inner.accept().await.map_err(DaemonError::io("accept on", &self.path))?;
            Ok(stream)
        }

        pub fn remove(&self) {
            // Removal is tidiness: the next daemon clears a stale socket file itself.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::path::{Path, PathBuf};

    use synevyr_protocol::pipe::OwnerOnly;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

    use crate::DaemonError;

    /// The win32 error a pipe name already in use reports.
    const ERROR_ACCESS_DENIED: i32 = 5;

    pub fn create_private_dir(path: &Path) -> Result<(), DaemonError> {
        std::fs::create_dir_all(path).map_err(DaemonError::io("create", path))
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
                    DaemonError::io("listen on", name)(error)
                }
            })?;
            Ok(Self { next, name: name.to_path_buf() })
        }

        pub fn endpoint(&self) -> &Path {
            &self.name
        }

        pub async fn accept(&mut self) -> Result<NamedPipeServer, DaemonError> {
            self.next.connect().await.map_err(DaemonError::io("accept on", &self.name))?;
            let fresh =
                create(&self.name, false).map_err(DaemonError::io("listen on", &self.name))?;
            Ok(std::mem::replace(&mut self.next, fresh))
        }

        pub fn remove(&self) {}
    }
}
