//! TreeFrame painting: from a laid-out page to a 2D-Engine
//! [`Scene`], and nothing after it.
//!
//! [`paint`] draws one page of `otf-treeframe-layout`'s boxes, text and images
//! in CSS's painting order. A scene names fonts and images by handle:
//! [`Registry`] says which faces and images those are, and the pages of a
//! document share one. Give the scene, the fonts and the images to any
//! 2D-Engine renderer; `otf-treeframe` does so for SVG and raster images.
//!
//! This crate has no output format, no renderer and no image decoder. It
//! takes images as their sizes alone ([`ImageSizes`]).
//!
//! ```
//! use otf_treeframe_layout::{Fonts, LayoutOptions, layout};
//! use otf_treeframe_paint::{ImageSizes, Registry, paint};
//! use otf_treeframe_style::{Base, Media, Theme, compute};
//! use otf_treeframe_nodes::{CancelToken, Tree};
//!
//! let tree = Tree::from_json(br#"{"type": "div", "style":
//!     {"height": 40, "borderRadius": 8, "backgroundColor": "teal"}}"#)?;
//! let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
//! let page = layout(&tree, &styles, &Fonts::new(), &LayoutOptions::new(200.0, 100.0))?;
//!
//! let mut registry = Registry::new();
//! let scene = paint(
//!     &page.styles,
//!     &page.root,
//!     &ImageSizes::default(),
//!     &mut registry,
//!     &CancelToken::new(),
//! )?;
//! assert!(!scene.is_empty());
//! assert!(registry.fonts().is_empty(), "no text, no fonts");
//! # Ok::<(), otf_treeframe_nodes::Error>(())
//! ```
//!
//! # The element at a point
//!
//! [`element_at`] gives the topmost element under a point of the same page,
//! for pointers. It goes through the page as painting does.
//!
//! # What a page means
//!
//! [`AccessTree`] says what a tree means to assistive technology: roles, names
//! and states, in reading order, before layout. [`Places`] says where its
//! nodes are on a page, from the same walk.
//!
//! [`paint_tagged`] draws as [`paint`] does and marks each piece of content
//! with the tag a [`Tagger`] gives its node, for tagged PDF.
#![forbid(unsafe_code)]

mod access;
mod hit;
mod paint;
mod places;
mod walk;

pub use otf_2d_engine_scene::{ContentTag, EncodeError, Scene, SceneBuilder};
pub use otf_treeframe_nodes::Role;

pub use crate::access::{AccessId, AccessNode, AccessTree, Step};
pub use crate::hit::{Hit, element_at};
pub use crate::paint::{ImageSizes, Registry, Tagger, Tags, paint, paint_tagged};
pub use crate::places::Places;

// The README's example runs as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
