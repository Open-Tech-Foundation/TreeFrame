//! Fragmentation (docs/SPEC.md §5): one layout, cut into pieces.
//!
//! The root element is laid out once, however far down it runs, and the
//! pieces are slices of that layout. A slice ends at a break
//! opportunity (CSS Fragmentation 3 §4): between two lines of a paragraph,
//! or between in-flow siblings (blocks, flex column items, grid rows and
//! table rows). Each opportunity is allowed, avoided (`break-*-avoid`,
//! `break-inside-avoid` around it, a heading's `break-after: avoid`,
//! orphans and widows) or forced (`break-before-page`, `break-after-page`).
//! A forced break may ask for a side (`left`, `right`, `recto`, `verso`),
//! which the caller is told: only it knows which side a piece is on.
//! A piece ends at the first forced break that fits, or else at the last
//! allowed one, or else at the last avoided one; a box that cannot break
//! and is taller than a piece is broken inside as a last resort, and with
//! nothing at all it is cut at the piece's end.
//!
//! Some boxes never break inside unless they are taller than a piece: a flex
//! row, a table row, `thead` and `tfoot`, images and transformed boxes.
//! Inline blocks and positioned boxes go with the line or position they
//! have. A box cut by a break loses its borders, padding and corners at the
//! cut (`box-decoration-break: slice`), or has them on every piece, with
//! room made for them (`clone`). A box going on to the next piece reaches
//! the piece's end, as Chrome draws it, but a table ends after its last
//! row in the piece, and its `tfoot`, repeated. Its `thead` repeats at the
//! top of each piece it goes on to.

use std::collections::HashMap;

use otf_treeframe_nodes::{Error, Tree};
use otf_treeframe_style::{
    BoxDecorationBreak, BreakBetween, BreakInside, ComputedStyle, Direction, Display,
    FlexDirection, LengthAuto, Overflow, Position, Styles,
};

use crate::fragment::{Content, Fragment, Page, Rect, TableBorder};
use crate::{Fonts, LayoutOptions, run};

/// Distances closer than this are the same.
const EPS: f32 = 0.01;

/// Cuts the flow of `page` (from [`layout`](crate::layout)) into pieces
/// `height` CSS px tall, at the places CSS lets it break. There is always at
/// least one.
///
/// A piece is a page box as [`Page::root`] is, holding what of the root
/// element falls in it, from the top of [`Page::area`]; its `fixed` boxes are
/// left out ([`layout_fixed`] gives them). Its styles are [`Page::styles`].
///
/// `next` is called before each piece with its number, from 0, and the side
/// the break before it asks for, if any: for the first, what a break before
/// the first box asks for. An error from it stops the work and is returned.
/// It is what limits the pieces: a tree a few bytes long can ask for any
/// number of them.
///
/// ```
/// use otf_treeframe_layout::{Fonts, LayoutOptions, fragment, layout};
/// use otf_treeframe_nodes::{Error, Tree};
/// use otf_treeframe_style::{Base, Media, Theme, compute};
///
/// let tree = Tree::from_json(br#"{"type": "div", "children": [
///     {"type": "div", "style": {"height": 80}},
///     {"type": "div", "style": {"height": 80}}]}"#)?;
/// let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
/// let page = layout(&tree, &styles, &Fonts::new(), &LayoutOptions::new(200.0, 100.0))?;
/// let pieces = fragment(&page, 100.0, |number, _side| match number {
///     0..10 => Ok(()),
///     _ => Err(Error::invalid("over 10 pieces")),
/// })?;
/// assert_eq!(pieces.len(), 2);
/// # Ok::<(), Error>(())
/// ```
///
/// # Errors
///
/// `ERR_TREEFRAME_INVALID` for a height that is not finite and positive, and
/// for content so tall that adding a piece's height no longer moves down it;
/// and what `next` returns.
pub fn fragment<E: From<Error>>(
    page: &Page,
    height: f32,
    next: impl FnMut(usize, Option<BreakSide>) -> Result<(), E>,
) -> Result<Vec<Fragment>, E> {
    if !(height.is_finite() && height > 0.0) {
        return Err(Error::invalid(format!("a piece's height {height}")).into());
    }
    cut(page, height, next)
}

