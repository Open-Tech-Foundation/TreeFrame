<div align="center">

# otf-treeframe-layout

***Block, inline, flex, grid and table layout of a styled tree, with real text shaping***

[crates.io](https://crates.io/crates/otf-treeframe-layout) | [Docs](https://docs.rs/otf-treeframe-layout) | [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> A styled tree and fonts in, boxes and shaped text in their places out, where a
> browser would put them.

> [!TIP]
> **Want images, SVG or a frame to show?** Use [`otf-treeframe`](https://crates.io/crates/otf-treeframe):
> it runs this crate and the others in one call.

## Use it

```rust,no_run
use otf_treeframe_layout::{Fonts, LayoutOptions, layout};
use otf_treeframe_style::{Base, Media, Theme, compute};
use otf_treeframe_nodes::Tree;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fonts = Fonts::new();
    fonts.add(std::fs::read("Inter.ttf")?)?;
    let tree = Tree::from_json(br##"{"type": "div", "style": {"display": "flex", "gap": 16},
        "children": [{"type": "p", "style": {"flexGrow": 1},
                      "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(600.0, 400.0))?;
    let page = layout(&tree, &styles, &fonts, &LayoutOptions::new(600.0, 400.0))?;
    // The page box holds the root's fragment, with its children inside.
    println!("{:?}", page.root.children[0].rect);
    Ok(())
}
```

Block flow with collapsing margins, inline text set by
[otf-fonts](https://crates.io/crates/otf-fonts)' rich-text layout (inline
boxes, inline blocks and images on the line), flexbox, grid, tables, and
`relative`, `absolute` and `fixed` positioning, with list
markers and either `box-sizing`, in either direction (`dir`).

`fragment` cuts the flow into pieces of a given height: between lines
(orphans and widows), table rows and blocks, with `break-*`, and `thead` and
`tfoot` repeated. It tells you which side (left or right) a break asks for,
and you say when there are too many. `layout_fixed` gives the `fixed` boxes
for each piece, and `LayoutOptions::fields` the text of the tree's fields,
such as page numbers. Pages themselves are
[Typeset](https://github.com/Open-Tech-Foundation/Typeset)'s.

## Install

```sh
cargo add otf-treeframe-layout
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
