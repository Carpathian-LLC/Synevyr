use std::net::IpAddr;
use std::time::Duration;

use synevyr_testkit::{Compression, FakeProvider, FakeSite, Page};

use super::{
    ACCEPT_TYPES, BadPort, BlockReason, FetchError, FetchLimits, FetchRequest, Fetched,
    MAX_REDIRECT_URL_BYTES, MAX_REDIRECTS, NetworkGuard, WebClient, fetch, status_note,
};
use crate::VERSION;

const HTML: &str = "text/html; charset=utf-8";
/// How deep the slow page nests `<div>`s. The parser's work per tag grows with depth, so
/// parsing all of it takes many seconds.
const SLOW_NESTING: usize = 60_000;
/// How long a fetch of the slow page runs before it's dropped: time for the page to arrive and
/// parsing to start.
const RUN_BEFORE_DROP: Duration = Duration::from_millis(300);
/// How soon the blocking thread must be free once the fetch is dropped. A parse left running
/// holds it for far longer.
const FREED_WITHIN: Duration = Duration::from_secs(5);
/// A fetch limit far longer than any test runs.
const NO_TIME_LIMIT: Duration = Duration::from_secs(3_600);
/// How long the made-up parameter in an overlong `Content-Type` is.
const LONG_PARAMETER: usize = 1_000;
/// The text limit the overlong `Content-Type` is read under.
const SHORT_TEXT: usize = 50;

fn client_with(guard: NetworkGuard, limits: FetchLimits) -> WebClient {
    WebClient::new(guard, limits).unwrap()
}

/// A client that may reach the fake site on loopback, and nothing else the strict guard
/// refuses.
fn local_client() -> WebClient {
    client_with(NetworkGuard::allowing_loopback(), FetchLimits::default())
}

/// A local client held to `limits`.
fn limited_client(limits: FetchLimits) -> WebClient {
    client_with(NetworkGuard::allowing_loopback(), limits)
}

async fn get(client: &WebClient, url: &str) -> Result<Fetched, FetchError> {
    fetch(client, &FetchRequest { url: url.to_owned(), max_bytes: None }).await
}

async fn site(pages: Vec<(&str, Page)>) -> FakeSite {
    FakeSite::start(pages).await.unwrap()
}

fn assert_blocked(result: Result<Fetched, FetchError>, address: &str, expected: BlockReason) {
    let error = result.unwrap_err();
    let FetchError::Blocked { address: found, reason, .. } = error else {
        panic!("expected a blocked address, got {error:?}");
    };
    assert_eq!(found, address.parse::<IpAddr>().unwrap());
    assert_eq!(reason, expected);
}

#[tokio::test]
async fn fetch_html_page_returns_its_title_and_readable_text() {
    let body = "<html><head><title>Field guide</title><script>track()</script></head><body>\
                <nav><a href=\"/\">Home</a></nav><h1>Birds</h1><p>See <a href=\"owls\">owls</a>.\
                </p><ul><li>Owl</li><li>Crow</li></ul></body></html>";
    let site = site(vec![("/guide/", Page::ok(HTML, body))]).await;
    let fetched = get(&local_client(), &site.url("/guide/")).await.unwrap();
    let owls = site.url("/guide/owls");
    assert_eq!(fetched.final_url, site.url("/guide/"));
    assert_eq!(fetched.status, 200);
    assert_eq!(fetched.content_type.as_deref(), Some(HTML));
    assert_eq!(fetched.title.as_deref(), Some("Field guide"));
    assert_eq!(fetched.text, format!("# Birds\n\nSee owls ({owls}).\n\n- Owl\n- Crow"));
    assert_eq!(fetched.description, None);
    assert!(!fetched.truncated);
    assert_eq!(fetched.bytes_read, body.len());
}

#[tokio::test]
async fn fetch_declared_charset_is_decoded() {
    let page = Page::ok("text/html; charset=windows-1252", b"<p>caf\xe9</p>".to_vec());
    let site = site(vec![("/latin", page)]).await;
    let fetched = get(&local_client(), &site.url("/latin")).await.unwrap();
    assert_eq!(fetched.text, "café");
}

#[tokio::test]
async fn fetch_json_passes_through_as_text() {
    let body = r#"{"birds": ["owl", "<crow>"]}"#;
    let site = site(vec![("/data.json", Page::ok("application/json", body))]).await;
    let fetched = get(&local_client(), &site.url("/data.json")).await.unwrap();
    assert_eq!(fetched.text, body);
    assert_eq!(fetched.title, None);
    assert_eq!(fetched.description, None);
}

