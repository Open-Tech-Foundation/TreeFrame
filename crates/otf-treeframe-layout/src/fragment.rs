//! What layout produces: a tree of positioned boxes, text and images.

use std::rc::Rc;
use std::sync::Arc;

use otf_fonts::Layout;
use otf_treeframe_nodes::Vector;
use otf_treeframe_style::{BorderStyle, Color, ComputedStyle};

use crate::fonts::Stack;

/// A rectangle in CSS px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// A rectangle at (`x`, `y`) of this size.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Four sides' sizes, in CSS px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    /// Top.
    pub top: f32,
    /// Right.
    pub right: f32,
    /// Bottom.
    pub bottom: f32,
    /// Left.
    pub left: f32,
}

impl Sides {
    /// Sides of these sizes.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// All four sides `size`.
    pub const fn all(size: f32) -> Self {
        Self::new(size, size, size, size)
    }

    /// Left plus right.
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Top plus bottom.
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// A laid-out tree: one frame, or what [`fragment`](crate::fragment) cuts
/// into pieces.
#[derive(Debug)]
pub struct Page {
    /// Its width, in CSS px.
    pub width: f32,
    /// Its height, in CSS px.
    pub height: f32,
    /// The styles fragments point into: the tree's elements in document
    /// order, then the anonymous boxes layout made.
    pub styles: Vec<ComputedStyle>,
    /// Where the root element is laid out: all of the page box, unless
    /// [`LayoutOptions::fixed_area`](crate::LayoutOptions) makes that larger.
    pub area: Rect,
    /// The page box: the area `fixed` boxes are placed in, holding them and
    /// the root element's fragment.
    pub root: Fragment,
}

/// A box placed on the page.
#[derive(Clone, Debug)]
pub struct Fragment {
    /// Its style, in [`Page::styles`].
    pub style: usize,
    /// Its element's index in document order (the tree's non-text nodes),
    /// or `None` for a box layout made (the page, anonymous blocks).
    pub node: Option<usize>,
    /// The border box, relative to the parent fragment's border box (the
    /// page's top left for the page's children).
    pub rect: Rect,
    /// Border widths, as laid out.
    pub border: Sides,
    /// Padding, as laid out.
    pub padding: Sides,
    /// What it holds besides child boxes.
    pub content: Content,
    /// Child boxes, in document order.
    pub children: Vec<Fragment>,
    /// A list item's marker, beside the box; its place is relative to the
    /// border box, like a child's.
    pub marker: Option<Box<Fragment>>,
    /// It is positioned (`relative`, `absolute` or `fixed`) and so paints
    /// after its parent's other children.
    pub positioned: bool,
    /// A `fixed` box: a child of the page box, placed in all of it.
    pub fixed: bool,
    /// The box began in an earlier piece: this piece has no top border,
    /// padding or corners (`box-decoration-break: slice`; with `clone` the
    /// piece has them, and this is false).
    pub cut_before: bool,
    /// The [`InlineGroup`] of its parent's text it paints in: an atomic
    /// inline in an inline element with an opacity, say.
    pub group: Option<usize>,
    /// How much of the box's top and bottom is a table's captions, which
    /// lie outside its border box: its background and borders leave them
    /// out.
    pub captions: (f32, f32),
    /// For a table's row or row group: where its background shows, behind
    /// its cells; for a list item's bullet: its room on the line, for
    /// pointers. Relative to the border box, which a cell spanning rows
    /// reaches out of.
    pub areas: Vec<Rect>,
    /// A copy of a box another piece has: a `thead` or `tfoot` at a break, or
    /// a `fixed` box after the first area. A document's structure holds each
    /// box once, so what a copy draws is no content.
    pub repeated: bool,
    /// The box goes on to a later piece: no bottom border, padding or
    /// corners on this piece.
    pub cut_after: bool,
}

impl Fragment {
    pub(crate) fn new(style: usize, node: Option<usize>, rect: Rect) -> Self {
        Self {
            style,
            node,
            rect,
            border: Sides::default(),
            padding: Sides::default(),
            content: Content::None,
            children: Vec::new(),
            marker: None,
            positioned: false,
            fixed: false,
            repeated: false,
            cut_before: false,
            cut_after: false,
            group: None,
            captions: (0.0, 0.0),
            areas: Vec::new(),
        }
    }

    /// Moves it by (`dx`, `dy`).
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        self.rect.x += dx;
        self.rect.y += dy;
    }
}

/// One collapsed table border: a run of a grid line, relative to the
/// table's border box once laid out.
#[derive(Clone, Debug)]
pub struct TableBorder {
    /// Where it is drawn.
    pub rect: Rect,
    /// Its colour; `currentcolor` reads `owner`'s colour.
    pub color: Color,
    /// The style (in [`Page::styles`](crate::Page)) the border came from.
    pub owner: usize,
    /// Solid or double.
    pub style: BorderStyle,
    /// A vertical line (between columns), else horizontal.
    pub vertical: bool,
}

impl TableBorder {
    pub(crate) fn new(
        rect: Rect,
        color: Color,
        owner: usize,
        style: BorderStyle,
        vertical: bool,
    ) -> Self {
        Self {
            rect,
            color,
            owner,
            style,
            vertical,
        }
    }
}

