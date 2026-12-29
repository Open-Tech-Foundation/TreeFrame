# otf-treeframe-paint

TreeFrame painting: from a laid-out page to a [2D-Engine](https://crates.io/crates/otf-2d-engine-scene) scene, in CSS's painting order, with the fonts and images it draws.

```rust
use otf_treeframe_layout::{Fonts, LayoutOptions, layout};
use otf_treeframe_paint::{ImageSizes, Registry, paint};
use otf_treeframe_style::{Base, Media, Theme, compute};
use otf_treeframe_nodes::{CancelToken, Tree};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tree = Tree::from_json(br#"{"type": "div", "style":
        {"height": 40, "borderRadius": 8, "backgroundColor": "teal"}}"#)?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
    let page = layout(&tree, &styles, &Fonts::new(), &LayoutOptions::new(200.0, 100.0))?;

    // The handles of the scene's fonts and images; pages can share it.
    let mut registry = Registry::new();
    let scene = paint(
        &page.styles,
        &page.root,
        &ImageSizes::default(),
        &mut registry,
        &CancelToken::new(),
    )?;
    assert!(!scene.is_empty());
    Ok(())
}
```

Use it to draw a laid-out tree with a renderer of your own. For SVG and image
files use [otf-treeframe](https://crates.io/crates/otf-treeframe), which
paints with this crate.

- **Drawing:** backgrounds, borders, shadows, gradients, masks, blend modes,
  transforms, clips, text with its decorations, images and inline SVG, with
  stacking contexts and `z-index`.
- **Pointers:** `element_at` gives the topmost element at a point of a page
  and its path in the tree, as `document.elementFromPoint` does in browsers.
- **Images** come in as sizes alone: decoding them is yours.
- **Accessibility:** `AccessTree` says what a tree means (roles, names, states,
  reading order), before layout; `Places` where its nodes are on a page and
  what their text reads.
- **Tagged content:** `paint_tagged` marks text and images with the tags you
  give the nodes of an `AccessTree`, for tagged PDF.
- **No output format:** the crate depends on no PDF or SVG writer, renderer
  or image decoder.

Part of [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
