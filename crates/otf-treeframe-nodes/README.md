# otf-treeframe-nodes

The input tree for TreeFrame: node types, node paths, limits, errors and a strict JSON reader. It is the contract that ES-Runtime and Rust callers build, and it changes rarely.

Part of [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.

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
