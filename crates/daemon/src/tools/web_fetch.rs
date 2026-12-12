//! Fetching a web page for a model and turning it into text it can read.
//!
//! A fetch is a plain `GET` with a User-Agent naming Synevyr and its version, and nothing
//! else about the user: the client keeps no cookies, sends no credentials and no `Referer`,
//! and ignores system proxies, since a proxy would resolve the host out of the guard's reach.
//! It accepts gzip and brotli bodies and decodes them as they arrive, so the size limit counts
//! the decoded bytes. Redirects are followed here, one hop at a time, so every hop's scheme,
//! port and address pass the same checks as the first request. [`NetworkGuard`] decides which
//! addresses a fetch may reach, and [`FetchLimits`] bounds its time and size.

mod content;
mod error;
mod guard;
mod html;
mod port;
mod stop;

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_TYPE, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};

pub use error::{FetchError, status_note};
pub use guard::{BlockReason, NetworkGuard};
pub use port::BadPort;

use crate::VERSION;
use crate::cut::cap_chars;
use crate::error::{chain, http_cause, innermost};
use stop::Stop;

/// How long to wait for a site to accept a connection, the same as for an AI provider.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one fetch may take from the first connection to the last byte, redirects
/// included, so a slow site can't hold a model's turn open.
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
/// How many redirects a fetch follows, the same as reqwest's own default policy.
pub const MAX_REDIRECTS: usize = 10;
/// The most body bytes a fetch reads, counted after decompression: room for a long article
/// with its markup, while one fetch can't fill memory.
pub const MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;
/// The most characters of text a fetch returns, and of its title and content type, so one page
/// can't fill a model's context.
pub const MAX_TEXT_CHARS: usize = 100_000;
/// What a fetch prefers: HTML, then plain text, then anything.
const ACCEPT_TYPES: &str = "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.8";
/// The longest address in bytes a redirect may lead to, the least RFC 9110 section 4.1
/// recommends every party support. Without a limit a site could send one as long as its
/// headers allow, carried into the fetched page or the error the model reads.
const MAX_REDIRECT_URL_BYTES: usize = 8_000;

/// The limits every fetch through a [`WebClient`] runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchLimits {
    /// How long to wait for a site to accept a connection.
    pub connect: Duration,
    /// How long the whole fetch may take.
    pub total: Duration,
    /// How many redirects to follow.
    pub redirects: usize,
    /// The most body bytes to read, after decompression.
    pub response_bytes: usize,
    /// The most characters of text to return, and of the title and content type.
    pub text_chars: usize,
}

impl Default for FetchLimits {
    fn default() -> Self {
        Self {
            connect: CONNECT_TIMEOUT,
            total: TOTAL_TIMEOUT,
            redirects: MAX_REDIRECTS,
            response_bytes: MAX_RESPONSE_BYTES,
            text_chars: MAX_TEXT_CHARS,
        }
    }
}

/// One page to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchRequest {
    /// An absolute `http` or `https` URL.
    pub url: String,
    /// A smaller body limit, for a caller that needs only the start of a page. A larger value
    /// is held to the client's [`FetchLimits::response_bytes`].
    pub max_bytes: Option<usize>,
}

/// A fetched page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// Where the page was found, after every redirect.
    pub final_url: String,
    /// The HTTP status the site answered with, which may be an error such as 404, with the
    /// text of the page it sent.
    pub status: u16,
    /// The `Content-Type` the site sent, if any, cut to [`FetchLimits::text_chars`].
    pub content_type: Option<String>,
    /// The page's `<title>`, for HTML that has one.
    pub title: Option<String>,
    /// The readable text. Empty when the content isn't text.
    pub text: String,
    /// What the content was when it isn't text, such as an image, with its type and size.
    pub description: Option<String>,
    /// Whether the body, its reading, the text, the title or the content type was cut short at
    /// a limit.
    pub truncated: bool,
    /// How many body bytes were read, after decompression.
    pub bytes_read: usize,
}

