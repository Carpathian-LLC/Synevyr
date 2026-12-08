//! Readable text from an HTML page: headings, paragraphs, list items and table rows in reading
//! order, links written as "text (url)" with relative links made absolute, and nothing a reader
//! never sees, such as scripts, styles, site navigation and hidden elements.
//!
//! The walk keeps its own stack instead of recursing, so a page nested thousands of elements
//! deep can't overflow the thread's stack. It checks the fetch's stop before every step, as
//! the parser does before every token, since a page can make either slow: a tree of copied
//! elements, each with a long inline style to read, can keep the walk busy for seconds.

mod parser;
#[cfg(test)]
mod tests;

use dom_query::{Document, NodeRef};
use reqwest::Url;

use super::stop::Stop;

/// The most bytes one character takes in UTF-8, so text longer than this many bytes per allowed
/// character is past the limit.
const MAX_CHAR_BYTES: usize = 4;

/// Line breaks between paragraphs and other blocks: one blank line.
const PARAGRAPH: usize = 2;
/// Line breaks between list items, table rows and other lines of one block.
const LINE: usize = 1;
/// The indent per level of a nested list.
const INDENT: &str = "  ";
/// The deepest HTML heading, `<h6>`.
const MAX_HEADING: usize = 6;
/// Where an ordered list starts counting when it doesn't say.
const FIRST_ITEM: u32 = 1;

/// Elements whose content is never part of the page a reader sees: the document head, code,
/// styling, embedded media, form controls and site navigation.
const SKIPPED: &[&str] = &[
    "head", "title", "script", "style", "noscript", "template", "nav", "svg", "canvas", "iframe",
    "object", "embed", "audio", "video", "button", "input", "select", "textarea", "datalist",
];
/// Elements set apart from their neighbors by a blank line.
const PARAGRAPHS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "div",
    "dl",
    "fieldset",
    "figure",
    "footer",
    "form",
    "header",
    "hgroup",
    "hr",
    "main",
    "p",
    "section",
    "table",
];
/// Elements that start on a line of their own.
const LINES: &[&str] = &["caption", "dd", "dt", "figcaption", "summary", "tr"];

/// The readable parts of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Page {
    /// The `<title>`, with its whitespace collapsed.
    pub(super) title: Option<String>,
    /// The text, blocks separated by blank lines.
    pub(super) text: String,
    /// Whether parsing or writing stopped before the end of the page: at the fetch's stop,
    /// with the tree full, or with the text past its limit.
    pub(super) is_partial: bool,
}

/// The title and readable text of `html`, found at `url`. Parsing and writing end at `stop`,
/// and the page holds what was read by then.
pub(super) fn read_html(html: &str, url: &Url, stop: &Stop, max_chars: usize) -> Page {
    let (document, is_parse_cut) = parser::parse(html, stop);
    let base = base_url(&document, url);
    let (text, is_write_cut) = write_text(&document, &base, stop, max_chars);
    Page { title: title_of(&document), text, is_partial: is_parse_cut || is_write_cut }
}

/// The readable text of `document`, and whether writing stopped early: at `stop`, or once the
/// text is past `max_chars`. Text can grow far past the page as it's written, such as every
/// relative link spelled out against a long `<base href>`, or a list indent that grows with
/// each level of nesting.
fn write_text(document: &Document, base: &Url, stop: &Stop, max_chars: usize) -> (String, bool) {
    let max_bytes = max_chars.saturating_mul(MAX_CHAR_BYTES);
    let mut writer = Writer::default();
    let mut steps = vec![Step::Enter(document.root())];
    let mut is_cut = false;
    while let Some(step) = steps.pop() {
        if writer.out.len() > max_bytes || stop.is_due() {
            is_cut = true;
            break;
        }
        match step {
            Step::Enter(node) => writer.enter(node, &mut steps),
            Step::Leave(exit) => writer.leave(exit, base),
        }
    }
    (writer.out.trim().to_owned(), is_cut)
}

