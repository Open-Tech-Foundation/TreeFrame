<div align="center">

# otf-treeframe

***Lay out and paint a tree of HTML-like tags into a 2D scene, an image or SVG***

[crates.io](https://crates.io/crates/otf-treeframe) | [Docs](https://docs.rs/otf-treeframe) | [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> Tags styled with CSS properties or Tailwind classes, laid out the way a browser
> would. Pure Rust, no `unsafe`, built for untrusted input.

## Use it

```rust,no_run
use otf_treeframe::{Base, ComposeOptions, Resources, Tree, compose};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;

    let card = Tree::from_json(br##"{"type": "div",
        "className": "flex h-full flex-col justify-between bg-indigo-600 p-16 text-white",
        "children": [{"type": "h1", "className": "text-7xl font-bold",
                      "children": [{"type": "#text", "text": "Hello, TreeFrame"}]}]}"##)?;

    // Tailwind's classes are written for its own resets.
    let options = ComposeOptions::new((1200.0, 630.0)).base(Base::Tailwind);
    let frame = compose(&card, &resources, &options)?;
    std::fs::write("card.png", frame.to_png()?)?; // or frame.to_svg()?, or frame.scene()
    let hit = frame.element_at(600.0, 300.0); // which element is under the pointer
    assert!(hit.is_some());
    Ok(())
}
```

`compose` lays the tree out in one size and paints it. The `Frame` it returns
has every output:

- `layout()`: each box with its element, position and size;
- `scene()`, `fonts()` and `images()`: a [2D-Engine](https://crates.io/crates/otf-2d-engine-scene)
  scene and what its handles name, for a renderer of your own;
- `access()` and `places()`: what the frame means to a screen reader (roles,
  names, states, reading order), and where each part is;
- `element_at(x, y)`: the topmost element there, as browsers'
  `document.elementFromPoint` gives it;
- `to_png()` and `to_image(options)`: PNG, JPEG, WebP or AVIF, or raw RGBA;
  for many images, keep a `Renderer`: it gives the same ones, faster after the
  first;
- `to_svg()`: an SVG 1.1 document, text as outlines and images inline.

### A tree that changes

A `Document` keeps a tree for an interface or a preview. `apply` makes a list
of changes, all or none; each node keeps its identity; and `compose` gives the
frame a new tree would, laying out only the text that changed:

```rust
use otf_treeframe::{Change, ComposeOptions, Document, Resources, Tree};

let mut document = Document::new(Tree::from_json(br##"{"type": "div", "children": [
    {"type": "div", "id": "save", "role": "button", "style": {"width": 80, "height": 24},
     "children": [{"type": "#text", "text": "Save"}]}]}"##)?);
let save = document.find("save").unwrap();
document.apply(vec![
    Change::text(document.children(save)[0], "Saved"),
    Change::attribute(save, "aria-disabled", "true"),
])?;

let frame = document.compose(&Resources::new(), &ComposeOptions::new((200.0, 100.0)))?;
let hit = frame.element_at(10.0, 10.0).unwrap();
assert_eq!(frame.node_id(hit.node), Some(save));
# Ok::<(), otf_treeframe::Error>(())
```

### What is supported

What is not supported is an error that names the node, never dropped;
`validate` lists every problem in a tree at once
([what is supported](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SUPPORTED.md)).

Tags start from a base stylesheet: `Base::Browser` (the default) is plain
HTML, with large bold headings, margins, list markers and blue links;
`Base::Tailwind` adds Tailwind's preflight. `style` objects set CSS
properties over it. The `tailwind` feature, on by default, adds `className`;
without it a `className` is an error.

### Fonts

TreeFrame never reads system fonts, and the fonts you add always win. The
default `bundled-fonts` feature compiles in Noto Sans and symbol subsets
(SIL Open Font License 1.1; ship its text, in `otf-fonts-bundled`'s
`fonts/OFL.txt`, with your binary), which set text only when you add no
font and draw the characters yours lack.

For pages, headers and footers, page numbers and PDF, use
[Typeset](https://github.com/Open-Tech-Foundation/Typeset), which builds on this.

## Install

```sh
cargo add otf-treeframe
```

Requires Rust 1.98.1+ and a modern CPU: x86-64-v3 (with AVX2) or 64-bit ARM
([which ones](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/README.md#requirements)).

All features are on by default:

| Feature | Adds |
| --- | --- |
| `tailwind` | Tailwind's classes in `className`, and its default theme; without it a `className` is an error |
| `raster` | PNG, JPEG, WebP and AVIF output and images in the tree, through [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu) and [otf-pixels](https://crates.io/crates/otf-pixels) |
| `svg` | SVG output, through [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg) |
| `bundled-fonts` | Noto Sans and symbols compiled in, for text your fonts lack |

Without any feature, `compose` still gives the layout, the 2D-Engine scene,
hit-testing and the accessibility tree.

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
