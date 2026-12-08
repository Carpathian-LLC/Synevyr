use std::time::{Duration, Instant};

use dom_query::Document;
use reqwest::Url;

use super::{MAX_CHAR_BYTES, Page, read_html, write_text};
use crate::tools::web_fetch::MAX_TEXT_CHARS;
use crate::tools::web_fetch::stop::Stop;

/// How deep the nesting test goes: far past what a recursive walk survives on a test thread's
/// stack.
const DEEP_NESTING: usize = 50_000;
/// How deep the deadline test nests `<div>`s: deep enough that parsing it all takes seconds.
const SLOW_NESTING: usize = 20_000;
/// How long the deadline test gives the parser.
const SHORT_DEADLINE: Duration = Duration::from_millis(50);
/// How long the expanding page's `<base href>` path is.
const LONG_PATH: usize = 10_000;
/// How many links the expanding page holds: written in full against its long base, about
/// 20 MB of text.
const MANY_LINKS: usize = 2_000;
/// The text limit the expanding page is read under.
const SMALL_LIMIT: usize = 1_000;

fn page_url() -> Url {
    Url::parse("https://site.test/docs/page").unwrap()
}

fn read(html: &str) -> Page {
    read_html(html, &page_url(), &Stop::at(None), MAX_TEXT_CHARS)
}

fn text_of(html: &str) -> String {
    read(html).text
}

fn nested(tag: &str, depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", format!("<{tag}>").repeat(depth), format!("</{tag}>").repeat(depth))
}

#[test]
fn read_html_headings_and_paragraphs_keep_reading_order() {
    let html = "<html><head><title> The \n Guide </title></head><body>\
                <h1>Start</h1><p>First   paragraph\n continues.</p>\
                <h2>Next</h2><p>Second.</p></body></html>";
    let page = read(html);
    assert_eq!(page.title.as_deref(), Some("The Guide"));
    assert_eq!(page.text, "# Start\n\nFirst paragraph continues.\n\n## Next\n\nSecond.");
    assert!(!page.is_partial);
}

#[test]
fn read_html_without_title_has_none() {
    assert_eq!(read("<p>Text</p>").title, None);
}

#[test]
fn read_html_page_longer_than_a_parse_piece_reads_whole() {
    // Pieces split words, tags and multibyte characters; the text must not show the seams.
    let paragraph = "<p>Ünïcödé &amp; <a href=\"/x\">link</a></p>";
    let html = paragraph.repeat(2_000);
    let expected = vec!["Ünïcödé & link (https://site.test/x)"; 2_000].join("\n\n");
    assert_eq!(text_of(&html), expected);
}

#[test]
fn read_html_inline_elements_join_their_words() {
    assert_eq!(text_of("<p>bold <b>word</b>s and<i> italic</i></p>"), "bold words and italic");
    assert_eq!(text_of("<p>one<br>two</p>"), "one\ntwo");
}

#[test]
fn read_html_lists_are_marked_and_nested() {
    let html = "<ul><li>One</li><li>Two<ul><li>Inner</li></ul></li></ul>\
                <ol start=\"3\"><li>Three</li><li>Four</li></ol>";
    assert_eq!(text_of(html), "- One\n- Two\n  - Inner\n\n3. Three\n4. Four");
}

#[test]
fn read_html_links_are_written_with_absolute_targets() {
    let html = "<p>Read <a href=\"/guide\">the guide</a>, <a href=\"other.html\">this</a>, \
                <a href=\"https://x.test/\">https://x.test/</a> and <a href=\"#top\">top</a>.</p>\
                <p><a href=\"mailto:a@b.test\"></a> <a href=\"javascript:go()\">run</a></p>";
    let expected = "Read the guide (https://site.test/guide), \
                    this (https://site.test/docs/other.html), https://x.test/ and top.\n\n\
                    mailto:a@b.test run";
    assert_eq!(text_of(html), expected);
}

