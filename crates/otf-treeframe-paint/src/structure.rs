//! A document's structure, for tagged output such as PDF: which element each
//! piece of content belongs to, from the tree's tags.
//!
//! It is made before layout, from the tree and its styles alone, so it can
//! be checked without either laying out or painting. Painting then names the
//! element of each run of text and each image; the first page opens every
//! element once, in the order of the tree, so what is read first does not
//! depend on what is painted first (`z-index`, `position`).

use std::collections::HashMap;

use otf_2d_engine_scene::{ContentTag, EncodeError, SceneBuilder};
use otf_treeframe_nodes::{HeaderScope, Node, Tag, Text, Tree};
use otf_treeframe_style::{ComputedStyle, Display, ListStyleType, Position};

/// How deep elements nest at most: otf-pdf takes 200, its root included.
/// Deeper ones are left out, and what they hold is their parent's.
const MAX_DEPTH: usize = 190;

/// What an element says of itself beyond its type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Attributes {
    /// The words for a figure: an image's or drawing's `alt`.
    pub alt: Option<String>,
    /// Its language, where it differs from that of the element it is in.
    pub lang: Option<String>,
    /// Which cells a header cell heads: its `scope`, or without one what its
    /// place in the table says.
    pub scope: Option<HeaderScope>,
    /// How many rows a cell spans, if more than one: as many as its row
    /// group has.
    pub row_span: Option<u32>,
    /// How many columns a cell spans, if more than one.
    pub col_span: Option<u32>,
}

/// An element of the structure.
#[derive(Debug)]
pub(crate) struct Element {
    /// A standard structure type of PDF 1.7.
    pub role: &'static str,
    /// The element it is in; `None` for the document.
    parent: Option<usize>,
    depth: usize,
    /// The tree's node it is for, by its index in document order.
    pub node: usize,
    /// The language in effect inside it.
    inherited: Option<String>,
    attributes: Attributes,
}

/// The structure of a tree: headings, paragraphs, lists, tables, figures and
/// links, each with its place and [`Attributes`].
#[derive(Debug, Default)]
pub struct Structure {
    pub(crate) elements: Vec<Element>,
    /// The element of each text node, by its number in document order.
    texts: HashMap<usize, usize>,
    /// The `Figure` of each `img` and `svg`, by node.
    figures: HashMap<usize, usize>,
    /// The `Lbl` of each list item with a marker, by node.
    labels: HashMap<usize, usize>,
    /// The `Link` of each `a`, by node.
    links: HashMap<usize, usize>,
    /// The `svg`s without `alt`, by node.
    undescribed: Vec<usize>,
}

/// The ID the content tags of an element have, by its number, such as
/// [`Structure::link`] gives.
pub fn id(element: usize) -> String {
    format!("e{element}")
}

impl Structure {
    /// The structure of `tree`. `styles` are its nodes', in document order.
    /// With `groups` false, row groups (`thead`, `tbody`, `tfoot`) get no
    /// element and their rows are the table's: PDF/A-1 has none.
    pub fn new(tree: &Tree, styles: &[ComputedStyle], groups: bool) -> Self {
        let nodes = arena(tree);
        let mut out = Self::default();
        let mut walk = Walk {
            nodes: &nodes,
            styles,
            groups,
            lang: tree.lang().map(str::to_owned),
            out: &mut out,
        };
        walk.flow(0, &[0], None, None, false);
        out
    }

    pub(crate) fn text(&self, number: usize) -> Option<usize> {
        self.texts.get(&number).copied()
    }

    pub(crate) fn figure(&self, node: usize) -> Option<usize> {
        self.figures.get(&node).copied()
    }

    pub(crate) fn label(&self, node: usize) -> Option<usize> {
        self.labels.get(&node).copied()
    }

    /// The number of the link element of an `a`, by its node's index in
    /// document order.
    pub fn link(&self, node: usize) -> Option<usize> {
        self.links.get(&node).copied()
    }

    /// The `svg`s without `alt`, by their nodes' indexes in document order.
    /// They are taken for decoration and are no elements.
    pub fn undescribed(&self) -> &[usize] {
        &self.undescribed
    }

    /// The node of the element with this [`id`], by its index in document
    /// order.
    pub fn node_of(&self, id: &str) -> Option<usize> {
        let index: usize = id.strip_prefix('e')?.parse().ok()?;
        self.elements.get(index).map(|e| e.node)
    }

