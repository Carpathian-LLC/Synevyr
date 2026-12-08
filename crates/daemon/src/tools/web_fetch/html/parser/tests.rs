use std::fmt::{self, Write as _};
use std::time::Instant;

use dom_query::Document;

use super::{MAX_TREE_SIZE, parse};
use crate::tools::web_fetch::stop::Stop;

/// How many formatting elements the copying page leaves open, each with its own attribute so
/// the parser keeps every one.
const OPEN_FORMATTING: usize = 1_000;
/// How many blocks follow them. The parser copies every open formatting element into each, so
/// from 22 KB the page would build a million nodes, each with an attribute.
const COPYING_BLOCKS: usize = 1_000;
/// How many attributes each heavy formatting element carries.
const MANY_ATTRIBUTES: usize = 2_000;
/// How many paragraphs follow one heavy element, each holding a copy of it.
const COPIES: usize = 1_000;
/// How many heavy elements the full-tree page opens: their copies, all made by one token, take
/// the tree far past its cap.
const HEAVY_ELEMENTS: usize = 200;
/// How many NUL characters the parse error page holds, each of which is a parse error.
const NUL_CHARACTERS: usize = 10_000;

fn never() -> Stop {
    Stop::at(None)
}

/// How much `document` holds, counted as the cap counts it: its nodes and their attributes.
fn tree_size(document: &Document) -> usize {
    let elements = document.select("*");
    let attributes: usize = elements.nodes().iter().map(|node| node.attrs().len()).sum();
    document.tree.len() + attributes
}

/// What `piece` writes for each of the first `count` numbers, starting at 0, one after another.
fn numbered(count: usize, piece: impl Fn(&mut String, usize) -> fmt::Result) -> String {
    let mut out = String::new();
    for k in 0..count {
        piece(&mut out, k).unwrap();
    }
    out
}

/// ` a0 a1 ...`: `count` attributes with different names.
fn attributes(count: usize) -> String {
    numbered(count, |out, k| write!(out, " a{k}"))
}

#[test]
fn parse_misnested_formatting_stops_at_the_cap() {
    let open = numbered(OPEN_FORMATTING, |out, k| write!(out, "<b id={k}>"));
    let html = format!("<div>{open}</div>{}", "<div>x</div>".repeat(COPYING_BLOCKS));
    let (document, is_partial) = parse(&html, &never());
    assert!(is_partial);
    // The cap is checked before every token, so the tree passes it by one token's work at
    // most: a copy of each formatting element with its attribute, and the text.
    let most = MAX_TREE_SIZE + 2 * OPEN_FORMATTING + 1;
    assert!(tree_size(&document) <= most, "{}", tree_size(&document));
}

#[test]
fn parse_copied_formatting_with_many_attributes_stops_at_the_cap() {
    // Each copy carries every attribute, so a few thousand nodes would hold two million.
    let html =
        format!("<div><b{}></div>{}", attributes(MANY_ATTRIBUTES), "<p>x</p>".repeat(COPIES));
    let (document, is_partial) = parse(&html, &never());
    assert!(is_partial);
    let most = MAX_TREE_SIZE + MANY_ATTRIBUTES + 2;
    assert!(tree_size(&document) <= most, "{}", tree_size(&document));
}

#[test]
fn parse_copies_made_once_the_tree_is_full_are_bare() {
    let heavy = attributes(MANY_ATTRIBUTES);
    let open = numbered(HEAVY_ELEMENTS, |out, k| write!(out, "<b id={k}{heavy}>"));
    // The text copies every heavy element at once, twice what the cap leaves room for.
    let (document, _) = parse(&format!("<div>{open}</div>x"), &never());
    let most = MAX_TREE_SIZE + MANY_ATTRIBUTES + HEAVY_ELEMENTS + 2;
    assert!(tree_size(&document) <= most, "{}", tree_size(&document));
}

#[test]
fn parse_page_of_parse_errors_keeps_none_of_them() {
    let (document, is_partial) = parse(&"\0".repeat(NUL_CHARACTERS), &never());
    assert_eq!(document.errors.borrow().len(), 0);
    assert!(!is_partial);
}

#[test]
fn parse_with_its_stop_already_come_reads_nothing() {
    let (document, is_partial) = parse("<p>Never parsed</p>", &Stop::at(Some(Instant::now())));
    assert!(is_partial);
    assert_eq!(document.select("p").length(), 0);
}
