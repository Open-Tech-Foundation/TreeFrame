//! The accessibility tree: what a tree means, for screen readers, tagged PDF
//! and whatever else reads a page rather than looks at it.
//!
//! It is made from the tree and its styles alone, before layout, so a caller
//! can check it without laying out. Where each node is and what its text
//! reads is [`Places`](crate::Places), which comes from the walk that paints.
//! No PDF and no operating system's names are here: callers map the roles.

use std::borrow::Cow;
use std::collections::HashMap;

use otf_treeframe_nodes::{
    Aria, Element, HeaderScope, Href, Node, Role, RowGroup, Tag, Text, Tree,
};
use otf_treeframe_style::{ComputedStyle, Display, ListStyleType, Position};

/// A node of an [`AccessTree`]. They are numbered in reading order, so a
/// parent comes before its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccessId(usize);

impl AccessId {
    /// Its number, from 0 for the root.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// What one part of a tree means.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AccessNode {
    /// What it is.
    pub role: Role,
    /// The node it is in; `None` for the root.
    pub parent: Option<AccessId>,
    /// What is in it, in reading order.
    pub children: Vec<AccessId>,
    /// The element it is for, by its index in document order, as
    /// [`Hit`](crate::Hit) and [`node_paths`](otf_treeframe_layout::node_paths)
    /// have it. Text, a marker and a run have the element they are in.
    pub node: usize,
    /// It is part of a line of text rather than a box of its own.
    pub inline: bool,
    /// Something the tree leaves out, such as a decorative image, stands
    /// between it and what is before it on the line.
    pub apart: bool,
    /// Its language, where it differs from its parent's.
    pub lang: Option<String>,
    /// For [`Role::Text`], the text as the tree has it: before white space
    /// collapses and `text-transform`. A field has none until layout.
    pub text: Option<String>,
    /// An image's or drawing's `alt`.
    pub alt: Option<String>,
    /// Where a link goes.
    pub href: Option<Href>,
    /// Which cells a header cell heads: its `scope`, or without one what its
    /// place in the table says.
    pub scope: Option<HeaderScope>,
    /// How many rows a cell spans, if more than one: as many as its row
    /// group has.
    pub row_span: Option<u32>,
    /// How many columns a cell spans, if more than one.
    pub col_span: Option<u32>,
    /// Its `aria-*` attributes: its label, description and states.
    pub aria: Aria,
}

/// A step of [`AccessTree::walk`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Into a node.
    Enter(AccessId),
    /// Out of it, after all it holds.
    Leave(AccessId),
}

/// What a tree means: headings, paragraphs, lists, tables, images, links and
/// what `role` and `aria-*` say, in the order they are read, which is the
/// tree's whatever is painted first.
///
/// - Left out: `display: none`, `aria-hidden`, images that are decoration
///   (`alt=""`) and drawings nothing describes ([`undescribed`]).
/// - An element that means nothing (`div`, `span`) has no node, and what it
///   holds is its parent's. It gets a [`Role::Generic`] one if it has an
///   `aria-label` or a state, its own language in a line of text, or is a box
///   in one.
/// - A [`Role::Region`] without a label is a plain section, no landmark.
///
/// [`undescribed`]: Self::undescribed
///
/// ```
/// use otf_treeframe_nodes::{Role, Tree};
/// use otf_treeframe_paint::AccessTree;
/// use otf_treeframe_style::{Base, Media, Theme, compute};
///
/// let tree = Tree::from_json(br##"{"type": "main", "children": [
///     {"type": "h1", "children": [{"type": "#text", "text": "Orders"}]},
///     {"type": "div", "role": "button", "aria-pressed": "true",
///      "children": [{"type": "#text", "text": "Open only"}]}]}"##)?;
/// let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
/// let access = AccessTree::new(&tree, styles.as_slice());
///
/// let read: Vec<_> = access.nodes().map(|(id, n)| (n.role, access.name(id))).collect();
/// assert_eq!(read[1], (Role::Main, "".into()));
/// assert_eq!(read[2], (Role::Heading(1), "Orders".into()));
/// assert_eq!(read[4], (Role::Button, "Open only".into()));
/// # Ok::<(), otf_treeframe_nodes::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct AccessTree {
    nodes: Vec<AccessNode>,
    /// The node of each element, by its index in document order.
    elements: HashMap<usize, AccessId>,
    /// The node of each text, by its number in document order.
    texts: HashMap<usize, AccessId>,
    /// The marker of each list item that has one, by its element.
    markers: HashMap<usize, AccessId>,
    undescribed: Vec<usize>,
    /// The element with the focus.
    focus: Option<usize>,
}