/// The `fixed` boxes of a tree for the area numbered `area`, to add to a
/// piece's children; empty when it has none. `page` is the tree's
/// [`layout`](crate::layout) with the same arguments.
///
/// Those that hold fields are laid out again, their
/// [`text`](LayoutOptions::fields) asked for with `area`. In every area but
/// 0 they are [`repeated`](Fragment::repeated).
///
/// # Errors
///
/// As [`layout`](crate::layout).
pub fn layout_fixed(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    page: &Page,
    area: usize,
) -> Result<Vec<Fragment>, Error> {
    let fixed: Vec<&Fragment> = page.root.children.iter().filter(|c| c.fixed).collect();
    let mut out = if fixed.iter().any(|f| has_fields(f)) {
        let mut laid = run(tree, styles, fonts, options, Some(area))?.root.children;
        for f in &mut laid {
            // Static positions come from the full layout.
            if let Some(orig) = fixed.iter().find(|o| o.node.is_some() && o.node == f.node) {
                let s = page
                    .styles
                    .get(f.style)
                    .unwrap_or_else(|| crate::block::initial_style());
                if matches!(
                    (s.left.clone(), s.right.clone()),
                    (LengthAuto::Auto, LengthAuto::Auto)
                ) {
                    f.rect.x = orig.rect.x;
                }
                if matches!(
                    (s.top.clone(), s.bottom.clone()),
                    (LengthAuto::Auto, LengthAuto::Auto)
                ) {
                    f.rect.y = orig.rect.y;
                }
            }
        }
        laid
    } else {
        fixed.into_iter().cloned().collect()
    };
    for f in &mut out {
        f.repeated = area > 0;
    }
    Ok(out)
}

/// How hard a break is to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    /// Nothing asks to avoid it.
    Allowed,
    /// Something asks to avoid it.
    Avoided,
    /// Inside a box that does not break, taller than a piece.
    LastResort,
}

/// A break opportunity.
#[derive(Clone, Debug)]
struct Candidate {
    /// The bottom of the content before it.
    end: f32,
    /// The top of the content after it: the next piece starts here.
    start: f32,
    class: Class,
    forced: bool,
    /// The side a forced break goes on to, if it asks for one.
    side: Option<BreakSide>,
    /// The boxes (by element) it cuts that have something to repeat around
    /// it, outermost first: tables, their `thead` and `tfoot`; boxes with
    /// `box-decoration-break: clone`, their edges.
    open: Vec<usize>,
    /// Half the collapsed line it goes along, which each piece shows whole.
    half: f32,
}

/// What a break before or after a box asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Edge {
    Auto,
    Avoid,
    Forced,
}

/// The side of a spread a break asks to go on to. `recto` and `verso` are
/// given as the side they are in the root's direction: recto is right left to
/// right, and left right to left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakSide {
    /// `break-before: left`, say.
    Left,
    /// `break-before: right`, say.
    Right,
}

/// The side a break asks for, with recto and verso in a document of this
/// direction.
fn side_of(value: BreakBetween, rtl: bool) -> Option<BreakSide> {
    let (recto, verso) = if rtl {
        (BreakSide::Left, BreakSide::Right)
    } else {
        (BreakSide::Right, BreakSide::Left)
    };
    match value {
        BreakBetween::Left => Some(BreakSide::Left),
        BreakBetween::Right => Some(BreakSide::Right),
        BreakBetween::Recto => Some(recto),
        BreakBetween::Verso => Some(verso),
        _ => None,
    }
}

fn edge_of(value: BreakBetween) -> Edge {
    match value {
        BreakBetween::Page
        | BreakBetween::Left
        | BreakBetween::Right
        | BreakBetween::Recto
        | BreakBetween::Verso
        | BreakBetween::All => Edge::Forced,
        BreakBetween::Avoid | BreakBetween::AvoidPage => Edge::Avoid,
        // `column` breaks only columns, and pieces have none.
        _ => Edge::Auto,
    }
}

/// A `thead` or `tfoot` that repeats.
#[derive(Clone, Debug)]
struct Repeat {
    /// The row group, as laid out.
    frag: Fragment,
    /// Its collapsed borders, relative to its top.
    borders: Vec<TableBorder>,
    /// Half the line between it and the rows.
    half: f32,
    /// The space between it and the rows (`border-spacing`).
    gap: f32,
}

impl Repeat {
    fn height(&self) -> f32 {
        self.frag.rect.height + self.gap
    }
}

/// What a table or a cloned box that may break repeats.
#[derive(Clone, Debug, Default)]
struct Table {
    head: Option<Repeat>,
    foot: Option<Repeat>,
    /// What is at the top and bottom of each piece, outside the rest: a
    /// cloned box's border and padding, and a collapsing table's half of the
    /// lines above its `thead` and below its `tfoot`.
    edges: (f32, f32),
}

impl Table {
    fn head_height(&self) -> f32 {
        self.edges.0 + self.head.as_ref().map_or(0.0, Repeat::height)
    }

    fn foot_height(&self) -> f32 {
        self.edges.1 + self.foot.as_ref().map_or(0.0, Repeat::height)
    }
}

