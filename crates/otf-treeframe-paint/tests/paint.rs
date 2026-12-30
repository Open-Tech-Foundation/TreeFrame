//! Painting for callers that bring their own renderer: what a scene's
//! handles name, and the tags content is given. What scenes look
//! like is otf-treeframe's goldens.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{Content, Fonts, Fragment, LayoutOptions, fragment, layout};
use otf_treeframe_nodes::{CancelToken, Error, ErrorCode, ImageSource, Tree};
use otf_treeframe_paint::{
    AccessId, AccessTree, ContentTag, EncodeError, ImageSizes, Registry, SceneBuilder, Tagger,
    Tags, paint, paint_tagged,
};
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

/// Tags each node by its number, and says which it was asked for.
#[derive(Default)]
struct Numbers {
    ids: Vec<String>,
    asked: std::cell::RefCell<Vec<usize>>,
}

impl Numbers {
    fn new(access: &AccessTree) -> Self {
        Self {
            ids: access
                .nodes()
                .map(|(id, _)| id.index().to_string())
                .collect(),
            asked: Default::default(),
        }
    }
}

impl Tagger for Numbers {
    fn tag(&self, id: AccessId) -> Option<ContentTag<'_>> {
        self.asked.borrow_mut().push(id.index());
        Some(ContentTag {
            role: Some("Part"),
            id: Some(&self.ids[id.index()]),
            ..ContentTag::default()
        })
    }

    fn outline(&self, scene: &mut SceneBuilder<'_>) -> Result<(), EncodeError> {
        scene.push_tag(&ContentTag::role("Outline"))?;
        scene.pop_tag()
    }
}

#[test]
fn a_tagger_is_asked_for_texts_markers_and_images() {
    let (tree, styles) = read(
        r##"{"type": "div", "children": [
            {"type": "ol", "children": [{"type": "li", "children": [
                {"type": "#text", "text": "One"}, {"type": "b", "children": [
                    {"type": "#text", "text": "two"}]}]}]},
            {"type": "img", "src": "a", "alt": "A star"},
            {"type": "img", "src": "a", "alt": ""},
            {"type": "p", "aria-hidden": true, "children": [{"type": "#text", "text": "No"}]}]}"##,
    );
    let laid = pages(&tree, &styles);
    let access = AccessTree::new(&tree, &laid.styles);
    let tagger = Numbers::new(&access);
    let mut images = ImageSizes::default();
    sizes(&laid.pages[0], &mut images);
    let scene = paint_tagged(
        &laid.styles,
        &laid.pages[0],
        &images,
        &mut Registry::new(),
        &CancelToken::new(),
        Tags::new(&access, &tagger, false),
    )
    .unwrap();
    assert!(!scene.is_empty());
    let mut asked = tagger.asked.into_inner();
    asked.sort_unstable();
    asked.dedup();
    let index = |id: Option<AccessId>| id.unwrap().index();
    // div 0, ol 1, li 2, b 3, img 4, img 5, p 6.
    let mut expected = vec![
        index(access.marker(2)),
        index(access.of_text(0)),
        index(access.of_text(1)),
        index(access.of(4)),
    ];
    expected.sort_unstable();
    assert_eq!(asked, expected);
    assert_eq!(
        (access.of(5), access.of(6), access.of_text(2)),
        (None, None, None)
    );
}

#[test]
fn tags_change_no_drawing() {
    let (tree, styles) = read(TABLE);
    let laid = pages(&tree, &styles);
    let mut images = ImageSizes::default();
    laid.pages.iter().for_each(|p| sizes(p, &mut images));
    let access = AccessTree::new(&tree, &laid.styles);
    let tagger = Numbers::new(&access);
    let cancel = CancelToken::new();
    for root in &laid.pages {
        let plain = paint(&laid.styles, root, &images, &mut Registry::new(), &cancel).unwrap();
        let tagged = paint_tagged(
            &laid.styles,
            root,
            &images,
            &mut Registry::new(),
            &cancel,
            Tags::new(&access, &tagger, true),
        )
        .unwrap();
        assert_eq!(plain.path_data(), tagged.path_data());
        assert_eq!(plain.path_verbs(), tagged.path_verbs());
        assert!(tagged.tags().len() > plain.tags().len());
    }
}

/// Glyph runs say what letter spacing their positions hold, so that a PDF
/// writer can keep spaced words whole.
#[test]
fn glyph_runs_say_their_letter_spacing() {
    let (tree, styles) = read(
        r##"{"type": "div", "children": [
            {"type": "p", "style": {"margin": 0, "fontSize": 20, "letterSpacing": "0.1em"}, "children": [
                {"type": "#text", "text": "AV"},
                {"type": "span", "style": {"fontSize": 10}, "children": [
                    {"type": "#text", "text": "same"}]},
                {"type": "span", "style": {"letterSpacing": -0.5}, "children": [
                    {"type": "#text", "text": "tight"}]},
                {"type": "span", "style": {"letterSpacing": "normal"}, "children": [
                    {"type": "#text", "text": "none"}]}]},
            {"type": "p", "style": {"margin": 0, "textAlign": "justify", "wordSpacing": 4, "width": 70}, "children": [
                {"type": "#text", "text": "one two three"}]},
            {"type": "p", "style": {"margin": 0, "letterSpacing": 3, "color": "#0008", "textShadow": "1px 1px red"},
             "children": [{"type": "#text", "text": "cast"}]},
            {"type": "p", "style": {"margin": 0, "letterSpacing": 1, "width": 40, "overflow": "hidden",
                "textOverflow": "ellipsis", "whiteSpace": "nowrap"},
             "children": [{"type": "#text", "text": "one two three"}]}]}"##,
    );
    let laid = pages(&tree, &styles);
    let (images, cancel) = (ImageSizes::default(), CancelToken::new());
    let scene = paint(
        &laid.styles,
        &laid.pages[0],
        &images,
        &mut Registry::new(),
        &cancel,
    )
    .unwrap();
    let mut found: Vec<f32> = Vec::new();
    for run in scene.glyph_runs() {
        assert_eq!(run.letter_spacing_known, 1);
        found.push(run.letter_spacing);
    }
    // The inherited spacing is a length, whatever size the text is. Words
    // that are spaced or justified are not letter-spaced. The text that casts
    // a shadow is there twice, and the ellipsis has a run of its own.
    assert_eq!(&found[..4], [2.0, 2.0, -0.5, 0.0]);
    let rest: Vec<f32> = found[4..].iter().copied().filter(|v| *v != 0.0).collect();
    assert_eq!(rest, [3.0, 3.0, 1.0, 1.0]);
}