    /// Opens and closes every element, empty, in document order. Painting
    /// does so for [`Tags`](crate::Tags) with an outline.
    ///
    /// # Errors
    ///
    /// What `sb` cannot hold.
    pub fn outline(&self, sb: &mut SceneBuilder<'_>) -> Result<(), EncodeError> {
        let mut open: Vec<usize> = Vec::new();
        for (index, e) in self.elements.iter().enumerate() {
            while open.last().copied() != e.parent {
                if open.pop().is_none() {
                    break;
                }
                sb.pop_tag()?;
            }
            sb.push_tag(&ContentTag {
                role: Some(e.role),
                id: Some(&id(index)),
                alt: e.attributes.alt.as_deref(),
                lang: e.attributes.lang.as_deref(),
            })?;
            open.push(index);
        }
        for _ in open {
            sb.pop_tag()?;
        }
        Ok(())
    }

    /// Each element's [`id`] and attributes, in document order. The outline
    /// carries `alt` and `lang`; the rest is for the writer to be told.
    pub fn attributes(&self) -> impl Iterator<Item = (String, &Attributes)> {
        self.elements
            .iter()
            .enumerate()
            .map(|(i, e)| (id(i), &e.attributes))
    }
}

/// A node of the tree with its places in document order.
struct Item<'t> {
    node: &'t Node,
    /// Among the non-text nodes.
    index: usize,
    /// Among the text nodes, for one.
    text: usize,
    parent: Option<usize>,
    children: Vec<usize>,
}

fn arena(tree: &Tree) -> Vec<Item<'_>> {
    let mut out: Vec<Item<'_>> = Vec::new();
    let (mut index, mut text) = (0, 0);
    let mut stack: Vec<(&Node, Option<usize>)> = vec![(tree.root(), None)];
    while let Some((node, parent)) = stack.pop() {
        let own = out.len();
        out.push(Item {
            node,
            index,
            text,
            parent,
            children: Vec::new(),
        });
        if let Some(p) = parent.and_then(|p| out.get_mut(p)) {
            p.children.push(own);
        }
        match node {
            Node::Text(_) => text += 1,
            Node::Element(e) => {
                index += 1;
                stack.extend(e.children.iter().rev().map(|c| (c, Some(own))));
            }
            Node::Image(_) | Node::Vector(_) => index += 1,
        }
    }
    out
}

struct Walk<'a, 't> {
    nodes: &'a [Item<'t>],
    styles: &'a [ComputedStyle],
    groups: bool,
    /// The language in effect.
    lang: Option<String>,
    out: &'a mut Structure,
}

/// How a node takes part in its parent's flow.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    /// Not at all: `display: none`, or `br`.
    None,
    /// Part of a paragraph.
    Inline,
    /// One object in a paragraph.
    Atomic,
    /// A box of its own.
    Block,
    /// A box of its own that the text around it runs past.
    Out,
}

/// The type an element is by its tag, if it has one.
fn role(tag: Tag) -> Option<&'static str> {
    Some(match tag {
        Tag::H1 => "H1",
        Tag::H2 => "H2",
        Tag::H3 => "H3",
        Tag::H4 => "H4",
        Tag::H5 => "H5",
        Tag::H6 => "H6",
        Tag::P | Tag::Pre => "P",
        Tag::Ul | Tag::Ol => "L",
        Tag::Li => "LI",
        Tag::Table => "Table",
        Tag::Thead => "THead",
        Tag::Tbody => "TBody",
        Tag::Tfoot => "TFoot",
        Tag::Tr => "TR",
        Tag::Th => "TH",
        Tag::Td => "TD",
        Tag::Caption | Tag::Figcaption => "Caption",
        Tag::Section | Tag::Nav | Tag::Aside => "Sect",
        Tag::Article => "Art",
        Tag::Blockquote => "BlockQuote",
        Tag::Code => "Code",
        Tag::A => "Link",
        _ => return None,
    })
}

/// Whether an element of this type holds text itself, as a paragraph does,
/// so that what is inside is part of it and no paragraph of its own.
fn is_paragraph(role: &str) -> bool {
    matches!(
        role,
        "P" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "Caption" | "Code" | "Link" | "Span"
    )
}

/// Whether an element of this type may hold text directly.
fn holds_text(role: &str) -> bool {
    is_paragraph(role) || matches!(role, "TH" | "TD" | "LBody")
}

