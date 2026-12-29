//! `compose` and the outputs of its `Frame`, which agree with one another.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe::{
    ComposeOptions, ErrorCode, Frame, Limits, Resources, Role, Tree, compose, validate,
};
use otf_treeframe_layout::{Content, Fragment};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    r
}

const TREE: &str = r##"{"type": "div", "style": {"padding": 10}, "children": [
  {"type": "p", "id": "a", "style": {"margin": 0, "height": 30, "backgroundColor": "teal"},
   "children": [{"type": "#text", "text": "One"}]},
  {"type": "div", "style": {"position": "absolute", "left": 50, "top": 20, "width": 40, "height": 40,
   "backgroundColor": "gold"}}]}"##;

fn frame(json: &str, size: (f32, f32)) -> Frame {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    compose(&tree, &resources(), &ComposeOptions::new(size)).unwrap()
}

/// Each box with an element: its index, and its place in the frame.
fn boxes(f: &Fragment, x: f32, y: f32, out: &mut Vec<(usize, [f32; 4])>) {
    let (x, y) = (x + f.rect.x, y + f.rect.y);
    if let Some(node) = f.node {
        out.push((node, [x, y, f.rect.width, f.rect.height]));
    }
    for c in &f.children {
        boxes(c, x, y, out);
    }
}

#[test]
fn a_frame_has_its_boxes_scene_and_fonts() {
    let frame = frame(TREE, (200.0, 100.0));
    assert_eq!((frame.width(), frame.height()), (200.0, 100.0));
    assert!(!frame.scene().is_empty());
    assert_eq!(frame.fonts().len(), 1, "one face sets the text");
    assert!(frame.images().is_empty());
    let mut found = Vec::new();
    boxes(&frame.layout().root, 0.0, 0.0, &mut found);
    let at = |node| found.iter().find(|(n, _)| *n == node).unwrap().1;
    assert_eq!(at(1), [10.0, 10.0, 180.0, 30.0]);
    assert_eq!(at(2), [50.0, 20.0, 40.0, 40.0]);
}

#[test]
fn the_element_at_a_point_is_a_box_there() {
    let frame = frame(TREE, (200.0, 100.0));
    let path = |x, y| frame.element_at(x, y).map(|hit| hit.path.to_string());
    assert_eq!(path(20.0, 35.0).as_deref(), Some("div > p#a"));
    assert_eq!(path(60.0, 35.0).as_deref(), Some("div > div[1]"), "on top");
    assert_eq!(path(2.0, 2.0).as_deref(), Some("div"));
    assert_eq!(path(60.0, 90.0), None, "below everything");
    assert_eq!(path(-1.0, 5.0), None, "outside");
    let mut found = Vec::new();
    boxes(&frame.layout().root, 0.0, 0.0, &mut found);
    for i in 0..200u8 {
        let (x, y) = (f32::from(i), f32::from(i) / 2.0);
        let Some(hit) = frame.element_at(x, y) else {
            continue;
        };
        assert_eq!(&frame.paths()[hit.node], hit.path);
        assert!(
            found.iter().any(|(n, [left, top, w, h])| {
                *n == hit.node && x >= *left && x < left + w && y >= *top && y < top + h
            }),
            "({x}, {y}): no box of {}",
            hit.path
        );
    }
}

#[test]
fn a_bad_size_is_an_error_validate_finds() {
    let tree = Tree::from_json(TREE.as_bytes()).unwrap();
    let r = resources();
    for size in [
        (0.0, 10.0),
        (10.0, -1.0),
        (f32::NAN, 10.0),
        (10.0, f32::INFINITY),
    ] {
        let options = ComposeOptions::new(size);
        let e = compose(&tree, &r, &options).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid, "{size:?}");
        let found = validate(&tree, &r, &options);
        assert_eq!(found.len(), 1, "{size:?}: {found:?}");
        assert_eq!(found[0].to_string(), e.to_string());
    }
}

/// There are no pages: content runs on past the bottom.
#[test]
fn one_frame_holds_everything() {
    fn texts(f: &Fragment, out: &mut String) {
        if let Content::Text(t) = &f.content {
            out.push_str(&t.text);
        }
        for c in &f.children {
            texts(c, out);
        }
    }
    let frame = frame(
        r##"{"type": "div", "children": [
            {"type": "div", "style": {"height": 500, "breakAfter": "page"}},
            {"type": "p", "children": [{"type": "#text", "text": "below"}]}]}"##,
        (200.0, 100.0),
    );
    let mut text = String::new();
    texts(&frame.layout().root, &mut text);
    assert_eq!(text, "below");
    assert_eq!(frame.height(), 100.0);
}