/// One piece's slice of the layout.
#[derive(Clone, Debug)]
struct Range {
    /// Where it starts, in the layout.
    a: f32,
    /// Where its content ends; infinite in the last piece.
    b: f32,
    /// Tables and cloned boxes going on from the piece before, outermost first.
    start_open: Vec<usize>,
    /// Those going on to the next piece, outermost first.
    end_open: Vec<usize>,
    /// Room for the half of a collapsed line that sticks out of the rows
    /// before the break, at the piece's top and at its end, where no header
    /// or footer has it.
    lines: (f32, f32),
}

/// What every slice needs to know.
struct Plan<'p> {
    styles: &'p [ComputedStyle],
    /// Where each piece's content goes.
    area: Rect,
    tables: HashMap<usize, Table>,
}

/// Is `style` out of flow?
fn out_of_flow(style: &ComputedStyle) -> bool {
    matches!(style.position, Position::Absolute | Position::Fixed)
}

fn transformed(style: &ComputedStyle) -> bool {
    let moved = |l: &otf_treeframe_style::Length| {
        !matches!(l, otf_treeframe_style::Length::Px(v) if *v == 0.0)
            && !matches!(l, otf_treeframe_style::Length::Percent(v) if *v == 0.0)
    };
    moved(&style.translate.x)
        || moved(&style.translate.y)
        || style.rotate != 0.0
        || style.scale.x != 1.0
        || style.scale.y != 1.0
}

/// A box that does not break inside unless it is taller than a piece.
fn monolithic(f: &Fragment, style: &ComputedStyle) -> bool {
    matches!(
        style.display,
        Display::TableRow
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::InlineBlock
    ) || (style.display == Display::Flex
        && matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        ))
        || matches!(f.content, Content::Image { .. } | Content::Vector { .. })
        || transformed(style)
}

/// Collects break opportunities.
struct Walk<'p> {
    styles: &'p [ComputedStyle],
    /// Whether the document runs right to left (recto is a left page).
    rtl: bool,
    area_h: f32,
    found: Vec<Candidate>,
    tables: HashMap<usize, Table>,
    /// The collapsed lines across the table being walked, each with its
    /// middle and half its width.
    lines: Vec<(f32, f32)>,
}

