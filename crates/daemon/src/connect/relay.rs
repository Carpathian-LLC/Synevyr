//! The relay connection: one WebSocket to Carpathian, opened with remote connect's access
//! token. It reconnects with backoff, refreshes the token on close code 4001, and turns
//! remote connect off on 4003, when Carpathian removed this computer.

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use reqwest::Url;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use rustls_platform_verifier::BuilderVerifierExt;
use synevyr_protocol::version::CURRENT;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_util::sync::CancellationToken;

use super::{inbound, switch};
use crate::carpathian::CarpathianError;
use crate::context::{Shared, lock};

/// The wait before the first reconnect, doubled after each failed one.
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The longest wait between reconnects.
const MAX_WAIT: Duration = Duration::from_mins(5);
/// The close code for an access token that expired or was revoked.
const EXPIRED: u16 = 4001;
/// The close code for a computer removed from the organization.
const REMOVED: u16 = 4003;

/// A TCP or TLS stream the WebSocket runs over.
trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// The relay connection.
type Socket = WebSocketStream<Box<dyn Stream>>;

/// Why a connection ended.
enum Ended {
    /// Remote connect was turned off, or the daemon is stopping.
    Stopped,
    /// Carpathian refused the access token.
    Expired,
    /// Carpathian removed this computer.
    Removed,
    /// The connection failed or dropped.
    Dropped,
}

/// Connects to the relay in the background and keeps the connection up until remote connect
/// is turned off, replacing a connection already running.
pub(super) fn start(shared: &Arc<Shared>) {
    let stop = shared.stopping.child_token();
    if let Some(old) = lock(&shared.connect.live).stop.replace(stop.clone()) {
        old.cancel();
    }
    let shared = Arc::clone(shared);
    shared.background.clone().spawn(async move { keep_connected(&shared, &stop).await });
}

/// Connects, holds the connection, and reconnects with backoff after it ends.
async fn keep_connected(shared: &Arc<Shared>, stop: &CancellationToken) {
    let mut wait = FIRST_WAIT;
    let mut expired = false;
    loop {
        let opened = tokio::select! {
            () = stop.cancelled() => return,
            opened = connect(shared, expired) => opened,
        };
        let ended = match opened {
            Ok(socket) => {
                wait = FIRST_WAIT;
                hold(shared, socket, stop).await
            }
            Err(CarpathianError::Unauthorized) => Ended::Expired,
            Err(CarpathianError::SignedOut) => {
                tracing::warn!("Carpathian ended remote connect's sign-in, so it was turned off");
                let _ = switch::turn_off(shared, false).await;
                return;
            }
            Err(error) => {
                tracing::info!(%error, "The relay couldn't be reached; trying again later");
                Ended::Dropped
            }
        };
        offline(shared, stop);
        match ended {
            Ended::Stopped => return,
            Ended::Removed => {
                let _ = switch::turn_off(shared, true).await;
                return;
            }
            Ended::Expired | Ended::Dropped => expired = matches!(ended, Ended::Expired),
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(wait) => {}
        }
        wait = wait.saturating_mul(2).min(MAX_WAIT);
    }
}

/// Opens the relay connection, refreshing the access token first when Carpathian refused it.
async fn connect(shared: &Shared, expired: bool) -> Result<Socket, CarpathianError> {
    let login = &shared.connect.login;
    let token = {
        let mut session = login.session().await;
        if expired {
            session.expire();
        }
        login.access_token(&mut session).await?
    };
    let url = login.carpathian().issuer().relay()?;
    let local = |what: &str| CarpathianError::Local(format!("the relay request {what}"));
    let mut request = url.as_str().into_client_request().map_err(|_| local("has no address"))?;
    let bearer = HeaderValue::from_str(&format!("Bearer {}", token.expose()))
        .map_err(|_| local("can't carry the token"))?;
    request.headers_mut().insert(AUTHORIZATION, bearer);
    let stream = open_stream(&url).await?;
    match tokio_tungstenite::client_async(request, stream).await {
        Ok((socket, _)) => Ok(socket),
        Err(WsError::Http(response)) if response.status().as_u16() == 401 => {
            Err(CarpathianError::Unauthorized)
        }
        Err(error) => Err(CarpathianError::Unreachable(error.to_string())),
    }
}