/// The URL relative links resolve against: the page's `<base href>`, or the page itself.
fn base_url(document: &Document, url: &Url) -> Url {
    document.base_uri().and_then(|href| url.join(href.trim()).ok()).unwrap_or_else(|| url.clone())
}

fn title_of(document: &Document) -> Option<String> {
    let head = document.head()?;
    let title = head.children_it(false).find(|n| n.node_name().as_deref() == Some("title"))?;
    let text = title.text().split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// One step of the walk: start a node, or finish an element whose children are written.
enum Step<'a> {
    Enter(NodeRef<'a>),
    Leave(Exit<'a>),
}

/// What finishing an element does.
#[derive(Clone, Copy)]
enum Exit<'a> {
    Break(usize),
    /// A link whose text starts at `start`. Its target is found only once the text is written,
    /// so links nested thousands deep hold no target each while the walk is inside them.
    Link {
        start: usize,
        node: NodeRef<'a>,
    },
    List,
    Preformatted,
    Cell,
}

enum List {
    Bullets,
    Numbered(u32),
}

/// The text so far, and what the next piece of content must be preceded by.
#[derive(Default)]
struct Writer {
    out: String,
    breaks: usize,
    space: bool,
    lists: Vec<List>,
    preformatted: usize,
    cells: usize,
}

impl Writer {
    fn enter<'a>(&mut self, node: NodeRef<'a>, steps: &mut Vec<Step<'a>>) {
        if node.is_text() {
            self.write_text(&node.text());
            return;
        }
        if let Some(name) = node.node_name() {
            if is_hidden(node, &name) {
                return;
            }
            if let Some(exit) = self.open_element(&name, node) {
                steps.push(Step::Leave(exit));
            }
        } else if !node.is_document() {
            return;
        }
        // Reversed, so the first child is the next popped.
        steps.extend(node.children_it(true).map(Step::Enter));
    }

    fn open_element<'a>(&mut self, name: &str, node: NodeRef<'a>) -> Option<Exit<'a>> {
        if let Some(level) = heading_level(name) {
            self.block(PARAGRAPH);
            self.write_word(&"#".repeat(level));
            self.space = true;
            return Some(Exit::Break(PARAGRAPH));
        }
        match name {
            "br" => {
                self.block(LINE);
                None
            }
            "li" => {
                self.block(LINE);
                self.write_marker();
                Some(Exit::Break(LINE))
            }
            "ul" | "ol" => Some(self.open_list(name == "ol", node)),
            "td" | "th" => Some(self.open_cell()),
            "a" => Some(Exit::Link { start: self.out.len(), node }),
            "pre" => {
                self.block(PARAGRAPH);
                self.preformatted += 1;
                Some(Exit::Preformatted)
            }
            _ => break_around(name).map(|breaks| {
                self.block(breaks);
                Exit::Break(breaks)
            }),
        }
    }

    fn leave(&mut self, exit: Exit<'_>, base: &Url) {
        match exit {
            Exit::Break(breaks) => self.block(breaks),
            Exit::Link { start, node } => {
                if let Some(target) = link_target(node, base) {
                    self.close_link(start, &target);
                }
            }
            Exit::List => {
                self.lists.pop();
                self.block(self.list_gap());
            }
            Exit::Preformatted => {
                self.preformatted = self.preformatted.saturating_sub(1);
                self.block(PARAGRAPH);
            }
            Exit::Cell => self.cells = self.cells.saturating_sub(1),
        }
    }

    fn open_list(&mut self, is_numbered: bool, node: NodeRef<'_>) -> Exit<'static> {
        self.block(self.list_gap());
        let start = node.attr("start").and_then(|s| s.trim().parse().ok()).unwrap_or(FIRST_ITEM);
        self.lists.push(if is_numbered { List::Numbered(start) } else { List::Bullets });
        Exit::List
    }

    /// A list nested in another starts on the next line; an outer list is its own block.
    fn list_gap(&self) -> usize {
        if self.lists.is_empty() { PARAGRAPH } else { LINE }
    }

    fn write_marker(&mut self) {
        let depth = self.lists.len().saturating_sub(1);
        let marker = match self.lists.last_mut() {
            Some(List::Numbered(next)) => {
                let marker = format!("{next}.");
                *next = next.saturating_add(1);
                marker
            }
            Some(List::Bullets) | None => "-".to_owned(),
        };
        self.write_word(&format!("{}{marker}", INDENT.repeat(depth)));
        self.space = true;
    }

    fn open_cell(&mut self) -> Exit<'static> {
        // A cell after another on the same row; nested tables read as running text.
        if self.cells == 0 && self.breaks == 0 && !self.out.is_empty() && !self.out.ends_with('\n')
        {
            self.out.push_str(" |");
            self.space = true;
        }
        self.cells += 1;
        Exit::Cell
    }

    fn close_link(&mut self, start: usize, target: &str) {
        let text = self.out.get(start..).unwrap_or_default().trim();
        if text.is_empty() {
            self.write_word(target);
        } else if text != target {
            self.out.push_str(" (");
            self.out.push_str(target);
            self.out.push(')');
        }
    }

    /// Asks for `breaks` line breaks before the next content. Inside a table cell, blocks
    /// run together so the row stays on one line.
    fn block(&mut self, breaks: usize) {
        if self.cells > 0 {
            self.space = true;
        } else {
            self.breaks = self.breaks.max(breaks);
        }
    }

    fn write_text(&mut self, text: &str) {
        if self.preformatted > 0 {
            if !text.is_empty() {
                self.flush();
                self.out.push_str(text);
            }
            return;
        }
        self.space |= text.starts_with(char::is_whitespace);
        let mut words = text.split_whitespace();
        if let Some(first) = words.next() {
            self.write_word(first);
            for word in words {
                self.space = true;
                self.write_word(word);
            }
            self.space = text.ends_with(char::is_whitespace);
        }
    }

    fn write_word(&mut self, word: &str) {
        self.flush();
        self.out.push_str(word);
    }

    /// Writes the line breaks or space owed before the next content.
    fn flush(&mut self) {
        if self.out.is_empty() {
            (self.breaks, self.space) = (0, false);
        } else if self.breaks > 0 {
            self.out.truncate(self.out.trim_end_matches(' ').len());
            let present = self.out.len() - self.out.trim_end_matches('\n').len();
            for _ in present..self.breaks {
                self.out.push('\n');
            }
            (self.breaks, self.space) = (0, false);
        } else if self.space {
            if !self.out.ends_with([' ', '\n']) {
                self.out.push(' ');
            }
            self.space = false;
        }
    }
}

