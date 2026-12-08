//! A website on loopback with the pages a test gives it, for testing a web fetch without the
//! network.

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::sync::{Arc, Mutex, PoisonError};

use brotli::enc::BrotliEncoderParams;
use flate2::write::GzEncoder;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::http;

/// What a page answers when all is well.
const OK_STATUS: u16 = 200;
/// What a redirect answers: `302 Found`.
const REDIRECT_STATUS: u16 = 302;
/// What the site answers for a path it has no page for.
const MISSING_STATUS: u16 = 404;
/// How much an endless page sends at a time.
const ENDLESS_CHUNK: usize = 16 * 1024;
/// The byte an endless page repeats: plain text, so any content type can read it.
const ENDLESS_BYTE: u8 = b'a';
/// How many more bytes an interrupted page promises than it sends.
const MISSING_BYTES: usize = 1024;

/// How the site answers a request for one path.
#[derive(Debug, Clone)]
pub enum Page {
    /// Answers with this status, these headers and this body, then closes the connection.
    Complete {
        /// The HTTP status.
        status: u16,
        /// Header names and values, in the order they're sent.
        headers: Vec<(String, String)>,
        /// The body, sent with its length.
        body: Vec<u8>,
    },
    /// Answers `200` with this content type and sends bytes until the client hangs up.
    Endless {
        /// The `Content-Type` to send.
        content_type: String,
    },
    /// Reads the request and never answers, as a site that stops responding does.
    Silent,
    /// Answers `200` with a length longer than `body`, sends `body` and closes the connection,
    /// as a site that drops partway through a page does.
    Interrupted {
        /// The `Content-Type` to send.
        content_type: String,
        /// The bytes sent before the connection closes.
        body: Vec<u8>,
    },
    /// Answers `200` with `body` compressed, whatever the client asked for, as a site that
    /// always compresses does.
    Compressed {
        /// The `Content-Type` to send.
        content_type: String,
        /// How the body is compressed, which the `Content-Encoding` names.
        compression: Compression,
        /// The body before it's compressed.
        body: Vec<u8>,
    },
}

/// A compression a [`Page::Compressed`] is sent with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// gzip (RFC 1952), sent as `Content-Encoding: gzip`.
    Gzip,
    /// Brotli (RFC 7932), sent as `Content-Encoding: br`.
    Brotli,
}

impl Page {
    /// A `200` page of `content_type`.
    #[must_use]
    pub fn ok(content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        let headers = vec![header("content-type", content_type)];
        Self::Complete { status: OK_STATUS, headers, body: body.into() }
    }

    /// A `302` redirect to `location`, which may be relative.
    #[must_use]
    pub fn redirect(location: &str) -> Self {
        Self::status(REDIRECT_STATUS).with_header("location", location)
    }

    /// An empty answer with `status`.
    #[must_use]
    pub fn status(status: u16) -> Self {
        Self::Complete { status, headers: Vec::new(), body: Vec::new() }
    }

    /// This page with one more header. Only a complete page has headers to add to.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        if let Self::Complete { headers, .. } = &mut self {
            headers.push(header(name, value));
        }
        self
    }
}

/// One request the site received.
#[derive(Debug, Clone)]
pub struct Visit {
    /// The path and query.
    pub path: String,
    /// Every header, names lowercased.
    pub headers: HashMap<String, String>,
}

struct Site {
    pages: HashMap<String, Page>,
    visits: Mutex<Vec<Visit>>,
}

/// A running fake website. It stops when dropped.
pub struct FakeSite {
    address: String,
    site: Arc<Site>,
    task: JoinHandle<()>,
}

impl FakeSite {
    /// Starts a site that serves each page under its path, such as `/article`, and answers
    /// `404` for any other path.
    ///
    /// # Errors
    ///
    /// Fails when no loopback port can be bound.
    pub async fn start(pages: Vec<(&str, Page)>) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let pages = pages.into_iter().map(|(path, page)| (path.to_owned(), page)).collect();
        let site = Arc::new(Site { pages, visits: Mutex::default() });
        let serving = Arc::clone(&site);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, Arc::clone(&serving)));
            }
        });
        Ok(Self { address, site, task })
    }

    /// The full URL of `path` on this site, such as `http://127.0.0.1:52100/article`.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.address)
    }

    /// Every request received so far, oldest first.
    #[must_use]
    pub fn visits(&self) -> Vec<Visit> {
        self.site.visits.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for FakeSite {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(mut stream: TcpStream, site: Arc<Site>) {
    let Ok(Some(request)) = http::read_request(&mut stream).await else {
        return;
    };
    let page = site.pages.get(&request.path).cloned();
    let visit = Visit { path: request.path, headers: request.headers };
    site.visits.lock().unwrap_or_else(PoisonError::into_inner).push(visit);
    // A failed write means the client left, which the test sees in what it fetched.
    let _ = answer(&mut stream, page.unwrap_or_else(|| Page::status(MISSING_STATUS))).await;
}

async fn answer(stream: &mut TcpStream, page: Page) -> io::Result<()> {
    match page {
        Page::Complete { status, headers, body } => {
            http::respond_with(stream, status, &headers, &body).await
        }
        Page::Endless { content_type } => {
            http::write_head(stream, OK_STATUS, &[header("content-type", &content_type)]).await?;
            let chunk = vec![ENDLESS_BYTE; ENDLESS_CHUNK];
            // Ends when a write fails because the client hung up.
            loop {
                stream.write_all(&chunk).await?;
            }
        }
        Page::Silent => {
            let mut byte = [0_u8; 1];
            // The client sends nothing more, so a read ends only when it hangs up.
            stream.read(&mut byte).await.map(drop)
        }
        Page::Interrupted { content_type, body } => {
            let length = body.len().saturating_add(MISSING_BYTES).to_string();
            let headers =
                [header("content-type", &content_type), header("content-length", &length)];
            http::write_head(stream, OK_STATUS, &headers).await?;
            stream.write_all(&body).await?;
            stream.shutdown().await
        }
        Page::Compressed { content_type, compression, body } => {
            let (token, compressed) = compress(compression, &body)?;
            let headers =
                [header("content-type", &content_type), header("content-encoding", token)];
            http::respond_with(stream, OK_STATUS, &headers, &compressed).await
        }
    }
}

/// `body` compressed with `compression`, and the `Content-Encoding` token that names it.
fn compress(compression: Compression, body: &[u8]) -> io::Result<(&'static str, Vec<u8>)> {
    match compression {
        Compression::Gzip => {
            let mut encoder = GzEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(body)?;
            Ok(("gzip", encoder.finish()?))
        }
        Compression::Brotli => {
            let mut compressed = Vec::new();
            brotli::BrotliCompress(&mut &*body, &mut compressed, &BrotliEncoderParams::default())?;
            Ok(("br", compressed))
        }
    }
}

fn header(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}