#[tokio::test]
async fn fetch_binary_is_described_instead_of_read() {
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    let site = site(vec![("/logo.png", Page::ok("image/png", png))]).await;
    let fetched = get(&local_client(), &site.url("/logo.png")).await.unwrap();
    assert_eq!(fetched.text, "");
    assert_eq!(fetched.bytes_read, 16);
    let description = fetched.description.unwrap();
    assert!(description.starts_with("image/png, 16 bytes. This isn't text"), "{description}");
}

#[tokio::test]
async fn fetch_endless_body_stops_at_the_byte_limit() {
    let page = Page::Endless { content_type: "text/plain".to_owned() };
    let site = site(vec![("/endless", page)]).await;
    let client = limited_client(FetchLimits { response_bytes: 40_000, ..FetchLimits::default() });
    let fetched = get(&client, &site.url("/endless")).await.unwrap();
    assert_eq!(fetched.bytes_read, 40_000);
    assert_eq!(fetched.text.len(), 40_000);
    assert!(fetched.truncated);
}

fn compressed(compression: Compression, content_type: &str, body: &str) -> Page {
    let (content_type, body) = (content_type.to_owned(), body.as_bytes().to_vec());
    Page::Compressed { content_type, compression, body }
}

#[tokio::test]
async fn fetch_compressed_page_is_read_as_text() {
    let body =
        "<html><head><title>Owls</title></head><body><p>They hunt at night.</p></body></html>";
    for compression in [Compression::Gzip, Compression::Brotli] {
        let site = site(vec![("/owls", compressed(compression, HTML, body))]).await;
        let fetched = get(&local_client(), &site.url("/owls")).await.unwrap();
        assert_eq!(fetched.title.as_deref(), Some("Owls"), "{compression:?}");
        assert_eq!(fetched.text, "They hunt at night.", "{compression:?}");
        assert_eq!((fetched.bytes_read, fetched.truncated), (body.len(), false), "{compression:?}");
    }
}

#[tokio::test]
async fn fetch_asks_for_gzip_and_brotli() {
    let site = site(vec![("/", Page::ok("text/plain", "plain"))]).await;
    get(&local_client(), &site.url("/")).await.unwrap();
    let visit = site.visits().pop().unwrap();
    let accepted = visit.headers.get("accept-encoding").cloned().unwrap_or_default();
    let tokens: Vec<&str> = accepted.split(',').map(str::trim).collect();
    assert!(tokens.contains(&"gzip") && tokens.contains(&"br"), "{accepted:?}");
}

#[tokio::test]
async fn fetch_compressed_body_that_expands_past_the_limit_is_cut_at_the_limit() {
    // A megabyte of one letter compresses to a body far under the limit, so only counting the
    // decompressed bytes stops it.
    let body = "a".repeat(1_000_000);
    let limit = 40_000;
    for compression in [Compression::Gzip, Compression::Brotli] {
        let site = site(vec![("/bomb", compressed(compression, "text/plain", &body))]).await;
        let client =
            limited_client(FetchLimits { response_bytes: limit, ..FetchLimits::default() });
        let fetched = get(&client, &site.url("/bomb")).await.unwrap();
        assert_eq!((fetched.bytes_read, fetched.truncated), (limit, true), "{compression:?}");
        assert_eq!(fetched.text, body[..limit], "{compression:?}");
    }
}

#[tokio::test]
async fn fetch_max_bytes_is_held_to_the_smaller_limit() {
    let site = site(vec![("/text", Page::ok("text/plain", "a".repeat(100)))]).await;
    let request = FetchRequest { url: site.url("/text"), max_bytes: Some(10) };
    let fetched = fetch(&local_client(), &request).await.unwrap();
    assert_eq!((fetched.bytes_read, fetched.truncated), (10, true));

    let client = limited_client(FetchLimits { response_bytes: 20, ..FetchLimits::default() });
    let request = FetchRequest { url: site.url("/text"), max_bytes: Some(1_000) };
    let fetched = fetch(&client, &request).await.unwrap();
    assert_eq!((fetched.bytes_read, fetched.truncated), (20, true));
}

#[tokio::test]
async fn fetch_text_past_the_character_limit_is_cut() {
    let site = site(vec![("/text", Page::ok("text/plain; charset=utf-8", "ééééééé"))]).await;
    let client = limited_client(FetchLimits { text_chars: 5, ..FetchLimits::default() });
    let fetched = get(&client, &site.url("/text")).await.unwrap();
    assert_eq!(fetched.text, "ééééé");
    assert!(fetched.truncated);
    assert_eq!(fetched.bytes_read, 14);
}