fn heading_level(name: &str) -> Option<usize> {
    let level = name.strip_prefix('h')?.parse::<usize>().ok()?;
    (1..=MAX_HEADING).contains(&level).then_some(level)
}

fn break_around(name: &str) -> Option<usize> {
    if PARAGRAPHS.contains(&name) {
        Some(PARAGRAPH)
    } else if LINES.contains(&name) {
        Some(LINE)
    } else {
        None
    }
}

/// Where a link leads, made absolute, when it's somewhere a reader could follow: not a jump
/// within the page, and not a script or inline data.
fn link_target(node: NodeRef<'_>, base: &Url) -> Option<String> {
    let href = node.attr("href")?;
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let target = base.join(href).ok()?;
    matches!(target.scheme(), "http" | "https" | "mailto").then(|| target.to_string())
}

/// Whether `node` and everything inside it is left out of the text.
fn is_hidden(node: NodeRef<'_>, name: &str) -> bool {
    let says = |attribute: &str, value: &str| {
        node.attr(attribute).is_some_and(|v| v.trim().eq_ignore_ascii_case(value))
    };
    SKIPPED.contains(&name)
        || node.has_attr("hidden")
        || (name == "dialog" && !node.has_attr("open"))
        || says("aria-hidden", "true")
        || says("role", "navigation")
        || node.attr("style").is_some_and(|style| hides(&style))
}

/// Whether an inline style hides its element.
fn hides(style: &str) -> bool {
    let compact: String =
        style.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_lowercase()).collect();
    compact.contains("display:none") || compact.contains("visibility:hidden")
}