impl AccessTree {
    /// What `tree` means. `styles` are its elements', in document order.
    pub fn new(tree: &Tree, styles: &[ComputedStyle]) -> Self {
        Self::with_focus(tree, styles, None)
    }

    /// As [`new`](Self::new), with the focus on an element, by its index in
    /// document order. That one has a node even if it would mean nothing
    /// without the focus.
    pub fn with_focus(tree: &Tree, styles: &[ComputedStyle], focus: Option<usize>) -> Self {
        let nodes = arena(tree);
        let lang = tree.lang().map(str::to_owned);
        let mut root = blank(Role::Document, None, 0);
        root.lang.clone_from(&lang);
        let mut walk = Walk {
            nodes: &nodes,
            styles,
            lang: lang.clone(),
            langs: vec![lang],
            out: Self {
                nodes: vec![root],
                elements: HashMap::new(),
                texts: HashMap::new(),
                markers: HashMap::new(),
                undescribed: Vec::new(),
                focus,
            },
        };
        walk.flow(0, &[0], ROOT, false, false);
        walk.out
    }

    /// The whole tree's node: a [`Role::Document`].
    pub const fn root(&self) -> AccessId {
        ROOT
    }

    /// A node, by an ID of this tree.
    pub fn get(&self, id: AccessId) -> Option<&AccessNode> {
        self.nodes.get(id.0)
    }

    /// Every node, in reading order.
    pub fn nodes(&self) -> impl DoubleEndedIterator<Item = (AccessId, &AccessNode)> {
        self.nodes.iter().enumerate().map(|(i, n)| (AccessId(i), n))
    }

    /// Goes through the tree in reading order, into and out of each node.
    pub fn walk(&self) -> impl Iterator<Item = Step> {
        self.walk_from(ROOT)
    }

    fn walk_from(&self, id: AccessId) -> impl Iterator<Item = Step> {
        let mut stack = vec![Step::Enter(id)];
        std::iter::from_fn(move || {
            let step = stack.pop()?;
            if let Step::Enter(id) = step {
                stack.push(Step::Leave(id));
                let children = self.get(id).map_or(&[][..], |n| &n.children);
                stack.extend(children.iter().rev().map(|c| Step::Enter(*c)));
            }
            Some(step)
        })
    }

    /// The node of an element, by its index in document order; `None` for
    /// one that has none.
    pub fn of(&self, element: usize) -> Option<AccessId> {
        self.elements.get(&element).copied()
    }

    /// The node of a text node, by its number among them in document order,
    /// as [`TextSpan::text`](otf_treeframe_layout::TextSpan::text) has it.
    pub fn of_text(&self, number: usize) -> Option<AccessId> {
        self.texts.get(&number).copied()
    }

    /// The node with the focus; `None` also if its element is not shown or
    /// is hidden from assistive technology.
    pub fn focus(&self) -> Option<AccessId> {
        self.of(self.focus?)
    }

    /// The marker of a list item, by its element's index.
    pub fn marker(&self, element: usize) -> Option<AccessId> {
        self.markers.get(&element).copied()
    }

    /// The `svg`s with no words for them, by their elements' indexes: they
    /// are taken for decoration, as most are icons. A check for
    /// accessibility may ask for `alt`.
    pub fn undescribed(&self) -> &[usize] {
        &self.undescribed
    }

