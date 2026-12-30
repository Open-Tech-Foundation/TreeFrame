//! Fragmentation (docs/SPEC.md §5): where a layout is cut into pieces, and
//! what repeats. The tests call the pieces pages, as they are in Typeset,
//! where they come from.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{
    BreakSide, Content, Fonts, Fragment, LayoutOptions, Page, Rect, fragment, layout, layout_fixed,
};
use otf_treeframe_nodes::{Error, ErrorCode, Fields, Limits, Tree};
use otf_treeframe_style::{Base, Media, Theme, compute};

const FONT: &[u8] = include_bytes!("../../otf-treeframe/tests/fonts/Cantarell-VF.otf");

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    fonts
}

/// The pieces of a tree, each with its `fixed` boxes, 200 × 300.
#[derive(Debug)]
struct Pages {
    pages: Vec<Fragment>,
}

fn paginate(json: &str) -> Pages {
    let pages = cut(json, 300.0, |n, _| {
        assert!(n < 100, "over 100 pieces");
        Ok::<_, Error>(())
    });
    Pages {
        pages: pages.unwrap(),
    }
}

/// Lays `json` out in 200 × 300, for `f`.
fn laid<T>(json: &str, f: impl FnOnce(&Page) -> T) -> T {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let media = Media::new(200.0, 300.0);
    let styles = compute(&tree, &Theme::new(), Base::Tailwind, media).unwrap();
    f(&layout(&tree, &styles, &fonts(), &LayoutOptions::new(200.0, 300.0)).unwrap())
}

fn cut<E: From<Error>>(
    json: &str,
    height: f32,
    next: impl FnMut(usize, Option<BreakSide>) -> Result<(), E>,
) -> Result<Vec<Fragment>, E> {
    laid(json, |page| fragment(page, height, next))
}

/// The side each piece is asked to be on.
fn sides(json: &str) -> Vec<Option<BreakSide>> {
    let mut out = Vec::new();
    let pieces = cut(json, 300.0, |n, side| {
        assert_eq!(n, out.len());
        out.push(side);
        Ok::<_, Error>(())
    });
    assert_eq!(pieces.unwrap().len(), out.len());
    out
}

/// Every piece of element `node` (document order): its page and border box
/// on the page.
fn pieces(pages: &Pages, node: usize) -> Vec<(usize, Rect, &Fragment)> {
    fn walk<'f>(
        f: &'f Fragment,
        x: f32,
        y: f32,
        node: usize,
        page: usize,
        out: &mut Vec<(usize, Rect, &'f Fragment)>,
    ) {
        let (x, y) = (x + f.rect.x, y + f.rect.y);
        if f.node == Some(node) {
            out.push((page, Rect::new(x, y, f.rect.width, f.rect.height), f));
        }
        for c in &f.children {
            walk(c, x, y, node, page, out);
        }
    }
    let mut out = Vec::new();
    for (i, page) in pages.pages.iter().enumerate() {
        walk(page, 0.0, 0.0, node, i, &mut out);
    }
    out
}

/// The page of element `node`'s only piece, and its top.
fn at(pages: &Pages, node: usize) -> (usize, f32) {
    let found = pieces(pages, node);
    assert_eq!(found.len(), 1, "node {node} should show once: {found:?}");
    (found[0].0, found[0].1.y)
}

