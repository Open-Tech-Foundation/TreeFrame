//! Painting for callers that bring their own renderer: what a scene's
//! handles name, and the structure content is tagged with. What scenes look
//! like is otf-treeframe's goldens.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{Content, Fonts, Fragment, LayoutOptions, fragment, layout};
use otf_treeframe_nodes::{CancelToken, Error, ErrorCode, HeaderScope, ImageSource, Tree};
use otf_treeframe_paint::structure::{Attributes, Structure, id};
use otf_treeframe_paint::{ImageSizes, Registry, Tags, paint, paint_tagged};
use otf_treeframe_style::{Base, ComputedStyle, Media, Styles, Theme, compute};

const FONT: &[u8] = include_bytes!("../../otf-treeframe/tests/fonts/Cantarell-VF.otf");

fn read(json: &str) -> (Tree, Styles) {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Browser,
        Media::new(200.0, 100.0),
    )
    .unwrap();
    (tree, styles)
}

/// A tree cut into pieces.
struct Pages {
    styles: Vec<ComputedStyle>,
    pages: Vec<Fragment>,
}

fn pages(tree: &Tree, styles: &Styles) -> Pages {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    let size = |_: usize, _: &ImageSource| Ok((20.0, 10.0));
    let mut options = LayoutOptions::new(200.0, 100.0);
    options.image_size = &size;
    let page = layout(tree, styles, &fonts, &options).unwrap();
    let pages = fragment(&page, 100.0, |_, _| Ok::<_, Error>(())).unwrap();
    Pages {
        styles: page.styles,
        pages,
    }
}

/// The sizes of the images `root` draws.
fn sizes(root: &Fragment, out: &mut ImageSizes) {
    if let Content::Image { node, .. } = &root.content {
        out.sizes.insert(*node, (20.0, 10.0));
    }
    root.children.iter().for_each(|c| sizes(c, out));
}

const TWO_PAGES: &str = r##"{"type": "div", "children": [
    {"type": "p", "children": [{"type": "#text", "text": "One"}]},
    {"type": "img", "src": "a"},
    {"type": "p", "style": {"breakBefore": "page"},
     "children": [{"type": "#text", "text": "Two"}, {"type": "b",
        "children": [{"type": "#text", "text": "bold"}]}]},
    {"type": "img", "src": "b"}, {"type": "img", "src": "a"}]}"##;

#[test]
fn pages_share_the_handles_of_one_registry() {
    let (tree, styles) = read(TWO_PAGES);
    let laid = pages(&tree, &styles);
    assert_eq!(laid.pages.len(), 2);
    let mut images = ImageSizes::default();
    laid.pages.iter().for_each(|p| sizes(p, &mut images));

    let mut reg = Registry::new();
    let cancel = CancelToken::new();
    assert!(reg.fonts().is_empty() && reg.images().is_empty());
    let first = paint(&laid.styles, &laid.pages[0], &images, &mut reg, &cancel).unwrap();
    assert!(!first.is_empty());
    let (fonts, drawn) = (reg.fonts().len(), reg.images().to_vec());
    // `img`s by their index in document order: div 0, p 1, img 2.
    assert_eq!((fonts, drawn.as_slice()), (1, [2].as_slice()));

    paint(&laid.styles, &laid.pages[1], &images, &mut reg, &cancel).unwrap();
    // Image 2 keeps its handle and the two further on come after. The bold
    // is the same variable font, at other coordinates.
    assert_eq!(reg.fonts().len(), 1);
    assert_eq!(reg.images(), [2, 5, 6]);

    // Alone, the second page's handles start from nothing.
    let mut own = Registry::new();
    paint(&laid.styles, &laid.pages[1], &images, &mut own, &cancel).unwrap();
    assert_eq!(own.images(), [5, 6]);
}

#[test]
fn a_cancelled_token_stops_painting() {
    let (tree, styles) = read(TWO_PAGES);
    let laid = pages(&tree, &styles);
    let cancel = CancelToken::new();
    cancel.cancel();
    let error = paint(
        &laid.styles,
        &laid.pages[0],
        &ImageSizes::default(),
        &mut Registry::new(),
        &cancel,
    )
    .unwrap_err();
    assert_eq!(error.code(), ErrorCode::Cancelled);
}