impl<'p> Walk<'p> {
    fn style(&self, i: usize) -> &'p ComputedStyle {
        self.styles
            .get(i)
            .unwrap_or_else(|| crate::block::initial_style())
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        end: f32,
        start: f32,
        class: Class,
        forced: bool,
        side: Option<BreakSide>,
        open: &[usize],
        half: f32,
    ) {
        if end.is_finite() && start.is_finite() {
            self.found.push(Candidate {
                end,
                start,
                class,
                forced,
                side,
                open: open.to_vec(),
                half,
            });
        }
    }

    /// What a break before (`first`) or after `f` asks for, with what its
    /// first or last in-flow descendants ask for at the same edge, and the
    /// side it asks for. Of several sides the latest in the flow wins:
    /// the innermost before a box, the outermost after it.
    fn edge(&self, f: &Fragment, first: bool) -> (Edge, Option<BreakSide>) {
        let mut out = Edge::Auto;
        let mut side = None;
        let mut cur = f;
        loop {
            let s = self.style(cur.style);
            let value = if first { s.break_before } else { s.break_after };
            out = out.max(edge_of(value));
            if let Some(this) = side_of(value, self.rtl)
                && (first || side.is_none())
            {
                side = Some(this);
            }
            if monolithic(cur, s) || matches!(cur.content, Content::Text(_)) {
                return (out, side);
            }
            let mut kids = cur
                .children
                .iter()
                .filter(|c| !out_of_flow(self.style(c.style)));
            let next = if first { kids.next() } else { kids.next_back() };
            match next {
                Some(next) => cur = next,
                None => return (out, side),
            }
        }
    }

    /// Opportunities inside `f`, whose top is at `y`.
    fn walk(&mut self, f: &Fragment, y: f32, avoid: bool, resort: bool, open: &[usize]) {
        let style = self.style(f.style);
        let avoid = avoid
            || matches!(
                style.break_inside,
                BreakInside::Avoid | BreakInside::AvoidPage
            );
        let class = |avoided: bool| {
            if resort {
                Class::LastResort
            } else if avoided {
                Class::Avoided
            } else {
                Class::Allowed
            }
        };
        let mono = monolithic(f, style);
        if mono && f.rect.height <= self.area_h + 0.5 {
            return;
        }
        let resort = resort || mono;
        let mut inner = open.to_vec();
        let table = style.display == Display::Table && f.node.is_some();
        let styles = self.styles;
        let caption = |c: &Fragment| {
            styles
                .get(c.style)
                .is_some_and(|s| s.display == Display::TableCaption)
        };
        let cloned = style.box_decoration_break == BoxDecorationBreak::Clone;
        if let Some(node) = f.node.filter(|_| table || cloned) {
            self.repeats(f, node, table, cloned);
            inner.push(node);
        }
        // Breaks in a cell are not along this table's lines.
        let lines = match &f.content {
            Content::TableBorders(borders) => Some(across(borders, y)),
            _ if table || style.display == Display::TableCell => Some(Vec::new()),
            _ => None,
        };
        let outer = lines.map(|lines| std::mem::replace(&mut self.lines, lines));
        if let Content::Text(t) = &f.content {
            let lines = &t.layout.lines;
            let n = lines.len();
            let (orphans, widows) = (style.orphans as usize, style.widows as usize);
            for i in 1..n {
                let (Some(prev), Some(next)) = (lines.get(i - 1), lines.get(i)) else {
                    continue;
                };
                let end = y + t.y + prev.top + prev.height;
                let start = y + t.y + next.top;
                let avoided = avoid || i < orphans || n - i < widows;
                self.push(end, start, class(avoided), false, None, &inner, 0.0);
            }
            // Atoms on the lines go with their lines.
            if let Some(outer) = outer {
                self.lines = outer;
            }
            return;
        }
        let mut kids: Vec<&Fragment> = f
            .children
            .iter()
            .filter(|c| !out_of_flow(self.style(c.style)))
            .collect();
        // A break in or next to a caption does not cut the table's grid, so
        // nothing repeats there.
        for c in &kids {
            let open = if table && caption(c) { open } else { &inner };
            self.walk(c, y + c.rect.y, avoid, resort, open);
        }
        kids.sort_by(|p, q| p.rect.y.total_cmp(&q.rect.y));
        let mut low = f32::NEG_INFINITY;
        // Cells spanning rows, past the row they start in: their tops and
        // bottoms.
        let mut spanning: Vec<(&Fragment, f32, f32)> = Vec::new();
        let mut prev: Option<&Fragment> = None;
        for c in kids {
            let top = y + c.rect.y;
            if let Some(p) = prev
                && top >= low - EPS
            {
                let ((after, after_side), (before, before_side)) =
                    (self.edge(p, false), self.edge(c, true));
                let forced = !resort && (after == Edge::Forced || before == Edge::Forced);
                // The box after the break is later in the flow.
                let side = before_side.or(after_side).filter(|_| forced);
                let group = |f: &Fragment, d: Display| self.style(f.style).display == d;
                let avoided = avoid
                    || after == Edge::Avoid
                    || before == Edge::Avoid
                    || (table
                        && (group(p, Display::TableHeaderGroup)
                            || group(c, Display::TableFooterGroup)));
                let captioned = table && (caption(p) || caption(c));
                spanning.retain(|(_, _, bottom)| *bottom > low + EPS);
                let class = if spanning.is_empty() {
                    class(avoided || captioned)
                } else if spanning.iter().any(|(f, y, _)| cuts_a_line(f, *y, low)) {
                    Class::LastResort
                } else {
                    class(true)
                };
                let open = if captioned { open } else { &inner };
                let half = if captioned { 0.0 } else { self.half_line(low) };
                self.push(low, top, class, forced, side, open, half);
            }
            if self.style(c.style).display == Display::TableRow {
                spanning.extend(
                    c.children
                        .iter()
                        .filter(|cell| cell.rect.height > c.rect.height + EPS)
                        .map(|cell| {
                            let y = top + cell.rect.y;
                            (cell, y, y + cell.rect.height)
                        }),
                );
            }
            low = low.max(top + c.rect.height);
            prev = Some(c);
        }
        if let Some(outer) = outer {
            self.lines = outer;
        }
    }

    /// Half the widest collapsed line at `y`.
    fn half_line(&self, y: f32) -> f32 {
        let at = self
            .lines
            .iter()
            .filter(|(middle, _)| (middle - y).abs() <= EPS);
        at.map(|(_, half)| *half).fold(0.0, f32::max)
    }

    /// Notes a table's repeating `thead` and `tfoot`, and a cloned box's
    /// edges.
    fn repeats(&mut self, f: &Fragment, node: usize, is_table: bool, cloned: bool) {
        let borders: &[TableBorder] = match &f.content {
            Content::TableBorders(list) => list,
            _ => &[],
        };
        let display = |c: &Fragment| self.style(c.style).display;
        let half = |at: f32| {
            let lines = across(borders, 0.0).into_iter();
            lines
                .filter(|(middle, _)| (middle - at).abs() <= EPS)
                .fold(0.0, |most: f32, (_, half)| most.max(half))
        };
        let repeat = |c: &Fragment, inner: f32, gap: f32| Repeat {
            frag: c.clone(),
            borders: band(borders, c.rect.y, c.rect.y + c.rect.height),
            half: half(inner),
            gap: gap.max(0.0),
        };
        let groups: Vec<&Fragment> = f
            .children
            .iter()
            .filter(|c| is_table && display(c) != Display::TableCaption)
            .collect();
        let head = groups
            .first()
            .filter(|c| display(c) == Display::TableHeaderGroup);
        let foot = groups
            .last()
            .filter(|c| groups.len() > 1 && display(c) == Display::TableFooterGroup);
        let mut edges = (
            head.map_or(0.0, |c| half(c.rect.y)),
            foot.map_or(0.0, |c| half(c.rect.y + c.rect.height)),
        );
        if cloned {
            edges.0 += f.border.top + f.padding.top;
            edges.1 += f.border.bottom + f.padding.bottom;
        }
        let end = |c: &Fragment| c.rect.y + c.rect.height;
        // From the group beside each, or none.
        let below = |c: &Fragment| groups.get(1).map_or(0.0, |next| next.rect.y - end(c));
        let above = |c: &Fragment| match groups.as_slice() {
            [.., before, _] => c.rect.y - end(before),
            _ => 0.0,
        };
        let table = Table {
            head: head.map(|c| repeat(c, end(c), below(c))),
            foot: foot.map(|c| repeat(c, c.rect.y, above(c))),
            edges,
        };
        self.tables.insert(node, table);
    }
}