fn div(class: &str, children: &str) -> String {
    format!(r#"{{"type": "div", "className": "{class}", "children": [{children}]}}"#)
}

fn boxes(classes: &[&str]) -> String {
    classes
        .iter()
        .map(|c| div(c, ""))
        .collect::<Vec<_>>()
        .join(",")
}

/// A paragraph of `n` 20 px lines, `a`, `b`, `c`… broken by `br`.
fn lines(n: usize, style: &str) -> String {
    let mut kids = Vec::new();
    for i in 0..n {
        if i > 0 {
            kids.push(r#"{"type": "br"}"#.to_owned());
        }
        let c = char::from(b'a' + u8::try_from(i).unwrap());
        kids.push(format!(r##"{{"type": "#text", "text": "{c}"}}"##));
    }
    format!(
        r#"{{"type": "p", "className": "text-[12px] leading-[20px]"{style}, "children": [{}]}}"#,
        kids.join(",")
    )
}

/// The lines of the paragraph `node` on each page it shows on.
fn line_ranges(pages: &Pages, node: usize) -> Vec<(usize, std::ops::Range<usize>)> {
    pieces(pages, node)
        .into_iter()
        .filter_map(|(page, _, f)| match &f.content {
            Content::Text(t) => Some((page, t.lines.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn blocks_flow_onto_the_next_page() {
    let json = div("", &boxes(&["h-[100px]"; 5]));
    let pages = paginate(&json);
    assert_eq!(pages.pages.len(), 2);
    assert_eq!(at(&pages, 3), (0, 200.0));
    assert_eq!(at(&pages, 4), (1, 0.0));
    assert_eq!(at(&pages, 5), (1, 100.0));
}

#[test]
fn content_that_fits_is_one_page() {
    let pages = paginate(&div("h-full", &boxes(&["h-[100px]"])));
    assert_eq!(pages.pages.len(), 1);
    let pages = paginate(&div("", ""));
    assert_eq!(pages.pages.len(), 1, "an empty document is a blank page");
}

#[test]
fn a_margin_at_a_break_is_dropped() {
    let json = div(
        "",
        &boxes(&["h-[100px] mb-[50px]", "h-[100px] mb-[50px]", "h-[100px]"]),
    );
    let pages = paginate(&json);
    assert_eq!(at(&pages, 2), (0, 150.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
}

#[test]
fn forced_breaks_start_a_page() {
    let before = div("", &boxes(&["h-[50px]", "h-[50px] break-before-page"]));
    let pages = paginate(&before);
    assert_eq!(pages.pages.len(), 2);
    assert_eq!(at(&pages, 2), (1, 0.0));

    let after = div("", &boxes(&["h-[50px] break-after-page", "h-[50px]"]));
    assert_eq!(at(&paginate(&after), 2), (1, 0.0));

    // A break before a box's first child is a break before the box.
    let nested = div(
        "",
        &format!(
            "{},{}",
            div("h-[50px]", ""),
            div("p-0", &boxes(&["h-[20px] break-before-page"]))
        ),
    );
    assert_eq!(at(&paginate(&nested), 2), (1, 0.0));

    // No blank first page for a break before the first box.
    let first = div("", &boxes(&["h-[50px] break-before-page"]));
    assert_eq!(paginate(&first).pages.len(), 1);
}

#[test]
fn break_inside_avoid_moves_a_box_whole() {
    let inner = boxes(&["h-[50px]"; 3]);
    let split = div("", &format!("{},{}", div("h-[200px]", ""), div("", &inner)));
    let pages = paginate(&split);
    // Without avoid, it breaks inside: two of three fit.
    assert_eq!(at(&pages, 4), (0, 250.0));
    assert_eq!(at(&pages, 5), (1, 0.0));

    let whole = div(
        "",
        &format!(
            "{},{}",
            div("h-[200px]", ""),
            div("break-inside-avoid", &inner)
        ),
    );
    let pages = paginate(&whole);
    assert_eq!(at(&pages, 2), (1, 0.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
}

#[test]
fn a_heading_keeps_with_what_follows() {
    let json = div(
        "",
        &format!(
            r##"{},{{"type": "h2", "className": "text-[16px] leading-[20px]", "children": [{{"type": "#text", "text": "Next"}}]}},{}"##,
            div("h-[260px]", ""),
            div("h-[100px]", "")
        ),
    );
    let pages = paginate(&json);
    assert_eq!(at(&pages, 2), (1, 0.0), "the heading moves with its block");
    assert_eq!(at(&pages, 3), (1, 20.0));
}

#[test]
fn orphans_and_widows_default_to_two() {
    // 80 px left: 4 of 6 lines, leaving 2.
    let p =
        |before: &str, style: &str| div("", &format!("{},{}", div(before, ""), lines(6, style)));
    assert_eq!(
        line_ranges(&paginate(&p("h-[220px]", "")), 2),
        vec![(0, 0..4), (1, 4..6)]
    );
    // 40 px left: 2 lines, enough for orphans.
    assert_eq!(
        line_ranges(&paginate(&p("h-[260px]", "")), 2),
        vec![(0, 0..2), (1, 2..6)]
    );
    // 20 px left: 1 line would be an orphan, so the paragraph moves.
    assert_eq!(
        line_ranges(&paginate(&p("h-[280px]", "")), 2),
        vec![(1, 0..6)]
    );
    // 100 px left: 5 lines would leave a widow, so 4.
    assert_eq!(
        line_ranges(&paginate(&p("h-[200px]", "")), 2),
        vec![(0, 0..4), (1, 4..6)]
    );
    // `orphans: 3` from a style object: 2 lines are too few.
    assert_eq!(
        line_ranges(
            &paginate(&p("h-[260px]", r#", "style": {"orphans": 3}"#)),
            2
        ),
        vec![(1, 0..6)]
    );
    // `widows` is inherited.
    let inherited = div(
        "",
        &format!(
            r#"{},{{"type": "div", "style": {{"widows": 3}}, "children": [{}]}}"#,
            div("h-[220px]", ""),
            lines(6, "")
        ),
    );
    assert_eq!(
        line_ranges(&paginate(&inherited), 3),
        vec![(0, 0..3), (1, 3..6)]
    );
}

fn row(cell: &str, text: &str, n: usize) -> String {
    format!(
        r##"{{"type": "tr", "children": [{{"type": "td", "className": "{cell}", "children": [{{"type": "#text", "text": "{text} {n}"}}]}}]}}"##
    )
}

/// A table: a header row, `n` 40 px body rows and a footer row.
fn table(n: usize) -> String {
    let body: Vec<String> = (0..n).map(|i| row("h-[40px] p-0", "Row", i)).collect();
    format!(
        r#"{{"type": "table", "className": "w-full", "children": [
            {{"type": "thead", "children": [{}]}},
            {{"type": "tbody", "children": [{}]}},
            {{"type": "tfoot", "children": [{}]}}]}}"#,
        row("h-[40px] p-0", "Head", 0),
        body.join(","),
        row("h-[40px] p-0", "Foot", 0)
    )
}

#[test]
fn table_rows_break_and_headers_repeat() {
    // root 0, table 1, thead 2, tr 3, td 4, tbody 5, rows 6, 8, … (each
    // with its cell), then tfoot and its row.
    let pages = paginate(&div("", &table(12)));
    // Page 1: head, 5 rows, foot (280 px); pages after: head, rows, foot.
    assert_eq!(pages.pages.len(), 3);
    let row_at = |i: usize| at(&pages, 6 + 2 * i);
    assert_eq!(row_at(0), (0, 40.0));
    assert_eq!(row_at(4), (0, 200.0));
    assert_eq!(row_at(5), (1, 40.0), "below the repeated header");
    assert_eq!(row_at(9), (1, 200.0));
    assert_eq!(row_at(10), (2, 40.0));
    assert_eq!(row_at(11), (2, 80.0));
    let heads: Vec<(usize, f32)> = pieces(&pages, 3)
        .iter()
        .map(|(p, r, _)| (*p, r.y))
        .collect();
    assert_eq!(heads, vec![(0, 0.0), (1, 0.0), (2, 0.0)]);
    let tfoot = 6 + 2 * 12 + 1;
    let feet: Vec<(usize, f32)> = pieces(&pages, tfoot)
        .iter()
        .map(|(p, r, _)| (*p, r.y))
        .collect();
    assert_eq!(feet, vec![(0, 240.0), (1, 240.0), (2, 120.0)]);
    // Rows stay whole.
    for i in 0..12 {
        for (_, r, _) in pieces(&pages, 6 + 2 * i) {
            assert_eq!(r.height, 40.0);
        }
    }
    // The table ends after its footer on each page, not at the page's end.
    let tables: Vec<(usize, f32, f32)> = pieces(&pages, 1)
        .iter()
        .map(|(p, r, f)| {
            assert_eq!(f.cut_before, *p > 0);
            assert_eq!(f.cut_after, *p < 2);
            (*p, r.y, r.height)
        })
        .collect();
    assert_eq!(
        tables,
        vec![(0, 0.0, 280.0), (1, 0.0, 280.0), (2, 0.0, 160.0)]
    );
}

#[test]
fn a_row_taller_than_a_page_breaks_inside() {
    let tall = format!(
        r#"{{"type": "table", "children": [{{"type": "tr", "children": [{{"type": "td", "className": "p-0", "children": [{}]}}]}}]}}"#,
        lines(20, "")
    );
    let pages = paginate(&div("", &tall));
    assert_eq!(pages.pages.len(), 2);
    // Every line shows, once.
    let shown: usize = pieces(&pages, 4)
        .iter()
        .map(|(_, _, f)| match &f.content {
            Content::Text(t) => t.lines.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(shown, 20);
}

#[test]
fn flex_columns_break_between_items_and_rows_move_whole() {
    let column = div(
        "",
        &format!(
            "{},{}",
            div("h-[200px]", ""),
            div("flex flex-col", &boxes(&["h-[60px]"; 3]))
        ),
    );
    let pages = paginate(&column);
    assert_eq!(at(&pages, 3), (0, 200.0));
    assert_eq!(at(&pages, 4), (1, 0.0));

    let row = div(
        "",
        &format!(
            "{},{}",
            div("h-[250px]", ""),
            div("flex gap-2", &boxes(&["h-[100px] w-10"; 2]))
        ),
    );
    let pages = paginate(&row);
    assert_eq!(at(&pages, 2), (1, 0.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
    assert_eq!(at(&pages, 4), (1, 0.0));
}

#[test]
fn a_box_cut_by_a_break_reaches_the_page_end() {
    let json = div("border-4 p-2", &boxes(&["h-[200px]", "h-[200px]"]));
    let pages = paginate(&json);
    let cut: Vec<(usize, Rect, bool, bool)> = pieces(&pages, 0)
        .iter()
        .map(|(p, r, f)| (*p, *r, f.cut_before, f.cut_after))
        .collect();
    assert_eq!(cut.len(), 2);
    assert_eq!(cut[0].0, 0);
    assert_eq!((cut[0].1.y, cut[0].1.height), (0.0, 300.0));
    assert_eq!((cut[0].2, cut[0].3), (false, true));
    // The second piece starts at the top: the first box's bottom (212)
    // ended page 1.
    assert_eq!((cut[1].1.y, cut[1].2, cut[1].3), (0.0, true, false));
    assert_eq!(at(&pages, 2), (1, 0.0));
}

/// `box-decoration-clone`: each piece has its border and padding, and the
/// content makes room for them at every cut.
#[test]
fn a_cloned_box_keeps_its_edges_on_every_page() {
    let doc = |class: &str| paginate(&div(&format!("p-4 border-2 {class}"), &boxes(&["h-16"; 9])));
    let pages = doc("box-decoration-clone");
    let found = pieces(&pages, 0);
    // 300 - 2 × 18 holds four 64 px boxes a page.
    assert_eq!(found.len(), 3);
    for (page, rect, f) in &found {
        assert!(!f.cut_before && !f.cut_after);
        assert_eq!(rect.y, 0.0);
        let height = if *page < 2 { 300.0 } else { 18.0 + 64.0 + 18.0 };
        assert!((rect.height - height).abs() < 0.01, "{rect:?}");
    }
    for (node, page, y) in [(1, 0, 18.0), (4, 0, 210.0), (5, 1, 18.0), (9, 2, 18.0)] {
        let (p, top) = at(&pages, node);
        assert_eq!(p, page, "node {node}");
        assert!((top - y).abs() < 0.01, "node {node}: {top}");
    }
    // Sliced: cut edges, and no room for them.
    let pages = doc("");
    let found = pieces(&pages, 0);
    assert!(found[0].2.cut_after && found[1].2.cut_before);
    assert_eq!(at(&pages, 5), (1, 0.0));

    // Nested, around a paragraph's own lines: the outer box's edges are
    // outside the inner one's.
    let pages = paginate(&div(
        "p-2 box-decoration-clone",
        &format!(
            r#"{{"type": "p", "className": "p-3 text-base/6 box-decoration-clone", "children": [{}]}}"#,
            (0..30)
                .map(|_| r##"{"type": "#text", "text": "x"}, {"type": "br"}"##)
                .collect::<Vec<_>>()
                .join(",")
        ),
    ));
    // (300 - 2 × 8 - 2 × 12) / 24 = 10 lines.
    let ranges = line_ranges(&pages, 1);
    assert_eq!(ranges[0].1, 0..10, "{ranges:?}");
    assert_eq!(ranges[1].1, 10..20);
    let inner = pieces(&pages, 1);
    assert_eq!((inner[1].1.y, inner[1].1.height), (8.0, 284.0));
}

#[test]
fn content_with_no_break_is_cut_at_the_page_end() {
    let pages = paginate(&div("", &boxes(&["h-[700px]"])));
    assert_eq!(pages.pages.len(), 3);
    let tops: Vec<(usize, f32, f32)> = pieces(&pages, 1)
        .iter()
        .map(|(p, r, _)| (*p, r.y, r.height))
        .collect();
    assert_eq!(
        tops,
        vec![(0, 0.0, 300.0), (1, 0.0, 300.0), (2, 0.0, 100.0)]
    );
}

fn el(tag: &str, props: &str, children: &[String]) -> String {
    format!(
        r#"{{"type": "{tag}", {props} "children": [{}]}}"#,
        children.join(",")
    )
}

/// A cell `h` px tall that spans `rows`.
fn cell(h: u32, rows: u32) -> String {
    el(
        "td",
        &format!(r#""rowSpan": {rows},"#),
        &[div(&format!("w-10 h-[{h}px]"), "")],
    )
}

#[test]
fn rows_a_cell_spans_stay_together() {
    // Three rows of 80 px, then two a cell spans: the break goes before
    // them, not between, though the first would fit.
    let mut rows = vec![el("tr", "", &[cell(80, 1), cell(80, 1)]); 2];
    rows.push(el("tr", "", &[cell(80, 2), cell(80, 1)]));
    rows.push(el("tr", "", &[cell(80, 1)]));
    let pages = paginate(&el("table", "", &[el("tbody", "", &rows)]));
    // table 0, tbody 1, rows 2, 7, 12, 17 (each cell holds a div).
    assert_eq!(at(&pages, 7), (0, 80.0));
    assert_eq!(at(&pages, 12), (1, 0.0));
    assert_eq!(at(&pages, 17), (1, 80.0));
}

#[test]
fn a_cell_spanning_more_than_a_page_goes_on_with_its_rows() {
    // Five rows of 100 px beside one cell: rows do not break, the cell does.
    let tall = el(
        "td",
        r#""rowSpan": 0, "className": "align-top","#,
        &[lines(24, "")],
    );
    let mut rows = vec![el("tr", "", &[tall, cell(100, 1)])];
    rows.extend(vec![el("tr", "", &[cell(100, 1)]); 4]);
    let head = el("thead", "", &[el("tr", "", &[cell(20, 1), cell(20, 1)])]);
    let pages = paginate(&el("table", "", &[head, el("tbody", "", &rows)]));
    // thead 1–6, tbody 7, tr 8, td 9, p 10 (23 `br`s), td 34.
    let found = pieces(&pages, 9);
    let on: Vec<(usize, f32, f32)> = found.iter().map(|(p, r, _)| (*p, r.y, r.height)).collect();
    assert_eq!(on, [(0, 20.0, 200.0), (1, 20.0, 200.0), (2, 20.0, 100.0)]);
    // Every line shows once, under the repeated header.
    assert_eq!(
        line_ranges(&pages, 10),
        [(0, 0..10), (1, 10..20), (2, 20..24)]
    );
    assert_eq!(pieces(&pages, 1).len(), 3);
    // Its background goes on with it, not that of the row, which is over.
    let row: Vec<f32> = pieces(&pages, 8)
        .iter()
        .map(|(_, r, f)| {
            assert_eq!(
                f.areas.iter().map(|a| a.height).fold(0.0, f32::max),
                r.height.max(f.areas[0].height)
            );
            r.height
        })
        .collect();
    assert_eq!(row, [100.0, 0.0, 0.0]);
}

#[test]
fn collapsed_lines_show_whole_on_both_sides_of_a_break() {
    // Rows of 40 px with 2 px lines under them: 41 px, then 42 px each.
    let line = r#""className": "border-b-2","#;
    let body = el("tbody", "", &vec![el("tr", line, &[cell(40, 1)]); 9]);
    // The horizontal lines on each page: top and bottom.
    let lines_on = |pages: &Pages| -> Vec<(f32, f32)> {
        let tables = pieces(pages, 0).into_iter();
        let ends = tables.map(|(_, table, f)| {
            let Content::TableBorders(borders) = &f.content else {
                panic!("no lines: {:?}", f.content);
            };
            let across = borders.iter().filter(|b| !b.vertical);
            let (mut first, mut last) = (f32::MAX, f32::MIN);
            for b in across {
                assert_eq!(b.rect.height, 2.0);
                first = first.min(table.y + b.rect.y);
                last = last.max(table.y + b.rect.y + b.rect.height);
            }
            (first, last)
        });
        ends.collect()
    };
    // table 0, tbody 1, then each row, its cell and what is in it.
    let pages = paginate(&el("table", "", std::slice::from_ref(&body)));
    let per_row = 3;
    let row_at = |pages: &Pages, first: usize, i: usize| at(pages, first + per_row * i);
    assert_eq!(row_at(&pages, 2, 6), (0, 251.0));
    // The line's other half has room above the row.
    assert_eq!(row_at(&pages, 2, 7), (1, 1.0));
    assert_eq!(lines_on(&pages), [(40.0, 294.0), (0.0, 86.0)]);
    // Below a repeated header, the line starts where the header ends.
    let head = el("thead", "", &[el("tr", "", &[cell(20, 1)])]);
    let pages = paginate(&el("table", "", &[head, body]));
    assert_eq!(row_at(&pages, 6, 5), (0, 229.0));
    assert_eq!(row_at(&pages, 6, 6), (1, 21.0));
    assert_eq!(lines_on(&pages), [(60.0, 272.0), (20.0, 148.0)]);
}

#[test]
fn captions_stay_with_their_table() {
    let caption = |class: &str| el("caption", &format!(r#""className": "{class} h-10","#), &[]);
    let head = el("thead", "", &[el("tr", "", &[cell(20, 1)])]);
    let body = |n: usize| el("tbody", "", &vec![el("tr", "", &[cell(100, 1)]); n]);
    // 240 px, then a caption, header and row that do not fit: all move on.
    let table = el("table", "", &[caption(""), head.clone(), body(1)]);
    let pages = paginate(&div("", &[boxes(&["h-[240px]"]), table].join(",")));
    assert_eq!(at(&pages, 3), (1, 0.0));
    assert_eq!(at(&pages, 4), (1, 40.0));
    // The header repeats, captions do not; the lower one is last.
    let table = el(
        "table",
        "",
        &[caption(""), caption("caption-bottom"), head, body(5)],
    );
    let pages = paginate(&table);
    assert_eq!(at(&pages, 1), (0, 0.0));
    let heads: Vec<(usize, f32)> = pieces(&pages, 3)
        .iter()
        .map(|(p, r, _)| (*p, r.y))
        .collect();
    assert_eq!(heads, [(0, 40.0), (1, 0.0), (2, 0.0)]);
    assert_eq!(at(&pages, 2), (2, 120.0));
    let captions: Vec<(f32, f32)> = pieces(&pages, 0).iter().map(|(.., f)| f.captions).collect();
    assert_eq!(captions, [(40.0, 0.0), (0.0, 0.0), (0.0, 40.0)]);
}

#[test]
fn the_caller_is_told_the_side_a_break_asks_for() {
    use BreakSide::{Left, Right};
    let classes = [
        "h-[50px] break-before-left",
        "h-[50px] break-before-page",
        "h-[50px] break-before-right",
        "h-[50px] break-after-left",
        "h-[50px]",
        "h-[300px]",
    ];
    let json = div("", &boxes(&classes));
    // The first is what the first box asks for: no break comes before it.
    // A break content makes, the last here, asks for none.
    let ltr = [Some(Left), None, Some(Right), Some(Left), None];
    assert_eq!(sides(&json), ltr);
    // From the first box's first child, too.
    let nested = div("", &div("p-0", &boxes(&classes[..1])));
    assert_eq!(sides(&nested), [Some(Left)]);
    assert_eq!(sides(&div("", "")), [None]);

    // Recto and verso are the sides they are in the root's direction.
    let boxes = r#"{"type": "div", "style": {"height": 50}},
        {"type": "div", "style": {"height": 50, "breakBefore": "recto"}},
        {"type": "div", "style": {"height": 50, "breakBefore": "verso"}}"#;
    let root = |dir: &str| format!(r#"{{"type": "div", "dir": "{dir}", "children": [{boxes}]}}"#);
    assert_eq!(sides(&root("ltr")), [None, Some(Right), Some(Left)]);
    assert_eq!(sides(&root("rtl")), [None, Some(Left), Some(Right)]);
}

#[test]
fn the_caller_can_refuse_a_piece_with_an_error_of_its_own() {
    #[derive(Debug, PartialEq)]
    enum Mine {
        TooMany(usize),
        Theirs(ErrorCode),
    }
    impl From<Error> for Mine {
        fn from(e: Error) -> Self {
            Self::Theirs(e.code())
        }
    }
    let at_most = |max: usize| {
        move |n: usize, _: Option<BreakSide>| {
            if n < max {
                Ok(())
            } else {
                Err(Mine::TooMany(max))
            }
        }
    };
    let json = div("", &boxes(&["h-[250px]"; 4]));
    assert_eq!(cut(&json, 300.0, at_most(4)).unwrap().len(), 4);
    assert_eq!(cut(&json, 300.0, at_most(3)).unwrap_err(), Mine::TooMany(3));
    assert_eq!(cut(&json, 300.0, at_most(0)).unwrap_err(), Mine::TooMany(0));
    // A runaway height stops there, not after making every piece.
    let tall = div("", &boxes(&["h-[100000000px]"]));
    assert_eq!(cut(&tall, 300.0, at_most(9)).unwrap_err(), Mine::TooMany(9));
    for height in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let e = cut(&json, height, at_most(9)).unwrap_err();
        assert_eq!(e, Mine::Theirs(ErrorCode::Invalid), "{height}");
    }
}

#[test]
fn a_cut_that_no_longer_moves_down_is_an_error() {
    // The margin at the break is dropped, so the second piece starts past
    // 2^30 px, where 32 more is the same number.
    let json = div(
        "",
        &boxes(&["h-[10px]", "mt-[1073741824px] h-[1000000000000px]"]),
    );
    let e = cut(&json, 32.0, |n, _| {
        assert!(n < 100, "it goes on");
        Ok::<_, Error>(())
    });
    assert_eq!(e.unwrap_err().code(), ErrorCode::Invalid);
}

#[test]
fn a_piece_can_be_of_another_height_than_the_layout() {
    let json = div("", &boxes(&["h-[100px]"; 5]));
    let pieces = cut(&json, 200.0, |_, _| Ok::<_, Error>(())).unwrap();
    assert_eq!(pieces.len(), 3);
    for piece in &pieces {
        assert_eq!((piece.rect.width, piece.rect.height), (200.0, 200.0));
    }
    let pages = Pages { pages: pieces };
    assert_eq!(at(&pages, 5), (2, 0.0));
    assert_eq!(pieces_of_root(&pages), [200.0, 200.0, 100.0]);
}

fn pieces_of_root(pages: &Pages) -> Vec<f32> {
    pieces(pages, 0).iter().map(|(_, r, _)| r.height).collect()
}

/// A tree with fields, laid out in 200 × 300 with a fixed area around it.
fn fields(json: &str, f: impl FnOnce(&Tree, &otf_treeframe_style::Styles, &Fonts)) {
    let names = Fields::new(["N", "Total"]);
    let tree = Tree::from_json_with(json.as_bytes(), &Limits::new(), &names).unwrap();
    let media = Media::new(200.0, 300.0);
    let styles = compute(&tree, &Theme::new(), Base::Tailwind, media).unwrap();
    f(&tree, &styles, &fonts());
}

fn texts(f: &Fragment, out: &mut Vec<String>) {
    if let Content::Text(t) = &f.content {
        out.push(t.text.clone());
    }
    f.children.iter().for_each(|c| texts(c, out));
}

fn text(f: &Fragment) -> Vec<String> {
    let mut out = Vec::new();
    texts(f, &mut out);
    out
}

#[test]
fn fields_read_what_the_caller_gives_for_each_area() {
    let json = div(
        "",
        r##"{"type": "p", "children": [{"type": "#text", "text": "a "}, {"type": "N"}]},
            {"type": "div", "className": "hidden", "children": [{"type": "N"}]},
            {"type": "p", "className": "uppercase", "children": [{"type": "Total"}, {"type": "N"}]},
            {"type": "p", "className": "fixed bottom-0", "children": [{"type": "N"}]}"##,
    );
    fields(&json, |tree, styles, fonts| {
        let give = |name: &str, n: usize, area: Option<usize>| {
            Ok(match (name, area) {
                ("Total", _) => "ß".to_owned(),
                (_, Some(area)) => format!("area {area}"),
                _ => format!("n{n}"),
            })
        };
        let options = LayoutOptions::new(200.0, 300.0).fields(&give);
        let page = layout(tree, styles, fonts, &options).unwrap();
        // Numbered in document order, the hidden one too.
        assert_eq!(text(&page.root), ["a n0", "SSN3", "n4"]);
        // Where each is, after `text-transform` made one longer.
        let find = |node: usize| {
            fn walk(f: &Fragment, node: usize) -> Option<&Fragment> {
                let own = (f.node == Some(node)).then_some(f);
                own.or_else(|| f.children.iter().find_map(|c| walk(c, node)))
            }
            match &walk(&page.root, node).unwrap().content {
                Content::Text(t) => t
                    .fields
                    .iter()
                    .map(|f| (f.name.clone(), f.number, t.text[f.range.clone()].to_owned()))
                    .collect::<Vec<_>>(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(find(1), [("N".into(), 0, "n0".into())]);
        assert_eq!(
            find(3),
            [
                ("Total".into(), 2, "SS".into()),
                ("N".into(), 3, "N3".into())
            ]
        );
        // A `fixed` box reads the area it is laid out for, in its place.
        for area in 0..2 {
            let boxes = layout_fixed(tree, styles, fonts, &options, &page, area).unwrap();
            assert_eq!(boxes.len(), 1);
            assert_eq!(text(&boxes[0]), [format!("area {area}")]);
            assert_eq!(boxes[0].repeated, area > 0);
            assert_eq!(boxes[0].rect.y + boxes[0].rect.height, 300.0);
        }
        let pieces = fragment(&page, 300.0, |_, _| Ok::<_, Error>(())).unwrap();
        assert_eq!(text(&pieces[0]), ["a n0", "SSN3"], "no `fixed` boxes");
    });
}

#[test]
fn a_field_without_text_is_an_error_at_its_node() {
    let json = div(
        "",
        r#"{"type": "p", "children": [{"type": "N"}, {"type": "Total"}, {"type": "N"}]}"#,
    );
    fields(&json, |tree, styles, fonts| {
        let e = layout(tree, styles, fonts, &LayoutOptions::new(200.0, 300.0)).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid);
        assert_eq!(e.subject(), Some("N"));
        assert!(e.to_string().contains("at div > p[1] > N[1]"), "{e}");
        let give = |name: &str, _: usize, _: Option<usize>| match name {
            "Total" => Ok(String::new()),
            _ => Err(Error::invalid("no number")),
        };
        // `check` finds each, the first as layout does.
        let options = LayoutOptions::new(200.0, 300.0).fields(&give);
        let found = otf_treeframe_layout::check(tree, styles, fonts, &options);
        let paths: Vec<String> = found
            .iter()
            .map(|e| e.path().unwrap().to_string())
            .collect();
        assert_eq!(paths, ["div > p[1] > N[1]", "div > p[1] > N[2]"]);
        // An empty one takes no room, and is nowhere.
        let empty = |_: &str, _: usize, _: Option<usize>| Ok(String::new());
        let options = LayoutOptions::new(200.0, 300.0).fields(&empty);
        let page = layout(tree, styles, fonts, &options).unwrap();
        assert_eq!(text(&page.root).concat(), "");
    });
}

#[test]
fn fixed_boxes_are_placed_in_the_fixed_area() {
    let json = div("h-full", &boxes(&["fixed inset-0", "absolute inset-0"]));
    fields(&json, |tree, styles, fonts| {
        let lay = |area: Option<Rect>| {
            let mut options = LayoutOptions::new(200.0, 300.0);
            options.fixed_area = area;
            let page = layout(tree, styles, fonts, &options)?;
            let fixed = layout_fixed(tree, styles, fonts, &options, &page, 1)?;
            assert!(fixed.len() == 1 && fixed[0].repeated && fixed[0].fixed);
            Ok::<_, Error>((page.area, page.root.rect, fixed[0].rect))
        };
        let own = Rect::new(0.0, 0.0, 200.0, 300.0);
        assert_eq!(lay(None).unwrap(), (own, own, own));
        let sheet = Rect::new(0.0, 0.0, 260.0, 340.0);
        assert_eq!(
            lay(Some(Rect::new(-40.0, -10.0, 260.0, 340.0))).unwrap(),
            (Rect::new(40.0, 10.0, 200.0, 300.0), sheet, sheet)
        );
        for bad in [
            Rect::new(1.0, 0.0, 200.0, 300.0),
            Rect::new(0.0, 0.0, 199.0, 300.0),
            Rect::new(0.0, -10.0, 200.0, 300.0),
            Rect::new(f32::NAN, 0.0, 200.0, 300.0),
            Rect::new(0.0, 0.0, f32::INFINITY, 300.0),
        ] {
            assert_eq!(
                lay(Some(bad)).unwrap_err().code(),
                ErrorCode::Invalid,
                "{bad:?}"
            );
        }
    });
}

/// The spacing between a table's header, rows and footer is there around a
/// repeated one too: the numbers are Chrome's, printing the same table on
/// pages of 200 px (`tsr chrome:print`).
#[test]
fn border_spacing_stays_beside_a_repeated_header_and_footer() {
    let row = |height: u32| {
        let inner = format!(r#"{{"type": "div", "style": {{"height": {height}}}}}"#);
        el(
            "tr",
            "",
            &[el("td", r#""style": {"padding": 0},"#, &[inner])],
        )
    };
    let spaced = r#""style": {"borderCollapse": "separate", "borderSpacing": 6},"#;
    let (head, foot) = (el("thead", "", &[row(20)]), el("tfoot", "", &[row(20)]));
    let body = el("tbody", "", &vec![row(40); 9]);
    let on = |groups: &[String]| {
        let json = el("table", spaced, groups);
        let pages = cut(&json, 200.0, |_, _| Ok::<_, Error>(())).unwrap();
        Pages { pages }
    };
    let tops = |pages: &Pages, node: usize| -> Vec<(usize, f32)> {
        let found = pieces(pages, node);
        found.iter().map(|(page, r, _)| (*page, r.y)).collect()
    };
    // table 0, thead 1, its row 2, tbody 5, its rows 6, 9, …, tfoot 33.
    let both = on(&[head.clone(), body.clone(), foot.clone()]);
    assert_eq!(tops(&both, 1), [(0, 6.0), (1, 0.0), (2, 0.0)]);
    let rows: Vec<_> = (0..9).map(|i| at(&both, 6 + 3 * i)).collect();
    let page = |n: usize, first: f32| [0.0, 46.0, 92.0].map(|y| (n, first + y));
    assert_eq!(rows, [page(0, 32.0), page(1, 26.0), page(2, 26.0)].concat());
    assert_eq!(tops(&both, 33), [(0, 170.0), (1, 164.0), (2, 164.0)]);
    // One alone has it on its own side.
    let headed = on(&[head, body.clone()]);
    assert_eq!(at(&headed, 6 + 3 * 2), (0, 124.0));
    assert_eq!(at(&headed, 6 + 3 * 3), (1, 26.0));
    let footed = on(&[body, foot]);
    assert_eq!(tops(&footed, 29), [(0, 144.0), (1, 138.0), (2, 138.0)]);
    assert_eq!(at(&footed, 2 + 3 * 3), (1, 0.0));
}
