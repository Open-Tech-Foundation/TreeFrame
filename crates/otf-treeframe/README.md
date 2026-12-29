# otf-treeframe

Lay out and paint a tree of HTML-like tags, styled with CSS properties or Tailwind classes, into a 2D scene, an image or SVG. Pure Rust, no unsafe, built for untrusted input.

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
  names, states, reading order), and where each part is.
- `element_at(x, y)`: the topmost element there, as browsers'
  `document.elementFromPoint` gives it;
- `to_png()` and `to_image(options)`: PNG, JPEG, WebP or AVIF, or raw RGBA;
- `to_svg()`: an SVG 1.1 document, text as outlines and images inline.

A `Document` keeps a tree that changes: `apply` takes a list of changes, each node
keeps its identity, and `compose` gives the frame a new tree would.

What is not supported is an error that names the node, never dropped;
`validate` lists every problem in a tree at once
([what is supported](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SUPPORTED.md)).

Tags start from a base stylesheet: `Base::Browser` (the default) is plain
HTML, with large bold headings, margins, list markers and blue links;
`Base::Tailwind` adds Tailwind's preflight. `style` objects set CSS
properties over it. The `tailwind` feature, on by default, adds `className`;
without it a `className` is an error.

TreeFrame never reads system fonts, and the fonts you add always win. The
default `bundled-fonts` feature compiles in Noto Sans and symbol subsets
(SIL Open Font License 1.1; ship its text, in `otf-fonts-bundled`'s
`fonts/OFL.txt`, with your binary), which set text only when you add no
font and draw the characters yours lack.

For pages, headers and footers, page numbers and PDF, use
[Typeset](https://github.com/Open-Tech-Foundation/Typeset), which builds on this.

Part of [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