/// The HTTP client fetches go through, with the guard and limits they run under. Build one and
/// share it, so connections are reused.
#[derive(Debug, Clone)]
pub struct WebClient {
    http: Client,
    guard: NetworkGuard,
    limits: FetchLimits,
}

impl WebClient {
    /// A client that refuses every address `guard` blocks and holds each fetch to `limits`.
    ///
    /// # Errors
    ///
    /// Fails only when the TLS backend can't initialize.
    pub fn new(guard: NetworkGuard, limits: FetchLimits) -> Result<Self, FetchError> {
        let http = Client::builder()
            .user_agent(format!("Synevyr/{VERSION}"))
            .connect_timeout(limits.connect)
            // Some sites compress whatever was asked for; these decode as the body streams in.
            .gzip(true)
            .brotli(true)
            .redirect(Policy::none())
            .referer(false)
            .no_proxy()
            .dns_resolver(guard::GuardedResolver::new(guard))
            .build()
            .map_err(|e| FetchError::Client(http_cause(e)))?;
        Ok(Self { http, guard, limits })
    }
}

/// Fetches `request.url`, following redirects, and returns its readable text: HTML turned
/// into text, text formats as sent, and a description for anything else. A page the site sends
/// with an error status, such as 404, is returned the same way with that status. Dropping the
/// future closes the connection and stops reading the page.
///
/// # Errors
///
/// Fails when the URL isn't an absolute `http` or `https` URL, carries credentials, or leads
/// to an address the guard blocks; when the site can't be found or reached, or redirects too
/// many times; and when the fetch runs past its time limit.
pub async fn fetch(client: &WebClient, request: &FetchRequest) -> Result<Fetched, FetchError> {
    let limit = client.limits.total;
    // Reading runs on a thread the timeout can't stop, so it stops itself at the same moment.
    let deadline = Instant::now().checked_add(limit);
    tokio::time::timeout(limit, fetch_page(client, request, deadline))
        .await
        .map_err(|_| FetchError::Timeout { limit })?
}

async fn fetch_page(
    client: &WebClient,
    request: &FetchRequest,
    deadline: Option<Instant>,
) -> Result<Fetched, FetchError> {
    let mut url = Url::parse(request.url.trim())
        .map_err(|e| FetchError::InvalidUrl { url: request.url.clone(), reason: e.to_string() })?;
    let mut redirects = 0;
    loop {
        let response = send_hop(client, &url).await?;
        let Some(next) = redirect_of(&url, &response)? else {
            return read_page(client, request, response, deadline).await;
        };
        redirects += 1;
        if redirects > client.limits.redirects {
            let limit = client.limits.redirects;
            return Err(FetchError::TooManyRedirects { limit, last: next.to_string() });
        }
        url = next;
    }
}

/// Sends one request of a fetch, the first or a redirect, after checking where it goes.
async fn send_hop(client: &WebClient, url: &Url) -> Result<Response, FetchError> {
    check_target(client.guard, url)?;
    client
        .http
        .get(url.clone())
        .header(ACCEPT, ACCEPT_TYPES)
        .send()
        .await
        .map_err(|e| send_failed(&e, url, client.limits.connect))
}

/// Refuses a URL no fetch may send: another scheme, credentials in the URL, a host that's an
/// address the guard blocks, or a port browsers refuse.
fn check_target(guard: NetworkGuard, url: &Url) -> Result<(), FetchError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(FetchError::UnsupportedScheme { scheme: url.scheme().to_owned() });
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(FetchError::Credentials);
    }
    guard::check_url_host(guard, url)?;
    port::check_url_port(url)
}

fn send_failed(error: &reqwest::Error, url: &Url, connect: Duration) -> FetchError {
    // The resolver's own refusal, carried up through the client's error.
    if let Some(refusal) = chain(error).find_map(|e| e.downcast_ref::<FetchError>()) {
        return refusal.clone();
    }
    if error.is_timeout() {
        return FetchError::Timeout { limit: connect };
    }
    FetchError::Unreachable { url: url.to_string(), detail: innermost(error) }
}

