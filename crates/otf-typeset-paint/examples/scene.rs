//! A scene from a tree with only the tree, style, layout and paint crates:
//! no output format and no renderer.
//!
//! `cargo run -p otf-typeset-paint --example scene`

use otf_typeset_layout::{Fonts, LayoutOptions, layout};
use otf_typeset_paint::{ImageSizes, Registry, paint};
use otf_typeset_style::{Base, Media, Theme, compute};
use otf_typeset_tree::{CancelToken, Error, Tree};

const TOOLBAR: &[u8] = br##"{"type": "nav", "style": {"display": "flex", "gap": 8, "padding": 8,
    "backgroundColor": "#e2e8f0"}, "children": [
  {"type": "div", "id": "back", "style": {"width": 32, "height": 32, "borderRadius": 16,
    "backgroundColor": "white"}},
  {"type": "div", "id": "address", "style": {"flexGrow": 1, "padding": "6px 12px",
    "borderRadius": 16, "backgroundColor": "white", "boxShadow": "0 1px 2px #0003"},
    "children": [{"type": "#text", "text": "https://opentechf.org"}]}]}"##;

fn main() -> Result<(), Error> {
    let (width, height) = (640.0, 48.0);
    // The fonts compiled into otf-typeset-layout (`bundled-fonts`).
    let fonts = Fonts::new();
    let tree = Tree::from_json(TOOLBAR)?;
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Browser,
        Media::new(width, height),
    )?;
    let page = layout(&tree, &styles, &fonts, &LayoutOptions::new(width, height))?;

    let mut registry = Registry::new();
    let scene = paint(
        &page.styles,
        &page.root,
        &ImageSizes::default(),
        &mut registry,
        &CancelToken::new(),
    )?;
    // For a renderer: `scene`, and the fonts its glyph runs name.
    println!(
        "{} × {} px: {} drawing commands, {} font(s)",
        page.width,
        page.height,
        scene.tags().len(),
        registry.fonts().len(),
    );
    Ok(())
}
