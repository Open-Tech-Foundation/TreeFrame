//! TreeFrame layout: from a styled tree to boxes, text and images, each in its
//! place.
//!
//! [`layout`] builds CSS's box tree from an [`otf_treeframe_nodes::Tree`] and
//! its [`otf_treeframe_style::Styles`], then lays it out in one frame: block
//! flow with collapsing margins, inline text through Fonts' rich-text
//! layout (inline boxes, inline blocks and images on the line), flexbox,
//! grid, tables, inline SVG, and `relative`, `absolute` and `fixed`
//! positioning, left to right or right to left (`dir`), with list markers
//! beside their items and either `box-sizing`.
//!
//! [`fragment`] cuts that layout into pieces of a given height: between lines
//! (orphans and widows), blocks, flex column items, grid rows and table
//! rows, with `break-before`, `-after` and `-inside`, and `thead` and `tfoot`
//! repeated. What the pieces are, pages say, and what else goes on them is the
//! caller's: [`layout_fixed`] gives the `fixed` boxes for each, and
//! [`LayoutOptions::fields`] fills in text only the caller knows.
//!
//! What is not supported is an `ERR_TREEFRAME_UNSUPPORTED` error, never
//! dropped.
//!
//! Layout recurses once per level of nesting: about 2.5 to 4.5 KB of stack
//! a level in a release build, so the tree's default `max_depth` of 128
//! fits in a 2 MiB thread stack (debug builds need about 4 MiB). With a
//! higher `max_depth`, give layout a bigger stack. Each box is laid
//! out once per distinct set of constraints and the results are reused, so
//! nested flex containers cost polynomial time in their depth.
//!
//! ```no_run
//! use otf_treeframe_layout::{Fonts, LayoutOptions, layout};
//! use otf_treeframe_style::{Base, Media, Theme, compute};
//! use otf_treeframe_nodes::Tree;
//!
//! let mut fonts = Fonts::new();
//! fonts.add(std::fs::read("Inter.ttf")?)?;
//! let tree = Tree::from_json(br##"{"type": "p", "style": {"padding": 16},
//!     "children": [{"type": "#text", "text": "Hello"}]}"##)?;
//! let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(400.0, 200.0))?;
//! let page = layout(&tree, &styles, &fonts, &LayoutOptions::new(400.0, 200.0))?;
//! assert_eq!(page.root.children.len(), 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]

mod block;
mod boxtree;
mod breaks;
mod case;
mod check;
mod flex;
mod fonts;
mod fragment;
mod grid;
mod inline;
mod table;
mod textcache;

use otf_treeframe_nodes::{CancelToken, Error, ImageSource, Tree};
use otf_treeframe_style::{ComputedStyle, Position, Styles};

use crate::block::{Ctx, Pending, Sizing, place};
use crate::boxtree::{BoxKind, BoxNode, Builder, InlineItem};
pub use crate::breaks::{BreakSide, fragment, layout_fixed};
pub use crate::check::{check, node_paths};
use crate::fonts::FontCache;
pub use crate::fonts::{Face, Fonts, Stack};
pub use crate::fragment::{
    Content, Field, Fragment, InlineBox, InlineGroup, InlinePiece, Page, Rect, Sides,
    SpanDecoration, TableBorder, Text, TextSpan,
};
pub use crate::textcache::TextCache;

/// The intrinsic size of an image, in CSS px (one image pixel each), or an
/// error naming what is wrong with it. It is given the `img` element's index
/// in document order (as [`Content::Image`] names it) and its source.
pub type ImageSizer<'a> = &'a dyn Fn(usize, &ImageSource) -> Result<(f32, f32), Error>;

/// The text of a field ([`Text::Field`](otf_treeframe_nodes::Text::Field)), or
/// an error saying why it has none. It is given the field's name; which of
/// the tree's fields it is, from 0 in document order, shown or not; and in
/// [`layout_fixed`] the area the box is laid out for.
pub type FieldText<'a> = &'a dyn Fn(&str, usize, Option<usize>) -> Result<String, Error>;

