//! Lay out, break into areas and paint hostile JSON: every outcome is an
//! error, a frame and its files, or the pieces, without panicking,
//! overflowing the stack or running away, whatever the classes, styles and
//! nesting. What renders is also hit tested, all over and past its edges.
#![no_main]

use libfuzzer_sys::{fuzz_mutator, fuzz_target};
use otf_treeframe::{
    Base, CancelToken, ColorScheme, ComposeOptions, ErrorCode, Frame, ImageFormat, ImageOptions,
    Limits, Resources, Tree, compose, validate,
};
use otf_treeframe_fuzz::{Share, Stage, mutate};
use otf_treeframe_layout::{
    Fragment, LayoutOptions, Rect, fragment, layout, layout_fixed, node_paths,
};
use otf_treeframe_nodes::{Error, Fields, NodePath};
use otf_treeframe_paint::{
    AccessId, AccessTree, ContentTag, ImageSizes, Places, Registry, Step, Tagger, Tags, element_at,
    paint, paint_tagged,
};
use otf_treeframe_style::{ComputedStyle, Media, compute};

static SHARE: Share = Share::new();

/// A 2 × 2 PNG, for `img` and `mask-image`.
const IMAGE: &[u8] = include_bytes!("../image.png");
const FONT: &[u8] = include_bytes!("../../crates/otf-treeframe/tests/fonts/Cantarell-VF.otf");

thread_local! {
    static RESOURCES: Resources = {
        let mut r = Resources::new();
        let _ = r.add_font(FONT);
        r.add_image("a", IMAGE);
        r
    };
}

/// Small enough that each input runs in milliseconds; depth still well past
/// what real documents nest.
fn limits() -> Limits {
    Limits::new()
        .max_depth(48)
        .max_nodes(512)
        .max_json_values(4096)
        .max_text_bytes(4096)
}

/// Reads a tree that may have fields: `fragments` fills them in, and to
/// `compose` they are errors.
fn read(data: &[u8]) -> Result<Tree, Error> {
    Tree::from_json_with(data, &limits(), &Fields::new(["PageNumber", "PageCount"]))
}

// One in 32 is cut and spliced as bytes; the `json` target does that more.
fuzz_mutator!(|data: &mut [u8], size: usize, max_size: usize, seed: u32| {
    mutate(data, size, max_size, seed, 32, |json| {
        read(json).is_ok_and(|tree| {
            let options = ComposeOptions::new((400.0, 300.0)).base(Base::Tailwind);
            RESOURCES.with(|r| {
                let found = validate(&tree, r, &options);
                found.iter().all(|d| d.message.starts_with("field "))
            })
        })
    })
});

/// Looks for the element at points of a painted area. Gives whether any
/// point had one.
fn hits(styles: &[ComputedStyle], root: &Fragment, paths: &[NodePath]) -> bool {
    let (w, h) = (root.rect.width, root.rect.height);
    let at = |x, y| element_at(styles, root, paths, x, y);
    let mut any = false;
    for i in 0..36u8 {
        let (across, down) = (f32::from(i % 6) + 0.5, f32::from(i / 6) + 0.5);
        if let Some(hit) = at(across * w / 6.0, down * h / 6.0) {
            assert_eq!(paths.get(hit.node), Some(hit.path));
            any = true;
        }
    }
    for (x, y) in [
        (-1.0, 1.0),
        (1.0, -1.0),
        (w, 0.0),
        (0.0, h),
        (f32::NAN, 0.0),
    ] {
        assert_eq!(at(x, y), None, "outside");
    }
    any
}

/// Tags all content alike.
struct Same;

impl Tagger for Same {
    fn tag(&self, _: AccessId) -> Option<ContentTag<'_>> {
        Some(ContentTag::role("P"))
    }
}

/// What holds of every accessibility tree and of where its nodes are.
fn access(access: &AccessTree, styles: &[ComputedStyle], root: &Fragment) {
    let count = access.nodes().count();
    let mut entered = 0;
    let mut open = Vec::new();
    for step in access.walk() {
        match step {
            Step::Enter(id) => {
                assert_eq!(id.index(), entered, "numbered in reading order");
                assert_eq!(access.get(id).and_then(|n| n.parent), open.last().copied());
                entered += 1;
                open.push(id);
            }
            Step::Leave(id) => assert_eq!(open.pop(), Some(id)),
        }
    }
    assert_eq!((entered, open.len()), (count, 0));
    let places = Places::new(access, styles, root);
    for (id, node) in access.nodes() {
        let name = access.name(id);
        assert!(!name.contains('\n') || node.alt.is_some() || node.aria.label.is_some());
        if let Some(b) = places.bounds(id) {
            assert!([b.x, b.y, b.width, b.height].iter().all(|v| v.is_finite()));
        }
        assert!(places.text(id).is_none() || node.children.is_empty());
    }
}

/// Why `fragments` got no pieces.
enum Stop {
    Enough,
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Self {
        Self::Failed(e)
    }
}