/// What a fragment holds besides child boxes.
#[derive(Clone, Debug)]
pub enum Content {
    /// Nothing.
    None,
    /// Lines of text.
    Text(Box<Text>),
    /// An image: the element's index in document order, and the box its
    /// pixels fill after `object-fit`, relative to the fragment.
    Image {
        /// The `img` element, in document order.
        node: usize,
        /// Where the image's pixels go, relative to the fragment's border
        /// box; may reach outside the content box with `object-cover`.
        dest: Rect,
        /// The content box, which clips `dest`.
        clip: Rect,
    },
    /// A collapsing table's borders, painted over its cells' backgrounds.
    TableBorders(Vec<TableBorder>),
    /// An inline `svg`: its shapes, mapped from the `viewBox` into `clip`
    /// (`preserveAspectRatio="xMidYMid meet"`) and clipped to it.
    Vector {
        /// The `svg`.
        vector: Arc<Vector>,
        /// The content box, relative to the fragment's border box.
        clip: Rect,
    },
    /// Where an absolutely positioned box would have been: used while
    /// laying out, never in a finished page.
    Placeholder(usize),
}

/// A paragraph: lines from Fonts' rich-text layout, with what painting needs
/// to know about each span.
#[derive(Clone, Debug)]
pub struct Text {
    /// Where the lines' coordinates start, relative to the fragment's border
    /// box.
    pub x: f32,
    /// See [`x`](Self::x).
    pub y: f32,
    /// The lines.
    pub layout: Layout,
    /// The paragraph text the layout's ranges point into.
    pub text: String,
    /// The paragraph's own style, which sets the ellipsis.
    pub base: TextSpan,
    /// Each span of the layout: its style and fonts. Spans of inline boxes'
    /// edges and atomic inlines are here too, with no stack.
    pub spans: Vec<TextSpan>,
    /// The inline boxes that are more than the text in them: with a
    /// background, border or padding, to paint behind the text, and around
    /// atomic inlines; and those that are links or have an `id`, for their
    /// areas.
    pub boxes: Vec<InlineBox>,
    /// The inline elements that paint as one, each after what encloses it.
    pub groups: Vec<InlineGroup>,
    /// The lines in this piece: all of them, or those a break left
    /// here. Lines outside are not drawn.
    pub lines: std::ops::Range<usize>,
    /// Where the tree's fields are in [`text`](Self::text), those that have
    /// any.
    pub fields: Vec<Field>,
}

/// An inline element whose opacity, blend mode, filter or isolation applies
/// to all it holds as one, on every line: its spans, boxes and atomic
/// inlines name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineGroup {
    /// Its style, in [`Page::styles`].
    pub style: usize,
    /// The group it is in.
    pub parent: Option<usize>,
}

/// One span of a paragraph.
#[derive(Clone, Debug)]
pub struct TextSpan {
    /// Its style, in [`Page::styles`].
    pub style: usize,
    /// Its fonts; `None` for an atom.
    pub stack: Option<Rc<Stack>>,
    /// The font size, in CSS px.
    pub size: f32,
    /// Lines through it: decorations of its own and of the inline boxes it
    /// is in, each with the colour of the box that set it.
    pub decorations: Vec<SpanDecoration>,
    /// The relative offset of the inline boxes around it (CSS
    /// `position: relative` on inline elements moves their text without
    /// moving the line), applied when painting.
    pub offset: (f32, f32),
    /// The innermost [`InlineGroup`] it is in.
    pub group: Option<usize>,
    /// The text node it starts in, counting the tree's text nodes in
    /// document order; `None` for an atom, an edge or a list marker.
    pub text: Option<usize>,
}

/// A field's place in its paragraph: text the caller filled in
/// ([`LayoutOptions::fields`](crate::LayoutOptions)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Which of the tree's fields it is, from 0 in document order, shown or
    /// not.
    pub number: usize,
    /// The text it reads, in the paragraph.
    pub range: std::ops::Range<usize>,
}

/// A decoration a span draws.
#[derive(Clone, Debug, PartialEq)]
pub struct SpanDecoration {
    /// Underline, or line-through.
    pub underline: bool,
    /// The style whose colour it takes.
    pub style: usize,
}

/// An inline box (a `span` with a background, padding or a border): the
/// spans it holds, so painting can find its runs on each line.
#[derive(Clone, Debug)]
pub struct InlineBox {
    /// Its style, in [`Page::styles`].
    pub style: usize,
    /// Its element's index in document order.
    pub node: Option<usize>,
    /// The spans it holds, from its start edge to its end edge.
    pub spans: std::ops::Range<usize>,
    /// Its font's ascent above the baseline: the top of its content area.
    pub ascent: f32,
    /// Its font's descent below the baseline.
    pub descent: f32,
    /// Padding.
    pub padding: Sides,
    /// Border widths.
    pub border: Sides,
    /// The relative offset of it and the inline boxes around it, applied
    /// when painting.
    pub offset: (f32, f32),
    /// The innermost [`InlineGroup`] it is in: its own, if it makes one.
    pub group: Option<usize>,
    /// Its paragraph runs right to left, so its pieces follow each other
    /// from right to left.
    pub rtl: bool,
    /// Its piece on each line it touches.
    pub pieces: Vec<InlinePiece>,
}

/// An inline box's piece on one line: its border box's horizontal extent,
/// from Fonts' inline edges where the line holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct InlinePiece {
    /// The line, in the paragraph's layout.
    pub line: usize,
    /// The border box's left, from the paragraph's left.
    pub x: f32,
    /// The border box's width.
    pub width: f32,
    /// The baseline its text sits on, after its baseline shift.
    pub baseline: f32,
    /// The line holds its left edge: draw its left border and corners.
    pub left: bool,
    /// The line holds its right edge.
    pub right: bool,
}
