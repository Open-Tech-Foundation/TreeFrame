//! The input tree for TreeFrame: the contract that ES-Runtime and Rust callers
//! build.
//!
//! A tree has four kinds of [`Node`]: containers ([`Element`]), [`Text`],
//! images ([`Image`]) and inline SVG ([`Vector`]). A container's [`Tag`] only
//! picks its default styles; Tailwind classes and a `style` object, kept
//! here as written, do the rest in `otf-treeframe-style`.
//!
//! Build a tree in Rust, or read it from JSON with TreeFrame's own small reader.
//! Either way, [`Tree`] checks it against the rules and the [`Limits`] and
//! names the node at fault:
//!
//! ```
//! use otf_treeframe_nodes::{Element, Node, Tag, Tree};
//!
//! let tree = Tree::from_json(br##"{
//!     "type": "div", "className": "flex gap-4 p-6", "id": "totals",
//!     "children": [
//!         { "type": "#text", "text": "Total" },
//!         { "type": "a", "href": "#totals", "children": [{ "type": "#text", "text": "42" }] }
//!     ]
//! }"##)?;
//! assert_eq!(tree.root().id(), Some("totals"));
//!
//! let built = Tree::new(
//!     Element::new(Tag::Div)
//!         .class_name("flex gap-4 p-6")
//!         .child(Node::text("Total"))
//!         .into(),
//! )?;
//! assert_eq!(built.root().name(), "div");
//!
//! let error = Tree::from_json(br#"{ "type": "div", "children": [{ "type": "form" }] }"#)
//!     .unwrap_err();
//! assert!(error
//!     .to_string()
//!     .starts_with(r#"ERR_TREEFRAME_UNSUPPORTED: tag "form" at div > form[1]. Hint: "#));
//! assert_eq!(error.subject(), Some("form"));
//! assert!(error.hint().is_some_and(|h| h.contains("not interactive")));
//! # Ok::<(), otf_treeframe_nodes::Error>(())
//! ```
//!
//! A [`LiveTree`] keeps a tree that changes: its nodes have an identity, a
//! [`NodeId`], that every [`Change`] leaves as it is.
//!
//! # JSON
//!
//! A node is an object with a `type` and the properties that type takes;
//! anything else is an error, never ignored.
//!
//! | `type` | Properties |
//! |---|---|
//! | a [`Tag`] (`div`, `p`, `td`, …) | `className`, `style`, `id`, `children`; `a` also `href`; `th` and `td` also `colSpan` and `rowSpan` |
//! | `#text` | `text` |
//! | a name of the caller's [`Fields`] | none |
//! | `img` | `src` (a key into the render options' images), `className`, `style`, `id` |
//! | `svg` | `viewBox`, `width`, `height`, `xmlns`, paint, `className`, `style`, `id`, `children` (shapes) |
//! | `path`, `rect`, `circle`, `line`, `polyline`, `polygon`, `g` (in `svg` only) | their geometry, paint; `g` also `children` |
//!
//! Paint is `fill`, `stroke`, `strokeWidth`, `strokeLinecap` and
//! `strokeLinejoin`, each also accepted in its SVG spelling (`stroke-width`).
//! SVG numbers may be JSON numbers or numeric strings, as JSX writes them.
//! Every element, `img` and `svg` also takes `dir`, `lang`, one [`Role`] as
//! `role`, and the `aria-*` attributes of [`Aria`], whose `true` and `false`
//! may be strings or booleans.
//! `style` values are numbers or strings. Links are `https://` URLs or `#id`.
#![forbid(unsafe_code)]

mod aria;
mod cancel;
mod convert;
mod error;
mod fields;
pub mod gaps;
mod json;
mod limits;
mod live;
mod node;
mod path;
mod schema;
mod validate;

pub use aria::{Aria, Current, Role, RowGroup, Toggle};
pub use cancel::CancelToken;
pub use error::{Error, ErrorCode};
pub use fields::Fields;
pub use limits::{Limit, Limits, MAX_DEPTH_CEILING};
pub use live::{Change, LiveTree, NodeId};
pub use node::{
    Dir, Element, HeaderScope, Href, Image, ImageSource, LineCap, LineJoin, Node, Paint, Props,
    Shape, ShapeKind, StyleValue, Tag, Text, Vector, ViewBox, is_language_tag,
};
pub use path::{NodePath, Segment};
pub use schema::{SHAPE_NAMES, json_schema};

/// A checked tree: every rule and limit holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    root: Node,
}

impl Tree {
    /// Checks a tree built in Rust, under the default [`Limits`].
    pub fn new(root: Node) -> Result<Self, Error> {
        Self::with_limits(root, &Limits::default())
    }

    /// Checks a tree built in Rust, under `limits`.
    pub fn with_limits(root: Node, limits: &Limits) -> Result<Self, Error> {
        validate::validate(&root, limits)?;
        Ok(Self { root })
    }

    /// Reads and checks a tree from JSON (UTF-8), under the default
    /// [`Limits`].
    pub fn from_json(input: &[u8]) -> Result<Self, Error> {
        Self::from_json_with_limits(input, &Limits::default())
    }

    /// Reads and checks a tree from JSON (UTF-8), under `limits`.
    pub fn from_json_with_limits(input: &[u8], limits: &Limits) -> Result<Self, Error> {
        Self::from_json_with(input, limits, &Fields::default())
    }

    /// As [`from_json_with_limits`](Self::from_json_with_limits), and reads a
    /// `type` that is one of `fields` as a [`Text::Field`]. It takes no other
    /// property.
    pub fn from_json_with(input: &[u8], limits: &Limits, fields: &Fields) -> Result<Self, Error> {
        let value = json::parse(input, limits)?;
        let root = convert::root(value, fields)?;
        Self::with_limits(root, limits)
    }

    /// The root node.
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// The document's language: the root's `lang` (a PDF's `/Lang`).
    pub fn lang(&self) -> Option<&str> {
        self.root.props().and_then(|props| props.lang.as_deref())
    }

    /// The root node, giving up the tree.
    pub fn into_root(self) -> Node {
        self.root
    }
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