#[tokio::test]
async fn fetch_title_past_the_character_limit_is_cut() {
    let body = "<html><head><title>ééééééé</title></head><body><p>Text</p></body></html>";
    let site = site(vec![("/titled", Page::ok(HTML, body))]).await;
    let client = limited_client(FetchLimits { text_chars: 5, ..FetchLimits::default() });
    let fetched = get(&client, &site.url("/titled")).await.unwrap();
    assert_eq!(fetched.title.as_deref(), Some("ééééé"));
    assert!(fetched.truncated);
}

#[tokio::test]
async fn fetch_redirects_are_followed_to_the_final_url() {
    let target = site(vec![("/new", Page::ok("text/plain", "moved here"))]).await;
    let start = site(vec![
        ("/old", Page::redirect("/middle")),
        ("/middle", Page::redirect(&target.url("/new"))),
    ])
    .await;
    let fetched = get(&local_client(), &start.url("/old")).await.unwrap();
    assert_eq!(fetched.final_url, target.url("/new"));
    assert_eq!(fetched.text, "moved here");
    let paths: Vec<String> = start.visits().into_iter().map(|v| v.path).collect();
    assert_eq!(paths, ["/old", "/middle"]);
}

#[tokio::test]
async fn fetch_redirects_up_to_the_limit_pass_and_one_more_fails() {
    let site = site(vec![
        ("/r0", Page::redirect("/r1")),
        ("/r1", Page::redirect("/r2")),
        ("/r2", Page::redirect("/end")),
        ("/end", Page::ok("text/plain", "end")),
    ])
    .await;
    let client = limited_client(FetchLimits { redirects: 3, ..FetchLimits::default() });
    assert_eq!(get(&client, &site.url("/r0")).await.unwrap().text, "end");

    let client = limited_client(FetchLimits { redirects: 2, ..FetchLimits::default() });
    let error = get(&client, &site.url("/r0")).await.unwrap_err();
    assert_eq!(error, FetchError::TooManyRedirects { limit: 2, last: site.url("/end") });
}

#[tokio::test]
async fn fetch_redirect_loop_stops_at_the_limit() {
    let site = site(vec![("/loop", Page::redirect("/loop"))]).await;
    let error = get(&local_client(), &site.url("/loop")).await.unwrap_err();
    assert!(matches!(error, FetchError::TooManyRedirects { limit: MAX_REDIRECTS, .. }));
    assert_eq!(site.visits().len(), MAX_REDIRECTS + 1);
}

#[tokio::test]
async fn fetch_redirect_to_a_blocked_address_is_refused() {
    let site = site(vec![
        ("/metadata", Page::redirect("http://169.254.169.254/latest/meta-data/")),
        ("/mapped", Page::redirect("http://[::ffff:10.0.0.1]/")),
        ("/file", Page::redirect("file:///etc/passwd")),
    ])
    .await;
    let client = local_client();
    assert_blocked(
        get(&client, &site.url("/metadata")).await,
        "169.254.169.254",
        BlockReason::LinkLocal,
    );
    assert_blocked(
        get(&client, &site.url("/mapped")).await,
        "::ffff:10.0.0.1",
        BlockReason::Private,
    );
    let error = get(&client, &site.url("/file")).await.unwrap_err();
    assert_eq!(error, FetchError::UnsupportedScheme { scheme: "file".to_owned() });
}

/// The refusal of a fetch to `127.0.0.1` on SMTP's port.
fn smtp_refusal() -> FetchError {
    let port = BadPort { number: 25, service: Some("smtp") };
    FetchError::BlockedPort { host: "127.0.0.1".to_owned(), port }
}

#[tokio::test]
async fn fetch_bad_port_is_refused() {
    assert_eq!(get(&local_client(), "http://127.0.0.1:25/").await.unwrap_err(), smtp_refusal());
}

#[tokio::test]
async fn fetch_redirect_to_a_bad_port_is_refused() {
    let site = site(vec![("/mail", Page::redirect("http://127.0.0.1:25/"))]).await;
    assert_eq!(get(&local_client(), &site.url("/mail")).await.unwrap_err(), smtp_refusal());
    assert_eq!(site.visits().len(), 1);
}

