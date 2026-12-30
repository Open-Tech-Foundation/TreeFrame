//! The box tree: elements and text sorted into block, inline and flex boxes
//! as CSS's display types make them, with anonymous blocks where inline and
//! block content mix.

use std::sync::Arc;

use otf_2d_engine_draw::parse_path;
use otf_treeframe_nodes::{
    CancelToken, Error, ImageSource, Node, NodePath, Paint, Segment, Shape, ShapeKind, Tag, Text,
    Tree, Vector,
};
use otf_treeframe_style::{
    BorderStyle, ComputedStyle, Direction, Display, LayerImage, Length, ListStyleType, Position,
    Radius, Styles, TextAlign, TextTransform, VerticalAlign, WhiteSpace, svg_paint,
};

use crate::{FieldText, ImageSizer, LayoutOptions};

/// A box.
#[derive(Debug)]
pub(crate) struct BoxNode {
    /// Unique in the tree, for caches.
    pub id: usize,
    /// Index into the arena of styles.
    pub style: usize,
    /// The element's index in document order; `None` for anonymous boxes.
    pub node: Option<usize>,
    /// The element's step in node paths, for errors.
    pub segment: Option<Segment>,
    pub kind: BoxKind,
    /// `absolute` or `fixed`: out of flow.
    pub out_of_flow: bool,
    /// A `list-item`'s marker, hanging beside it.
    pub marker: Option<Box<Marker>>,
}

/// A list item's marker: a box of its own, laid out apart from the item.
#[derive(Debug)]
pub(crate) enum Marker {
    /// Its number, as a one-line paragraph.
    Text(BoxNode),
    /// A disc, circle or square, by the style that paints it: a background
    /// or border in the item's colour.
    Symbol {
        style: usize,
        /// A circle's 1 px line runs along the shape's edge.
        hollow: bool,
    },
}

#[derive(Debug)]
pub(crate) enum BoxKind {
    /// A block container whose children are block-level.
    Flow(Vec<BoxNode>),
    /// A block container holding one inline formatting context.
    Inline(Vec<InlineItem>),
    /// A flex container and its items.
    Flex(Vec<BoxNode>),
    /// A grid container and its items.
    Grid(Vec<BoxNode>),
    /// A table: its row groups and captions, in source order.
    Table(Vec<BoxNode>),
    /// A row group (`thead`, `tbody`, `tfoot`) and its rows.
    TableGroup(Vec<BoxNode>),
    /// A row: its cells, each a block container, with its span.
    TableRow(Vec<(BoxNode, Span)>),
    /// An image or inline `svg`, with its intrinsic size in CSS px.
    Image {
        node: usize,
        width: f32,
        height: f32,
        /// The `svg`, for a vector.
        vector: Option<Arc<Vector>>,
    },
}

/// One piece of inline content.
#[derive(Debug)]
pub(crate) enum InlineItem {
    /// Text in a style (its parent element's). A field's says which it is.
    Text {
        text: String,
        style: usize,
        field: Option<FieldId>,
        /// Which of the tree's text nodes it is; `None` for a marker's.
        number: Option<usize>,
    },
    /// An inline element starts. With `dir`, its text is ordered apart from
    /// the text around it, in this direction (HTML's `[dir] { unicode-bidi:
    /// isolate }`).
    Open {
        style: usize,
        node: usize,
        isolate: Option<Direction>,
    },
    /// The innermost open inline element ends.
    Close,
    /// An inline-block or inline image: one unbreakable object.
    Atomic(BoxNode),
    /// An absolutely positioned box among the text.
    OutOfFlow(BoxNode),
    /// A forced line break (`br`), in its parent's style.
    Break { style: usize },
}

/// Which field a piece of text is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FieldId {
    pub name: String,
    /// Which of the tree's fields, from 0 in document order.
    pub number: usize,
}

/// An `svg`'s intrinsic size (its ratio, when only that is known): its
/// `width` and `height`, the `viewBox`'s ratio for a missing one, and
/// 300 × 150 without either, as in browsers. (With only a `viewBox`, its
/// style is `width: 100%`, from otf-treeframe-style.)
fn vector_size(vector: &Vector) -> (f32, f32) {
    let ratio = vector
        .view_box
        .map(|vb| vb.width / vb.height)
        .filter(|r| r.is_finite() && *r > 0.0);
    let (w, h) = match (vector.width, vector.height, ratio) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some(r)) => (w, w / r),
        (None, Some(h), Some(r)) => (h * r, h),
        (None, None, Some(_)) => vector
            .view_box
            .map_or((300.0, 150.0), |vb| (vb.width, vb.height)),
        (w, h, None) => (w.unwrap_or(300.0), h.unwrap_or(150.0)),
    };
    (w as f32, h as f32)
}