/// Whether a break at `at` goes through a line of text or an image in `f`,
/// whose top is at `y`.
fn cuts_a_line(f: &Fragment, y: f32, at: f32) -> bool {
    let cuts = |top: f32, bottom: f32| top < at - EPS && bottom > at + EPS;
    let own = match &f.content {
        Content::Text(t) => t.layout.lines.iter().any(|l| {
            let top = y + t.y + l.top;
            cuts(top, top + l.height)
        }),
        Content::Image { .. } | Content::Vector { .. } => cuts(y, y + f.rect.height),
        _ => false,
    };
    own || f.children.iter().any(|c| cuts_a_line(c, y + c.rect.y, at))
}

/// The collapsed lines across a table whose top is at `y`: the middle of
/// each and half its width.
fn across(borders: &[TableBorder], y: f32) -> Vec<(f32, f32)> {
    let lines = borders.iter().filter(|b| !b.vertical);
    lines
        .map(|b| {
            let half = b.rect.height / 2.0;
            (y + b.rect.y + half, half)
        })
        .collect()
}

/// The collapsed borders in the band `y0..y1` of a table, relative to `y0`:
/// vertical lines cut to it, horizontal lines centred in it or on its edges.
fn band(borders: &[TableBorder], y0: f32, y1: f32) -> Vec<TableBorder> {
    borders
        .iter()
        .filter_map(|b| {
            let (top, bottom) = (b.rect.y, b.rect.y + b.rect.height);
            let mut out = b.clone();
            if b.vertical {
                let (t, e) = (top.max(y0), bottom.min(y1));
                if e - t <= EPS {
                    return None;
                }
                out.rect.y = t - y0;
                out.rect.height = e - t;
            } else {
                let centre = (top + bottom) / 2.0;
                if centre < y0 - EPS || centre > y1 + EPS {
                    return None;
                }
                out.rect.y = top - y0;
            }
            Some(out)
        })
        .collect()
}

/// How far down the flow reaches: the lowest bottom of a box or one inside
/// it, but not inside a box that clips.
fn extent(f: &Fragment, y: f32, styles: &[ComputedStyle]) -> f32 {
    let mut low = y + f.rect.height;
    let clips = styles
        .get(f.style)
        .is_some_and(|s| s.overflow != Overflow::Visible);
    if !clips {
        for c in &f.children {
            low = low.max(extent(c, y + c.rect.y, styles));
        }
    }
    low
}

