//! The element at a point, one rule at a time. Whole documents are compared
//! with Chrome's `elementFromPoint` in otf-treeframe's tests/hits.rs.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{
    Fonts, Fragment, LayoutOptions, Page, fragment, layout, layout_fixed, node_paths,
};
use otf_treeframe_nodes::{Error, NodePath, Tree};
use otf_treeframe_paint::element_at;
use otf_treeframe_style::{Base, ComputedStyle, Media, Theme, compute};

const FONT: &[u8] = include_bytes!("../../otf-treeframe/tests/fonts/Cantarell-VF.otf");
const SIZE: (f32, f32) = (400.0, 300.0);

/// A laid-out document to ask about points of.
struct Doc {
    paths: Vec<NodePath>,
    page: Page,
}

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    fonts
}

impl Doc {
    /// `children` in a `main` as large as the page.
    fn new(children: &str) -> Self {
        let json = format!(
            r##"{{"type": "main", "style": {{"position": "relative", "height": 300,
                "fontSize": 16, "lineHeight": "20px"}}, "children": [{children}]}}"##
        );
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let (w, h) = SIZE;
        let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(w, h)).unwrap();
        let page = layout(&tree, &styles, &fonts(), &LayoutOptions::new(w, h)).unwrap();
        Self {
            paths: node_paths(&tree),
            page,
        }
    }

    /// The `id`, or else the path, of the element at a point.
    fn at(&self, x: f32, y: f32) -> String {
        find(&self.page.styles, &self.page.root, &self.paths, x, y)
    }

    /// Checks points against the elements they should be in.
    fn check(&self, points: &[(f32, f32, &str)]) {
        for (x, y, want) in points {
            assert_eq!(self.at(*x, *y), *want, "at ({x}, {y})");
        }
    }
}

fn find(styles: &[ComputedStyle], root: &Fragment, paths: &[NodePath], x: f32, y: f32) -> String {
    match element_at(styles, root, paths, x, y) {
        None => "none".to_owned(),
        Some(hit) => {
            assert_eq!(&paths[hit.node], hit.path);
            let path = hit.path.to_string();
            let last = path.rsplit(" > ").next().unwrap().to_owned();
            last.split_once('#').map_or(path, |(_, id)| id.to_owned())
        }
    }
}

/// A `div` placed on the page.
fn boxed(id: &str, x: i32, y: i32, w: i32, h: i32, more: &str, children: &str) -> String {
    format!(
        r##"{{"type": "div", "id": "{id}", "style": {{"position": "absolute", "left": {x},
            "top": {y}, "width": {w}, "height": {h}{more}}}, "children": [{children}]}}"##
    )
}

#[test]
fn each_edge_ends_the_box() {
    let doc = Doc::new(&boxed("a", 10, 20, 30, 40, "", ""));
    // Left and top are in the box, right and bottom out of it.
    doc.check(&[
        (10.0, 30.0, "a"),
        (9.99, 30.0, "main"),
        (39.99, 30.0, "a"),
        (40.0, 30.0, "main"),
        (20.0, 20.0, "a"),
        (20.0, 19.99, "main"),
        (20.0, 59.99, "a"),
        (20.0, 60.0, "main"),
    ]);
}

#[test]
fn borders_and_padding_are_the_box_and_margins_are_not() {
    let more = r##", "margin": 5, "padding": 6, "border": "4px solid red""##;
    let inner = boxed("in", 0, 0, 5, 5, "", "");
    let doc = Doc::new(&boxed("a", 10, 10, 20, 20, more, &inner));
    // Its margin box starts at 10, its border box at 15; the child is
    // placed on the padding box, at 19.
    doc.check(&[
        (14.9, 25.0, "main"),
        (15.1, 25.0, "a"),
        (18.9, 21.0, "a"),
        (19.1, 21.0, "in"),
        (24.1, 21.0, "a"),
        (54.9, 25.0, "a"),
        (55.1, 25.0, "main"),
    ]);
}

#[test]
fn there_is_nothing_outside_the_page() {
    // A box past every side of the page.
    let doc = Doc::new(&boxed("a", -50, -50, 600, 600, "", ""));
    doc.check(&[
        (0.0, 0.0, "a"),
        (399.9, 299.9, "a"),
        (-0.1, 10.0, "none"),
        (10.0, -0.1, "none"),
        (400.0, 10.0, "none"),
        (10.0, 300.0, "none"),
        (f32::NAN, 10.0, "none"),
        (f32::INFINITY, 10.0, "none"),
    ]);
}

