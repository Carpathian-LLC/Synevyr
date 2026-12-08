use reqwest::Url;

use super::{describe, read_body};
use crate::tools::web_fetch::MAX_TEXT_CHARS;
use crate::tools::web_fetch::stop::Stop;

fn page_url() -> Url {
    Url::parse("https://site.test/docs/page").unwrap()
}

fn read(body: &[u8], content_type: Option<&str>) -> Option<super::Page> {
    read_body(body, content_type, &page_url(), &Stop::at(None), MAX_TEXT_CHARS)
}

fn text_of(body: &[u8], content_type: Option<&str>) -> Option<String> {
    read(body, content_type).map(|page| page.text)
}

#[test]
fn read_body_html_becomes_text_with_its_title() {
    let html = b"<html><head><title>Guide</title></head><body><p>Hello</p></body></html>";
    let page = read(html, Some("text/html; charset=utf-8")).unwrap();
    assert_eq!(page.title.as_deref(), Some("Guide"));
    assert_eq!(page.text, "Hello");
}

#[test]
fn read_body_text_formats_pass_through() {
    let json = br#"{"name": "<b>kept</b>"}"#;
    for content_type in [
        "application/json",
        "application/ld+json",
        "application/xml",
        "text/csv",
        "text/markdown; charset=utf-8",
        "Text/Plain",
    ] {
        let text = text_of(json, Some(content_type));
        assert_eq!(text.as_deref(), Some(r#"{"name": "<b>kept</b>"}"#), "{content_type}");
    }
}

#[test]
fn read_body_binary_types_are_not_read() {
    for content_type in ["image/png", "application/pdf", "application/octet-stream"] {
        assert_eq!(text_of(b"%PDF-1.7 text-like bytes", Some(content_type)), None);
    }
}

#[test]
fn read_body_header_charset_decodes_the_body() {
    // "café" in windows-1252.
    let body = b"caf\xe9";
    assert_eq!(text_of(body, Some("text/plain; charset=windows-1252")).as_deref(), Some("café"));
    assert_eq!(text_of(body, Some("text/plain; Charset=\"ISO-8859-1\"")).as_deref(), Some("café"));
}

#[test]
fn read_body_meta_charset_decodes_html() {
    let short = b"<html><head><meta charset=\"windows-1252\"></head><body>caf\xe9</body></html>";
    let long = b"<html><head><meta http-equiv=\"Content-Type\" \
                 content=\"text/html; charset=iso-8859-1\"></head><body>caf\xe9</body></html>";
    assert_eq!(text_of(short, Some("text/html")).as_deref(), Some("café"));
    assert_eq!(text_of(long, Some("text/html")).as_deref(), Some("café"));
}

#[test]
fn read_body_meta_utf16_or_replacement_label_reads_as_utf8() {
    // A `<meta>` readable as ASCII means the page isn't UTF-16, so the HTML standard reads it
    // as UTF-8. `iso-2022-kr` names the replacement encoding, which reads nothing.
    for label in ["utf-16", "iso-2022-kr"] {
        let html = format!("<meta charset=\"{label}\"><p>café</p>");
        assert_eq!(text_of(html.as_bytes(), Some("text/html")).as_deref(), Some("café"), "{label}");
    }
}

#[test]
fn read_body_header_charset_outranks_meta() {
    let html = "<meta charset=\"windows-1252\"><p>café</p>".as_bytes();
    assert_eq!(text_of(html, Some("text/html; charset=utf-8")).as_deref(), Some("café"));
}

#[test]
fn read_body_byte_order_mark_outranks_the_header() {
    let body = b"\xef\xbb\xbfcaf\xc3\xa9";
    assert_eq!(text_of(body, Some("text/plain; charset=windows-1252")).as_deref(), Some("café"));
}

#[test]
fn read_body_undeclared_type_is_sniffed() {
    let html = text_of(b"  <!DOCTYPE html><p>Page</p>", None);
    assert_eq!(html.as_deref(), Some("Page"));
    assert_eq!(text_of(b"plain words", Some("")).as_deref(), Some("plain words"));
    assert_eq!(text_of(b"\x89PNG\r\n\x1a\n\0\0", None), None);
}

#[test]
fn read_body_text_cut_mid_character_is_still_text() {
    // "é" is two bytes in UTF-8; a body cut at the byte limit can keep only the first.
    let text = text_of(b"caf\xc3", None).unwrap();
    assert!(text.starts_with("caf"));
}

#[test]
fn describe_names_the_type_and_size() {
    let complete = describe(Some("image/png; name=x"), 2048, false);
    assert!(complete.starts_with("image/png, 2048 bytes. This isn't text"), "{complete}");
    let partial = describe(Some("application/pdf"), 10, true);
    assert!(partial.starts_with("application/pdf, more than 10 bytes."), "{partial}");
    let unknown = describe(None, 3, false);
    assert!(unknown.starts_with("content of an unknown type, 3 bytes."), "{unknown}");
}
