//! Table layout (docs/SPEC.md §5): row groups, rows and cells; `colspan` and
//! `rowspan`; captions; automatic and fixed column widths; the separate and
//! collapsing border models; vertical alignment in cells. Column elements
//! come later.
//!
//! Heights go to rows as in Chrome (measured, see `share`), and the
//! background of a row or row group shows behind its cells only, a cell
//! that spans rows showing that of the row it starts in.
//!
//! In the collapsing model (Tailwind's preflight default) each grid line
//! between cells gets one border, chosen as CSS 2 §17.6.2.1 says: the
//! widest, then by style (double, solid, dashed, dotted), then cell over
//! row over row group over table, then the one above or to the left. As in
//! browsers, cells meet in the middle of the lines between them, each with
//! its half of the widest line along its side as its border. The outer
//! lines are inside the table's box, where CSS puts half of them outside:
//! half is the table's own, the other half its cells'.
//!
//! Automatic column widths follow Chromium's `table_layout_utils.cc` (CSS
//! Tables 3 §3.9.3), which `tests/tables.rs` of otf-treeframe measures.

use std::ops::Range;

use otf_treeframe_nodes::Error;
use otf_treeframe_style::{
    BorderCollapse, BorderStyle, CaptionSide, Color, ComputedStyle, Direction, Display, Length,
    Size, TableLayout, VerticalAlign,
};

use crate::block::{Ctx, Sizing, definite, definite_box, len, place};
use crate::boxtree::{BoxKind, BoxNode};
use crate::fragment::{Content, Fragment, Rect, Sides, TableBorder};

/// What laying out a table gives its block.
pub(crate) struct TableOut {
    pub children: Vec<Fragment>,
    /// The content box's height.
    pub height: f32,
    pub baseline: Option<f32>,
    /// Collapsed borders, relative to the content box.
    pub borders: Vec<TableBorder>,
}

/// What cells ask of a column, or one cell asks of its columns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Column {
    /// The least it takes, and what it would like.
    min: f32,
    max: f32,
    /// Its share of the table, in percent.
    percent: Option<f32>,
    /// `max` is a width a cell sets.
    fixed: bool,
}

impl Column {
    /// Makes room for one more cell.
    fn hold(&mut self, cell: &Self) {
        self.min = self.min.max(cell.min);
        self.max = match (self.fixed, cell.fixed) {
            (true, false) => self.max.max(cell.min),
            (false, true) => self.min.max(cell.max),
            _ => self.max.max(cell.max),
        };
        self.fixed |= cell.fixed;
        self.percent = match (self.percent, cell.percent) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
    }

    /// Its share of `space`, or its least width if that is more.
    fn share_of(&self, space: f32) -> Option<f32> {
        self.percent.map(|p| (p / 100.0 * space).max(self.min))
    }
}

/// The room before, between and after columns and rows, and the collapsed
/// lines.
type Between = (Vec<f32>, Vec<f32>, Option<Lines>);

/// A row, in display order.
struct Row<'b> {
    node: &'b BoxNode,
    cells: Vec<Cell<'b>>,
}

/// A cell at its place in the grid.
#[derive(Clone, Copy)]
struct Cell<'b> {
    node: &'b BoxNode,
    /// Its first column.
    col: usize,
    /// How many columns and rows it spans, 1 or more, within its row group.
    cols: usize,
    rows: usize,
    /// It has a `colspan`, whose columns may have come down to one: then
    /// its width does not make that column's.
    wide: bool,
}

/// How wide a table would like to be whose percentages leave its other
/// columns no room, as in Chromium.
const MAX_WIDTH: f32 = 1_000_000.0;

/// The most cells (columns times rows) a table's grid may have.
const MAX_GRID: usize = 1_000_000;

struct Group<'b> {
    node: &'b BoxNode,
    rows: Range<usize>,
}

/// A table's rows, their groups and the number of columns.
type Table<'b> = (Vec<Row<'b>>, Vec<Group<'b>>, usize);

/// One border candidate on a grid line.
#[derive(Clone, Debug)]
struct Edge {
    width: f32,
    style: BorderStyle,
    color: Color,
    /// The style its `currentcolor` reads.
    owner: usize,
    /// Cell 3, row 2, row group 1, table 0.
    rank: u8,
}

impl Edge {
    fn style_rank(style: BorderStyle) -> u8 {
        match style {
            BorderStyle::Double => 4,
            BorderStyle::Solid => 3,
            BorderStyle::Dashed => 2,
            BorderStyle::Dotted => 1,
            BorderStyle::None => 0,
        }
    }

    /// Whether `self` wins over what holds the line now.
    fn beats(&self, now: Option<&Edge>) -> bool {
        let Some(now) = now else { return true };
        if self.width != now.width {
            return self.width > now.width;
        }
        let (a, b) = (Self::style_rank(self.style), Self::style_rank(now.style));
        if a != b {
            return a > b;
        }
        self.rank > now.rank
    }
}

/// A box's border on one side as a candidate, if it has one.
fn edge(style: &ComputedStyle, owner: usize, rank: u8, side: Side) -> Option<Edge> {
    let (width, bstyle, color) = match side {
        Side::Top => (
            style.border_top_width.clone(),
            style.border_top_style,
            &style.border_top_color,
        ),
        Side::Right => (
            style.border_right_width.clone(),
            style.border_right_style,
            &style.border_right_color,
        ),
        Side::Bottom => (
            style.border_bottom_width.clone(),
            style.border_bottom_style,
            &style.border_bottom_color,
        ),
        Side::Left => (
            style.border_left_width.clone(),
            style.border_left_style,
            &style.border_left_color,
        ),
    };
    let width = len(&width, 0.0);
    (width > 0.0 && bstyle != BorderStyle::None).then(|| Edge {
        width,
        style: bstyle,
        color: color.clone(),
        owner,
        rank,
    })
}

#[derive(Clone, Copy)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// The collapsed borders of every grid line: `h[j][c]` above row `j` in
/// column `c`, `v[r][i]` left of column `i` in row `r`.
struct Lines {
    h: Vec<Vec<Option<Edge>>>,
    v: Vec<Vec<Option<Edge>>>,
}