/// Chooses the breaks of `page`'s flow (its children but the `fixed` ones)
/// and cuts a piece at each.
fn cut<E: From<Error>>(
    page: &Page,
    height: f32,
    mut next_piece: impl FnMut(usize, Option<BreakSide>) -> Result<(), E>,
) -> Result<Vec<Fragment>, E> {
    let styles = &page.styles[..];
    let area = Rect {
        height,
        ..page.area
    };
    let mut page_box = page.root.rect;
    if height != page.area.height {
        page_box.height += height - page.area.height;
    }
    let flow: Vec<&Fragment> = page.root.children.iter().filter(|c| !c.fixed).collect();
    // The root element's direction sets which side recto is.
    let rtl = flow
        .iter()
        .find(|c| c.node == Some(0))
        .and_then(|c| styles.get(c.style))
        .is_some_and(|s| s.direction == Direction::Rtl);
    let mut walk = Walk {
        styles,
        rtl,
        area_h: area.height,
        found: Vec::new(),
        tables: HashMap::new(),
        lines: Vec::new(),
    };
    let mut bottom = area.y;
    for c in &flow {
        if !out_of_flow(walk.style(c.style)) {
            walk.walk(c, c.rect.y, false, false, &[]);
        }
        bottom = bottom.max(extent(c, c.rect.y, styles));
    }
    // What a break before the first box asks for (propagated from its
    // first descendants, as `edge` does; CSS Fragmentation 3 §3.1.1) is
    // the first piece's side: there is nothing to break from.
    let first_side = flow
        .iter()
        .find(|c| !out_of_flow(walk.style(c.style)))
        .and_then(|c| walk.edge(c, true).1);
    next_piece(0, first_side)?;
    let Walk {
        mut found, tables, ..
    } = walk;
    found.sort_by(|p, q| p.end.total_cmp(&q.end));
    let plan = Plan {
        styles,
        area,
        tables,
    };
    let tables = &plan.tables;
    let foot = |c: &Candidate| -> f32 {
        c.open
            .iter()
            .filter_map(|n| tables.get(n))
            .map(Table::foot_height)
            .sum()
    };
    let mut pieces: Vec<Fragment> = Vec::new();
    let slice = |range: &Range, first: bool, last: bool| {
        let slice = Slice::new(&plan, range, first, last);
        let mut root = Fragment::new(page.root.style, None, page_box);
        for c in &flow {
            if let Some((mut f, top)) = slice.slice(c, c.rect.y, Around::default()) {
                f.rect.y = top;
                root.children.push(f);
            }
        }
        root
    };
    let mut a = area.y;
    let mut start_open: Vec<usize> = Vec::new();
    // The room for the half line along a break: a repeated header or
    // footer of the table it is in has its own, and what the two differ
    // by keeps lines on the pixels they were on.
    let line = |c: &Candidate| {
        let table = c.open.last().and_then(|n| tables.get(n));
        let beside = |repeat: Option<f32>| (c.half - repeat.unwrap_or(0.0)).abs();
        (
            beside(table.and_then(|t| t.head.as_ref()).map(|r| r.half)),
            beside(table.and_then(|t| t.foot.as_ref()).map(|r| r.half)),
        )
    };
    let mut lead = 0.0;
    let mut first = 0;
    loop {
        let head: f32 = start_open
            .iter()
            .filter_map(|n| tables.get(n))
            .map(Table::head_height)
            .sum();
        let mut cap = area.height - head - lead;
        if cap < 1.0 {
            // Headers that leave no room do not repeat.
            cap = area.height;
            start_open.clear();
        }
        while found.get(first).is_some_and(|c| c.end <= a + EPS) {
            first += 1;
        }
        let mut best: Option<&Candidate> = None;
        for c in found.iter().skip(first) {
            if c.end - a > cap + EPS {
                break;
            }
            if c.start <= a + EPS || c.end - a + foot(c) + line(c).1 > cap + EPS {
                continue;
            }
            if c.forced {
                best = Some(c);
                break;
            }
            let better =
                best.is_none_or(|b| c.class < b.class || (c.class == b.class && c.end >= b.end));
            if better {
                best = Some(c);
            }
        }
        let forced = best.is_some_and(|c| c.forced);
        if !forced && bottom <= a + cap + EPS {
            // The rest fits, and nothing forces a break before.
            let range = Range {
                a,
                b: f32::INFINITY,
                start_open,
                end_open: Vec::new(),
                lines: (lead, 0.0),
            };
            pieces.push(slice(&range, pieces.is_empty(), true));
            return Ok(pieces);
        }
        let (b, next, end_open, side) = match best {
            Some(c) => (c.end, c.start, c.open.clone(), c.side),
            // Nothing fits: cut at the piece's end.
            None => (a + cap, a + cap, Vec::new(), None),
        };
        let (next_lead, trail) = best.map_or((0.0, 0.0), line);
        let range = Range {
            a,
            b,
            start_open,
            end_open: end_open.clone(),
            lines: (lead, trail),
        };
        pieces.push(slice(&range, pieces.is_empty(), false));
        next_piece(pieces.len(), side)?;
        if next <= a {
            return Err(
                Error::invalid(format!("content too tall to cut into pieces of {height}")).into(),
            );
        }
        a = next;
        start_open = end_open;
        lead = next_lead;
    }
}

impl<'p> Plan<'p> {
    fn style(&self, i: usize) -> &'p ComputedStyle {
        self.styles
            .get(i)
            .unwrap_or_else(|| crate::block::initial_style())
    }
}

/// Whether `f` or a box inside holds a field.
fn has_fields(f: &Fragment) -> bool {
    let mut stack = vec![f];
    while let Some(f) = stack.pop() {
        if matches!(&f.content, Content::Text(t) if !t.fields.is_empty()) {
            return true;
        }
        stack.extend(f.children.iter());
    }
    false
}