#[test]
fn a_mask_whose_image_has_no_size_is_an_error() {
    let (tree, styles) = read(
        r##"{"type": "div", "style": {"height": 20, "maskImage": "url(star)",
            "backgroundColor": "red"}}"##,
    );
    let laid = pages(&tree, &styles);
    let mut images = ImageSizes::default();
    let go = |images: &ImageSizes| {
        paint(
            &laid.styles,
            &laid.pages[0],
            images,
            &mut Registry::new(),
            &CancelToken::new(),
        )
    };
    let error = go(&images).unwrap_err();
    assert_eq!(error.code(), ErrorCode::Invalid);
    assert!(error.to_string().contains("star"), "{error}");
    images.masks.insert("star".to_owned(), 7);
    images.sizes.insert(7, (8.0, 8.0));
    go(&images).unwrap();
}

const TABLE: &str = r##"{"type": "div", "lang": "en", "children": [
    {"type": "img", "src": "a", "alt": "A star"},
    {"type": "p", "lang": "de", "children": [{"type": "#text", "text": "Hallo"}]},
    {"type": "a", "href": "https://example.org", "children": [{"type": "#text", "text": "More"}]},
    {"type": "svg", "viewBox": "0 0 1 1"},
    {"type": "table", "children": [{"type": "tbody", "children": [
        {"type": "tr", "children": [
            {"type": "th", "colSpan": 2, "children": [{"type": "#text", "text": "Both"}]}]},
        {"type": "tr", "children": [
            {"type": "th", "scope": "rowgroup", "rowSpan": 2,
             "children": [{"type": "#text", "text": "Side"}]},
            {"type": "td", "children": [{"type": "#text", "text": "1"}]}]},
        {"type": "tr", "children": [
            {"type": "td", "children": [{"type": "#text", "text": "2"}]}]}]}]}]}"##;

#[test]
fn a_structure_says_what_its_elements_are() {
    let (tree, styles) = read(TABLE);
    let styles: Vec<_> = styles.iter().cloned().collect();
    let structure = Structure::new(&tree, &styles, true);
    let said: Vec<(usize, Attributes)> = structure
        .attributes()
        .filter(|(_, a)| **a != Attributes::default())
        .map(|(e, a)| (structure.node_of(&e).unwrap(), a.clone()))
        .collect();
    let find = |node: usize| {
        let found = said.iter().find(|(n, _)| *n == node);
        &found.unwrap_or_else(|| panic!("node {node}: {said:?}")).1
    };
    assert_eq!(find(1).alt.as_deref(), Some("A star"));
    assert_eq!(find(2).lang.as_deref(), Some("de"));
    let both = find(8);
    assert_eq!(
        (both.scope, both.col_span),
        (Some(HeaderScope::Col), Some(2))
    );
    assert_eq!(both.row_span, None);
    let side = find(10);
    assert_eq!(
        (side.scope, side.row_span),
        (Some(HeaderScope::RowGroup), Some(2))
    );
    // The link by its node, and the drawing nothing describes.
    let link = structure.link(3).unwrap();
    assert_eq!(structure.node_of(&id(link)), Some(3));
    assert_eq!(structure.link(2), None);
    assert_eq!(structure.undescribed(), [4]);
}

#[test]
fn tags_change_no_drawing() {
    let (tree, styles) = read(TABLE);
    let laid = pages(&tree, &styles);
    let mut images = ImageSizes::default();
    laid.pages.iter().for_each(|p| sizes(p, &mut images));
    let structure = Structure::new(&tree, &laid.styles, true);
    let cancel = CancelToken::new();
    for root in &laid.pages {
        let plain = paint(&laid.styles, root, &images, &mut Registry::new(), &cancel).unwrap();
        let tagged = paint_tagged(
            &laid.styles,
            root,
            &images,
            &mut Registry::new(),
            &cancel,
            Tags::new(&structure, true),
        )
        .unwrap();
        assert_eq!(plain.path_data(), tagged.path_data());
        assert_eq!(plain.path_verbs(), tagged.path_verbs());
        assert!(tagged.tags().len() > plain.tags().len());
    }
}