/// Pushes shapes with their paths so the first is popped first.
fn push_shapes<'s>(stack: &mut Vec<(&'s Shape, NodePath)>, shapes: &'s [Shape], at: &NodePath) {
    let start = stack.len();
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for shape in shapes {
        let count = counts.entry(shape.name()).or_insert(0);
        *count += 1;
        let mut path = at.clone();
        path.push(Segment::child(shape.name(), *count));
        stack.push((shape, path));
    }
    if let Some(pushed) = stack.get_mut(start..) {
        pushed.reverse();
    }
}

/// The first 40 characters of a value, for an error message.
fn short(text: &str) -> String {
    match text.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", text.get(..i).unwrap_or(text)),
        None => text.to_owned(),
    }
}

/// How far a table cell reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub cols: u32,
    /// 0 is to the end of the row group.
    pub rows: u32,
}

/// Which table part's children are being read.
#[derive(Clone, Copy)]
enum Part {
    Table,
    Group,
    Row,
}

pub(crate) struct Builder<'a> {
    pub styles: Vec<ComputedStyle>,
    /// Each style's language (`lang`), by the same index.
    pub langs: Vec<Option<String>>,
    image_size: ImageSizer<'a>,
    next_id: usize,
    next_style: usize,
    path: NodePath,
    /// What fields read.
    field_text: FieldText<'a>,
    /// The area `fixed` boxes are laid out for, given to `field_text`.
    area: Option<usize>,
    /// Fields met so far.
    next_field: usize,
    /// Stops it between nodes.
    pub cancel: CancelToken,
    /// How many text nodes came before.
    next_text: usize,
    /// Elements that are links or have an `id`: their inline boxes are
    /// kept, so their areas are known.
    pub anchors: std::collections::HashSet<usize>,
    /// When checking: the problems met, each skipped so building goes on.
    /// `None` stops at the first.
    pub problems: Option<Vec<Error>>,
    /// The `list-item` counter of each list being read, innermost last:
    /// `ul` and `ol` start one at 0, each list item adds 1 (HTML's
    /// `counter-reset: list-item`).
    counters: Vec<u32>,
    /// The next node is a table part's child: it may be a table part.
    pub table_part: bool,
}

/// What one child turns into.
enum Built {
    None,
    Block(BoxNode),
    Inline(Vec<InlineItem>),
}

impl<'a> Builder<'a> {
    pub(crate) fn new(styles: &Styles, options: &LayoutOptions<'a>, area: Option<usize>) -> Self {
        Self {
            styles: styles.iter().cloned().collect(),
            langs: (0..styles.len())
                .map(|i| styles.lang(i).map(str::to_owned))
                .collect(),
            image_size: options.image_size,
            next_id: 0,
            next_style: 0,
            path: NodePath::new(),
            field_text: options.fields,
            area,
            next_field: 0,
            next_text: 0,
            anchors: std::collections::HashSet::new(),
            problems: None,
            table_part: false,
            counters: vec![0],
            cancel: CancelToken::new(),
        }
    }

    /// A problem, at the current node unless it names its own: kept when
    /// checking, so the caller goes on without what failed; returned
    /// otherwise.
    fn report(&mut self, error: Error) -> Result<(), Error> {
        let error = if error.path().is_some() {
            error
        } else {
            error.at(&self.path)
        };
        match &mut self.problems {
            Some(problems) => {
                problems.push(error);
                Ok(())
            }
            None => Err(error),
        }
    }