/// Cuts one piece.
struct Slice<'s, 'p> {
    plan: &'s Plan<'p>,
    range: &'s Range,
    /// The layout from here up belongs to this piece.
    lo: f32,
    /// The layout from here down belongs to later pieces.
    hi: f32,
    first: bool,
    last: bool,
    /// The height of what repeats at the top, and of the half line there.
    head: f32,
}

/// What surrounds a box in a piece.
#[derive(Clone, Copy, Default)]
struct Around {
    /// The height of what the boxes around it repeat at the piece's top.
    heads: f32,
    /// The height of what they repeat at its end.
    feet: f32,
    /// How many of the boxes around it go on to the next piece and repeat
    /// something.
    open: usize,
    /// One of those is a table.
    in_table: bool,
}

impl<'s, 'p> Slice<'s, 'p> {
    fn new(plan: &'s Plan<'p>, range: &'s Range, first: bool, last: bool) -> Self {
        let heads = range.start_open.iter().filter_map(|n| plan.tables.get(n));
        let head = heads.map(Table::head_height).sum::<f32>() + range.lines.0;
        Self {
            plan,
            range,
            lo: if first { f32::NEG_INFINITY } else { range.a },
            hi: if last { f32::INFINITY } else { range.b },
            first,
            last,
            head,
        }
    }

    /// A point of the layout on this piece.
    fn map(&self, y: f32) -> f32 {
        y - self.range.a + self.plan.area.y + self.head
    }

    /// Where the content before the break ends in the piece.
    fn end(&self) -> f32 {
        self.map(self.range.b) + self.range.lines.1
    }

    /// The height of what repeats after the content before the break, for
    /// the open boxes past the `depth` outermost.
    fn feet_inside(&self, depth: usize) -> f32 {
        self.range
            .end_open
            .iter()
            .skip(depth)
            .filter_map(|n| self.plan.tables.get(n))
            .map(Table::foot_height)
            .sum()
    }

    /// `f`, whose top is at `y` in the layout, as it shows on this piece, and
    /// its top in the piece; `None` if it is not on it.
    fn slice(&self, f: &Fragment, y: f32, around: Around) -> Option<(Fragment, f32)> {
        let bottom = y + f.rect.height;
        // Cells reach out of their row when they span more.
        let reach = f
            .areas
            .iter()
            .fold(bottom, |low, a| low.max(y + a.y + a.height));
        let visible = if reach - y <= EPS {
            y >= self.lo - EPS && y < self.hi - EPS
        } else {
            y < self.hi - EPS && reach > self.lo + EPS
        };
        if !visible {
            return None;
        }
        let style = self.plan.style(f.style);
        let cut_before = !self.first && y < self.lo - EPS;
        let cut_after = !self.last && bottom > self.hi + EPS;
        let is_table = style.display == Display::Table;
        let table = f.node;
        let table_info = table.and_then(|n| self.plan.tables.get(&n));
        let starts_open = table.is_some_and(|n| self.range.start_open.contains(&n));
        let ends_open = table.is_some_and(|n| self.range.end_open.contains(&n));
        let top = if cut_before {
            self.plan.area.y + around.heads
        } else {
            self.map(y)
        };
        let bottom = if !cut_after {
            self.map(bottom)
        } else if is_table || around.in_table {
            self.end() + self.feet_inside(around.open)
        } else {
            self.plan.area.y + self.plan.area.height - around.feet
        };
        // Content placed relative to the box moves by this.
        let delta = self.map(y) - top;
        let mut out = Fragment::new(f.style, f.node, f.rect);
        out.rect.height = (bottom - top).max(0.0);
        out.border = f.border;
        out.padding = f.padding;
        out.positioned = f.positioned;
        out.fixed = f.fixed;
        out.repeated = f.repeated;
        // Captions are outside the box that is cut.
        let (box_top, box_bottom) = (y + f.captions.0, y + f.rect.height - f.captions.1);
        if f.captions != (0.0, 0.0) {
            if box_top >= self.lo - EPS {
                out.captions.0 = (self.map(box_top.min(self.hi)) - top).min(out.rect.height);
            }
            if box_bottom <= self.hi + EPS {
                out.captions.1 = (bottom - self.map(box_bottom.max(self.lo))).max(0.0);
            }
        }
        out.areas = f
            .areas
            .iter()
            .filter_map(|a| {
                let t = (y + a.y).max(self.lo);
                let b = (y + a.y + a.height).min(self.hi);
                (b - t > EPS).then(|| Rect::new(a.x, self.map(t) - top, a.width, b - t))
            })
            .collect();
        // The marker is on the item's first line, so on its first piece.
        if !cut_before {
            out.marker.clone_from(&f.marker);
        }
        let cloned = style.box_decoration_break == BoxDecorationBreak::Clone;
        out.cut_before =
            (cut_before && box_top < self.lo - EPS && !(cloned && starts_open)) || f.cut_before;
        out.cut_after =
            (cut_after && box_bottom > self.hi + EPS && !(cloned && ends_open)) || f.cut_after;
        // Where the repeated `thead` and `tfoot` go, relative to the table.
        let head_at = (starts_open && table_info.is_some_and(|t| t.head.is_some())).then_some(
            self.plan.area.y + around.heads + table_info.map_or(0.0, |t| t.edges.0) - top,
        );
        let foot_at = (ends_open && table_info.is_some_and(|t| t.foot.is_some())).then_some(
            self.end()
                + self.feet_inside(around.open + 1)
                + (table_info.and_then(|t| t.foot.as_ref())).map_or(0.0, |r| r.gap)
                - top,
        );
        out.content = self.content(
            f,
            y,
            top,
            delta,
            out.rect.height,
            head_at,
            foot_at,
            table_info,
        );
        let repeated =
            |on: bool, height: fn(&Table) -> f32| table_info.filter(|_| on).map_or(0.0, height);
        let inside = Around {
            heads: around.heads + repeated(starts_open, Table::head_height),
            feet: around.feet + repeated(ends_open, Table::foot_height),
            open: around.open + usize::from(ends_open),
            in_table: around.in_table || (is_table && ends_open),
        };
        if let (Some(at), Some(head)) = (head_at, table_info.and_then(|t| t.head.as_ref())) {
            let mut copy = head.frag.clone();
            copy.rect.y = at;
            copy.repeated = true;
            out.children.push(copy);
        }
        for c in &f.children {
            if let Some((mut cf, ctop)) = self.slice(c, y + c.rect.y, inside) {
                cf.rect.y = ctop - top;
                out.children.push(cf);
            }
        }
        if let (Some(at), Some(foot)) = (foot_at, table_info.and_then(|t| t.foot.as_ref())) {
            let mut copy = foot.frag.clone();
            copy.rect.y = at;
            copy.repeated = true;
            out.children.push(copy);
        }
        Some((out, top))
    }

