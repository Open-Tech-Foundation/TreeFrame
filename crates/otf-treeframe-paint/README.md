<div align="center">

# otf-treeframe-paint

***From laid-out boxes to a 2D scene, in CSS's painting order***

[crates.io](https://crates.io/crates/otf-treeframe-paint) | [Docs](https://docs.rs/otf-treeframe-paint) | [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> A laid-out tree in, a [2D-Engine](https://crates.io/crates/otf-2d-engine-scene)
> scene out, with the fonts and images it draws. No renderer, no file format.

> [!TIP]
> **Want images, SVG or a frame to show?** Use [`otf-treeframe`](https://crates.io/crates/otf-treeframe):
> it runs this crate and the others in one call.

## Use it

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

## Install

```sh
cargo add otf-treeframe-paint
```

Requires Rust 1.98.1+ and a modern CPU: x86-64-v3 (with AVX2) or 64-bit ARM
([which ones](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/README.md#requirements)).

## Part of TreeFrame

| Crate | Role |
| --- | --- |
| [`otf-treeframe`](https://crates.io/crates/otf-treeframe) | **Start here.** `compose`, `Document`, `validate`, image and SVG output |
| [`otf-treeframe-paint`](https://crates.io/crates/otf-treeframe-paint) | Laid-out boxes to a 2D-Engine scene, the element at a point, the accessibility tree; no renderer |
| [`otf-treeframe-layout`](https://crates.io/crates/otf-treeframe-layout) | The box tree, layout and fragmentation |
| [`otf-treeframe-style`](https://crates.io/crates/otf-treeframe-style) | Base styles, `style` objects and Tailwind classes to computed styles |
| [`otf-treeframe-nodes`](https://crates.io/crates/otf-treeframe-nodes) | The input tree: node types, the JSON reader, limits and errors |

> [!NOTE]
> **Pre-1.0.** The API can change between minor versions; see the
> [changelog](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/CHANGELOG.md).

## License

Apache-2.0 — see [LICENSE](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/LICENSE).
