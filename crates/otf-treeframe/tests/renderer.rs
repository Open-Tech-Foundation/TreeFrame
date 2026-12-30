//! A kept `Renderer` gives the images `Frame::to_image` gives.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe::{
    CancelToken, ComposeOptions, ErrorCode, Frame, ImageFormat, ImageOptions, Renderer, Resources,
    Tree, compose,
};

mod documents;

const WORDS: &str = r##"{"type": "p", "style": {"fontSize": 20, "color": "#123456"},
    "children": [{"type": "#text", "text": "The same words in two fonts, 0123"}]}"##;

const SCALES: [f32; 2] = [1.0, 1.5];

fn frame(json: &str, resources: &Resources) -> Frame {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    compose(&tree, resources, &ComposeOptions::new((320.0, 90.0))).unwrap()
}

fn raw() -> ImageOptions {
    ImageOptions::new().format(ImageFormat::Rgba)
}

/// Every golden document at two scales, forwards and then backwards, so each
/// follows others and meets its own letters again.
#[test]
fn a_kept_renderer_gives_the_images_of_a_new_one() {
    let resources = documents::resources();
    let images: Vec<_> = documents::cases()
        .into_iter()
        .map(|(name, json, width, height, look)| {
            let tree = Tree::from_json(json.as_bytes()).unwrap();
            let options = ComposeOptions::new((width, height))
                .base(look.0)
                .color_scheme(look.1);
            let frame = compose(&tree, &resources, &options).unwrap();
            let alone = SCALES.map(|scale| frame.to_image(&raw().scale(scale)).unwrap());
            (name, frame, alone)
        })
        .collect();
    let mut renderer = Renderer::new();
    for (name, frame, alone) in images.iter().chain(images.iter().rev()) {
        for (scale, alone) in SCALES.into_iter().zip(alone) {
            let kept = renderer.to_image(frame, &raw().scale(scale)).unwrap();
            assert!(kept == *alone, "{name} at {scale}");
        }
    }
}

/// Fonts whose handles are the same number in each frame are told apart.
#[test]
fn a_kept_renderer_tells_fonts_apart() {
    let (cantarell, bundled) = (documents::resources(), Resources::new());
    let frames = [frame(WORDS, &cantarell), frame(WORDS, &bundled)];
    let alone = frames.each_ref().map(|f| f.to_image(&raw()).unwrap());
    assert!(alone[0] != alone[1], "two fonts");
    let mut renderer = Renderer::new();
    for _ in 0..2 {
        for (frame, alone) in frames.iter().zip(&alone) {
            assert!(renderer.to_image(frame, &raw()).unwrap() == *alone);
        }
    }
}

#[test]
fn a_renderer_is_usable_after_an_error() {
    let resources = documents::resources();
    let good = frame(WORDS, &resources);
    let alone = good.to_png().unwrap();
    let mut renderer = Renderer::new();

    let e = renderer
        .to_image(&good, &raw().scale(f32::NAN))
        .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(renderer.to_image(&good, &ImageOptions::new()).unwrap() == alone);

    // Refused by 2D-Engine: a shadow from so far away needs too large a layer.
    let far = format!(
        r#"{{"type": "div", "style": {{"filter": "drop-shadow(90000px 0 2px red)",
            "marginLeft": -90000, "width": 320}}, "children": [{WORDS}]}}"#
    );
    let e = renderer
        .to_image(&frame(&far, &resources), &raw())
        .unwrap_err();
    assert!(e.to_string().contains("rendering"), "{e}");
    assert!(renderer.to_image(&good, &ImageOptions::new()).unwrap() == alone);
}

#[test]
fn a_cancelled_frame_is_not_drawn_by_a_kept_renderer() {
    let tree = Tree::from_json(WORDS.as_bytes()).unwrap();
    let cancel = CancelToken::new();
    let options = ComposeOptions::new((320.0, 90.0)).cancel(cancel.clone());
    let frame = compose(&tree, &documents::resources(), &options).unwrap();
    cancel.cancel();
    let e = Renderer::new().to_image(&frame, &raw()).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Cancelled);
}

#[test]
fn a_renderer_can_move_to_another_thread() {
    fn moves<T: Send + 'static>() {}
    moves::<Renderer>();
}
