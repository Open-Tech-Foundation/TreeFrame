<div align="center">

# otf-treeframe-nodes

***The input tree for TreeFrame: nodes, paths, limits, errors and a strict JSON reader***

[crates.io](https://crates.io/crates/otf-treeframe-nodes) | [Docs](https://docs.rs/otf-treeframe-nodes) | [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> The contract that callers build, from JSON or in Rust. It changes rarely, and
> depends on no other crate.

> [!TIP]
> **Want images, SVG or a frame to show?** Use [`otf-treeframe`](https://crates.io/crates/otf-treeframe):
> it runs this crate and the others in one call.

## Use it

```rust
use otf_treeframe_nodes::{Dir, Element, Node, Tag, Tree};

// HTML's `dir` and `lang`, on any element: inherited, and the root's
// `lang` is the document's language.
let tree = Tree::from_json(br#"{"type": "div", "dir": "rtl", "lang": "he",
    "children": [{"type": "p", "dir": "auto"}]}"#)?;
assert_eq!(tree.lang(), Some("he"));
let built = Element::new(Tag::Div)
    .dir(Dir::Rtl)
    .lang("he")
    .child(Element::new(Tag::P).dir(Dir::Auto));
assert_eq!(tree.root(), &Node::Element(built));
# Ok::<(), otf_treeframe_nodes::Error>(())
```

## Install

```sh
cargo add otf-treeframe-nodes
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