    /// What a node is called: its `aria-label`; an image's `alt`; for a
    /// heading, link, button, cell and the like the text in it, and for a
    /// table or figure its caption's. Empty if nothing names it.
    ///
    /// It is from the tree, so a field's text, which layout is given, is not
    /// in it: see [`Places::text`](crate::Places::text).
    pub fn name(&self, id: AccessId) -> Cow<'_, str> {
        let Some(node) = self.get(id) else {
            return Cow::Borrowed("");
        };
        if let Some(own) = own_name(node) {
            return Cow::Borrowed(own);
        }
        let from = match node.role {
            Role::Table | Role::Figure => node
                .children
                .iter()
                .copied()
                .find(|c| self.get(*c).is_some_and(|n| n.role == Role::Caption)),
            role => named_by_content(role).then_some(id),
        };
        from.map_or(Cow::Borrowed(""), |from| Cow::Owned(self.words(from)))
    }

    /// The text in a node, each run of white space one space, boxes set
    /// apart, and what has a name of its own by that.
    fn words(&self, id: AccessId) -> String {
        let mut raw = String::new();
        let mut named = None;
        for step in self.walk_from(id) {
            let (Step::Enter(at) | Step::Leave(at)) = step;
            let Some(node) = self.get(at) else { continue };
            if let Some(id) = named {
                if step != Step::Leave(id) {
                    continue;
                }
                named = None;
            }
            if !node.inline {
                raw.push(' ');
            }
            if matches!(step, Step::Leave(_)) || node.role == Role::Marker {
                continue;
            }
            if let Some(text) = &node.text {
                raw.push_str(text);
            } else if at != id
                && let Some(own) = own_name(node)
            {
                raw.push_str(own);
                named = Some(at);
            }
        }
        raw.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
    }
}

const ROOT: AccessId = AccessId(0);

/// The name an attribute gives a node.
fn own_name(node: &AccessNode) -> Option<&str> {
    label(&node.aria).or(node.alt.as_deref())
}

/// An `aria-label` that says something.
fn label(aria: &Aria) -> Option<&str> {
    aria.label.as_deref().filter(|l| !l.trim().is_empty())
}

/// ARIA's roles that are named by what is in them, and text.
fn named_by_content(role: Role) -> bool {
    matches!(
        role,
        Role::Text
            | Role::Heading(_)
            | Role::Link
            | Role::Button
            | Role::Cell
            | Role::ColumnHeader
            | Role::RowHeader
            | Role::Row
            | Role::Checkbox
            | Role::Radio
            | Role::Switch
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckbox
            | Role::MenuItemRadio
            | Role::Option
            | Role::Tooltip
            | Role::TreeItem
    )
}