    fn id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }

    fn anonymous(&mut self, parent: usize, display: Display) -> usize {
        let parent_index = parent;
        let parent = self
            .styles
            .get(parent)
            .cloned()
            .unwrap_or_else(ComputedStyle::initial);
        let mut style = ComputedStyle::inherit(&parent);
        style.display = display;
        let lang = self.langs.get(parent_index).cloned().flatten();
        self.styles.push(style);
        self.langs.resize(self.styles.len() - 1, None);
        self.langs.push(lang);
        self.styles.len() - 1
    }

    /// The root's box: always block-level.
    pub(crate) fn root(&mut self, tree: &Tree) -> Result<Option<BoxNode>, Error> {
        let root = tree.root();
        let segment = Segment::root(root.name()).with_id(root.id());
        Ok(match self.node(root, segment)? {
            Built::None => None,
            Built::Block(b) => Some(b),
            Built::Inline(items) => {
                // An inline root still makes a block of its own.
                let style = self.anonymous(0, Display::Block);
                let id = self.id();
                Some(BoxNode {
                    id,
                    style,
                    node: None,
                    segment: None,
                    kind: BoxKind::Inline(items),
                    out_of_flow: false,
                    marker: None,
                })
            }
        })
    }

    fn style(&self, index: usize) -> &ComputedStyle {
        // Every element has a style; the arena is built from them all.
        self.styles
            .get(index)
            .unwrap_or_else(|| unreachable_style())
    }

    fn node(&mut self, node: &Node, segment: Segment) -> Result<Built, Error> {
        self.cancel.check()?;
        let index = match node {
            Node::Text(_) => return Ok(Built::None),
            _ => {
                let index = self.next_style;
                self.next_style += 1;
                index
            }
        };
        self.path.push(segment.clone());
        let built = self.element(node, index, segment);
        let built = built.map_err(|e| {
            if e.path().is_some() {
                e
            } else {
                e.at(&self.path)
            }
        });
        self.path.pop();
        built
    }

    fn element(&mut self, node: &Node, index: usize, segment: Segment) -> Result<Built, Error> {
        if let Node::Element(e) = node
            && (e.href.is_some() || node.id().is_some())
        {
            self.anchors.insert(index);
        }
        let style = self.style(index);
        let display = style.display;
        let out_of_flow = matches!(style.position, Position::Absolute | Position::Fixed);
        let vertical_align = style.vertical_align.clone();
        if display == Display::None {
            self.skip_children(node);
            return Ok(Built::None);
        }
        let named: Vec<String> = style
            .background_image
            .iter()
            .chain(&style.mask_image)
            .filter_map(|m| match m {
                LayerImage::Url(key) => Some(key.clone()),
                _ => None,
            })
            .collect();
        for key in named {
            if let Err(e) = (self.image_size)(index, &ImageSource::Key(key)) {
                self.report(e)?;
            }
        }
        let in_table = std::mem::take(&mut self.table_part);
        if !in_table
            && matches!(
                display,
                Display::TableHeaderGroup
                    | Display::TableRowGroup
                    | Display::TableFooterGroup
                    | Display::TableRow
                    | Display::TableCaption
            )
        {
            self.report(
                Error::unsupported(format!(
                    "<{}> with display {display:?} outside a table (TreeFrame makes no anonymous \
                     table boxes)",
                    node.name()
                ))
                .with_hint(otf_treeframe_style::gaps::layout_hint(
                    "misplaced table content",
                )),
            )?;
        }
        let id = self.id();
        let make = |kind, out_of_flow| BoxNode {
            id,
            style: index,
            node: Some(index),
            segment: Some(segment.clone()),
            kind,
            out_of_flow,
            marker: None,
        };
        let marker = if display == Display::ListItem {
            self.marker(index)
        } else {
            None
        };
        let is_list = matches!(node, Node::Element(e) if matches!(e.tag, Tag::Ul | Tag::Ol));
        if is_list {
            self.counters.push(0);
        }
        let kind = match node {
            Node::Image(image) => {
                let (width, height) = match (self.image_size)(index, &image.src) {
                    Ok(size) => size,
                    Err(e) => {
                        self.report(e)?;
                        (0.0, 0.0)
                    }
                };
                BoxKind::Image {
                    node: index,
                    width,
                    height,
                    vector: None,
                }
            }
            Node::Vector(vector) => {
                self.check_vector(vector)?;
                let (width, height) = vector_size(vector);
                BoxKind::Image {
                    node: index,
                    width,
                    height,
                    vector: Some(Arc::new(vector.clone())),
                }
            }
            Node::Text(_) => return Ok(Built::None),
            Node::Element(element) => match display {
                Display::Grid => BoxKind::Grid(self.flex_items(&element.children, index)?),
                Display::Table => {
                    let parts = self.table_parts(&element.children, Part::Table)?;
                    BoxKind::Table(self.imply_tbody(parts, index))
                }
                Display::TableHeaderGroup | Display::TableRowGroup | Display::TableFooterGroup => {
                    BoxKind::TableGroup(
                        self.table_parts(&element.children, Part::Group)?
                            .into_iter()
                            .map(|(b, _)| b)
                            .collect(),
                    )
                }
                Display::TableRow => {
                    BoxKind::TableRow(self.table_parts(&element.children, Part::Row)?)
                }
                Display::Flex => BoxKind::Flex(self.flex_items(&element.children, index)?),
                Display::Inline if !out_of_flow => {
                    let (blocks, items) = self.children(&element.children, index)?;
                    if !blocks
                        && matches!(vertical_align, VerticalAlign::Top | VerticalAlign::Bottom)
                    {
                        // The line box's top and bottom come out of
                        // layout_spans after every span is placed.
                        self.report(
                            Error::unsupported(
                                "vertical-align: top or bottom (align-top, align-bottom)",
                            )
                            .with_hint(otf_treeframe_style::gaps::layout_hint("align-top")),
                        )?;
                    }
                    if blocks {
                        // A block inside an inline element: the element
                        // becomes a block, a simplification of CSS's split.
                        self.flow(items, index)
                    } else {
                        let mut all = vec![InlineItem::Open {
                            style: index,
                            node: index,
                            isolate: element
                                .props
                                .dir
                                .is_some()
                                .then(|| self.style(index).direction),
                        }];
                        all.extend(items.into_iter().filter_map(Piece::into_inline));
                        all.push(InlineItem::Close);
                        return Ok(Built::Inline(all));
                    }
                }
                _ => {
                    let (_, items) = self.children(&element.children, index)?;
                    self.flow(items, index)
                }
            },
        };
        if is_list {
            self.counters.pop();
        }
        let mut b = make(kind, out_of_flow);
        b.marker = marker;
        if out_of_flow {
            return Ok(Built::Block(b));
        }
        let atomic = matches!(display, Display::InlineBlock | Display::Inline);
        if atomic && matches!(vertical_align, VerticalAlign::Top | VerticalAlign::Bottom) {
            // The line box's top and bottom come out of layout_spans, after
            // the atom's place on the baseline is fixed.
            self.report(
                Error::unsupported("vertical-align: top or bottom (align-top, align-bottom)")
                    .with_hint(otf_treeframe_style::gaps::layout_hint("align-top")),
            )?;
        }
        Ok(match (display, &b.kind) {
            (Display::InlineBlock | Display::Inline, _) => {
                Built::Inline(vec![InlineItem::Atomic(b)])
            }
            _ => Built::Block(b),
        })
    }

    /// Counts a list item and makes its marker, if its style has one.
    fn marker(&mut self, item: usize) -> Option<Box<Marker>> {
        let n = match self.counters.last_mut() {
            Some(n) => {
                *n = n.saturating_add(1);
                *n
            }
            None => 1,
        };
        let kind = self.style(item).list_style_type;
        if kind == ListStyleType::None {
            return None;
        }
        let style = self.anonymous(item, Display::Block);
        let Some(text) = kind.text(n) else {
            let s = self.styles.get_mut(style)?;
            let hollow = kind == ListStyleType::Circle;
            if kind != ListStyleType::Square {
                let round = Radius::Length(Length::Percent(50.0));
                s.border_top_left_radius = round.clone();
                s.border_top_right_radius = round.clone();
                s.border_bottom_right_radius = round.clone();
                s.border_bottom_left_radius = round.clone();
            }
            if hollow {
                s.border_top_style = BorderStyle::Solid;
                s.border_right_style = BorderStyle::Solid;
                s.border_bottom_style = BorderStyle::Solid;
                s.border_left_style = BorderStyle::Solid;
            } else {
                s.background_color = s.color.clone();
            }
            return Some(Box::new(Marker::Symbol { style, hollow }));
        };
        if let Some(s) = self.styles.get_mut(style) {
            // CSS Lists 3 §3.2's rules for `::marker`, and no alignment: the
            // marker's box is as wide as its text.
            s.white_space = WhiteSpace::Nowrap;
            s.text_transform = TextTransform::None;
            s.text_align = TextAlign::Start;
            s.text_align_last = None;
        }
        let id = self.id();
        Some(Box::new(Marker::Text(BoxNode {
            id,
            style,
            node: None,
            segment: None,
            kind: BoxKind::Inline(vec![InlineItem::Text {
                text,
                style,
                field: None,
                number: None,
            }]),
            out_of_flow: false,
            marker: None,
        })))
    }

    /// A table part's children, which must be the parts it holds: row
    /// groups or rows in a table, rows in a group, cells in a row (each with
    /// its column span). Whitespace text between them is dropped; anything
    /// else is unsupported (CSS would wrap it in anonymous table boxes).
    fn table_parts(
        &mut self,
        children: &[Node],
        part: Part,
    ) -> Result<Vec<(BoxNode, Span)>, Error> {
        let mut out = Vec::new();
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let holder = match part {
            Part::Table => "a table",
            Part::Group => "a row group",
            Part::Row => "a table row",
        };
        for child in children {
            let count = counts.entry(child.name()).or_insert(0);
            *count += 1;
            let segment = Segment::child(child.name(), *count).with_id(child.id());
            let misplaced = |what: &str, path: &NodePath| {
                let mut path = path.clone();
                path.push(segment.clone());
                Error::unsupported(format!(
                    "{what} directly in {holder} (TreeFrame makes no anonymous table boxes)"
                ))
                .at(&path)
                .with_hint(otf_treeframe_style::gaps::layout_hint(
                    "misplaced table content",
                ))
            };
            if let Node::Text(text) = child {
                let blank = match text {
                    Text::Literal(s) => s.chars().all(char::is_whitespace),
                    _ => false,
                };
                if blank {
                    continue;
                }
                let e = misplaced("text", &self.path);
                self.report(e)?;
                continue;
            }
            let span = match child {
                Node::Element(e) => Span {
                    cols: e.col_span.unwrap_or(1).max(1),
                    rows: e.row_span.unwrap_or(1),
                },
                _ => Span { cols: 1, rows: 1 },
            };
            self.table_part = true;
            match self.node(child, segment.clone())? {
                Built::None => {}
                Built::Block(b) => {
                    let display = self.style(b.style).display;
                    let fits = match part {
                        Part::Table => matches!(
                            display,
                            Display::TableHeaderGroup
                                | Display::TableRowGroup
                                | Display::TableFooterGroup
                                | Display::TableRow
                                | Display::TableCaption
                        ),
                        Part::Group => display == Display::TableRow,
                        Part::Row => display == Display::TableCell,
                    };
                    if !fits || b.out_of_flow {
                        let what = format!("<{}> with display {display:?}", child.name());
                        let e = misplaced(&what, &self.path);
                        self.report(e)?;
                        continue;
                    }
                    out.push((b, span));
                }
                Built::Inline(_) => {
                    let e = misplaced(&format!("inline <{}>", child.name()), &self.path);
                    self.report(e)?;
                }
            }
        }
        Ok(out)
    }

    /// Reads every paint value and path in an `svg` now, so a bad one fails
    /// with the path of the shape it is on, not when painting.
    fn check_vector(&mut self, vector: &Vector) -> Result<(), Error> {
        let paint = |p: &Paint| -> Result<(), Error> {
            for (name, value) in [("fill", &p.fill), ("stroke", &p.stroke)] {
                if let Some(text) = value {
                    svg_paint(text).map_err(|why| {
                        Error::invalid(format!("svg {name} \"{}\": {why}", short(text)))
                    })?;
                }
            }
            Ok(())
        };
        if let Err(e) = paint(&vector.paint) {
            self.report(e)?;
        }
        // Each shape with its path, children numbered among same-named
        // siblings, as validation numbers them.
        let mut stack: Vec<(&Shape, NodePath)> = Vec::new();
        push_shapes(&mut stack, &vector.children, &self.path);
        while let Some((shape, path)) = stack.pop() {
            if let Err(e) = paint(&shape.paint) {
                self.report(e.at(&path))?;
            }
            match &shape.kind {
                ShapeKind::Path { d } => {
                    if let Err(why) = parse_path(d) {
                        self.report(
                            Error::invalid(format!("svg path \"{}\": {why}", short(d))).at(&path),
                        )?;
                    }
                }
                ShapeKind::Group { children } => push_shapes(&mut stack, children, &path),
                _ => {}
            }
        }
        Ok(())
    }

    /// Wraps each run of rows directly in a table in a `tbody`, as HTML's
    /// parser does: an anonymous group with the browser's `tbody` style.
    fn imply_tbody(&mut self, parts: Vec<(BoxNode, Span)>, table: usize) -> Vec<BoxNode> {
        let mut out = Vec::new();
        let mut run: Vec<BoxNode> = Vec::new();
        let close = |this: &mut Self, run: &mut Vec<BoxNode>, out: &mut Vec<BoxNode>| {
            if run.is_empty() {
                return;
            }
            let style = this.anonymous(table, Display::TableRowGroup);
            if let Some(s) = this.styles.get_mut(style) {
                s.vertical_align = VerticalAlign::Middle;
            }
            let id = this.id();
            out.push(BoxNode {
                id,
                style,
                node: None,
                segment: None,
                kind: BoxKind::TableGroup(std::mem::take(run)),
                out_of_flow: false,
                marker: None,
            });
        };
        for (part, _) in parts {
            if matches!(part.kind, BoxKind::TableRow(_)) {
                run.push(part);
            } else {
                close(self, &mut run, &mut out);
                out.push(part);
            }
        }
        close(self, &mut run, &mut out);
        out
    }

    /// Advances the style counter past a subtree that makes no boxes.
    fn skip_children(&mut self, node: &Node) {
        let mut stack: Vec<&Node> = match node {
            Node::Element(e) => e.children.iter().collect(),
            _ => Vec::new(),
        };
        while let Some(n) = stack.pop() {
            match n {
                // Fields count in document order, shown or not.
                Node::Text(text) => {
                    self.next_text += 1;
                    if let Text::Field(_) = text {
                        self.next_field += 1;
                    }
                }
                Node::Element(e) => {
                    self.next_style += 1;
                    stack.extend(e.children.iter());
                }
                Node::Image(_) | Node::Vector(_) => self.next_style += 1,
            }
        }
    }

    /// A node's children as pieces, and whether any is block-level.
    fn children(&mut self, children: &[Node], parent: usize) -> Result<(bool, Vec<Piece>), Error> {
        let mut pieces = Vec::new();
        let mut blocks = false;
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for child in children {
            let count = counts.entry(child.name()).or_insert(0);
            *count += 1;
            match child {
                Node::Text(text) => {
                    let number = Some(self.next_text);
                    self.next_text += 1;
                    let (text, field) = match text {
                        Text::Literal(s) => (s.clone(), None),
                        Text::Field(name) => {
                            let id = FieldId {
                                name: name.clone(),
                                number: self.next_field,
                            };
                            self.next_field += 1;
                            let text = match (self.field_text)(name, id.number, self.area) {
                                Ok(text) => text,
                                Err(e) => {
                                    self.path.push(Segment::child(name, *count));
                                    let reported = self.report(e);
                                    self.path.pop();
                                    reported?;
                                    String::new()
                                }
                            };
                            (text, Some(id))
                        }
                        _ => (String::new(), None),
                    };
                    pieces.push(Piece::Inline(InlineItem::Text {
                        text,
                        style: parent,
                        field,
                        number,
                    }));
                }
                _ => {
                    let is_br =
                        matches!(child, Node::Element(e) if e.tag == otf_treeframe_nodes::Tag::Br);
                    let segment = Segment::child(child.name(), *count).with_id(child.id());
                    if is_br {
                        let index = self.next_style;
                        self.next_style += 1;
                        if self.style(index).display != Display::None {
                            pieces.push(Piece::Inline(InlineItem::Break { style: parent }));
                        }
                        continue;
                    }
                    match self.node(child, segment)? {
                        Built::None => {}
                        Built::Block(b) if b.out_of_flow => pieces.push(Piece::OutOfFlow(b)),
                        Built::Block(b) => {
                            blocks = true;
                            pieces.push(Piece::Block(b));
                        }
                        Built::Inline(items) => pieces.extend(items.into_iter().map(Piece::Inline)),
                    }
                }
            }
        }
        Ok((blocks, pieces))
    }

    /// A block container from pieces: inline runs among blocks go into
    /// anonymous blocks.
    fn flow(&mut self, pieces: Vec<Piece>, parent: usize) -> BoxKind {
        let has_blocks = pieces.iter().any(|p| matches!(p, Piece::Block(_)));
        if !has_blocks {
            return BoxKind::Inline(pieces.into_iter().filter_map(Piece::into_inline).collect());
        }
        let mut boxes = Vec::new();
        let mut run: Vec<InlineItem> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Block(b) => {
                    self.close_run(&mut run, &mut boxes, parent);
                    boxes.push(b);
                }
                Piece::OutOfFlow(b) => {
                    if run.is_empty() {
                        boxes.push(b);
                    } else {
                        run.push(InlineItem::OutOfFlow(b));
                    }
                }
                Piece::Inline(item) => run.push(item),
            }
        }
        self.close_run(&mut run, &mut boxes, parent);
        BoxKind::Flow(boxes)
    }

    fn close_run(&mut self, run: &mut Vec<InlineItem>, boxes: &mut Vec<BoxNode>, parent: usize) {
        if run.is_empty() {
            return;
        }
        let items = std::mem::take(run);
        if is_blank(&items) {
            // Only collapsible spaces: CSS makes an empty anonymous block.
            for item in items {
                if let InlineItem::OutOfFlow(b) = item {
                    boxes.push(b);
                }
            }
            return;
        }
        let style = self.anonymous(parent, Display::Block);
        let id = self.id();
        boxes.push(BoxNode {
            id,
            style,
            node: None,
            segment: None,
            kind: BoxKind::Inline(items),
            out_of_flow: false,
            marker: None,
        });
    }

    /// A flex container's items: each in-flow child is blockified; runs of
    /// text become anonymous items.
    fn flex_items(&mut self, children: &[Node], parent: usize) -> Result<Vec<BoxNode>, Error> {
        let (_, pieces) = self.children(children, parent)?;
        let mut items = Vec::new();
        let mut run: Vec<InlineItem> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Block(b) | Piece::OutOfFlow(b) => {
                    self.close_run(&mut run, &mut items, parent);
                    items.push(b);
                }
                Piece::Inline(InlineItem::Atomic(b)) => {
                    self.close_run(&mut run, &mut items, parent);
                    items.push(b);
                }
                Piece::Inline(item @ InlineItem::Open { .. }) if run.is_empty() => {
                    // An inline element as a flex item: blockified, it
                    // holds its own content.
                    run.push(item);
                }
                Piece::Inline(item) => {
                    let closes = matches!(item, InlineItem::Close);
                    run.push(item);
                    if closes
                        && balanced(&run)
                        && matches!(run.first(), Some(InlineItem::Open { .. }))
                    {
                        self.close_item(&mut run, &mut items);
                    }
                }
            }
        }
        self.close_run(&mut run, &mut items, parent);
        Ok(items)
    }

    /// An inline element that is a flex item: a block of its own content.
    fn close_item(&mut self, run: &mut Vec<InlineItem>, items: &mut Vec<BoxNode>) {
        let mut taken = std::mem::take(run);
        let Some(InlineItem::Open { style, node, .. }) = taken.first() else {
            return;
        };
        let (style, node) = (*style, *node);
        taken.remove(0);
        taken.pop();
        if let Some(s) = self.styles.get_mut(style) {
            s.display = Display::Block;
        }
        let id = self.id();
        items.push(BoxNode {
            id,
            style,
            node: Some(node),
            segment: None,
            kind: BoxKind::Inline(taken),
            out_of_flow: false,
            marker: None,
        });
    }
}

fn balanced(items: &[InlineItem]) -> bool {
    let mut depth = 0i32;
    for item in items {
        match item {
            InlineItem::Open { .. } => depth += 1,
            InlineItem::Close => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

/// Inline content with nothing but collapsible white space.
fn is_blank(items: &[InlineItem]) -> bool {
    items.iter().all(|item| match item {
        InlineItem::Text { text, .. } => {
            text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
        }
        InlineItem::OutOfFlow(_) => true,
        _ => false,
    })
}

enum Piece {
    Block(BoxNode),
    OutOfFlow(BoxNode),
    Inline(InlineItem),
}

impl Piece {
    fn into_inline(self) -> Option<InlineItem> {
        match self {
            Piece::Inline(item) => Some(item),
            Piece::OutOfFlow(b) => Some(InlineItem::OutOfFlow(b)),
            Piece::Block(_) => None,
        }
    }
}

fn unreachable_style() -> &'static ComputedStyle {
    static INITIAL: std::sync::OnceLock<ComputedStyle> = std::sync::OnceLock::new();
    INITIAL.get_or_init(ComputedStyle::initial)
}