/// How to lay out a tree.
#[non_exhaustive]
pub struct LayoutOptions<'a> {
    /// The width the root element is laid out in, in CSS px.
    pub width: f32,
    /// The height, in CSS px.
    pub height: f32,
    /// Gives each image's intrinsic size. The default knows no images: any
    /// `img` is an error.
    pub image_size: ImageSizer<'a>,
    /// Gives each field's text. The default knows none: any field is an
    /// error.
    pub fields: FieldText<'a>,
    /// Where `fixed` boxes are placed, relative to the root element's area,
    /// which it must hold: a page around its content, say. It becomes the
    /// page box ([`Page::root`]). By default the area itself, as in CSS.
    pub fixed_area: Option<Rect>,
    /// The most steps laying out one paragraph may take, so that no input
    /// keeps a caller waiting; about a byte of text looked at once each.
    /// Default [`DEFAULT_MAX_TEXT_WORK`].
    pub max_text_work: u64,
    /// Text kept from the last layout, to be quicker with what is the same,
    /// and kept for the next. The default keeps nothing.
    pub text_cache: Option<&'a TextCache>,
    /// Stops the layout between boxes.
    pub cancel: CancelToken,
}

/// [`LayoutOptions::max_text_work`]'s default: a few seconds at most. Ordinary
/// text takes two to four steps a byte.
pub const DEFAULT_MAX_TEXT_WORK: u64 = otf_fonts::LayoutOptions::DEFAULT_MAX_WORK;

/// How much of a length rounding may take off.
const HAIR: f32 = 1e-5;

fn no_images(_: usize, _: &ImageSource) -> Result<(f32, f32), Error> {
    Err(Error::invalid("image: no images were given"))
}

fn no_fields(name: &str, _: usize, _: Option<usize>) -> Result<String, Error> {
    Err(Error::invalid(format!("field \"{name}\": nothing gives its text")).with_subject(name))
}

impl<'a> LayoutOptions<'a> {
    /// An area `width` × `height` CSS px.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            image_size: &no_images,
            fields: &no_fields,
            fixed_area: None,
            max_text_work: DEFAULT_MAX_TEXT_WORK,
            text_cache: None,
            cancel: CancelToken::new(),
        }
    }

    /// Sets how images are measured.
    #[must_use]
    pub fn image_size(mut self, image_size: ImageSizer<'a>) -> Self {
        self.image_size = image_size;
        self
    }

    /// Sets the most steps one paragraph may take.
    #[must_use]
    pub fn max_text_work(mut self, steps: u64) -> Self {
        self.max_text_work = steps;
        self
    }

    /// Sets where text is kept from one layout to the next.
    #[must_use]
    pub fn text_cache(mut self, cache: &'a TextCache) -> Self {
        self.text_cache = Some(cache);
        self
    }

    /// Sets what stops the layout between boxes.
    #[must_use]
    pub fn cancel(mut self, cancel: CancelToken) -> Self {
        self.cancel = cancel;
        self
    }

    /// Sets what fields read.
    #[must_use]
    pub fn fields(mut self, fields: FieldText<'a>) -> Self {
        self.fields = fields;
        self
    }

    /// Sets where `fixed` boxes are placed.
    #[must_use]
    pub fn fixed_area(mut self, area: Rect) -> Self {
        self.fixed_area = Some(area);
        self
    }
}

/// Lays out `tree`, styled by `styles` (from [`otf_treeframe_style::compute`]
/// on the same tree), in one frame. Content taller than the area runs on past
/// its bottom; [`fragment`] cuts it into pieces.
///
/// # Errors
///
/// `ERR_TREEFRAME_UNSUPPORTED` for layout TreeFrame does not do yet,
/// `ERR_TREEFRAME_INVALID` for an area that is not finite and positive, a
/// [`fixed_area`](LayoutOptions::fixed_area) that is not finite or does not
/// hold it, an image or a field the options refuse, or text with no fonts;
/// `ERR_TREEFRAME_LIMIT` for a paragraph past
/// [`max_text_work`](LayoutOptions::max_text_work); each with the node's path
/// where there is one.
pub fn layout(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
) -> Result<Page, Error> {
    run(tree, styles, fonts, options, None)
}