#[tokio::test]
async fn fetch_strict_guard_refuses_this_machine() {
    let site = site(vec![("/", Page::ok("text/plain", "local"))]).await;
    let client = client_with(NetworkGuard::STRICT, FetchLimits::default());
    let port = site.url("").rsplit(':').next().unwrap().to_owned();
    assert_blocked(get(&client, &site.url("/")).await, "127.0.0.1", BlockReason::Loopback);
    assert_blocked(
        get(&client, &format!("http://[::1]:{port}/")).await,
        "::1",
        BlockReason::Loopback,
    );
    // A name is refused by the client's resolver, before any connection.
    let error = get(&client, &format!("http://localhost:{port}/")).await.unwrap_err();
    let FetchError::Blocked { host, reason, .. } = &error else {
        panic!("expected a blocked address, got {error:?}");
    };
    assert_eq!((host.as_str(), *reason), ("localhost", BlockReason::Loopback));
    assert!(site.visits().is_empty());
}

#[tokio::test]
async fn fetch_other_schemes_and_bad_urls_are_refused() {
    let client = local_client();
    for (url, scheme) in [("file:///etc/passwd", "file"), ("ftp://example.com/x", "ftp")] {
        let error = get(&client, url).await.unwrap_err();
        assert_eq!(error, FetchError::UnsupportedScheme { scheme: scheme.to_owned() });
    }
    let error = get(&client, "example.com/page").await.unwrap_err();
    assert!(matches!(error, FetchError::InvalidUrl { .. }), "{error:?}");
}

#[tokio::test]
async fn fetch_credentials_in_the_url_are_refused() {
    let site = site(vec![("/", Page::ok("text/plain", "private"))]).await;
    let url = site.url("/").replace("http://", "http://user:secret@");
    assert_eq!(get(&local_client(), &url).await.unwrap_err(), FetchError::Credentials);
    assert!(site.visits().is_empty());
}

#[tokio::test]
async fn fetch_error_status_returns_the_page_with_its_code() {
    let site = site(vec![("/broken", Page::status(503)), ("/moved", Page::status(302))]).await;
    let client = local_client();
    let page = get(&client, &site.url("/missing")).await.unwrap();
    assert_eq!((page.final_url.as_str(), page.status), (site.url("/missing").as_str(), 404));
    assert_eq!(get(&client, &site.url("/broken")).await.unwrap().status, 503);
    let error = get(&client, &site.url("/moved")).await.unwrap_err();
    assert_eq!(error, FetchError::BadRedirect { url: site.url("/moved"), status: 302 });
    assert!(error.is_finding());
}

#[test]
fn status_note_says_what_an_error_status_means_and_nothing_for_a_success() {
    let note = status_note(404).unwrap();
    assert!(note.starts_with("The site answered 404 Not Found. The page isn't there"), "{note}");
    assert!(status_note(503).unwrap().contains("503 Service Unavailable. The site failed"));
    assert_eq!(status_note(200), None);
}

/// A closed port is refused on every OS, in the system's own words: "Connection refused" on
/// macOS and Linux, "actively refused it" on Windows.
#[tokio::test]
async fn fetch_closed_port_is_unreachable_naming_the_refusal() {
    let url = FakeProvider::closed_address().await.unwrap();
    let error = get(&local_client(), &url).await.unwrap_err();
    let FetchError::Unreachable { detail, .. } = &error else {
        panic!("expected an unreachable site, got {error:?}");
    };
    assert!(detail.contains("refused"), "{detail}");
}

/// The HTTP client says only "error decoding response body", and the cause under it says the
/// connection ended early.
#[tokio::test]
async fn fetch_body_cut_off_partway_is_interrupted_naming_why() {
    let page = Page::Interrupted { content_type: HTML.to_owned(), body: b"<p>Half".to_vec() };
    let site = site(vec![("/cut", page)]).await;
    let error = get(&local_client(), &site.url("/cut")).await.unwrap_err();
    let FetchError::Interrupted { url, detail } = &error else {
        panic!("expected an interrupted body, got {error:?}");
    };
    assert_eq!(url, &site.url("/cut"));
    assert!(detail.contains("end of file before message length reached"), "{detail}");
}

#[tokio::test(start_paused = true)]
async fn fetch_site_that_never_finishes_connecting_times_out_at_the_connect_limit() {
    // A TLS handshake with a site that speaks only plain HTTP never completes, and the
    // handshake is part of connecting.
    let site = site(vec![("/", Page::ok("text/plain", "plain"))]).await;
    let url = site.url("/").replace("http://", "https://");
    let connect = Duration::from_secs(1);
    let client = limited_client(FetchLimits { connect, ..FetchLimits::default() });
    let error = get(&client, &url).await.unwrap_err();
    assert_eq!(error, FetchError::Timeout { limit: connect });
}

