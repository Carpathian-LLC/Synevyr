//! Parsing a fetched page into a tree, held to limits a page can't get around.
//!
//! Before each token the parser checks whether to go on, and drops the rest of the page once
//! the fetch's stop comes or the tree is full. A check between pieces of the page wouldn't do:
//! each tag costs the parser work that grows with how deep the page nests, so one small piece
//! of a deep page can take seconds, and misnested formatting tags make it copy every open one
//! into each block that follows, so a few kilobytes can build a million nodes. The tree counts
//! attributes as well as nodes, since every copy carries all of its element's attributes.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::cell::Cell;

use dom_query::{Document, NodeId};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use html5ever::tree_builder::{
    Attribute, ElementFlags, NodeOrText, QuirksMode, TreeBuilder, TreeBuilderOpts, TreeSink,
};
use html5ever::{QualName, TokenizerResult};

use crate::tools::web_fetch::stop::Stop;

/// How much HTML the tokenizer is handed at a time, so the rest of a page is never read once
/// parsing stops.
const PARSE_PIECE_BYTES: usize = 4 * 1024;
/// The most nodes and attributes the tree may hold, each counted as one. The GNU Bash manual's
/// HTML, 733 KB, holds 53,430, so a page at the 5 MiB response limit as dense as that fits
/// whole. One token can copy at most what the tree already holds, so it never holds more than
/// about twice this.
pub(super) const MAX_TREE_SIZE: usize = 500_000;

/// Parses `html` until it ends, `stop` comes or the tree is full, and says whether it stopped
/// early.
pub(super) fn parse(html: &str, stop: &Stop) -> (Document, bool) {
    // The options `Document::from` parses with.
    let options = TreeBuilderOpts { scripting_enabled: false, ..TreeBuilderOpts::default() };
    let tree = CountedTree { document: Document::default(), attributes: Cell::new(0) };
    let builder = TreeBuilder::new(tree, options);
    let sink = Bounded { builder, stop, has_stopped: Cell::new(false) };
    let tokenizer = Tokenizer::new(sink, TokenizerOpts::default());
    let input = BufferQueue::default();
    let mut rest = html;
    while !rest.is_empty() && !tokenizer.sink.has_stopped.get() {
        let Some((piece, tail)) =
            rest.split_at_checked(rest.floor_char_boundary(PARSE_PIECE_BYTES))
        else {
            break;
        };
        input.push_back(piece.into());
        // The builder pauses after each `</script>` for the script to run, and after each
        // `<meta charset>` for the page to be decoded again. Neither happens here, since no
        // script runs and the body was decoded before parsing, so it reads on to the end.
        while !matches!(tokenizer.feed(&input), TokenizerResult::Done) {}
        rest = tail;
    }
    tokenizer.end();
    let Bounded { builder, has_stopped, .. } = tokenizer.sink;
    (builder.sink.finish(), has_stopped.get())
}

/// The tree builder, behind a check before each token of whether to go on.
struct Bounded<'a> {
    builder: TreeBuilder<NodeId, CountedTree>,
    stop: &'a Stop,
    has_stopped: Cell<bool>,
}

impl Bounded<'_> {
    /// Whether to drop the rest of the page: the stop has come or the tree is full. Once it
    /// says so it always does.
    fn should_stop(&self) -> bool {
        if !self.has_stopped.get() {
            let is_full = self.builder.sink.size() >= MAX_TREE_SIZE;
            self.has_stopped.set(is_full || self.stop.is_due());
        }
        self.has_stopped.get()
    }
}

impl TokenSink for Bounded<'_> {
    type Handle = NodeId;

    fn process_token(&self, token: Token, line_number: u64) -> TokenSinkResult<NodeId> {
        // The end of the page always reaches the builder, which finishes the tree as it would
        // at the end of any page.
        if !matches!(token, Token::EOFToken) && self.should_stop() {
            return TokenSinkResult::Continue;
        }
        self.builder.process_token(token, line_number)
    }

    fn end(&self) {
        self.builder.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.builder.adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// The document being built, counting the attributes it's given. It drops the parser's error
/// messages, which nothing reads and a page can make one of per byte.
struct CountedTree {
    document: Document,
    attributes: Cell<usize>,
}

impl CountedTree {
    /// How much the tree holds: its nodes and their attributes.
    fn size(&self) -> usize {
        self.document.tree.len().saturating_add(self.attributes.get())
    }

    fn count(&self, attributes: usize) {
        self.attributes.set(self.attributes.get().saturating_add(attributes));
    }
}

impl TreeSink for CountedTree {
    type Handle = NodeId;
    type Output = Document;
    type ElemName<'a>
        = <Document as TreeSink>::ElemName<'a>
    where
        Self: 'a;

    fn finish(self) -> Document {
        self.document.finish()
    }

    fn parse_error(&self, _message: Cow<'static, str>) {}

    fn get_document(&self) -> NodeId {
        self.document.get_document()
    }

    fn elem_name<'a>(&'a self, target: &'a NodeId) -> Self::ElemName<'a> {
        self.document.elem_name(target)
    }

    fn create_element(
        &self,
        name: QualName,
        mut attrs: Vec<Attribute>,
        flags: ElementFlags,
    ) -> NodeId {
        // Once the tree is full, elements are made bare, so the copies one token makes of an
        // element with thousands of attributes can't fill memory before parsing stops.
        if self.size() >= MAX_TREE_SIZE {
            attrs.clear();
        }
        self.count(attrs.len());
        self.document.create_element(name, attrs, flags)
    }

    fn create_comment(&self, text: StrTendril) -> NodeId {
        self.document.create_comment(text)
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> NodeId {
        self.document.create_pi(target, data)
    }

    fn append(&self, parent: &NodeId, child: NodeOrText<NodeId>) {
        self.document.append(parent, child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &NodeId,
        prev_element: &NodeId,
        child: NodeOrText<NodeId>,
    ) {
        self.document.append_based_on_parent_node(element, prev_element, child);
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        self.document.append_doctype_to_document(name, public_id, system_id);
    }

    fn get_template_contents(&self, target: &NodeId) -> NodeId {
        self.document.get_template_contents(target)
    }

    fn same_node(&self, x: &NodeId, y: &NodeId) -> bool {
        self.document.same_node(x, y)
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.document.set_quirks_mode(mode);
    }

    fn append_before_sibling(&self, sibling: &NodeId, new_node: NodeOrText<NodeId>) {
        self.document.append_before_sibling(sibling, new_node);
    }

    fn add_attrs_if_missing(&self, target: &NodeId, attrs: Vec<Attribute>) {
        // Counted whether or not they're missing, so the count never falls short.
        self.count(attrs.len());
        self.document.add_attrs_if_missing(target, attrs);
    }

    fn remove_from_parent(&self, target: &NodeId) {
        self.document.remove_from_parent(target);
    }

    fn reparent_children(&self, node: &NodeId, new_parent: &NodeId) {
        self.document.reparent_children(node, new_parent);
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &NodeId) -> bool {
        self.document.is_mathml_annotation_xml_integration_point(handle)
    }
}