/// Lays out the tree, or with `fixed_only` just its `fixed` boxes for that
/// area (with no static positions: those come from a full layout).
pub(crate) fn run(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    fixed_only: Option<usize>,
) -> Result<Page, Error> {
    let (width, height) = (options.width, options.height);
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(Error::invalid(format!("page size {width} × {height}")));
    }
    let fixed = options
        .fixed_area
        .unwrap_or(Rect::new(0.0, 0.0, width, height));
    let (right, bottom) = (fixed.x + fixed.width, fixed.y + fixed.height);
    // Its size is rounded where its edges add up: a hair short still holds it.
    let holds = fixed.x <= 0.0
        && fixed.y <= 0.0
        && right >= width - HAIR * width.max(1.0)
        && bottom >= height - HAIR * height.max(1.0);
    if !(holds
        && [fixed.x, fixed.y, right, bottom]
            .iter()
            .all(|v| v.is_finite()))
    {
        return Err(Error::invalid(format!(
            "fixed area {} × {} at {}, {} does not hold the {width} × {height} it is around",
            fixed.width, fixed.height, fixed.x, fixed.y
        )));
    }
    // From the page box's corner.
    let area = Rect::new(0.0 - fixed.x, 0.0 - fixed.y, width, height);
    let sheet = Rect::new(0.0, 0.0, fixed.width, fixed.height);
    let mut builder = Builder::new(styles, options, fixed_only);
    builder.cancel = options.cancel.clone();
    let root = builder.root(tree)?;
    let anchors = std::mem::take(&mut builder.anchors);
    let langs = builder.langs;
    let mut styles: Vec<ComputedStyle> = builder.styles;
    styles.push(ComputedStyle::initial());
    let page_style = styles.len() - 1;

    let mut page = Fragment::new(page_style, None, sheet);
    {
        let mut ctx = Ctx::new(
            &styles,
            &langs,
            &anchors,
            FontCache::new(fonts, options.text_cache),
        );
        ctx.cancel = options.cancel.clone();
        ctx.max_text_work = options.max_text_work;
        // What the styles and fonts decide, before measuring: the checks
        // `check` reports, stopping at the first.
        if let Some(root) = &root {
            let paths = check::node_paths(tree);
            check::walk(root, &ctx, &paths, &mut Err)?;
        }
        if fixed_only.is_some() {
            if let Some(root) = &root {
                let mut found = Vec::new();
                fixed_boxes(root, &styles, &mut found);
                ctx.adopt(
                    found
                        .into_iter()
                        // Placeholder 0 is never made: no static position.
                        .map(|node| Pending {
                            node,
                            placeholder: 0,
                        })
                        .collect(),
                );
            }
        } else if let Some(root) = &root {
            if root.out_of_flow {
                let id = ctx.defer(root);
                let mut placeholder =
                    Fragment::new(root.style, None, Rect::new(area.x, area.y, 0.0, 0.0));
                placeholder.content = Content::Placeholder(id);
                page.children.push(placeholder);
            } else {
                let sizing = Sizing {
                    bfc: true,
                    ..Sizing::default()
                };
                let mut laid = ctx.layout(root, width, Some(height), sizing)?;
                ctx.adopt(std::mem::take(&mut laid.pending));
                let style = ctx.style(root.style);
                place(
                    &mut laid.frag,
                    area.x + laid.margin.left,
                    area.y + laid.margin.top,
                    style,
                    width,
                    Some(height),
                );
                page.children.push(laid.frag);
            }
        }
        // What is left: absolute boxes with no positioned ancestor, whose
        // containing block is the area, and `fixed` boxes, placed in
        // the whole page box. Fixed boxes inside those come back for another
        // round.
        let mut list = ctx.pending.pop().unwrap_or_default();
        while !list.is_empty() {
            let (fixed, absolute): (Vec<_>, Vec<_>) = list
                .into_iter()
                .partition(|p| ctx.style(p.node.style).position == Position::Fixed);
            let mut up = ctx.place_absolutes(&mut page, absolute, area)?;
            let first = page.children.len();
            up.extend(ctx.place_absolutes(&mut page, fixed, sheet)?);
            for child in page.children.iter_mut().skip(first) {
                child.fixed = true;
            }
            list = up;
        }
    }
    Ok(Page {
        width: sheet.width,
        height: sheet.height,
        styles,
        area,
        root: page,
    })
}

/// The `fixed` boxes in a box tree, in document order, not looking inside
/// them (those inside come up when they are laid out).
fn fixed_boxes<'b>(root: &'b BoxNode, styles: &[ComputedStyle], out: &mut Vec<&'b BoxNode>) {
    let mut stack = vec![root];
    while let Some(b) = stack.pop() {
        if styles
            .get(b.style)
            .is_some_and(|s| s.position == Position::Fixed)
        {
            out.push(b);
            continue;
        }
        match &b.kind {
            BoxKind::Flow(c)
            | BoxKind::Flex(c)
            | BoxKind::Grid(c)
            | BoxKind::Table(c)
            | BoxKind::TableGroup(c) => stack.extend(c.iter().rev()),
            BoxKind::TableRow(cells) => stack.extend(cells.iter().rev().map(|(b, _)| b)),
            BoxKind::Inline(items) => {
                for item in items.iter().rev() {
                    if let InlineItem::Atomic(b) | InlineItem::OutOfFlow(b) = item {
                        stack.push(b);
                    }
                }
            }
            BoxKind::Image { .. } => {}
        }
    }
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