/// Fields are for callers of the layout crate: here nothing fills them in,
/// so one is an error, which `validate` finds too.
#[test]
fn a_field_is_an_error() {
    let json = br#"{"type": "p", "children": [{"type": "PageNumber"}]}"#;
    let e = Tree::from_json(json).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    let fields = otf_treeframe_nodes::Fields::new(["PageNumber"]);
    let tree = Tree::from_json_with(json, &Limits::new(), &fields).unwrap();
    let options = ComposeOptions::new((10.0, 10.0));
    let e = compose(&tree, &resources(), &options).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert_eq!(e.path().unwrap().to_string(), "p > PageNumber[1]");
    let found = validate(&tree, &resources(), &options);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].to_string(), e.to_string());
}

#[cfg(not(feature = "raster"))]
#[test]
fn an_image_needs_raster() {
    let tree = Tree::from_json(br#"{"type": "img", "src": "a"}"#).unwrap();
    let mut r = Resources::new();
    r.add_image("a", b"x".to_vec());
    let e = compose(&tree, &r, &ComposeOptions::new((10.0, 10.0))).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.to_string().contains("`raster`"), "{e}");
}

#[test]
fn a_frame_says_what_it_means_and_where_it_is() {
    let json = r##"{"type": "main", "style": {"padding": 10}, "children": [
        {"type": "h1", "style": {"margin": 0, "height": 20},
         "children": [{"type": "#text", "text": "Orders"}]},
        {"type": "svg", "viewBox": "0 0 1 1", "style": {"display": "block", "width": 5, "height": 5}},
        {"type": "div", "role": "button", "aria-disabled": "true", "aria-label": "Delete",
         "style": {"position": "absolute", "left": 50, "top": 40, "width": 30, "height": 12},
         "children": [{"type": "svg", "viewBox": "0 0 1 1", "aria-hidden": true,
          "style": {"display": "block", "width": 5, "height": 5}}]}]}"##;
    let frame = frame(json, (200.0, 100.0));
    let (access, places) = (frame.access(), frame.places());
    let said: Vec<_> = access
        .nodes()
        .map(|(id, n)| (n.role, access.name(id).into_owned()))
        .collect();
    let role = |role, name: &str| (role, name.to_owned());
    assert_eq!(
        said[..5],
        [
            role(Role::Document, ""),
            role(Role::Main, ""),
            role(Role::Heading(1), "Orders"),
            role(Role::Text, "Orders"),
            role(Role::Button, "Delete"),
        ]
    );
    // The element under the pointer and the accessible one are the same.
    let hit = frame.element_at(75.0, 45.0).unwrap();
    let button = access.of(hit.node).unwrap();
    assert_eq!(access.get(button).unwrap().aria.disabled, Some(true));
    let b = places.bounds(button).unwrap();
    assert_eq!([b.x, b.y, b.width, b.height], [50.0, 40.0, 30.0, 12.0]);
    let page = places.bounds(access.root()).unwrap();
    assert_eq!((page.width, page.height), (200.0, 100.0));
    assert_eq!(access.undescribed(), [2]);
}

#[test]
fn roles_and_states_change_no_drawing() {
    let plain = frame(TREE, (200.0, 100.0));
    let said = TREE.replacen(
        r#""type": "p","#,
        r#""type": "p", "role": "status", "aria-label": "x", "aria-hidden": true,"#,
        1,
    );
    let said = frame(&said, (200.0, 100.0));
    assert_eq!(plain.scene().path_data(), said.scene().path_data());
    assert_eq!(plain.fonts().len(), said.fonts().len());
    assert_eq!(said.access().nodes().count(), 1, "nothing but the document");
}

#[test]
fn a_paragraph_past_max_text_work_is_a_limit_error() {
    let words = "word ".repeat(500);
    let json =
        format!(r##"{{"type": "p", "children": [{{"type": "#text", "text": "{words}"}}]}}"##);
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let mut options = ComposeOptions::new((200.0, 100.0));
    compose(&tree, &Resources::new(), &options).unwrap();
    options.max_text_work = 100;
    let error = compose(&tree, &Resources::new(), &options).unwrap_err();
    assert_eq!(error.code().as_str(), "ERR_TREEFRAME_LIMIT");
    assert!(error.to_string().contains("limit max_text_work"), "{error}");
    assert!(error.hint().is_some());
}