    /// `f`'s content on this piece.
    #[allow(clippy::too_many_arguments)]
    fn content(
        &self,
        f: &Fragment,
        y: f32,
        top: f32,
        delta: f32,
        height: f32,
        head_at: Option<f32>,
        foot_at: Option<f32>,
        info: Option<&Table>,
    ) -> Content {
        let clamp = |clip: Rect, height: f32| {
            let t = (clip.y + delta).max(0.0);
            let b = (clip.y + delta + clip.height).min(height);
            Rect::new(clip.x, t, clip.width, (b - t).max(0.0))
        };
        match &f.content {
            Content::Text(t) => {
                let mut t = t.clone();
                let lines = &t.layout.lines;
                let on = |i: &usize| {
                    lines.get(*i).is_some_and(|l| {
                        let centre = y + t.y + l.top + l.height / 2.0;
                        centre >= self.lo && centre < self.hi
                    })
                };
                let first = (0..lines.len()).find(|i| on(i));
                let last = (0..lines.len()).rev().find(|i| on(i));
                t.lines = match (first, last) {
                    (Some(a), Some(b)) => a..b + 1,
                    _ => 0..0,
                };
                t.y += delta;
                Content::Text(t)
            }
            Content::TableBorders(list) => {
                let mut out: Vec<TableBorder> = list
                    .iter()
                    .filter_map(|b| {
                        let (t, e) = (y + b.rect.y, y + b.rect.y + b.rect.height);
                        let mut b = b.clone();
                        if b.vertical {
                            let (t, e) = (t.max(self.lo), e.min(self.hi));
                            if e - t <= EPS {
                                return None;
                            }
                            b.rect.y = self.map(t) - top;
                            b.rect.height = e - t;
                        } else {
                            if e < self.lo - EPS || t > self.hi + EPS {
                                return None;
                            }
                            b.rect.y = self.map(t) - top;
                        }
                        Some(b)
                    })
                    .collect();
                if let Some(t) = info {
                    for (repeat, at) in [(&t.head, head_at), (&t.foot, foot_at)] {
                        if let (Some(r), Some(at)) = (repeat, at) {
                            out.extend(r.borders.iter().cloned().map(|mut b| {
                                b.rect.y += at;
                                b
                            }));
                        }
                    }
                }
                Content::TableBorders(out)
            }
            Content::Image { node, dest, clip } => Content::Image {
                node: *node,
                dest: Rect::new(dest.x, dest.y + delta, dest.width, dest.height),
                clip: clamp(*clip, height),
            },
            Content::Vector { vector, clip } => Content::Vector {
                vector: vector.clone(),
                clip: clamp(*clip, height),
            },
            other => other.clone(),
        }
    }
}