/// A TCP stream to `url`'s host, under TLS checked against the system's roots for `wss`.
async fn open_stream(url: &Url) -> Result<Box<dyn Stream>, CarpathianError> {
    let unreachable = |error: std::io::Error| CarpathianError::Unreachable(error.to_string());
    let host = url.host_str().unwrap_or_default().to_owned();
    let port = url.port_or_known_default().unwrap_or_default();
    let tcp = TcpStream::connect(format!("{host}:{port}")).await.map_err(unreachable)?;
    if url.scheme() != "wss" {
        return Ok(Box::new(tcp));
    }
    let tls = |error: rustls::Error| CarpathianError::Local(error.to_string());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(tls)?
        .with_platform_verifier()
        .map_err(tls)?
        .with_no_client_auth();
    let name = host.trim_start_matches('[').trim_end_matches(']').to_owned();
    let name = ServerName::try_from(name)
        .map_err(|_| CarpathianError::Unexpected("the issuer has no host name".to_owned()))?;
    let connector = TlsConnector::from(Arc::new(config));
    Ok(Box::new(connector.connect(name, tcp).await.map_err(unreachable)?))
}

/// Sends what the daemon queues for the relay and handles what arrives, until the
/// connection ends or remote connect is turned off.
async fn hold(shared: &Arc<Shared>, mut socket: Socket, stop: &CancellationToken) -> Ended {
    let (outbox, mut queued) = mpsc::unbounded_channel();
    {
        let mut live = lock(&shared.connect.live);
        live.outbox = Some(outbox);
        live.online = true;
    }
    report_protocol(shared).await;
    loop {
        tokio::select! {
            () = stop.cancelled() => {
                let _ = socket.close(None).await;
                return Ended::Stopped;
            }
            Some(frame) = queued.recv() => {
                if socket.send(Message::text(frame)).await.is_err() {
                    return Ended::Dropped;
                }
            }
            received = socket.next() => match received {
                Some(Ok(Message::Text(text))) => inbound::frame(shared, text.as_str()).await,
                Some(Ok(Message::Close(close))) => {
                    return match close.map(|close| u16::from(close.code)) {
                        Some(EXPIRED) => Ended::Expired,
                        Some(REMOVED) => Ended::Removed,
                        _ => Ended::Dropped,
                    };
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return Ended::Dropped,
            },
        }
    }
}

/// Marks remote connect offline after its connection ended on its own. A connection that
/// was stopped leaves it alone, since a newer one may already hold it.
fn offline(shared: &Shared, stop: &CancellationToken) {
    if stop.is_cancelled() {
        return;
    }
    let mut live = lock(&shared.connect.live);
    live.online = false;
    live.outbox = None;
}

/// Tells Carpathian the protocol this computer serves when it changed since the last report,
/// as after an update. A failure tries again at the next connection.
async fn report_protocol(shared: &Shared) {
    let current = CURRENT.to_string();
    let Ok(Some(row)) = shared.store.connect_row().await else {
        return;
    };
    if row.protocol == current {
        return;
    }
    let carpathian = shared.connect.login.carpathian();
    let protocol = current.as_str();
    let reported = shared
        .connect
        .authorized(|token| async move { carpathian.report_protocol(&token, protocol).await });
    if let Err(error) = reported.await {
        tracing::info!(%error, "Carpathian didn't take this computer's protocol version");
        return;
    }
    if let Err(error) = shared.store.set_connect_protocol(current).await {
        tracing::warn!(%error, "The protocol version reported to Carpathian couldn't be kept");
    }
}