#[test]
fn a_page_with_no_element_at_the_point_has_none() {
    let json = br##"{"type": "div", "style": {"width": 50, "height": 20}}"##;
    let tree = Tree::from_json(json).unwrap();
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Browser,
        Media::new(400.0, 300.0),
    )
    .unwrap();
    let page = layout(
        &tree,
        &styles,
        &Fonts::new(),
        &LayoutOptions::new(400.0, 300.0),
    )
    .unwrap();
    let paths = node_paths(&tree);
    let at = |x, y| find(&page.styles, &page.root, &paths, x, y);
    assert_eq!(at(10.0, 10.0), "div");
    assert_eq!(at(10.0, 30.0), "none");
    // Paths that are not this tree's name nothing.
    assert_eq!(element_at(&page.styles, &page.root, &[], 10.0, 10.0), None);
}

#[test]
fn the_highest_z_index_is_on_top() {
    let doc = Doc::new(
        &[
            boxed("low", 10, 10, 100, 100, r##", "zIndex": 1"##, ""),
            boxed("high", 60, 10, 100, 100, r##", "zIndex": 3"##, ""),
            boxed("middle", 110, 10, 100, 100, r##", "zIndex": 2"##, ""),
            boxed("auto", 10, 60, 200, 100, "", ""),
            boxed("under", 0, 150, 100, 50, r##", "zIndex": -1"##, ""),
            boxed(
                "context",
                250,
                10,
                100,
                100,
                r##", "isolation": "isolate""##,
                &[
                    boxed("sunk", 0, 0, 50, 50, r##", "zIndex": -1"##, ""),
                    r##"{"type": "p", "id": "flow", "style": {"margin": 0, "height": 20}}"##
                        .to_owned(),
                ]
                .join(","),
            ),
        ]
        .join(","),
    );
    doc.check(&[
        (20.0, 20.0, "low"),
        (80.0, 20.0, "high"),
        (150.0, 20.0, "high"),
        (180.0, 20.0, "middle"),
        // `auto` is under all three, though it comes later.
        (20.0, 70.0, "low"),
        (20.0, 115.0, "auto"),
        // `main` makes no context, so the page's -1 is under it too.
        (20.0, 180.0, "main"),
        // Under what its context holds, but over its background.
        (260.0, 20.0, "flow"),
        (260.0, 40.0, "sunk"),
        (320.0, 40.0, "context"),
    ]);
}

#[test]
fn a_z_index_counts_inside_its_context_only() {
    let context = r##", "zIndex": 1"##;
    let doc = Doc::new(
        &[
            boxed(
                "first",
                10,
                10,
                100,
                100,
                context,
                &boxed("inner", 50, 0, 100, 50, r##", "zIndex": 99"##, ""),
            ),
            boxed("second", 80, 10, 50, 100, context, ""),
            // `opacity` makes a context as well, with a z-index of 0.
            boxed(
                "faded",
                200,
                10,
                50,
                50,
                r##", "opacity": 0.5"##,
                &boxed("deep", 0, 0, 50, 50, r##", "zIndex": 5"##, ""),
            ),
            boxed("later", 220, 10, 50, 50, "", ""),
        ]
        .join(","),
    );
    doc.check(&[
        (65.0, 20.0, "inner"),
        // Over `first`'s 99, as `second` comes after `first`.
        (100.0, 20.0, "second"),
        (140.0, 20.0, "inner"),
        (210.0, 20.0, "deep"),
        (230.0, 20.0, "later"),
    ]);
}

#[test]
fn positioned_boxes_are_over_the_flow() {
    let doc = Doc::new(
        r##"{"type": "div", "id": "raised", "style": {"position": "relative", "height": 40}},
            {"type": "div", "id": "flow", "style": {"height": 40, "marginTop": -20}}"##,
    );
    doc.check(&[
        (10.0, 30.0, "raised"),
        (10.0, 39.9, "raised"),
        (10.0, 40.1, "flow"),
    ]);
}

#[test]
fn a_clip_cuts_what_is_in_it() {
    let flow = r##"{"type": "div", "id": "tall", "style": {"width": 200, "height": 200}}"##;
    let doc = Doc::new(&boxed(
        "clip",
        10,
        10,
        100,
        50,
        r##", "border": "5px solid red", "overflow": "hidden""##,
        flow,
    ));
    // The clip is the padding box: 15..115 by 15..65.
    doc.check(&[
        (12.0, 30.0, "clip"),
        (15.1, 30.0, "tall"),
        (114.9, 30.0, "tall"),
        (115.1, 30.0, "clip"),
        (50.0, 64.9, "tall"),
        (50.0, 65.1, "clip"),
        (50.0, 70.1, "main"),
        (150.0, 30.0, "main"),
    ]);
}

#[test]
fn a_clip_leaves_what_is_placed_outside_it() {
    let doc = Doc::new(
        &r##"{"type": "div", "id": "clip", "style": {"width": 50, "height": 50, "overflow": "hidden"},
            "children": [CHILDREN]}"##
        .replace(
            "CHILDREN",
            &[
                // Its containing block is `main`, so `clip` does not cut it.
                boxed("free", 40, 0, 100, 20, "", ""),
                r##"{"type": "div", "id": "held", "style": {"position": "relative", "top": 30,
                    "width": 100, "height": 100}}"##
                    .to_owned(),
            ]
            .join(","),
        ),
    );
    doc.check(&[
        (45.0, 10.0, "free"),
        (100.0, 10.0, "free"),
        (10.0, 40.0, "held"),
        (60.0, 40.0, "main"),
        (10.0, 60.0, "main"),
    ]);
}

#[test]
fn nested_clips_cut_together_and_end_with_their_boxes() {
    let hidden = r##", "overflow": "hidden""##;
    let deep = boxed("deep", 0, 0, 300, 300, "", "");
    let inner = boxed("inner", 50, 0, 100, 100, hidden, &deep);
    let doc = Doc::new(
        &[
            boxed("outer", 0, 0, 100, 60, hidden, &inner),
            boxed("next", 0, 100, 20, 20, "", ""),
        ]
        .join(","),
    );
    doc.check(&[
        (40.0, 10.0, "outer"),
        (60.0, 10.0, "deep"),
        (99.0, 59.0, "deep"),
        (101.0, 10.0, "main"),
        (60.0, 61.0, "main"),
        (10.0, 110.0, "next"),
    ]);
}

#[test]
fn turned_boxes_are_where_they_are_drawn() {
    // 100 × 20 about its centre (100, 60): upright, 90..110 by 10..110.
    let doc = Doc::new(&boxed("a", 50, 50, 100, 20, r##", "rotate": "90deg""##, ""));
    doc.check(&[
        (100.0, 10.1, "a"),
        (100.0, 9.9, "main"),
        (100.0, 109.9, "a"),
        (100.0, 110.1, "main"),
        (90.1, 60.0, "a"),
        (89.9, 60.0, "main"),
        (109.9, 60.0, "a"),
        (110.1, 60.0, "main"),
        (60.0, 60.0, "main"),
    ]);
    // A square on its corner: 100√2 across.
    let doc = Doc::new(&boxed(
        "a",
        50,
        50,
        100,
        100,
        r##", "rotate": "45deg""##,
        "",
    ));
    let half = 50.0 * std::f32::consts::SQRT_2;
    doc.check(&[
        (100.0 - half + 0.1, 100.0, "a"),
        (100.0 - half - 0.1, 100.0, "main"),
        (100.0, 100.0 + half - 0.1, "a"),
        (100.0, 100.0 + half + 0.1, "main"),
        // Its own corners before the turn.
        (52.0, 52.0, "main"),
    ]);
}

#[test]
fn scaled_and_moved_boxes_are_where_they_are_drawn() {
    let doc = Doc::new(
        &[
            boxed("big", 50, 50, 20, 20, r##", "scale": "2 3""##, ""),
            boxed(
                "moved",
                200,
                50,
                20,
                20,
                r##", "translate": "50% 100px""##,
                "",
            ),
            boxed("flat", 300, 50, 20, 20, r##", "scale": "0""##, ""),
        ]
        .join(","),
    );
    doc.check(&[
        // 40..80 by 30..90.
        (40.1, 60.0, "big"),
        (39.9, 60.0, "main"),
        (79.9, 60.0, "big"),
        (80.1, 60.0, "main"),
        (60.0, 30.1, "big"),
        (60.0, 29.9, "main"),
        (60.0, 89.9, "big"),
        (60.0, 90.1, "main"),
        (205.0, 60.0, "main"),
        (210.1, 150.1, "moved"),
        (229.9, 169.9, "moved"),
        (310.0, 60.0, "main"),
    ]);
}

#[test]
fn transforms_nest_and_turn_clips_too() {
    let inner = boxed("inner", 0, 0, 400, 10, r##", "scale": "1 2""##, "");
    let doc = Doc::new(&boxed(
        "outer",
        50,
        50,
        100,
        20,
        r##", "rotate": "90deg", "overflow": "hidden""##,
        &inner,
    ));
    // `outer` is 90..110 by 10..110. In its own space `inner` is 0..400 by
    // -5..15, so on the page it leaves the 5 px on the left.
    doc.check(&[
        (93.0, 60.0, "outer"),
        (96.0, 60.0, "inner"),
        (109.0, 60.0, "inner"),
        (112.0, 60.0, "main"),
        (100.0, 109.0, "inner"),
        (100.0, 111.0, "main"),
    ]);
}

#[test]
fn round_corners_are_cut_off() {
    let doc = Doc::new(
        &[
            boxed("disc", 10, 10, 40, 40, r##", "borderRadius": "50%""##, ""),
            boxed(
                "one",
                100,
                10,
                40,
                40,
                r##", "borderRadius": "20px 0 0 0""##,
                "",
            ),
        ]
        .join(","),
    );
    let inside = 20.0 - 20.0 * std::f32::consts::FRAC_1_SQRT_2;
    let (near, far) = (inside + 0.1, inside - 0.1);
    doc.check(&[
        (10.1, 30.0, "disc"),
        (49.9, 30.0, "disc"),
        (10.0 + near, 10.0 + near, "disc"),
        (10.0 + far, 10.0 + far, "main"),
        (50.0 - near, 10.0 + near, "disc"),
        (50.0 - far, 10.0 + far, "main"),
        (50.0 - near, 50.0 - near, "disc"),
        (50.0 - far, 50.0 - far, "main"),
        (10.0 + near, 50.0 - near, "disc"),
        (10.0 + far, 50.0 - far, "main"),
        // Only the first corner of the other is round.
        (100.0 + far, 10.0 + far, "main"),
        (100.0 + near, 10.0 + near, "one"),
        (139.9, 10.1, "one"),
        (139.9, 49.9, "one"),
        (100.1, 49.9, "one"),
    ]);
}

#[test]
fn a_round_clip_cuts_corners_inside_its_border() {
    let fill = r##"{"type": "div", "id": "fill", "style": {"height": 100}}"##;
    let doc = Doc::new(&boxed(
        "clip",
        0,
        0,
        80,
        80,
        r##", "border": "10px solid red", "borderRadius": 30, "overflow": "hidden""##,
        fill,
    ));
    // The padding box starts at (10, 10) with corners of 20: its curve
    // passes 5.86 px in from both sides.
    doc.check(&[
        (15.7, 15.7, "clip"),
        (16.0, 16.0, "fill"),
        (10.1, 50.0, "fill"),
        (9.9, 50.0, "clip"),
        (8.0, 8.0, "main"),
    ]);
}

#[test]
fn nested_boxes_give_the_innermost() {
    let doc = Doc::new(
        r##"{"type": "section", "id": "a", "style": {"padding": 10}, "children": [
              {"type": "div", "style": {"padding": 10}, "children": [
                {"type": "div", "id": "c", "style": {"height": 10}}]}]}"##,
    );
    doc.check(&[
        (5.0, 5.0, "a"),
        (15.0, 15.0, "main > section#a > div[1]"),
        (25.0, 25.0, "c"),
        (25.0, 35.0, "main > section#a > div[1]"),
        (25.0, 45.0, "a"),
        (25.0, 55.0, "main"),
    ]);
}

#[test]
fn text_is_its_elements() {
    let doc = Doc::new(
        r##"{"type": "p", "id": "p", "style": {"margin": 0, "width": 30, "whiteSpace": "nowrap"}, "children": [
              {"type": "#text", "text": "Out of its box "},
              {"type": "a", "id": "a", "href": "https://example.org", "style": {"padding": "0 10px"},
               "children": [{"type": "b", "id": "b", "children": [{"type": "#text", "text": "bold"}]}]}]},
            {"type": "ul", "id": "ul", "style": {"margin": 0}, "children": [
              {"type": "li", "id": "li", "children": [{"type": "#text", "text": "Item"}]}]}"##,
    );
    // The words, then the link's padding, then the bold in it.
    let first = |id: &str| (0..400).find(|x| doc.at(*x as f32, 10.0) == id).unwrap();
    assert!((90..115).contains(&first("a")), "{}", first("a"));
    assert_eq!(first("b") - first("a"), 10);
    doc.check(&[
        (20.0, 10.0, "p"),
        (60.0, 10.0, "p"),
        (300.0, 10.0, "main"),
        // The bullet, in the list's padding; the item is 40 px in.
        (26.0, 30.0, "li"),
        (10.0, 30.0, "ul"),
        (45.0, 30.0, "li"),
    ]);
}

#[test]
fn a_line_is_over_the_padding_of_the_one_before() {
    let doc = Doc::new(
        r##"{"type": "p", "id": "p", "style": {"margin": 0}, "children": [
              {"type": "a", "id": "a", "href": "https://example.org", "style": {"padding": "20px 0"},
               "children": [{"type": "#text", "text": "A link"}]},
              {"type": "br"}, {"type": "#text", "text": "The next line, longer than it"}]}"##,
    );
    doc.check(&[(20.0, 10.0, "a"), (20.0, 21.0, "p"), (20.0, 30.0, "p")]);
}

#[test]
fn see_through_elements_are_there() {
    let doc = Doc::new(
        &[
            boxed("under", 0, 0, 100, 100, "", ""),
            boxed("clear", 0, 0, 50, 100, r##", "opacity": 0"##, ""),
            boxed(
                "masked",
                50,
                50,
                50,
                50,
                r##", "maskImage": "linear-gradient(transparent, transparent)""##,
                "",
            ),
            boxed(
                "shadow",
                200,
                10,
                20,
                20,
                r##", "boxShadow": "40px 0 red""##,
                "",
            ),
        ]
        .join(","),
    );
    doc.check(&[
        (10.0, 10.0, "clear"),
        (60.0, 10.0, "under"),
        (60.0, 60.0, "masked"),
        // A shadow is no part of its box.
        (210.0, 20.0, "shadow"),
        (250.0, 20.0, "main"),
    ]);
}

#[test]
fn a_cell_that_spans_rows_is_not_the_next_rows() {
    let doc = Doc::new(
        r##"{"type": "table", "id": "table", "style": {"borderSpacing": 4}, "children": [
              {"type": "tr", "children": [
                {"type": "td", "id": "tall", "rowSpan": 2, "style": {"padding": 0, "width": 40, "height": 64}},
                {"type": "td", "id": "a", "style": {"padding": 0, "width": 40, "height": 30}}]},
              {"type": "tr", "children": [
                {"type": "td", "id": "b", "style": {"padding": 0, "height": 30}}]}]}"##,
    );
    doc.check(&[
        (20.0, 10.0, "tall"),
        (20.0, 60.0, "tall"),
        (60.0, 10.0, "a"),
        (60.0, 60.0, "b"),
        (46.0, 60.0, "table"),
    ]);
}

#[test]
fn each_page_has_its_own_elements() {
    let json = br##"{"type": "div", "children": [
        {"type": "div", "id": "head", "style": {"position": "fixed", "top": 0, "height": 10, "width": 400}},
        {"type": "div", "id": "one", "style": {"height": 50}},
        {"type": "div", "id": "two", "style": {"height": 50, "breakBefore": "page"}}]}"##;
    let tree = Tree::from_json(json).unwrap();
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Browser,
        Media::new(400.0, 300.0),
    )
    .unwrap();
    let options = LayoutOptions::new(400.0, 300.0);
    let fonts = Fonts::new();
    let page = layout(&tree, &styles, &fonts, &options).unwrap();
    let mut pages = fragment(&page, 300.0, |_, _| Ok::<_, Error>(())).unwrap();
    for (area, piece) in pages.iter_mut().enumerate() {
        let fixed = layout_fixed(&tree, &styles, &fonts, &options, &page, area).unwrap();
        piece.children.extend(fixed);
    }
    let styles = page.styles;
    let paths = node_paths(&tree);
    let at = |page: usize, y| find(&styles, &pages[page], &paths, 20.0, y);
    assert_eq!(pages.len(), 2);
    assert_eq!((at(0, 5.0), at(0, 30.0)), ("head".into(), "one".into()));
    assert_eq!((at(1, 5.0), at(1, 30.0)), ("head".into(), "two".into()));
}

#[test]
fn an_inline_block_is_over_the_span_around_it() {
    let block = |id: &str| {
        format!(
            r##"{{"type": "span", "id": "{id}", "style": {{"display": "inline-block",
                "width": 40, "height": 10}}}}"##
        )
    };
    let doc = Doc::new(&format!(
        r##"{{"type": "p", "style": {{"margin": 0}}, "children": [
              {{"type": "span", "id": "plain", "style": {{"backgroundColor": "red"}}, "children": [{}]}},
              {{"type": "span", "id": "group", "style": {{"opacity": 0.5}}, "children": [{}]}}]}}"##,
        block("a"),
        block("b"),
    ));
    // The blocks stand on the baseline, 15 px down.
    doc.check(&[
        (20.0, 10.0, "a"),
        (20.0, 17.0, "plain"),
        (60.0, 10.0, "b"),
        (60.0, 17.0, "group"),
    ]);
}