fn blank(role: Role, parent: Option<AccessId>, node: usize) -> AccessNode {
    AccessNode {
        role,
        parent,
        children: Vec::new(),
        node,
        inline: false,
        apart: false,
        lang: None,
        text: None,
        alt: None,
        href: None,
        scope: None,
        row_span: None,
        col_span: None,
        aria: Aria::default(),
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
    /// The language in effect.
    lang: Option<String>,
    /// The one in effect in each node made.
    langs: Vec<Option<String>>,
    out: AccessTree,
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

/// Whether a node of this role holds a line of text itself, as a paragraph
/// does, rather than in a run.
fn holds_text(role: Role) -> bool {
    named_by_content(role) && role != Role::Row
        || matches!(
            role,
            Role::Paragraph
                | Role::Caption
                | Role::Code
                | Role::ListItem
                | Role::TextBox
                | Role::SearchBox
                | Role::ComboBox
        )
}

/// Whether a role is of a list, a table or a part of one.
fn is_table_or_list(role: Role) -> bool {
    matches!(
        role,
        Role::List
            | Role::ListItem
            | Role::Table
            | Role::RowGroup(_)
            | Role::Row
            | Role::Cell
            | Role::ColumnHeader
            | Role::RowHeader
    )
}

/// What a cell says of its place in a table.
#[derive(Default)]
struct Cell {
    scope: Option<HeaderScope>,
    row_span: Option<u32>,
    col_span: Option<u32>,
}

impl<'t> Walk<'_, 't> {
    fn item(&self, i: usize) -> Option<&Item<'t>> {
        self.nodes.get(i)
    }

    fn style(&self, i: usize) -> Option<&ComputedStyle> {
        self.styles.get(self.item(i)?.index)
    }

    /// Adds a node for the element `node`, in the language in effect.
    fn add(&mut self, role: Role, parent: AccessId, node: usize) -> AccessId {
        let id = AccessId(self.out.nodes.len());
        let mut new = blank(role, Some(parent), node);
        if self.langs.get(parent.0) != Some(&self.lang) {
            new.lang.clone_from(&self.lang);
        }
        self.out.nodes.push(new);
        self.langs.push(self.lang.clone());
        if let Some(parent) = self.out.nodes.get_mut(parent.0) {
            parent.children.push(id);
        }
        id
    }

    fn set(&mut self, id: AccessId, change: impl FnOnce(&mut AccessNode)) {
        if let Some(node) = self.out.nodes.get_mut(id.0) {
            change(node);
        }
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

    /// Nodes in a box, the element `within`: runs of inline ones, each a
    /// paragraph, among boxes. With `own` the box has the node `parent`,
    /// which may hold a lone run itself; with `items` every node is a box
    /// (flex, grid).
    fn flow(&mut self, within: usize, nodes: &[usize], parent: AccessId, own: bool, items: bool) {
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
                    self.node(i, parent, false);
                }
                continue;
            }
            let holds = own && self.out.get(parent).is_some_and(|n| holds_text(n.role));
            let holder = if lone && holds {
                parent
            } else {
                self.add(Role::Run, parent, within)
            };
            self.run(&nodes, holder, &mut false);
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

    /// A run's nodes, in `holder`. `apart` says that something left out was
    /// the last thing on the line.
    fn run(&mut self, nodes: &[usize], holder: AccessId, apart: &mut bool) {
        for &i in nodes {
            let level = self.level(i, false);
            let Some(item) = self.nodes.get(i) else {
                continue;
            };
            if level == Level::None {
                continue;
            }
            let before = self.out.nodes.len();
            if let Node::Text(text) = item.node {
                let node = self.out.get(holder).map_or(0, |n| n.node);
                let id = self.add(Role::Text, holder, node);
                self.set(id, |n| {
                    n.inline = true;
                    if let Text::Literal(text) = text {
                        n.text = Some(text.clone());
                    }
                });
                self.out.texts.insert(item.text, id);
            } else if level != Level::Inline {
                self.node(i, holder, true);
                *apart |= before == self.out.nodes.len();
            } else if let Node::Element(e) = item.node {
                if e.props.aria.hidden == Some(true) {
                    *apart = true;
                    continue;
                }
                let outer = self.enter(item.node);
                let own_lang = e.props.lang.is_some() && self.lang != outer;
                let focused = self.out.focus == Some(item.index);
                let role = self
                    .role(i, e, holder)
                    // A list or table laid out as text is none, as browsers
                    // have it, unless its attribute says so.
                    .filter(|r| e.props.role.is_some() || !is_table_or_list(*r))
                    .or((own_lang || focused).then_some(Role::Generic));
                match role {
                    Some(role) => {
                        let id = self.element_node(i, item.index, e, role, holder);
                        self.set(id, |n| {
                            n.inline = true;
                            n.apart = *apart;
                        });
                        // What it ends with goes for what follows it.
                        *apart = false;
                        self.run(&item.children, id, apart);
                    }
                    None => self.run(&item.children, holder, apart),
                }
                self.lang = outer;
                continue;
            }
            if let Some(new) = self.out.nodes.get_mut(before) {
                new.apart = *apart;
                *apart = false;
            }
        }
    }

    /// Puts a node's language in effect; gives the one before.
    fn enter(&mut self, node: &Node) -> Option<String> {
        let outer = self.lang.clone();
        if let Some(lang) = node.props().and_then(|p| p.lang.clone()) {
            self.lang = Some(lang);
        }
        outer
    }

    /// A box: its node, if it means something or stands in a line of text,
    /// and what is in it.
    fn node(&mut self, i: usize, parent: AccessId, in_line: bool) {
        let Some(item) = self.nodes.get(i) else {
            return;
        };
        if item
            .node
            .props()
            .is_some_and(|p| p.aria.hidden == Some(true))
        {
            return;
        }
        let outer = self.enter(item.node);
        match item.node {
            Node::Text(_) => {}
            Node::Image(_) | Node::Vector(_) => self.image(item, parent),
            Node::Element(e) => {
                let display = self.style(i).map_or(Display::Block, |s| s.display);
                let items = matches!(display, Display::Flex | Display::Grid);
                let role = self.role(i, e, parent);
                match role {
                    Some(role) => {
                        let id = self.element_node(i, item.index, e, role, parent);
                        if role == Role::ListItem && self.marked(i) {
                            let marker = self.add(Role::Marker, id, item.index);
                            self.set(marker, |n| n.inline = true);
                            self.out.markers.insert(item.index, marker);
                        }
                        self.flow(item.index, &item.children, id, true, items);
                    }
                    None if in_line => {
                        let id = self.add(Role::Generic, parent, item.index);
                        self.out.elements.insert(item.index, id);
                        self.flow(item.index, &item.children, id, false, items);
                    }
                    None => self.flow(item.index, &item.children, parent, false, items),
                }
            }
        }
        self.lang = outer;
    }

    /// Whether a list item shows a marker.
    fn marked(&self, i: usize) -> bool {
        self.style(i).is_some_and(|s| {
            s.display == Display::ListItem && s.list_style_type != ListStyleType::None
        })
    }

    /// An element's node, with what its attributes say.
    fn element_node(
        &mut self,
        i: usize,
        index: usize,
        e: &Element,
        role: Role,
        parent: AccessId,
    ) -> AccessId {
        let id = self.add(role, parent, index);
        let cell = matches!(role, Role::Cell | Role::ColumnHeader | Role::RowHeader)
            .then(|| self.cell(i, e))
            .unwrap_or_default();
        self.set(id, |n| {
            n.aria.clone_from(&e.props.aria);
            n.href.clone_from(&e.href);
            (n.scope, n.row_span, n.col_span) = (cell.scope, cell.row_span, cell.col_span);
        });
        self.out.elements.insert(index, id);
        id
    }

    /// An image: left out if its `alt` is empty, which says it is
    /// decoration, or its role says so. A drawing nothing describes is taken
    /// for decoration too.
    fn image(&mut self, item: &Item<'t>, parent: AccessId) {
        let Some(props) = item.node.props() else {
            return;
        };
        // With the focus on it, it is there whatever it says of itself.
        let shown = label(&props.aria).is_some() || self.out.focus == Some(item.index);
        let role = match props.role {
            Some(Role::Presentation) if !shown => return,
            Some(role) if role != Role::Presentation => role,
            _ if shown || is_described(item.node) => Role::Image,
            _ => {
                if alt(item.node).flatten().is_none() && matches!(item.node, Node::Vector(_)) {
                    self.out.undescribed.push(item.index);
                }
                return;
            }
        };
        let id = self.add(role, parent, item.index);
        let alt = alt(item.node).flatten().map(str::to_owned);
        self.set(id, |n| {
            n.alt = alt;
            n.aria.clone_from(&props.aria);
        });
        self.out.elements.insert(item.index, id);
    }

    /// The nearest role around that a list's or table's parts go by: past
    /// those that only group.
    fn around(&self, parent: AccessId) -> Role {
        let mut at = Some(parent);
        while let Some(node) = at.and_then(|id| self.out.get(id)) {
            match node.role {
                Role::Generic
                | Role::Group
                | Role::Main
                | Role::Banner
                | Role::ContentInfo
                | Role::Figure => at = node.parent,
                role => return role,
            }
        }
        Role::Document
    }

    /// What an element is: what `role` says, or its tag. A part of a list or
    /// table outside one is a plain box.
    fn role(&self, i: usize, e: &Element, parent: AccessId) -> Option<Role> {
        let around = self.around(parent);
        let tag = match e.tag {
            Tag::H1 => Some(Role::Heading(1)),
            Tag::H2 => Some(Role::Heading(2)),
            Tag::H3 => Some(Role::Heading(3)),
            Tag::H4 => Some(Role::Heading(4)),
            Tag::H5 => Some(Role::Heading(5)),
            Tag::H6 => Some(Role::Heading(6)),
            Tag::P | Tag::Pre => Some(Role::Paragraph),
            Tag::Ul | Tag::Ol => Some(Role::List),
            Tag::Li => (around == Role::List).then_some(Role::ListItem),
            Tag::Table => Some(Role::Table),
            Tag::Thead => (around == Role::Table).then_some(Role::RowGroup(RowGroup::Head)),
            Tag::Tbody => (around == Role::Table).then_some(Role::RowGroup(RowGroup::Body)),
            Tag::Tfoot => (around == Role::Table).then_some(Role::RowGroup(RowGroup::Foot)),
            Tag::Tr => matches!(around, Role::Table | Role::RowGroup(_)).then_some(Role::Row),
            Tag::Td => (around == Role::Row).then_some(Role::Cell),
            Tag::Th => (around == Role::Row).then(|| match self.cell(i, e).scope {
                Some(HeaderScope::Row | HeaderScope::RowGroup) => Role::RowHeader,
                _ => Role::ColumnHeader,
            }),
            Tag::Caption | Tag::Figcaption => Some(Role::Caption),
            Tag::Figure => Some(Role::Figure),
            Tag::Section => Some(Role::Region),
            Tag::Nav => Some(Role::Navigation),
            Tag::Aside => Some(Role::Complementary),
            Tag::Main => Some(Role::Main),
            Tag::Article => Some(Role::Article),
            // Of the page, not of a part of it.
            Tag::Header => (!self.in_section(i)).then_some(Role::Banner),
            Tag::Footer => (!self.in_section(i)).then_some(Role::ContentInfo),
            Tag::Blockquote => Some(Role::Blockquote),
            Tag::Code => Some(Role::Code),
            Tag::Hr => Some(Role::Separator),
            Tag::A => e.href.is_some().then_some(Role::Link),
            _ => None,
        };
        let role = match (e.props.role, tag) {
            (None, tag) => tag,
            (Some(Role::Presentation), _) => None,
            // The attribute gives no level: the tag may.
            (Some(Role::Heading(2)), Some(Role::Heading(level))) => Some(Role::Heading(level)),
            (role, _) => role,
        };
        let mut said = e.props.aria.clone();
        said.hidden = None;
        let focused = self
            .item(i)
            .is_some_and(|item| self.out.focus == Some(item.index));
        role.or((focused || said != Aria::default()).then_some(Role::Generic))
    }

    /// Whether an element is in a part of the page with a meaning of its own.
    fn in_section(&self, i: usize) -> bool {
        let mut at = self.parent(i);
        while let Some(i) = at {
            let sections = [Tag::Article, Tag::Aside, Tag::Main, Tag::Nav, Tag::Section];
            if sections.into_iter().any(|tag| self.is(i, tag)) {
                return true;
            }
            at = self.parent(i);
        }
        false
    }

    /// A cell's spans, cut to its row group as layout cuts them, and a
    /// header's scope.
    fn cell(&self, i: usize, e: &Element) -> Cell {
        let mut out = Cell::default();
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
        if e.tag == Tag::Th || e.scope.is_some() {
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

/// Whether an image or drawing is more than decoration: one with words for
/// it, or an `img` that does not say it is decoration.
fn is_described(node: &Node) -> bool {
    match alt(node) {
        Some(Some(text)) => !text.trim().is_empty(),
        Some(None) => matches!(node, Node::Image(_)),
        None => false,
    }
}