impl Lines {
    fn offer(slot: &mut Option<Edge>, candidate: Option<Edge>) {
        if let Some(c) = candidate
            && c.beats(slot.as_ref())
        {
            *slot = Some(c);
        }
    }

    fn width(edge: Option<&Option<Edge>>) -> f32 {
        edge.and_then(Option::as_ref).map_or(0.0, |e| e.width)
    }

    /// The widest line along each side of the cells of `cols` in `rows`: at
    /// the start, the end, above and below.
    fn around(&self, rows: Range<usize>, cols: Range<usize>) -> [f32; 4] {
        let side = |i: usize| {
            let rows = self.v.get(rows.clone()).into_iter().flatten();
            rows.map(|row| Self::width(row.get(i))).fold(0.0, f32::max)
        };
        let across = |j: usize| {
            let line = self.h.get(j).and_then(|line| line.get(cols.clone()));
            line.into_iter()
                .flatten()
                .map(|e| Self::width(Some(e)))
                .fold(0.0, f32::max)
        };
        [
            side(cols.start),
            side(cols.end),
            across(rows.start),
            across(rows.end),
        ]
    }

    /// Where lines cross, above row `j` at the start of column `i`: the
    /// widest across, and the widest up and down.
    fn joint(&self, j: usize, i: usize) -> (f32, f32) {
        let across = |c: Option<usize>| {
            Self::width(c.and_then(|c| self.h.get(j).and_then(|line| line.get(c))))
        };
        let down = |r: Option<usize>| {
            Self::width(r.and_then(|r| self.v.get(r).and_then(|row| row.get(i))))
        };
        (
            across(i.checked_sub(1)).max(across(Some(i))),
            down(j.checked_sub(1)).max(down(Some(j))),
        )
    }
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// Whether a box's own border is replaced by collapsed lines: a table
    /// or a cell in the collapsing model. (A collapsing table's padding is
    /// ignored too.)
    pub(crate) fn collapsed(&self, b: &BoxNode) -> bool {
        let style = self.style(b.style);
        style.border_collapse == BorderCollapse::Collapse
            && (matches!(b.kind, BoxKind::Table(_)) || style.display == Display::TableCell)
    }

    /// Finds what layout refuses in a table: a grid that is too large, and
    /// dashed and dotted lines in a collapsing one.
    pub(crate) fn check_table(&self, table: &'b BoxNode) -> Result<(), Error> {
        let BoxKind::Table(parts) = &table.kind else {
            return Ok(());
        };
        let (rows, groups, ncols) = self.rows(parts)?;
        if self.style(table.style).border_collapse != BorderCollapse::Collapse {
            return Ok(());
        }
        self.resolve_lines(table, &rows, &groups, ncols).map(|_| ())
    }

    /// A table's captions, laid out across its border box `width` wide, each
    /// at its `y` from the top of the ones on its side; and the height of
    /// those above and below.
    #[allow(clippy::type_complexity)]
    pub(crate) fn captions(
        &mut self,
        b: &'b BoxNode,
        width: f32,
    ) -> Result<(Vec<(CaptionSide, Fragment)>, (f32, f32)), Error> {
        let mut out = Vec::new();
        let mut heights = (0.0, 0.0);
        let BoxKind::Table(parts) = &b.kind else {
            return Ok((out, heights));
        };
        for part in parts {
            let style = self.style(part.style);
            if style.display != Display::TableCaption {
                continue;
            }
            let sizing = Sizing {
                bfc: true,
                rtl_parent: self.style(b.style).direction == Direction::Rtl,
                ..Sizing::default()
            };
            let mut laid = self.layout(part, width, None, sizing)?;
            self.adopt(std::mem::take(&mut laid.pending));
            let side = match style.caption_side {
                CaptionSide::Top => &mut heights.0,
                CaptionSide::Bottom => &mut heights.1,
            };
            let y = *side + laid.margin.top;
            *side = y + laid.frag.rect.height + laid.margin.bottom;
            place(&mut laid.frag, laid.margin.left, y, style, width, None);
            out.push((style.caption_side, laid.frag));
        }
        Ok((out, heights))
    }

