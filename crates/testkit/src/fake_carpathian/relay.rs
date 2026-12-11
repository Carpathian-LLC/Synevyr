//! The fake's relay: the WebSocket a computer with remote connect on holds open to Carpathian.
//! A test plays Carpathian and the browser on the other end: it sends frames down with
//! [`FakeCarpathian::relay_send`] and reads what the daemon sends with
//! [`FakeCarpathian::relay_next`].

use std::sync::{Arc, Mutex, PoisonError};

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::frame::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::{Message, Role};

use super::connect::connect_bearer;
use super::{CarpathianVisit, FakeCarpathian, Server};
use crate::http;
use crate::wait::WAIT_LIMIT;

/// Where the relay listens.
pub(super) const PATH: &str = "/synevyr/v1/relay";

/// What a test sends down the relay.
enum Down {
    /// A text frame.
    Frame(String),
    /// Closes the connection with this code.
    Close(u16),
}

/// The fake's side of the relay connection that's open now.
pub(super) struct Relay {
    down: Mutex<Option<mpsc::UnboundedSender<Down>>>,
    up: mpsc::UnboundedSender<Value>,
    connections: watch::Sender<u32>,
}

/// The frames the daemon sent up the relay, oldest first.
pub(super) struct Inbox(tokio::sync::Mutex<mpsc::UnboundedReceiver<Value>>);

/// A relay with nothing connected, and the inbox its frames go to.
pub(super) fn relay() -> (Relay, Inbox) {
    let (up, inbox) = mpsc::unbounded_channel();
    let relay = Relay { down: Mutex::default(), up, connections: watch::Sender::new(0) };
    (relay, Inbox(tokio::sync::Mutex::new(inbox)))
}

/// Takes a relay connection: answers 401 without a remote connect access token, otherwise
/// upgrades to a WebSocket and carries frames both ways until either side closes it.
pub(super) async fn accept(mut stream: TcpStream, server: Arc<Server>, visit: &CarpathianVisit) {
    let allowed = connect_bearer(&server.state(), visit);
    let key = visit.headers.get("sec-websocket-key").filter(|_| allowed);
    let Some(key) = key else {
        let _ = http::respond_with(&mut stream, 401, &[], b"").await;
        return;
    };
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\n\
         sec-websocket-accept: {}\r\n\r\n",
        derive_accept_key(key.as_bytes())
    );
    if stream.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let mut socket = WebSocketStream::from_raw_socket(stream, Role::Server, None).await;
    let (down, mut sending) = mpsc::unbounded_channel();
    let relay = &server.relay;
    *relay.down.lock().unwrap_or_else(PoisonError::into_inner) = Some(down);
    relay.connections.send_modify(|count| *count = count.saturating_add(1));
    loop {
        tokio::select! {
            Some(down) = sending.recv() => match down {
                Down::Frame(text) => {
                    if socket.send(Message::text(text)).await.is_err() {
                        return;
                    }
                }
                Down::Close(code) => {
                    let close = CloseFrame { code: code.into(), reason: "".into() };
                    let _ = socket.close(Some(close)).await;
                    return;
                }
            },
            received = socket.next() => match received {
                Some(Ok(Message::Text(text))) => {
                    let _ = relay.up.send(serde_json::from_str(text.as_str()).unwrap_or_default());
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}

impl FakeCarpathian {
    /// Waits until the daemon has opened the relay `count` times in all.
    ///
    /// # Panics
    ///
    /// When it hasn't within the wait limit.
    pub async fn wait_for_relay(&self, count: u32) {
        let mut connections = self.server.relay.connections.subscribe();
        let opened = tokio::time::timeout(WAIT_LIMIT, connections.wait_for(|n| *n >= count)).await;
        assert!(matches!(opened, Ok(Ok(_))), "the daemon didn't open the relay {count} times");
    }

    /// Sends `frame` down the open relay connection, as Carpathian passes on what a browser
    /// sent.
    ///
    /// # Panics
    ///
    /// When no relay connection is open.
    pub fn relay_send(&self, frame: &Value) {
        self.down(Down::Frame(frame.to_string()));
    }

    /// Closes the open relay connection with `code`, such as 4003 for a computer removed in
    /// Carpathian.
    ///
    /// # Panics
    ///
    /// When no relay connection is open.
    pub fn relay_close(&self, code: u16) {
        self.down(Down::Close(code));
    }

    /// The next frame the daemon sent up the relay.
    ///
    /// # Panics
    ///
    /// When none comes within the wait limit.
    pub async fn relay_next(&self) -> Value {
        let mut inbox = self.inbox.0.lock().await;
        let next = tokio::time::timeout(WAIT_LIMIT, inbox.recv()).await.ok().flatten();
        assert!(next.is_some(), "the daemon sent nothing up the relay within {WAIT_LIMIT:?}");
        next.unwrap_or_default()
    }

    /// Hands `down` to the open relay connection.
    fn down(&self, down: Down) {
        let open = self.server.relay.down.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = open.as_ref().map(|sender| sender.send(down));
        assert!(matches!(sent, Some(Ok(()))), "no relay connection is open");
    }
}