#[tokio::test(start_paused = true)]
async fn fetch_silent_site_times_out_at_the_total_limit() {
    let site = site(vec![("/silent", Page::Silent)]).await;
    let total = Duration::from_secs(1);
    let client = limited_client(FetchLimits { total, ..FetchLimits::default() });
    let error = get(&client, &site.url("/silent")).await.unwrap_err();
    assert_eq!(error, FetchError::Timeout { limit: total });
}

#[test]
fn fetch_dropped_while_parsing_leaves_no_parse_running() {
    // One blocking thread, so the probe runs only once the parse has let go of it. The clock is
    // real, since a running blocking task holds paused time still.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    let freed = runtime.block_on(async {
        let site = site(vec![("/deep", Page::ok(HTML, "<div>".repeat(SLOW_NESTING)))]).await;
        // Only dropping the fetch can stop this parse, as a cancelled turn does.
        let client = limited_client(FetchLimits { total: NO_TIME_LIMIT, ..FetchLimits::default() });
        let fetched = tokio::time::timeout(RUN_BEFORE_DROP, get(&client, &site.url("/deep"))).await;
        assert!(fetched.is_err(), "the fetch finished before it was dropped");
        tokio::time::timeout(FREED_WITHIN, tokio::task::spawn_blocking(|| ())).await
    });
    // A parse left running would keep the runtime from dropping, so it's left behind.
    runtime.shutdown_background();
    assert!(freed.is_ok(), "the parse kept running after the fetch was dropped");
}

#[tokio::test]
async fn fetch_content_type_past_the_character_limit_is_cut() {
    let long = format!("text/plain; note={}", "a".repeat(LONG_PARAMETER));
    let binary = format!("image/{}", "a".repeat(LONG_PARAMETER));
    let site =
        site(vec![("/text", Page::ok(&long, "text")), ("/image", Page::ok(&binary, "\0"))]).await;
    let client = limited_client(FetchLimits { text_chars: SHORT_TEXT, ..FetchLimits::default() });
    let fetched = get(&client, &site.url("/text")).await.unwrap();
    assert_eq!(fetched.content_type.as_deref(), long.get(..SHORT_TEXT));
    assert!(fetched.truncated);
    // A description names the type, so it's held to the limit there too.
    let fetched = get(&client, &site.url("/image")).await.unwrap();
    let description = fetched.description.unwrap();
    assert!(
        description.starts_with(&format!("{}, 1 bytes", &binary[..SHORT_TEXT])),
        "{description}"
    );
}

#[tokio::test]
async fn fetch_redirect_to_an_address_past_the_length_limit_is_refused() {
    let target = site(vec![]).await;
    // An address on the target site exactly `length` bytes long.
    let address = |length: usize| {
        let root = target.url("/");
        format!("{root}{}", "a".repeat(length - root.len()))
    };
    let start = site(vec![
        ("/longest", Page::redirect(&address(MAX_REDIRECT_URL_BYTES))),
        ("/too-long", Page::redirect(&address(MAX_REDIRECT_URL_BYTES + 1))),
    ])
    .await;
    let client = local_client();
    // The longest address allowed is followed, to a page the target doesn't have.
    let page = get(&client, &start.url("/longest")).await.unwrap();
    assert_eq!((page.final_url, page.status), (address(MAX_REDIRECT_URL_BYTES), 404));
    let error = get(&client, &start.url("/too-long")).await.unwrap_err();
    assert_eq!(error, FetchError::BadRedirect { url: start.url("/too-long"), status: 302 });
}

#[tokio::test]
async fn fetch_sends_no_cookies_referer_or_credentials() {
    let site = site(vec![
        ("/login", Page::redirect("/home").with_header("set-cookie", "session=abc; Path=/")),
        ("/home", Page::ok("text/plain", "home")),
    ])
    .await;
    let client = local_client();
    get(&client, &site.url("/login")).await.unwrap();
    get(&client, &site.url("/home")).await.unwrap();
    let visits = site.visits();
    assert_eq!(visits.len(), 3);
    for visit in &visits {
        assert_eq!(visit.headers.get("user-agent"), Some(&format!("Synevyr/{VERSION}")));
        assert_eq!(visit.headers.get("accept").map(String::as_str), Some(ACCEPT_TYPES));
        for header in ["cookie", "referer", "authorization", "proxy-authorization"] {
            assert!(!visit.headers.contains_key(header), "{} sent {header}", visit.path);
        }
    }
}