impl<'t> Walk<'_, 't> {
    fn item(&self, i: usize) -> Option<&Item<'t>> {
        self.nodes.get(i)
    }

    fn style(&self, i: usize) -> Option<&ComputedStyle> {
        self.styles.get(self.item(i)?.index)
    }

    fn role_of(&self, element: Option<usize>) -> Option<&'static str> {
        Some(self.out.elements.get(element?)?.role)
    }

    /// Adds an element, or gives `parent` if it would be too deep.
    fn add(&mut self, role: &'static str, parent: Option<usize>, node: usize) -> Option<usize> {
        let (depth, inherited) = match parent.and_then(|p| self.out.elements.get(p)) {
            Some(p) => (p.depth + 1, p.inherited.clone()),
            None => (1, self.nodes.first().and_then(|n| own_lang(n.node))),
        };
        if depth > MAX_DEPTH {
            return parent;
        }
        let lang = self.lang.clone().filter(|_| self.lang != inherited);
        self.out.elements.push(Element {
            role,
            parent,
            depth,
            node,
            inherited: self.lang.clone(),
            attributes: Attributes {
                lang,
                ..Attributes::default()
            },
        });
        Some(self.out.elements.len() - 1)
    }

    fn level(&self, i: usize, items: bool) -> Level {
        let Some(item) = self.item(i) else {
            return Level::None;
        };
        match item.node {
            Node::Text(_) => return Level::Inline,
            Node::Element(e) if e.tag == Tag::Br => return Level::None,
            _ => {}
        }
        let Some(style) = self.style(i) else {
            return Level::None;
        };
        if style.display == Display::None {
            return Level::None;
        }
        if matches!(style.position, Position::Absolute | Position::Fixed) {
            return Level::Out;
        }
        if items {
            return Level::Block;
        }
        match style.display {
            Display::Inline if matches!(item.node, Node::Element(_)) => Level::Inline,
            Display::Inline | Display::InlineBlock => Level::Atomic,
            _ => Level::Block,
        }
    }

    /// Nodes in a box, the node `within`: runs of inline ones, each a paragraph, among boxes.
    /// `own` is the element made for the box itself, which holds a lone run
    /// without a paragraph; `items` that every node is a box (flex, grid).
    fn flow(
        &mut self,
        within: usize,
        nodes: &[usize],
        parent: Option<usize>,
        own: Option<usize>,
        items: bool,
    ) {
        let mut parts: Vec<(Level, Vec<usize>)> = Vec::new();
        for &i in nodes {
            let level = self.level(i, items);
            match level {
                Level::None => {}
                Level::Block | Level::Out => parts.push((level, vec![i])),
                Level::Inline | Level::Atomic => {
                    // A run goes on past what is out of the flow.
                    let run = parts.iter_mut().rev().find(|(l, _)| *l != Level::Out);
                    match run {
                        Some((Level::Inline, run)) => run.push(i),
                        _ => parts.push((Level::Inline, vec![i])),
                    }
                }
            }
        }
        parts.retain(|(level, nodes)| *level != Level::Inline || !self.is_blank(nodes));
        let lone = parts.len() == 1;
        for (level, nodes) in parts {
            if level != Level::Inline {
                for i in nodes {
                    self.node(i, parent);
                }
                continue;
            }
            let holder = match own {
                Some(own) if lone && self.role_of(Some(own)).is_some_and(holds_text) => Some(own),
                _ => {
                    let inside = self.role_of(parent).is_some_and(is_paragraph);
                    self.add(if inside { "Span" } else { "P" }, parent, within)
                }
            };
            if let Some(holder) = holder {
                let split = nodes.iter().any(|i| self.has_element(*i));
                self.run(&nodes, holder, split, &mut None);
            }
        }
    }

    /// Whether a run is nothing but white space, which makes no line.
    fn is_blank(&self, nodes: &[usize]) -> bool {
        nodes.iter().all(|i| {
            self.item(*i).is_none_or(|item| {
                matches!(item.node, Node::Text(Text::Literal(s)) if s.trim_matches([' ', '\t', '\n', '\r']).is_empty())
            })
        })
    }

    /// The type of an inline element's own element, if it has one.
    fn inline_role(&self, node: &Node) -> Option<&'static str> {
        let Node::Element(e) = node else { return None };
        match role(e.tag) {
            Some("Link") if e.href.is_none() => {}
            Some(role) if is_paragraph(role) => return Some(role),
            _ => {}
        }
        // Text in another language needs an element to say so.
        own_lang(node)
            .filter(|l| Some(l) != self.lang.as_ref())
            .map(|_| "Span")
    }

    /// Whether a node of a run, or one inside it, is an element of its own.
    fn has_element(&self, i: usize) -> bool {
        let mut stack = vec![i];
        while let Some(i) = stack.pop() {
            let Some(item) = self.item(i) else { continue };
            match self.level(i, false) {
                Level::None => continue,
                Level::Inline => {
                    if self.inline_role(item.node).is_some() {
                        return true;
                    }
                }
                _ if alt(item.node).is_none() || is_figure(item.node) => return true,
                _ => {}
            }
            stack.extend(&item.children);
        }
        false
    }

    /// A run's nodes, whose text belongs to `holder`: straight to it, or
    /// with `split`, where other elements stand between, to a `Span` for
    /// each stretch, `leaf` the one going on.
    fn run(&mut self, nodes: &[usize], holder: usize, split: bool, leaf: &mut Option<usize>) {
        for &i in nodes {
            let level = self.level(i, false);
            let Some(item) = self.nodes.get(i) else {
                continue;
            };
            if level == Level::None {
                continue;
            }
            if let Node::Text(_) = item.node {
                let element = if split {
                    if leaf.is_none() {
                        let node = self.out.elements.get(holder).map_or(0, |e| e.node);
                        *leaf = self.add("Span", Some(holder), node);
                    }
                    leaf.unwrap_or(holder)
                } else {
                    holder
                };
                self.out.texts.insert(item.text, element);
                continue;
            }
            if level != Level::Inline {
                if split {
                    *leaf = None;
                }
                self.node(i, Some(holder));
                continue;
            }
            let outer = self.enter(item.node);
            match self.inline_role_in(item.node, &outer) {
                Some(role) => {
                    *leaf = None;
                    if let Some(own) = self.add(role, Some(holder), item.index) {
                        if role == "Link" {
                            self.out.links.insert(item.index, own);
                        }
                        let split = item.children.iter().any(|c| self.has_element(*c));
                        self.run(&item.children, own, split, &mut None);
                    }
                }
                None => self.run(&item.children, holder, split, leaf),
            }
            self.lang = outer;
        }
    }

    /// [`inline_role`](Self::inline_role) once `node`'s language is in
    /// effect, `outer` the one around it.
    fn inline_role_in(&mut self, node: &Node, outer: &Option<String>) -> Option<&'static str> {
        let inner = std::mem::replace(&mut self.lang, outer.clone());
        let role = self.inline_role(node);
        self.lang = inner;
        role
    }

    /// Puts a node's language in effect; gives the one before.
    fn enter(&mut self, node: &Node) -> Option<String> {
        let outer = self.lang.clone();
        if let Some(lang) = own_lang(node) {
            self.lang = Some(lang);
        }
        outer
    }

    /// A box: its element, if its tag has one, and what is in it.
    fn node(&mut self, i: usize, parent: Option<usize>) {
        let Some(item) = self.nodes.get(i) else {
            return;
        };
        let outer = self.enter(item.node);
        match item.node {
            Node::Text(_) => {}
            Node::Image(_) | Node::Vector(_) => self.figure(item, parent),
            Node::Element(e) => self.element(i, item, e, parent),
        }
        self.lang = outer;
    }

    /// An image: a `Figure`, unless its `alt` is empty, which says it is
    /// decoration. A drawing without `alt` is taken for decoration too, as
    /// most are icons; the checks for PDF/UA ask for one.
    fn figure(&mut self, item: &Item<'t>, parent: Option<usize>) {
        let text = alt(item.node).flatten();
        if text.is_none() && matches!(item.node, Node::Vector(_)) {
            self.out.undescribed.push(item.index);
        }
        if !is_figure(item.node) {
            return;
        }
        let Some(own) = self.add("Figure", parent, item.index) else {
            return;
        };
        if let Some(e) = self.out.elements.get_mut(own)
            && e.role == "Figure"
        {
            e.attributes.alt = text.map(str::to_owned);
        }
        self.out.figures.insert(item.index, own);
    }

    fn element(
        &mut self,
        i: usize,
        item: &Item<'t>,
        e: &otf_treeframe_nodes::Element,
        parent: Option<usize>,
    ) {
        let display = self.style(i).map_or(Display::Block, |s| s.display);
        let items = matches!(display, Display::Flex | Display::Grid);
        let around = self.role_of(parent);
        // A part of a list or table outside one is a plain box.
        let own = role(e.tag).filter(|role| match *role {
            "Link" => e.href.is_some(),
            "LI" => around == Some("L"),
            "THead" | "TBody" | "TFoot" => self.groups && around == Some("Table"),
            "TR" => matches!(around, Some("Table" | "THead" | "TBody" | "TFoot")),
            "TH" | "TD" => around == Some("TR"),
            _ => true,
        });
        let Some(role) = own else {
            self.flow(item.index, &item.children, parent, None, items);
            return;
        };
        let Some(own) = self.add(role, parent, item.index) else {
            return self.flow(item.index, &item.children, parent, None, items);
        };
        match role {
            "Link" => {
                self.out.links.insert(item.index, own);
            }
            "TH" | "TD" => {
                let attributes = self.cell(i, e);
                if let Some(e) = self.out.elements.get_mut(own) {
                    e.attributes = Attributes {
                        lang: e.attributes.lang.take(),
                        ..attributes
                    };
                }
            }
            "LI" => {
                let marked = self.style(i).is_some_and(|s| {
                    s.display == Display::ListItem && s.list_style_type != ListStyleType::None
                });
                if marked && let Some(label) = self.add("Lbl", Some(own), item.index) {
                    self.out.labels.insert(item.index, label);
                }
                let body = self.add("LBody", Some(own), item.index);
                return self.flow(item.index, &item.children, body, body, items);
            }
            _ => {}
        }
        self.flow(item.index, &item.children, Some(own), Some(own), items);
    }

    /// A cell's spans, cut to its row group as layout cuts them, and a
    /// header's scope.
    fn cell(&self, i: usize, e: &otf_treeframe_nodes::Element) -> Attributes {
        let mut out = Attributes::default();
        if let Some(cols) = e.col_span.filter(|n| *n > 1) {
            out.col_span = Some(cols);
        }
        // Up the tree: the row, then the group or table with its rows.
        let row = self.parent(i);
        let group = row.and_then(|r| self.parent(r));
        if let Some(rows) = e.row_span.filter(|n| *n != 1) {
            let after = group
                .and_then(|g| self.item(g))
                .into_iter()
                .flat_map(|g| &g.children)
                .skip_while(|c| Some(**c) != row)
                .filter(|c| self.is(**c, Tag::Tr) && self.level(**c, true) != Level::None)
                .count();
            let after = u32::try_from(after).unwrap_or(u32::MAX).max(1);
            let rows = if rows == 0 { after } else { rows.min(after) };
            if rows > 1 {
                out.row_span = Some(rows);
            }
        }
        if e.tag == Tag::Th {
            out.scope = Some(match e.scope {
                Some(scope) => scope,
                None => {
                    let in_head = group.is_some_and(|g| self.is(g, Tag::Thead));
                    let data = row
                        .and_then(|r| self.item(r))
                        .is_some_and(|r| r.children.iter().any(|c| self.is(*c, Tag::Td)));
                    if in_head || !data {
                        HeaderScope::Col
                    } else {
                        HeaderScope::Row
                    }
                }
            });
        }
        out
    }

    fn parent(&self, i: usize) -> Option<usize> {
        self.item(i)?.parent
    }

    fn is(&self, i: usize, tag: Tag) -> bool {
        self.item(i)
            .is_some_and(|n| matches!(n.node, Node::Element(e) if e.tag == tag))
    }
}

/// The `alt` of an image or drawing, given or not; `None` for other nodes.
#[allow(clippy::option_option)]
fn alt(node: &Node) -> Option<Option<&str>> {
    match node {
        Node::Image(i) => Some(i.alt.as_deref()),
        Node::Vector(v) => Some(v.alt.as_deref()),
        _ => None,
    }
}

/// Whether an image or drawing is a `Figure`: one with words for it, or an
/// `img` that does not say it is decoration.
fn is_figure(node: &Node) -> bool {
    match alt(node) {
        Some(Some(text)) => !text.trim().is_empty(),
        Some(None) => matches!(node, Node::Image(_)),
        None => false,
    }
}

fn own_lang(node: &Node) -> Option<String> {
    match node {
        Node::Text(_) => None,
        Node::Element(e) => e.props.lang.clone(),
        Node::Image(i) => i.props.lang.clone(),
        Node::Vector(v) => v.props.lang.clone(),
    }
}