    /// Rows in display order (the first header group first, the first
    /// footer group last), their groups, and the number of columns.
    ///
    /// Cells take the first free columns, as in HTML's table model
    /// (§4.9.12.1): a cell from a row above that reaches down holds its own.
    /// Columns no cell starts in, which only a `colspan` makes, are dropped,
    /// as in browsers: `colSpan: 1000` spans a table of three columns.
    fn rows(&self, parts: &'b [BoxNode]) -> Result<Table<'b>, Error> {
        let display = |b: &BoxNode| self.style(b.style).display;
        let head = parts
            .iter()
            .position(|p| display(p) == Display::TableHeaderGroup);
        let foot = parts
            .iter()
            .position(|p| display(p) == Display::TableFooterGroup);
        let mut order: Vec<usize> = Vec::new();
        order.extend(head);
        order.extend((0..parts.len()).filter(|i| Some(*i) != head && Some(*i) != foot));
        order.extend(foot);
        let too_large = || {
            Error::unsupported(format!(
                "a table of more than {MAX_GRID} cells, columns times rows"
            ))
            .with_hint(otf_treeframe_style::gaps::layout_hint("a table too large"))
        };
        let (mut rows, mut groups) = (Vec::new(), Vec::new());
        // Whether a cell starts in each column.
        let mut starts: Vec<bool> = Vec::new();
        for part in order.into_iter().filter_map(|i| parts.get(i)) {
            let BoxKind::TableGroup(list) = &part.kind else {
                continue;
            };
            let first = rows.len();
            // How many more rows each column is taken for.
            let mut taken: Vec<usize> = Vec::new();
            for (k, node) in list.iter().enumerate() {
                let mut cells = Vec::new();
                let mut col = 0;
                if let BoxKind::TableRow(row) = &node.kind {
                    for (cell, span) in row {
                        while taken.get(col).is_some_and(|n| *n > 0) {
                            col += 1;
                        }
                        let cols = usize::try_from(span.cols).unwrap_or(1).max(1);
                        let left = list.len() - k;
                        let down = match usize::try_from(span.rows).unwrap_or(1) {
                            0 => left,
                            n => n.min(left),
                        };
                        let end = col + cols;
                        if end > MAX_GRID {
                            return Err(too_large());
                        }
                        if taken.len() < end {
                            taken.resize(end, 0);
                        }
                        if starts.len() < end {
                            starts.resize(end, false);
                        }
                        if let Some(start) = starts.get_mut(col) {
                            *start = true;
                        }
                        for n in taken.get_mut(col..end).into_iter().flatten() {
                            *n = down.max(*n);
                        }
                        cells.push(Cell {
                            node: cell,
                            col,
                            cols,
                            rows: down,
                            wide: cols > 1,
                        });
                        col = end;
                    }
                }
                for n in &mut taken {
                    *n = n.saturating_sub(1);
                }
                rows.push(Row { node, cells });
            }
            groups.push(Group {
                node: part,
                rows: first..rows.len(),
            });
        }
        // Each column's index among those a cell starts in.
        let mut ncols = 0;
        let mut index = Vec::with_capacity(starts.len() + 1);
        for start in starts {
            index.push(ncols);
            ncols += usize::from(start);
        }
        index.push(ncols);
        if ncols.saturating_mul(rows.len()) > MAX_GRID {
            return Err(too_large());
        }
        let at = |i: usize| index.get(i).copied().unwrap_or(ncols);
        for cell in rows.iter_mut().flat_map(|r: &mut Row<'_>| &mut r.cells) {
            let end = at(cell.col + cell.cols);
            cell.col = at(cell.col);
            cell.cols = end - cell.col;
        }
        Ok((rows, groups, ncols))
    }

    fn resolve_lines(
        &self,
        table: &BoxNode,
        rows: &[Row<'b>],
        groups: &[Group<'b>],
        ncols: usize,
    ) -> Result<Lines, Error> {
        let nrows = rows.len();
        let mut lines = Lines {
            h: vec![vec![None; ncols]; nrows + 1],
            v: vec![vec![None; ncols + 1]; nrows],
        };
        let set_h = |lines: &mut Lines, j: usize, cols: Range<usize>, e: Option<Edge>| {
            if let Some(line) = lines.h.get_mut(j) {
                for c in cols {
                    if let Some(slot) = line.get_mut(c) {
                        Lines::offer(slot, e.clone());
                    }
                }
            }
        };
        let set_v = |lines: &mut Lines, r: usize, i: usize, e: Option<Edge>| {
            if let Some(slot) = lines.v.get_mut(r).and_then(|row| row.get_mut(i)) {
                Lines::offer(slot, e);
            }
        };
        // Lowest rank first: a later equal one wins only by rank.
        let ts = self.style(table.style);
        let (start, end) = match ts.direction {
            Direction::Rtl => (Side::Right, Side::Left),
            Direction::Ltr => (Side::Left, Side::Right),
        };
        set_h(&mut lines, 0, 0..ncols, edge(ts, table.style, 0, Side::Top));
        set_h(
            &mut lines,
            nrows,
            0..ncols,
            edge(ts, table.style, 0, Side::Bottom),
        );
        for r in 0..nrows {
            set_v(&mut lines, r, 0, edge(ts, table.style, 0, start));
            set_v(&mut lines, r, ncols, edge(ts, table.style, 0, end));
        }
        for g in groups {
            let s = self.style(g.node.style);
            set_h(
                &mut lines,
                g.rows.start,
                0..ncols,
                edge(s, g.node.style, 1, Side::Top),
            );
            set_h(
                &mut lines,
                g.rows.end,
                0..ncols,
                edge(s, g.node.style, 1, Side::Bottom),
            );
            for r in g.rows.clone() {
                set_v(&mut lines, r, 0, edge(s, g.node.style, 1, start));
                set_v(&mut lines, r, ncols, edge(s, g.node.style, 1, end));
            }
        }
        for (r, row) in rows.iter().enumerate() {
            let s = self.style(row.node.style);
            set_h(
                &mut lines,
                r,
                0..ncols,
                edge(s, row.node.style, 2, Side::Top),
            );
            set_h(
                &mut lines,
                r + 1,
                0..ncols,
                edge(s, row.node.style, 2, Side::Bottom),
            );
            set_v(&mut lines, r, 0, edge(s, row.node.style, 2, start));
            set_v(&mut lines, r, ncols, edge(s, row.node.style, 2, end));
        }
        // Cells, top left first: of two equal cell borders the earlier (the
        // one above or to the left) stays.
        for (r, row) in rows.iter().enumerate() {
            for cell in &row.cells {
                let owner = cell.node.style;
                let s = self.style(owner);
                let cols = cell.col..cell.col + cell.cols;
                let last = r + cell.rows;
                set_h(&mut lines, r, cols.clone(), edge(s, owner, 3, Side::Top));
                set_h(
                    &mut lines,
                    last,
                    cols.clone(),
                    edge(s, owner, 3, Side::Bottom),
                );
                for row in r..last {
                    set_v(&mut lines, row, cols.start, edge(s, owner, 3, start));
                    set_v(&mut lines, row, cols.end, edge(s, owner, 3, end));
                }
            }
        }
        // No line inside a spanning cell.
        for (r, row) in rows.iter().enumerate() {
            for cell in &row.cells {
                let (cols, end) = (cell.col..cell.col + cell.cols, r + cell.rows);
                for line in lines.v.get_mut(r..end).into_iter().flatten() {
                    for slot in line.get_mut(cols.start + 1..cols.end).into_iter().flatten() {
                        *slot = None;
                    }
                }
                for line in lines.h.get_mut(r + 1..end).into_iter().flatten() {
                    for slot in line.get_mut(cols.clone()).into_iter().flatten() {
                        *slot = None;
                    }
                }
            }
        }
        let mut styled = lines.h.iter().chain(lines.v.iter()).flatten().flatten();
        if styled.any(|e| matches!(e.style, BorderStyle::Dashed | BorderStyle::Dotted)) {
            return Err(Error::unsupported(
                "dashed or dotted borders in a collapsing table (border-collapse: collapse)",
            )
            .with_hint(otf_treeframe_style::gaps::layout_hint(
                "dashed or dotted collapsed borders",
            )));
        }
        Ok(lines)
    }

    /// What a cell asks of its columns, its padding and borders included.
    fn cell_needs(&mut self, cell: &'b BoxNode) -> Result<Column, Error> {
        let style = self.style(cell.style);
        let (pad, bord) = self.frame(cell, 0.0);
        let floor = pad.horizontal() + bord.horizontal();
        let size = |size: &Size| definite_box(style, size, None, floor).map(|w| w.max(floor));
        let (width, low) = (size(&style.width), size(&style.min_width));
        let high = size(&style.max_width).map(|w| w.max(low.unwrap_or(0.0)));
        let (content_min, content_max) = self.content_sizes(cell)?;
        let mut min = content_min.max(low.unwrap_or(0.0));
        let mut max = width.unwrap_or(content_max);
        if let Some(high) = high {
            min = min.min(high);
            max = max.min(high);
        }
        let percent = |size: &Size| match size {
            Size::Length(Length::Percent(p)) => Some(*p),
            _ => None,
        };
        let percent = match (percent(&style.width), percent(&style.max_width)) {
            (Some(w), Some(high)) => Some(w.min(high)),
            (w, _) => w,
        };
        Ok(Column {
            min,
            max: max.max(min),
            percent: percent.filter(|p| *p > 0.0),
            fixed: width.is_some(),
        })
    }

    /// What its cells ask of each column.
    fn columns(
        &mut self,
        rows: &[Row<'b>],
        ncols: usize,
        between: &[f32],
    ) -> Result<Vec<Column>, Error> {
        let mut columns: Vec<Option<Column>> = vec![None; ncols];
        let mut spanning = Vec::new();
        for cell in rows.iter().flat_map(|row| &row.cells) {
            let needs = self.cell_needs(cell.node)?;
            if cell.wide {
                spanning.push((cell.cols, cell.col, needs));
            } else if let Some(column) = columns.get_mut(cell.col) {
                match column {
                    Some(column) => column.hold(&needs),
                    None => *column = Some(needs),
                }
            }
        }
        let mut columns: Vec<Column> = columns.into_iter().map(Option::unwrap_or_default).collect();
        // What spanning cells need beyond that, the shortest first.
        spanning.sort_by_key(|(cols, col, _)| (*cols, *col));
        for (cols, col, needs) in spanning {
            let end = (col + cols).min(ncols);
            let inner: f32 = between.get(col + 1..end).map_or(0.0, |b| b.iter().sum());
            if let Some(columns) = columns.get_mut(col..end) {
                spread(&needs, columns, inner);
            }
        }
        // Not more than all of the table.
        let mut left = 100.0f32;
        for percent in columns.iter_mut().filter_map(|c| c.percent.as_mut()) {
            *percent = percent.min(left);
            left -= *percent;
        }
        Ok(columns)
    }

    /// The table's min- and max-content widths: its columns and what is
    /// between them, with the table's own padding and border added by the
    /// caller.
    pub(crate) fn table_intrinsic(
        &mut self,
        b: &'b BoxNode,
        parts: &'b [BoxNode],
    ) -> Result<(f32, f32), Error> {
        let (rows, groups, ncols) = self.rows(parts)?;
        let between = self.between(b, &rows, &groups, ncols)?.0;
        let columns = self.columns(&rows, ncols, &between)?;
        let lines: f32 = between.iter().sum();
        let min: f32 = columns.iter().map(|c| c.min).sum();
        let mut max: f32 = columns.iter().map(|c| c.max).sum();
        // Wide enough that each percentage is what its column would like,
        // and that the other columns fit in the rest.
        let (mut percent, mut rest) = (0.0, 0.0);
        for column in &columns {
            if let Some(p) = column.percent.filter(|p| *p > 0.0 && self.within == 0) {
                percent += p;
                max = max.max(100.0 / p * column.max);
            } else {
                rest += column.max;
            }
        }
        if percent > 0.0 && rest > 0.0 {
            max = max.max(if percent < 100.0 {
                100.0 / (100.0 - percent) * rest
            } else {
                MAX_WIDTH
            });
        }
        Ok((min + lines, max.max(min) + lines))
    }

    /// What lies between columns (`ncols + 1` of them, the outer edges
    /// included) and between rows: border spacing. Collapsed lines are the
    /// cells' borders, half each, and those of the table on the outside.
    fn between(
        &mut self,
        b: &BoxNode,
        rows: &[Row<'b>],
        groups: &[Group<'b>],
        ncols: usize,
    ) -> Result<Between, Error> {
        let style = self.style(b.style);
        if style.border_collapse == BorderCollapse::Collapse {
            let lines = self.resolve_lines(b, rows, groups, ncols)?;
            let rtl = style.direction == Direction::Rtl;
            for (r, row) in rows.iter().enumerate() {
                for cell in &row.cells {
                    let [start, end, top, bottom] = lines
                        .around(r..r + cell.rows, cell.col..cell.col + cell.cols)
                        .map(|w| w / 2.0);
                    let (left, right) = if rtl { (end, start) } else { (start, end) };
                    let halves = Sides {
                        top,
                        right,
                        bottom,
                        left,
                    };
                    self.halves.insert(cell.node.id, halves);
                }
            }
            let [start, end, top, bottom] = lines.around(0..rows.len(), 0..ncols).map(|w| w / 2.0);
            let room = |n: usize, before: f32, after: f32| {
                let mut room = vec![0.0; n + 1];
                if n > 0 {
                    if let Some(first) = room.first_mut() {
                        *first = before;
                    }
                    if let Some(last) = room.last_mut() {
                        *last = after;
                    }
                }
                room
            };
            let (v, h) = (room(ncols, start, end), room(rows.len(), top, bottom));
            Ok((v, h, Some(lines)))
        } else {
            let sx = len(&style.border_spacing.x, 0.0);
            let sy = len(&style.border_spacing.y, 0.0);
            let v = if ncols == 0 {
                Vec::new()
            } else {
                vec![sx; ncols + 1]
            };
            let h = if rows.is_empty() {
                Vec::new()
            } else {
                vec![sy; rows.len() + 1]
            };
            Ok((v, h, None))
        }
    }

    /// Lays out a table's rows in a content box `width` wide.
    pub(crate) fn table(
        &mut self,
        b: &'b BoxNode,
        parts: &'b [BoxNode],
        width: f32,
        height: Option<f32>,
    ) -> Result<TableOut, Error> {
        let style = self.style(b.style);
        let rtl = style.direction == Direction::Rtl;
        let (rows, groups, ncols) = self.rows(parts)?;
        let (vlines, hlines, lines) = self.between(b, &rows, &groups, ncols)?;
        let assignable = (width - vlines.iter().sum::<f32>()).max(0.0);

        // Column widths.
        let cols = if style.table_layout == TableLayout::Fixed && style.width != Size::Auto {
            self.fixed_columns(&rows, ncols, assignable)
        } else {
            distribute(&self.columns(&rows, ncols, &vlines)?, assignable, true)
        };
        let mut col_x = Vec::with_capacity(ncols);
        let mut x = vlines.first().copied().unwrap_or(0.0);
        for (i, w) in cols.iter().enumerate() {
            col_x.push(x);
            x += w + vlines.get(i + 1).copied().unwrap_or(0.0);
        }
        let span_w = |col: usize, span: usize| {
            let end = (col + span).min(ncols);
            cols.get(col..end).map_or(0.0, |c| c.iter().sum::<f32>())
                + vlines
                    .get(col + 1..end)
                    .map_or(0.0, |v| v.iter().sum::<f32>())
        };

        // Row heights, from the height of each cell in one row at its width.
        let mut heights = Vec::with_capacity(rows.len());
        // Rows with a height of their own, or a cell with one.
        let mut fixed = Vec::with_capacity(rows.len());
        let mut naturals: Vec<Vec<(f32, Option<f32>)>> = Vec::with_capacity(rows.len());
        let mut spanning = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let own = definite(&self.style(row.node.style).height, None);
            let mut h = own.unwrap_or(0.0);
            let mut set = own.is_some();
            let (mut above, mut below) = (0.0f32, 0.0f32);
            let mut list = Vec::new();
            for cell in &row.cells {
                let w = span_w(cell.col, cell.cols);
                let laid = self.layout(cell.node, w, None, cell_sizing(w, None))?;
                let ch = laid.frag.rect.height;
                let cs = self.style(cell.node.style);
                if cell.rows == 1 {
                    h = h.max(ch);
                    set |= definite(&cs.height, None).is_some();
                } else {
                    spanning.push((r, cell.rows, ch));
                }
                if on_baseline(&cs.vertical_align.clone()) {
                    let base = laid.first_baseline.unwrap_or(ch);
                    above = above.max(base);
                    // How far down a spanning cell goes is not this row's.
                    if cell.rows == 1 {
                        below = below.max(ch - base);
                    }
                }
                // The cell's own `height` makes its row higher, not what is
                // aligned in it (CSS 2 §17.5.3).
                let natural = if definite(&cs.height, None).is_some() {
                    let content = Sizing {
                        content_height: true,
                        ..cell_sizing(w, None)
                    };
                    self.layout(cell.node, w, None, content)?.frag.rect.height
                } else {
                    ch
                };
                list.push((natural, laid.first_baseline));
            }
            heights.push(h.max(above + below));
            fixed.push(set);
            naturals.push(list);
        }
        // What spanning cells need beyond their rows, the shortest first.
        let spans: Vec<bool> = rows
            .iter()
            .map(|r| r.cells.iter().any(|c| c.rows > 1))
            .collect();
        spanning.sort_by_key(|s| s.1);
        for (r, n, need) in spanning {
            let end = r + n;
            let inner: f32 = hlines.get(r + 1..end).map_or(0.0, |l| l.iter().sum());
            if let (Some(heights), Some(fixed), Some(spans)) = (
                heights.get_mut(r..end),
                fixed.get(r..end),
                spans.get(r..end),
            ) {
                let extra = need - inner - heights.iter().sum::<f32>();
                share(heights, fixed, Some(spans), extra);
            }
        }
        // A taller table shares the extra among its rows.
        let used = heights.iter().sum::<f32>() + hlines.iter().sum::<f32>();
        if let Some(h) = height {
            share(&mut heights, &fixed, None, h - used);
        }
        let mut row_y = Vec::with_capacity(rows.len());
        let mut y = hlines.first().copied().unwrap_or(0.0);
        for (r, h) in heights.iter().enumerate() {
            row_y.push(y);
            y += h + hlines.get(r + 1).copied().unwrap_or(0.0);
        }
        let content_h = y;

        // The span of the columns, which rows and groups cover.
        let first_x = col_x.first().copied().unwrap_or(0.0);
        let cover_w = span_w(0, ncols);
        // The height of `n` rows from row `r`, with what is between them.
        let span_h = |r: usize, n: usize| {
            let end = (r + n).min(rows.len());
            heights.get(r..end).map_or(0.0, |h| h.iter().sum::<f32>())
                + hlines
                    .get(r + 1..end)
                    .map_or(0.0, |l| l.iter().sum::<f32>())
        };
        let mirror = |x: f32, w: f32| if rtl { width - x - w } else { x };

        let mut row_frags: Vec<Fragment> = Vec::with_capacity(rows.len());
        let mut baseline = None;
        for (r, row) in rows.iter().enumerate() {
            let row_h = heights.get(r).copied().unwrap_or(0.0);
            let max_base = row
                .cells
                .iter()
                .zip(naturals.get(r).into_iter().flatten())
                .filter(|(cell, _)| on_baseline(&self.style(cell.node.style).vertical_align))
                .filter_map(|(_, (_, b))| *b)
                .fold(None, |m: Option<f32>, b| Some(m.map_or(b, |m| m.max(b))));
            let rx = mirror(first_x, cover_w);
            let mut row_frag = Fragment::new(
                row.node.style,
                row.node.node,
                Rect::new(rx, row_y.get(r).copied().unwrap_or(0.0), cover_w, row_h),
            );
            for (k, cell) in row.cells.iter().enumerate() {
                let w = span_w(cell.col, cell.cols);
                let cell_h = span_h(r, cell.rows);
                let mut laid =
                    self.layout(cell.node, w, Some(cell_h), cell_sizing(w, Some(cell_h)))?;
                self.adopt(std::mem::take(&mut laid.pending));
                let (natural, base) = naturals
                    .get(r)
                    .and_then(|l| l.get(k))
                    .copied()
                    .unwrap_or((cell_h, None));
                let cs = self.style(cell.node.style);
                let dy = match cs.vertical_align {
                    VerticalAlign::Middle => (cell_h - natural) / 2.0,
                    VerticalAlign::Bottom => cell_h - natural,
                    VerticalAlign::Top => 0.0,
                    _ => match (max_base, base) {
                        (Some(m), Some(b)) => m - b,
                        _ => 0.0,
                    },
                };
                let mut frag = laid.frag;
                shift_content(&mut frag, dy.max(0.0));
                if baseline.is_none() && r == 0 {
                    baseline = base.map(|b| b + dy.max(0.0) + row_frag.rect.y);
                }
                let left = col_x.get(cell.col).copied().unwrap_or(0.0);
                let cx = mirror(left, w) - rx;
                add_area(&mut row_frag.areas, Rect::new(cx, 0.0, w, cell_h));
                place(&mut frag, cx, 0.0, cs, w, Some(cell_h));
                row_frag.children.push(frag);
            }
            row_frags.push(row_frag);
        }

        // Groups take their rows.
        let mut children = Vec::new();
        let mut row_frags = row_frags.into_iter();
        for group in &groups {
            let top = row_y.get(group.rows.start).copied().unwrap_or(0.0);
            let gx = mirror(first_x, cover_w);
            let mut frag = Fragment::new(
                group.node.style,
                group.node.node,
                Rect::new(gx, top, cover_w, span_h(group.rows.start, group.rows.len())),
            );
            for mut row in row_frags.by_ref().take(group.rows.len()) {
                row.shift(-gx, -top);
                for area in &row.areas {
                    let mut area = *area;
                    area.x += row.rect.x;
                    area.y += row.rect.y;
                    add_area(&mut frag.areas, area);
                }
                frag.children.push(row);
            }
            children.push(frag);
        }

        // Collapsed lines, about the middle between their cells. Where they
        // cross, the widest goes on through and the others end at it; of
        // equal ones, those across do.
        let mut borders = Vec::new();
        if let Some(lines) = lines {
            let line_x = |i: usize| {
                col_x.get(i).copied().unwrap_or_else(|| {
                    col_x.last().copied().unwrap_or(0.0) + cols.last().copied().unwrap_or(0.0)
                })
            };
            let line_y = |j: usize| {
                row_y.get(j).copied().unwrap_or_else(|| {
                    row_y.last().copied().unwrap_or(0.0) + heights.last().copied().unwrap_or(0.0)
                })
            };
            for (r, row) in lines.v.iter().enumerate() {
                for (i, e) in row.iter().enumerate() {
                    let Some(e) = e else { continue };
                    // How far it reaches past the joint's middle.
                    let past = |j: usize| {
                        let (across, down) = lines.joint(j, i);
                        let wins = down > across && e.width >= down;
                        if wins { across / 2.0 } else { -across / 2.0 }
                    };
                    let (up, down) = (past(r), past(r + 1));
                    let x = mirror(line_x(i) - e.width / 2.0, e.width);
                    let y = line_y(r) - up;
                    let rect = Rect::new(x, y, e.width, line_y(r + 1) + down - y);
                    borders.push(TableBorder::new(
                        rect,
                        e.color.clone(),
                        e.owner,
                        e.style,
                        true,
                    ));
                }
            }
            for (j, line) in lines.h.iter().enumerate() {
                for (c, e) in line.iter().enumerate() {
                    let Some(e) = e else { continue };
                    let past = |i: usize| {
                        let (across, down) = lines.joint(j, i);
                        let wins = across >= down && e.width >= across;
                        if wins { down / 2.0 } else { -down / 2.0 }
                    };
                    let x = line_x(c) - past(c);
                    let w = line_x(c + 1) + past(c + 1) - x;
                    let y = line_y(j) - e.width / 2.0;
                    let rect = Rect::new(mirror(x, w), y, w, e.width);
                    borders.push(TableBorder::new(
                        rect,
                        e.color.clone(),
                        e.owner,
                        e.style,
                        false,
                    ));
                }
            }
        }
        // The widest wins where lines meet.
        borders.sort_by(|a, b| {
            let thick = |b: &TableBorder| {
                if b.vertical {
                    b.rect.width
                } else {
                    b.rect.height
                }
            };
            thick(a).total_cmp(&thick(b))
        });
        Ok(TableOut {
            children,
            height: content_h,
            baseline,
            borders,
        })
    }

    /// A cell's own `width`, as a border-box width. A percentage is a share
    /// of the table, padding and borders included, whatever `box-sizing`.
    fn cell_width(&self, cell: &BoxNode, base: Option<f32>) -> Option<f32> {
        let style = self.style(cell.style);
        if matches!(style.width, Size::Length(Length::Percent(_))) {
            return definite(&style.width, base);
        }
        // CSS Tables 3 §3.8: with both a percentage and a length, `auto`.
        if matches!(style.width.clone(), Size::Length(l) if l.has_percent()) {
            return None;
        }
        let (pad, bord) = self.frame(cell, 0.0);
        definite_box(
            style,
            &style.width,
            base,
            pad.horizontal() + bord.horizontal(),
        )
    }

    /// `table-layout: fixed`: the first row's widths, the rest shared.
    fn fixed_columns(&self, rows: &[Row<'b>], ncols: usize, assignable: f32) -> Vec<f32> {
        let mut cols: Vec<Option<f32>> = vec![None; ncols];
        if let Some(first) = rows.first() {
            for &Cell {
                node: cell,
                col,
                cols: span,
                ..
            } in &first.cells
            {
                if let Some(w) = self.cell_width(cell, Some(assignable)) {
                    let each = w / span as f32;
                    for c in cols.get_mut(col..col + span).into_iter().flatten() {
                        *c = Some(each);
                    }
                }
            }
        }
        let set: f32 = cols.iter().flatten().sum();
        let unset = cols.iter().filter(|c| c.is_none()).count();
        let left = (assignable - set).max(0.0);
        if unset > 0 {
            let each = left / unset as f32;
            cols.iter().map(|c| c.unwrap_or(each)).collect()
        } else {
            let extra = if ncols > 0 { left / ncols as f32 } else { 0.0 };
            cols.iter().map(|c| c.unwrap_or(0.0) + extra).collect()
        }
    }
}

/// Below this, a size is rounding.
const EPS: f32 = 0.001;

/// Adds where a row's or group's background shows, joining it to the last
/// area when they meet in one rectangle: a seam between two would show.
fn add_area(areas: &mut Vec<Rect>, area: Rect) {
    let close = |a: f32, b: f32| (a - b).abs() <= EPS;
    if let Some(last) = areas.last_mut() {
        if close(last.y, area.y) && close(last.height, area.height) {
            // The next cell, to the right or (right to left) to the left.
            if close(last.x + last.width, area.x) {
                last.width += area.width;
                return;
            }
            if close(area.x + area.width, last.x) {
                last.x = area.x;
                last.width += area.width;
                return;
            }
        }
        if close(last.x, area.x)
            && close(last.width, area.width)
            && close(last.y + last.height, area.y)
        {
            last.height += area.height;
            return;
        }
    }
    areas.push(area);
}

/// Puts a table's captions above and below its border box, `heights` tall
/// together.
pub(crate) fn add_captions(
    frag: &mut Fragment,
    captions: Vec<(CaptionSide, Fragment)>,
    heights: (f32, f32),
) {
    let bottom = heights.0 + frag.rect.height;
    frag.rect.height = bottom + heights.1;
    frag.captions = heights;
    for child in &mut frag.children {
        child.shift(0.0, heights.0);
    }
    if let Content::TableBorders(borders) = &mut frag.content {
        for border in borders {
            border.rect.y += heights.0;
        }
    }
    let mut above = 0;
    for (side, mut caption) in captions {
        if side == CaptionSide::Top {
            frag.children.insert(above, caption);
            above += 1;
        } else {
            caption.shift(0.0, bottom);
            frag.children.push(caption);
        }
    }
}

/// Shares `extra` height among rows, as Chrome does (measured in tests):
/// `spans`, given for the rows one cell spans, says which have a cell of
/// their own that spans rows.
fn share(heights: &mut [f32], fixed: &[bool], spans: Option<&[bool]>, extra: f32) {
    if extra <= 0.0 || heights.is_empty() {
        return;
    }
    let n = heights.len();
    let all = |keep: &dyn Fn(usize) -> bool| (0..n).filter(|i| keep(*i)).collect::<Vec<_>>();
    let height = |i: usize| heights.get(i).copied().unwrap_or(0.0);
    let flag = |list: &[bool], i: usize| list.get(i) == Some(&true);
    // Rows inside the span where another spanning cell starts.
    let starting = all(&|i| i > 0 && spans.is_some_and(|s| flag(s, i)));
    let empty = all(&|i| height(i) <= 0.0);
    let growing = all(&|i| height(i) > 0.0 && !flag(fixed, i));
    let (rows, equal) = if !starting.is_empty() {
        (starting, true)
    } else if !growing.is_empty() {
        (growing, false)
    } else if spans.is_none() && !empty.is_empty() {
        (empty, true)
    } else if empty.len() == n {
        (vec![n - 1], true)
    } else {
        (all(&|_| true), false)
    };
    let sum: f32 = rows.iter().map(|i| height(*i)).sum();
    for i in &rows {
        if let Some(h) = heights.get_mut(*i) {
            *h += if equal {
                extra / rows.len() as f32
            } else {
                extra * *h / sum
            };
        }
    }
}

/// Whether a cell's first line goes on its row's baseline: all but three values
/// do that to a cell, `text-top` and lengths too (CSS 2 §17.5.3).
fn on_baseline(align: &VerticalAlign) -> bool {
    !matches!(
        align,
        VerticalAlign::Top | VerticalAlign::Middle | VerticalAlign::Bottom
    )
}

/// How a cell lays out: exactly `width` wide, stretched to `height` when
/// given, in a formatting context of its own.
fn cell_sizing(width: f32, height: Option<f32>) -> Sizing {
    Sizing {
        width: Some(width),
        height,
        bfc: true,
        ..Sizing::default()
    }
}

/// Moves a cell's content down (vertical alignment), its box staying put.
fn shift_content(frag: &mut Fragment, dy: f32) {
    if dy == 0.0 {
        return;
    }
    for child in &mut frag.children {
        child.shift(0.0, dy);
    }
    match &mut frag.content {
        Content::Text(text) => text.y += dy,
        Content::Image { dest, clip, .. } => {
            dest.y += dy;
            clip.y += dy;
        }
        _ => {}
    }
}

/// Gives `columns`, with `inner` between them, what a cell over them all
/// needs: more min- and max-content width, and percent.
fn spread(needs: &Column, columns: &mut [Column], inner: f32) {
    if let Some(percent) = needs.percent {
        // What their own percentages lack goes to those without one.
        let more = percent - columns.iter().filter_map(|c| c.percent).sum::<f32>();
        let without = |c: &&Column| c.percent.is_none();
        let count = columns.iter().filter(without).count();
        let width: f32 = columns.iter().filter(without).map(|c| c.max).sum();
        if more > 0.0 {
            for column in columns.iter_mut().filter(|c| c.percent.is_none()) {
                column.percent = Some(if width > 0.0 {
                    more * column.max / width
                } else {
                    more / count as f32
                });
            }
        }
    }
    let min = distribute(columns, (needs.min - inner).max(0.0), true);
    for (column, min) in columns.iter_mut().zip(min) {
        column.min = column.min.max(min);
    }
    let max = distribute(columns, (needs.max - inner).max(0.0), needs.fixed);
    for (column, max) in columns.iter_mut().zip(max) {
        column.max = column.max.max(column.min).max(max);
    }
}

/// Column widths in `space` (CSS Tables 3 §3.9.3.1, as Chromium does it).
/// From their least widths, columns grow in turn: those with a percentage
/// to it, those with a width to that, and the others to what they would
/// like; each kind together, in proportion to what each lacks. Space past
/// that goes to the last kind there is, in proportion to their widths; to
/// columns with a width only if `grow`.
fn distribute(columns: &[Column], space: f32, grow: bool) -> Vec<f32> {
    let kind = |c: &Column| match (c.percent, c.fixed) {
        (Some(_), _) => 0,
        (None, true) => 1,
        (None, false) => 2,
    };
    let full = |c: &Column| c.share_of(space).unwrap_or(c.max);
    let mut widths: Vec<f32> = columns.iter().map(|c| c.min).collect();
    let space = space.max(widths.iter().sum());
    let mut left = space - widths.iter().sum::<f32>();
    for k in 0..3 {
        let lack = |c: &Column| if kind(c) == k { full(c) - c.min } else { 0.0 };
        let all: f32 = columns.iter().map(lack).sum();
        if all <= 0.0 {
            continue;
        }
        let part = (left / all).min(1.0);
        for (width, column) in widths.iter_mut().zip(columns) {
            // Exactly its width where there is room, so its lines do not
            // wrap for a rounding.
            if part >= 1.0 && kind(column) == k {
                *width = full(column);
            } else {
                *width += part * lack(column);
            }
        }
        left -= part * all;
        if part < 1.0 {
            return widths;
        }
    }
    if left <= 0.0 {
        return widths;
    }
    let has = |k: usize| columns.iter().any(|c| kind(c) == k);
    let last = if has(2) {
        2
    } else if has(1) && grow {
        1
    } else if has(0) {
        0
    } else {
        return widths;
    };
    let weight = |c: &Column| {
        if last == 0 {
            c.percent.unwrap_or(0.0)
        } else {
            c.max
        }
    };
    let count = columns.iter().filter(|c| kind(c) == last).count();
    let all: f32 = columns.iter().filter(|c| kind(c) == last).map(weight).sum();
    for (width, column) in widths.iter_mut().zip(columns) {
        if kind(column) == last {
            *width += if all > 0.0 {
                left * weight(column) / all
            } else {
                left / count as f32
            };
        }
    }
    widths
}

#[cfg(test)]
mod tests {
    use super::{Column, distribute, share};

    #[test]
    fn rows_share_height_as_chrome_does() {
        let shared = |heights: &[f32], fixed: &[bool], spans: Option<&[bool]>, extra| {
            let mut heights = heights.to_vec();
            share(&mut heights, fixed, spans, extra);
            heights
        };
        let no = [false; 3];
        // A table with nothing in it: equally. One cell over it: the last.
        assert_eq!(shared(&[0.0; 3], &no, None, 90.0), [30.0; 3]);
        assert_eq!(shared(&[0.0; 3], &no, Some(&no), 90.0), [0.0, 0.0, 90.0]);
        // Nothing to share, or no rows.
        assert_eq!(shared(&[1.0, 2.0], &no, None, -5.0), [1.0, 2.0]);
        assert_eq!(shared(&[], &[], None, 5.0), [0.0; 0]);
    }

    #[test]
    fn columns_share_space_as_browsers_do() {
        let auto = |min: f32, max: f32| Column {
            min,
            max,
            ..Column::default()
        };
        let fixed = |min: f32, max: f32| Column {
            fixed: true,
            ..auto(min, max)
        };
        let percent = |min: f32, max: f32, p: f32| Column {
            percent: Some(p),
            ..auto(min, max)
        };
        let at = |columns: &[Column], space| distribute(columns, space, true);
        // Room for every max: extra in proportion to max, skipping fixed.
        let two = [auto(10.0, 100.0), auto(10.0, 300.0)];
        assert_eq!(at(&two, 800.0), [200.0, 600.0]);
        let one = [fixed(10.0, 100.0), auto(10.0, 300.0)];
        assert_eq!(at(&one, 800.0), [100.0, 700.0]);
        // Between: each the same share of its range.
        let two = [auto(0.0, 100.0), auto(100.0, 300.0)];
        assert_eq!(at(&two, 250.0), [50.0, 200.0]);
        // Too narrow: min-content, overflowing.
        let two = [auto(60.0, 100.0), auto(60.0, 100.0)];
        assert_eq!(at(&two, 50.0), [60.0, 60.0]);
        // Percentages first, then widths, then the rest.
        let three = [
            percent(10.0, 20.0, 50.0),
            fixed(10.0, 60.0),
            auto(10.0, 90.0),
        ];
        assert_eq!(at(&three, 100.0), [50.0, 40.0, 10.0]);
        assert_eq!(at(&three, 200.0), [100.0, 60.0, 40.0]);
        // Fixed columns grow only when no others can, and if they may.
        let two = [fixed(10.0, 50.0), fixed(10.0, 150.0)];
        assert_eq!(at(&two, 400.0), [100.0, 300.0]);
        assert_eq!(distribute(&two, 400.0, false), [50.0, 150.0]);
        // No columns, and columns with nothing in them.
        assert_eq!(at(&[], 100.0), [0.0; 0]);
        assert_eq!(at(&[auto(0.0, 0.0); 2], 100.0), [50.0, 50.0]);
    }
}