/// Where a redirect points, or `None` when `response` is the page itself, an error page
/// included.
fn redirect_of(url: &Url, response: &Response) -> Result<Option<Url>, FetchError> {
    let status = response.status();
    if !status.is_redirection() {
        return Ok(None);
    }
    let bad = || FetchError::BadRedirect { url: url.to_string(), status: status.as_u16() };
    let location = response.headers().get(LOCATION).ok_or_else(bad)?;
    let location = location.to_str().map_err(|_| bad())?;
    let next = url.join(location).map_err(|_| bad())?;
    if next.as_str().len() > MAX_REDIRECT_URL_BYTES {
        return Err(bad());
    }
    Ok(Some(next))
}

/// A final response as it arrived, before its body is read as text.
struct Received {
    final_url: Url,
    status: u16,
    content_type: Option<String>,
    body: Vec<u8>,
    is_partial: bool,
}

async fn read_page(
    client: &WebClient,
    request: &FetchRequest,
    response: Response,
    deadline: Option<Instant>,
) -> Result<Fetched, FetchError> {
    let final_url = response.url().clone();
    let status = response.status().as_u16();
    let content_type =
        response.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let cap = request.max_bytes.unwrap_or(usize::MAX).min(client.limits.response_bytes);
    let (body, is_partial) = read_capped(response, cap).await?;
    let received = Received { final_url, status, content_type, body, is_partial };
    let url = received.final_url.to_string();
    let text_chars = client.limits.text_chars;
    let stop = Stop::at(deadline);
    // Dropping this future, at the timeout or when the caller gives up, stops the reading too.
    let _stop_on_drop = stop.cancel_on_drop();
    // Parsing a large page is CPU work, kept off the async threads.
    tokio::task::spawn_blocking(move || into_fetched(received, text_chars, &stop))
        .await
        .map_err(|_| FetchError::Unreadable { url })
}

/// The body up to `cap` bytes, and whether the site sent more. The stream yields decompressed
/// bytes in small pieces, so a compressed body that expands without end stops here at `cap`.
async fn read_capped(response: Response, cap: usize) -> Result<(Vec<u8>, bool), FetchError> {
    let url = response.url().to_string();
    let mut stream = response.bytes_stream();
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk
            .map_err(|e| FetchError::Interrupted { url: url.clone(), detail: innermost(&e) })?;
        let room = cap.saturating_sub(body.len());
        if chunk.len() > room {
            body.extend_from_slice(chunk.get(..room).unwrap_or_default());
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

fn into_fetched(received: Received, text_chars: usize, stop: &Stop) -> Fetched {
    let Received { final_url, status, content_type, body, is_partial } = received;
    let bytes_read = body.len();
    // Read with the whole header, whose charset can come after a long parameter.
    let read = content::read_body(&body, content_type.as_deref(), &final_url, stop, text_chars);
    // A site can send a header as long as it likes, so it's returned no longer than the title.
    let (content_type, is_type_cut) = cap_some(content_type, text_chars);
    let (title, text, description, is_cut) = if let Some(page) = read {
        let (text, is_text_cut) = cap_chars(page.text, text_chars);
        let (title, is_title_cut) = cap_some(page.title, text_chars);
        (title, text, None, is_text_cut || is_title_cut || page.is_partial)
    } else {
        let description = content::describe(content_type.as_deref(), bytes_read, is_partial);
        (None, String::new(), Some(description), false)
    };
    Fetched {
        final_url: final_url.to_string(),
        status,
        content_type,
        title,
        text,
        description,
        truncated: is_partial || is_cut || is_type_cut,
        bytes_read,
    }
}

/// [`cap_chars`] for text that may be missing.
fn cap_some(text: Option<String>, limit: usize) -> (Option<String>, bool) {
    text.map_or((None, false), |text| {
        let (text, is_cut) = cap_chars(text, limit);
        (Some(text), is_cut)
    })
}