/// Breaks a tree that composes, but for its fields, into areas inside a
/// larger one for its `fixed` boxes, and paints and hit tests each, plain and
/// tagged. Few areas, so a runaway height stops quickly; nothing else may
/// fail. Gives whether any point had an element.
fn fragments(tree: &Tree, r: &Resources, options: &ComposeOptions) -> bool {
    const AREAS: usize = 16;
    let (w, h) = (options.width * 0.95, options.height * 0.8);
    let sheet = Rect::new(w - options.width, -h / 10.0, options.width, options.height);
    let media = Media::new(w, h).color_scheme(options.color_scheme);
    let styles = compute(tree, &r.theme, options.base, media).expect("it composes");
    // Every image is the one picture.
    let size = |_: usize, _: &_| Ok((2.0, 2.0));
    let text = |name: &str, n: usize, area: Option<usize>| Ok(format!("{name} {n} {area:?}"));
    let layout_options = LayoutOptions::new(w, h)
        .image_size(&size)
        .fields(&text)
        .fixed_area(sheet);
    let page = layout(tree, &styles, &r.fonts, &layout_options).expect("it composes");
    let mut asked = 0;
    let cut = fragment(&page, h, |number, _side| {
        assert_eq!(number, asked, "each piece is asked for once, in order");
        asked += 1;
        if number < AREAS {
            Ok(())
        } else {
            Err(Stop::Enough)
        }
    });
    let pieces = match cut {
        Ok(pieces) => pieces,
        Err(Stop::Enough) => return false,
        Err(Stop::Failed(e)) => {
            assert!(e.message().starts_with("content too tall"), "{e}");
            return false;
        }
    };
    assert_eq!(pieces.len(), asked);
    let paths = node_paths(tree);
    let cancel = CancelToken::new();
    let sizes = ImageSizes {
        sizes: (0..=paths.len()).map(|i| (i, (2.0, 2.0))).collect(),
        named: [("a".to_owned(), paths.len())].into(),
    };
    let (mut plain, mut tagged) = (Registry::new(), Registry::new());
    let meaning = AccessTree::new(tree, &page.styles);
    let mut any = false;
    for (i, mut root) in pieces.into_iter().enumerate() {
        let fixed = layout_fixed(tree, &styles, &r.fonts, &layout_options, &page, i);
        root.children.extend(fixed.expect("they were laid out"));
        let one = paint(&page.styles, &root, &sizes, &mut plain, &cancel);
        let tags = Tags::new(&meaning, &Same, i == 0);
        let two = paint_tagged(&page.styles, &root, &sizes, &mut tagged, &cancel, tags);
        assert_eq!(one.is_ok(), two.is_ok(), "tags decide what paints");
        any |= hits(&page.styles, &root, &paths);
        access(&meaning, &page.styles, &root);
    }
    any
}

/// The files of a frame: whatever they are given, the writers write one or
/// fail cleanly.
fn files(frame: &Frame, pick: usize) {
    if pick % 2 == 0 {
        if let Err(e) = frame.to_svg() {
            let _ = e.to_string();
        }
    } else {
        // Pixels, at a size the renderer is quick at.
        let options = ImageOptions::new().scale(0.25).format(ImageFormat::Rgba);
        if let Err(e) = frame.to_image(&options) {
            let _ = e.to_string();
        }
    }
}

fuzz_target!(|data: &[u8]| {
    SHARE.input();
    let Ok(tree) = read(data) else {
        return;
    };
    SHARE.reached(Stage::Read);
    // Each input composes at one size and to one file, which its bytes pick:
    // more inputs, rather than one input every way.
    let pick = data.iter().fold(7usize, |a, b| {
        a.wrapping_mul(31).wrapping_add(usize::from(*b))
    });
    let (w, h, base) = [
        (400.0, 300.0, Base::Tailwind),
        (400.0, 300.0, Base::Browser),
        (300.0, 200.0, Base::Tailwind),
        (1.0, 1.0, Base::Browser),
    ][pick % 4];
    let scheme = [ColorScheme::Light, ColorScheme::Dark][pick / 4 % 2];
    RESOURCES.with(|r| {
        let options = ComposeOptions::new((w, h)).base(base).color_scheme(scheme);
        // `validate` finds first what composing stops at; when it finds
        // nothing, nothing stops it.
        let found = validate(&tree, r, &options);
        if found.is_empty() {
            SHARE.reached(Stage::LaidOut);
        }
        match compose(&tree, r, &options) {
            Err(e) => {
                let first = found.first().map(ToString::to_string);
                assert_eq!(Some(e.to_string()), first);
                // Only fields are in the way: the layout crate fills them.
                if found.iter().all(|d| d.message.starts_with("field ")) {
                    SHARE.reached(Stage::LaidOut);
                    SHARE.reached(Stage::Rendered);
                    if fragments(&tree, r, &options) {
                        SHARE.reached(Stage::Hit);
                    }
                }
            }
            Ok(frame) => {
                assert!(found.is_empty(), "composed, but {}", found[0]);
                SHARE.reached(Stage::Rendered);
                let page = frame.layout();
                let whole = hits(&page.styles, &page.root, frame.paths());
                let pieces = fragments(&tree, r, &options);
                if whole || pieces {
                    SHARE.reached(Stage::Hit);
                }
                files(&frame, pick / 8);
            }
        }
        if pick / 16 % 8 == 0 {
            // A cancelled call says so, whatever else is wrong.
            let token = CancelToken::new();
            token.cancel();
            let e = compose(&tree, r, &options.cancel(token)).err();
            assert_eq!(e.map(|e| e.code()), Some(ErrorCode::Cancelled));
        }
    });
});
