//! TreeFrame painting: from a laid-out page to a 2D-Engine
//! [`Scene`], and nothing after it.
//!
//! [`paint`] draws one page of `otf-treeframe-layout`'s boxes, text and images
//! in CSS's painting order. A scene names fonts and images by handle:
//! [`Registry`] says which faces and images those are, and the pages of a
//! document share one. Give the scene, the fonts and the images to any
//! 2D-Engine renderer; `otf-treeframe` does so for PDF, SVG and raster images.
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
//! # Tagged content
//!
//! [`paint_tagged`] draws the same and marks each piece of content with the
//! element it belongs to in a [`structure::Structure`], for tagged PDF.
#![forbid(unsafe_code)]

mod hit;
mod paint;
pub mod structure;
mod walk;

pub use otf_2d_engine_scene::Scene;

pub use crate::hit::{Hit, element_at};
pub use crate::paint::{ImageSizes, Registry, Tags, paint, paint_tagged};

// The README's example runs as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
