# otf-treeframe-layout

TreeFrame layout: the box tree, and block, inline, flex, grid and table layout of styled trees with real text shaping.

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

Part of [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