#[test]
fn read_html_nested_links_each_close_with_their_own_target() {
    let html = "<p><a href=\"/outer\">out <a href=\"/inner\">in</a></a></p>\
                <div><a href=\"/a\">a <b><a href=\"/b\">b</a></b> tail</a></div>";
    let expected = "out (https://site.test/outer) in (https://site.test/inner)\n\n\
                    a (https://site.test/a) b (https://site.test/b) tail";
    assert_eq!(text_of(html), expected);
}

#[test]
fn read_html_base_element_sets_where_links_resolve() {
    let html = "<html><head><base href=\"https://cdn.test/root/\"></head>\
                <body><a href=\"file.html\">File</a></body></html>";
    assert_eq!(text_of(html), "File (https://cdn.test/root/file.html)");
}

#[test]
fn read_html_scripts_navigation_and_hidden_elements_are_dropped() {
    let html = "<body><nav><a href=\"/\">Home</a></nav><script>var x = 1;</script>\
                <style>p { color: red }</style><p>Kept</p><div hidden>Gone</div>\
                <p aria-hidden=\"true\">Gone</p><p style=\"display: none\">Gone</p>\
                <p style=\"VISIBILITY:hidden\">Gone</p><div role=\"navigation\">Gone</div>\
                <noscript>Gone</noscript><template>Gone</template><dialog>Gone</dialog>\
                <dialog open>Shown</dialog><button>Gone</button></body>";
    assert_eq!(text_of(html), "Kept\n\nShown");
}

#[test]
fn read_html_table_rows_put_cells_on_one_line() {
    let html = "<table><tr><th>Name</th><th>Role</th></tr>\
                <tr><td>Ana</td><td><p>Lead</p></td></tr></table><p>After</p>";
    assert_eq!(text_of(html), "Name | Role\nAna | Lead\n\nAfter");
}

#[test]
fn read_html_preformatted_text_keeps_its_layout() {
    let html = "<p>Code:</p><pre>fn main() {\n    x();\n}</pre><p>After</p>";
    assert_eq!(text_of(html), "Code:\n\nfn main() {\n    x();\n}\n\nAfter");
}

#[test]
fn read_html_deep_nesting_is_read_without_overflowing() {
    // Inline elements, which the parser nests quickly at any depth.
    assert_eq!(text_of(&nested("span", DEEP_NESTING, "deep")), "deep");
}

#[test]
fn read_html_past_its_deadline_stops_parsing() {
    let url = page_url();
    let now = Stop::at(Some(Instant::now()));
    let page = read_html("<p>Never parsed</p>", &url, &now, MAX_TEXT_CHARS);
    assert_eq!((page.text.as_str(), page.is_partial), ("", true));

    // Nested blocks cost the parser more at every level, so this would take seconds in full.
    let soon = Stop::at(Instant::now().checked_add(SHORT_DEADLINE));
    let page = read_html(&nested("div", SLOW_NESTING, "deep"), &url, &soon, MAX_TEXT_CHARS);
    assert!(page.is_partial);
    assert!(!page.text.contains("deep"), "{}", page.text);
}

#[test]
fn write_text_at_a_stop_that_has_come_writes_nothing() {
    let document = Document::from("<p>Parsed before the stop came</p>");
    let now = Stop::at(Some(Instant::now()));
    assert_eq!(write_text(&document, &page_url(), &now, MAX_TEXT_CHARS), (String::new(), true));
}

#[test]
fn read_html_text_that_grows_as_it_is_written_stops_at_the_limit() {
    // Each relative link is written out against the long base, so a small page would otherwise
    // grow without bound while it's written, long before the text is cut to its limit.
    let base = format!("<base href=\"https://site.test/{}/\">", "a".repeat(LONG_PATH));
    let html = format!("{base}{}", "<a href=\"x\">y</a>".repeat(MANY_LINKS));
    let page = read_html(&html, &page_url(), &Stop::at(None), SMALL_LIMIT);
    assert!(page.is_partial);
    // Writing stops at the first link past the limit.
    let most = SMALL_LIMIT * MAX_CHAR_BYTES + 2 * LONG_PATH;
    assert!(page.text.len() < most, "{} bytes", page.text.len());
}
