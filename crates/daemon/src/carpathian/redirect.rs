//! The loopback redirect (RFC 8252 section 7.3): a listener on `127.0.0.1` at a port the OS
//! picks, where the browser lands after the person signs in, and which takes exactly one
//! request carrying the sign-in's `state`.

use std::net::Ipv4Addr;
use std::time::Duration;

use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::CarpathianError;
use crate::secrets::Secret;

/// The path Carpathian redirects to.
const CALLBACK: &str = "/callback";

/// The most a redirect request's head may hold.
const MAX_HEAD: usize = 8 * 1024;

/// How long one connection may take to send its request, so a stray connection can't hold
/// the listener.
const HEAD_LIMIT: Duration = Duration::from_secs(10);

/// The longest error code a failed sign-in repeats.
const MAX_ERROR_CODE: usize = 64;

/// What the browser shows once the sign-in is over.
const DONE_PAGE: &str = "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
                         <title>Synevyr</title></head><body><p>You can close this tab and go \
                         back to Synevyr.</p></body></html>";

/// The listener a sign-in's redirect lands on.
pub struct Redirect {
    listener: TcpListener,
    uri: String,
}

impl Redirect {
    /// Binds a listener on `127.0.0.1` at a port the OS picks.
    ///
    /// # Errors
    ///
    /// Fails when the OS refuses the listener.
    pub async fn bind() -> Result<Self, CarpathianError> {
        let bound = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
        let listener = bound.map_err(|error| local(&error))?;
        let port = listener.local_addr().map_err(|error| local(&error))?.port();
        Ok(Self { listener, uri: format!("http://127.0.0.1:{port}{CALLBACK}") })
    }

    /// The redirect URI, the same string in the authorization request and the exchange.
    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Waits for the one request whose `state` matches, then closes the listener. A request
    /// with another path or another `state` is answered with a 404 or a 400 and ignored.
    /// `issuer`, when given, must match the request's `iss` (RFC 9207).
    ///
    /// # Errors
    ///
    /// Fails when Carpathian sent an `error`, no code, or another issuer, or the listener
    /// fails.
    pub async fn code(self, state: &str, issuer: Option<&str>) -> Result<Secret, CarpathianError> {
        loop {
            let (stream, _) = self.listener.accept().await.map_err(|error| local(&error))?;
            let answer = tokio::time::timeout(HEAD_LIMIT, answer(stream, state, issuer)).await;
            if let Ok(Some(outcome)) = answer {
                return outcome;
            }
        }
    }
}

/// Reads one request from `stream` and answers it. `None` when it isn't the redirect this
/// sign-in waits for.
async fn answer(
    mut stream: TcpStream,
    state: &str,
    issuer: Option<&str>,
) -> Option<Result<Secret, CarpathianError>> {
    let target = request_target(&mut stream).await?;
    let url = Url::parse("http://127.0.0.1").and_then(|base| base.join(&target)).ok();
    let Some(url) = url.filter(|url| url.path() == CALLBACK) else {
        respond(&mut stream, "404 Not Found", "").await;
        return None;
    };
    let param = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, v)| v);
    if param("state").as_deref() != Some(state) {
        respond(&mut stream, "400 Bad Request", "").await;
        return None;
    }
    respond(&mut stream, "200 OK", DONE_PAGE).await;
    if issuer.is_some_and(|issuer| param("iss").as_deref() != Some(issuer)) {
        return Some(Err(signed("the redirect came from another issuer")));
    }
    if let Some(error) = param("error") {
        let code = error.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_');
        let code: String = code.take(MAX_ERROR_CODE).collect();
        return Some(Err(signed(&format!("Carpathian ended the sign-in with {code}"))));
    }
    let code = param("code").filter(|code| !code.is_empty());
    Some(code.map(|code| Secret::new(code.into_owned())).ok_or_else(|| signed("no code came")))
}

/// The request target of a `GET` on `stream`, or `None` for anything else.
async fn request_target(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).await.ok().filter(|&read| read > 0)?;
        head.extend_from_slice(buffer.get(..read)?);
        if head.len() > MAX_HEAD {
            return None;
        }
    }
    let line = String::from_utf8_lossy(&head);
    let mut parts = line.lines().next()?.split(' ');
    if parts.next()? != "GET" {
        return None;
    }
    parts.next().map(str::to_owned)
}

/// Writes a response with `status` and an HTML `body`, then closes. A browser that already
/// left needs no answer, so a failed write is dropped.
async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// A sign-in that ended without a code, saying `why`.
fn signed(why: &str) -> CarpathianError {
    CarpathianError::SignIn(format!("The sign-in didn't finish: {why}."))
}

/// The OS refused the listener or a connection.
fn local(error: &std::io::Error) -> CarpathianError {
    CarpathianError::Local(format!("Synevyr couldn't listen for the sign-in: {error}"))
}
