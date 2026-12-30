<div align="center">

# otf-treeframe-style

***From a tree to computed styles: base styles, CSS `style` objects and Tailwind classes***

[crates.io](https://crates.io/crates/otf-treeframe-style) | [Docs](https://docs.rs/otf-treeframe-style) | [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> Each node gets one computed style: its tag's defaults, then its Tailwind
> classes, then its `style` object.

> [!TIP]
> **Want images, SVG or a frame to show?** Use [`otf-treeframe`](https://crates.io/crates/otf-treeframe):
> it runs this crate and the others in one call.

## Use it

```rust
use otf_treeframe_style::{Base, Length, Media, Theme, compute};
use otf_treeframe_nodes::Tree;

fn main() -> Result<(), otf_treeframe_nodes::Error> {
    let tree = Tree::from_json(br#"{"type": "h1", "style": {"padding": 32}}"#)?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(794.0, 1123.0))?;
    let h1 = styles.get(0).unwrap();
    assert_eq!(h1.padding_top, Length::Px(32.0));
    assert_eq!(h1.font_size, Length::Px(32.0)); // 2em, as in a browser
    Ok(())
}
```

`Base::Browser` gives tags the HTML spec's built-in styles; `Base::Tailwind`
adds Tailwind's preflight. The `tailwind` feature (on by default) adds
`className`: Tailwind 4.3.5's classes, checked against a fixture of the CSS
Tailwind generates, and its default theme. Anything unsupported is an error,
never dropped.

## Install

```sh
cargo add otf-treeframe-style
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
