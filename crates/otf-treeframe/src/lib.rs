//! Lays out and paints a tree of HTML-like tags, styled with CSS properties
//! or Tailwind classes, into a 2D scene, an image or SVG.
//!
//! A [`Tree`] comes from JSON or is built in Rust. [`Resources`] holds what it
//! draws with: fonts, images by key, and the theme. [`compose`] lays the tree
//! out in the size [`ComposeOptions`] gives and paints it, and the [`Frame`]
//! it returns has every output: the boxes, the 2D-Engine scene, the element at
//! a point, and the frame as an image or SVG.
//!
//! ```
//! # #[cfg(all(feature = "raster", feature = "svg"))] {
//! use otf_treeframe::{ComposeOptions, Resources, Tree, compose};
//!
//! let tree = Tree::from_json(br##"{"type": "div",
//!     "style": {"display": "flex", "height": "100%", "alignItems": "center",
//!               "justifyContent": "center", "backgroundColor": "#0f172b"},
//!     "children": [{"type": "h1", "style": {"fontSize": 24, "color": "white"},
//!         "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;
//! let frame = compose(&tree, &Resources::new(), &ComposeOptions::new((240.0, 120.0)))?;
//! let png = frame.to_png()?;
//! let svg = frame.to_svg()?;
//! let hit = frame.element_at(120.0, 60.0).map(|hit| hit.path.to_string());
//! assert_eq!(hit.as_deref(), Some("div > h1[1]"));
//! # assert!(png.starts_with(b"\x89PNG") && svg.contains("<svg"));
//! # }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is not supported is an `ERR_TREEFRAME_UNSUPPORTED` error that names the
//! node, never dropped. [`validate`] lists every problem at once.
//!
//! # A tree that changes
//!
//! [`compose`] lays a tree out once. A [`Document`] keeps one: it takes
//! [`Change`]s, and its nodes keep their identity from frame to frame.
//!
//! # Styling
//!
//! Tags start from the base styles the options pick: [`Base::Browser`] (the
//! default) is plain HTML, [`Base::Tailwind`] adds Tailwind's preflight.
//! `style` objects set CSS properties over them. With the `tailwind`
//! feature, `className` takes Tailwind's classes, which are written for
//! [`Base::Tailwind`]:
//!
//! ```
//! # #[cfg(all(feature = "tailwind", feature = "raster"))] {
//! use otf_treeframe::{Base, ComposeOptions, Resources, Tree, compose};
//!
//! let tree = Tree::from_json(br##"{"type": "div",
//!     "className": "h-full bg-indigo-600 p-16"}"##)?;
//! let options = ComposeOptions::new((120.0, 63.0)).base(Base::Tailwind);
//! let png = compose(&tree, &Resources::new(), &options)?.to_png()?;
//! # }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Features
//!
#![cfg_attr(
    feature = "raster",
    doc = "- `raster` (default): decoding `img` sources, and [`Frame::to_image`]."
)]
#![cfg_attr(
    not(feature = "raster"),
    doc = "- `raster` (default): decoding `img` sources, and `Frame::to_image`."
)]
#![cfg_attr(feature = "svg", doc = "- `svg` (default): [`Frame::to_svg`].")]
#![cfg_attr(not(feature = "svg"), doc = "- `svg` (default): `Frame::to_svg`.")]
//! - `bundled-fonts` (default): Noto Sans and 235 symbols compiled in
//!   (about 0.9 MB, SIL Open Font License 1.1), after the fonts you add:
//!   they set text when you add none and draw characters yours lack, and
//!   never win over yours. [`Fonts::set_bundled`] turns them off.
//! - `tailwind` (default): Tailwind's classes in `className`, and its
//!   default theme. Without it a `className` is an error.
//!
//! Without them, [`compose`] still gives the boxes, the scene and the element
//! at a point; an `img` is an error without `raster`.
#![forbid(unsafe_code)]

mod document;
mod frame;
#[cfg(feature = "raster")]
mod images;
#[cfg(feature = "raster")]
mod raster;
pub mod reference;
#[cfg(feature = "svg")]
mod svg;
mod validate;

use std::collections::HashMap;
use std::sync::Arc;

use crate::frame::Ids;
use otf_treeframe_layout::{LayoutOptions, TextCache, layout, node_paths};
use otf_treeframe_paint::{ImageSizes, Registry, paint};

pub use otf_2d_engine_color::Color;
pub use otf_2d_engine_scene::Scene;
pub use otf_treeframe_layout::{Face, Fonts, Page, Sides};
pub use otf_treeframe_nodes::{
    Aria, CancelToken, Change, Current, Error, ErrorCode, Limit, Limits, Node, NodeId, Role,
    StyleValue, Toggle, Tree,
};
pub use otf_treeframe_paint::{AccessId, AccessNode, AccessTree, Hit, Places};
pub use otf_treeframe_style::{Base, ColorScheme, Theme};

pub use crate::document::Document;
pub use crate::frame::{DecodedImage, Frame};
#[cfg(feature = "raster")]
pub use crate::raster::{ImageFormat, ImageOptions, Renderer};
#[cfg(feature = "svg")]
pub use crate::svg::SvgOptions;
pub use crate::validate::{Diagnostic, ValidateOptions, validate, validate_json};

/// [`ComposeOptions::max_image_pixels`]'s default: pixels of all images,
/// decoded.
pub(crate) const DEFAULT_MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// `ImageOptions::max_output_pixels`'s default: pixels of a rendered image.
pub(crate) const DEFAULT_MAX_OUTPUT_PIXELS: u64 = 64_000_000;

/// What a tree draws with: fonts, images by key, and the theme.
///
/// Build one and reuse it: fonts are parsed once, when added.
#[derive(Debug, Default)]
pub struct Resources {
    /// The fonts text is set in.
    pub fonts: Fonts,
    /// The theme classes resolve against; Tailwind's default.
    pub theme: Theme,
    images: HashMap<String, Arc<[u8]>>,
}

impl Resources {
    /// No fonts, no images, Tailwind's default theme.
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            theme: Theme::new(),
            images: HashMap::new(),
        }
    }

    /// Adds a font file (TrueType, OpenType or a collection; WOFF and WOFF2
    /// too), giving the number of faces in it.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` if it is not a font.
    pub fn add_font(&mut self, data: impl Into<Arc<[u8]>>) -> Result<usize, Error> {
        self.fonts.add(data)
    }

    /// Adds an encoded image (PNG, JPEG, WebP or AVIF) for `img` elements
    /// whose `src` is `key`. It is decoded when a tree uses it.
    pub fn add_image(&mut self, key: impl Into<String>, data: impl Into<Arc<[u8]>>) {
        self.images.insert(key.into(), data.into());
    }

    #[cfg(feature = "raster")]
    pub(crate) fn image(&self, key: &str) -> Option<&Arc<[u8]>> {
        self.images.get(key)
    }
}

/// How to lay out and paint a tree.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ComposeOptions {
    /// The width the tree is laid out in, in CSS px.
    pub width: f32,
    /// The height, in CSS px. Content taller than it runs on past the bottom.
    pub height: f32,
    /// The most pixels all of a tree's images may decode to. Default
    /// 100 million.
    pub max_image_pixels: u64,
    /// The most steps laying out one paragraph may take, so that no input
    /// keeps a caller waiting ([`otf_treeframe_layout::LayoutOptions`]).
    pub max_text_work: u64,
    /// The styles tags start from. Default [`Base::Browser`].
    pub base: Base,
    /// The colour scheme, CSS's `prefers-color-scheme`: whether `dark:`
    /// classes apply. Nothing else changes, the background included.
    /// Default [`ColorScheme::Light`].
    pub color_scheme: ColorScheme,
    /// Stops the work between nodes and images. Default none.
    pub cancel: Option<CancelToken>,
}

impl ComposeOptions {
    /// An error once the work was cancelled.
    pub(crate) fn go_on(&self) -> Result<(), Error> {
        self.cancel.as_ref().map_or(Ok(()), CancelToken::check)
    }

    /// What stops the work: a token nobody has, if none was given.
    pub(crate) fn token(&self) -> CancelToken {
        self.cancel.clone().unwrap_or_default()
    }

    /// A frame of `(width, height)` CSS px.
    pub fn new((width, height): (f32, f32)) -> Self {
        Self {
            width,
            height,
            max_image_pixels: DEFAULT_MAX_IMAGE_PIXELS,
            max_text_work: otf_treeframe_layout::DEFAULT_MAX_TEXT_WORK,
            base: Base::default(),
            color_scheme: ColorScheme::default(),
            cancel: None,
        }
    }

    /// Sets the stylesheet under the tree's own styles: [`Base::Browser`]
    /// (the default), or [`Base::Tailwind`] for templates written with
    /// Tailwind's classes.
    #[must_use]
    pub fn base(mut self, base: Base) -> Self {
        self.base = base;
        self
    }

    /// Sets the colour scheme the tree is composed for: in
    /// [`ColorScheme::Dark`], `dark:` classes apply.
    #[must_use]
    pub fn color_scheme(mut self, color_scheme: ColorScheme) -> Self {
        self.color_scheme = color_scheme;
        self
    }

    /// Lets `cancel` stop the work from another thread: it checks between
    /// nodes and images, and returns `ERR_TREEFRAME_CANCELLED`. The frame's
    /// outputs check it too.
    #[must_use]
    pub fn cancel(mut self, cancel: CancelToken) -> Self {
        self.cancel = Some(cancel);
        self
    }
}

/// Styles `tree`, lays it out and paints it, once.
///
/// Fields ([`otf_treeframe_nodes::Text::Field`]) are for callers of
/// `otf-treeframe-layout`, which fill them in; here one is an error.
///
/// # Errors
///
/// `ERR_TREEFRAME_UNSUPPORTED` for tags, classes, properties and layout
/// TreeFrame does not do; `ERR_TREEFRAME_INVALID` for bad values, a size that
/// is not finite and above zero, images that do not decode and text with no
/// fonts; `ERR_TREEFRAME_LIMIT` past [`ComposeOptions::max_image_pixels`]
/// or [`ComposeOptions::max_text_work`]. An
/// error about a node has its path. [`validate`] finds them all at once.
pub fn compose(
    tree: &Tree,
    resources: &Resources,
    options: &ComposeOptions,
) -> Result<Frame, Error> {
    compose_focused(tree, resources, options, None, None)
}

/// [`compose`], with the focus on an element, by its index, and text kept
/// from the last frame.
fn compose_focused(
    tree: &Tree,
    resources: &Resources,
    options: &ComposeOptions,
    focus: Option<usize>,
    text: Option<&TextCache>,
) -> Result<Frame, Error> {
    let ready = validate::before_layout(tree, resources, options, None)?
        .ok_or_else(|| Error::invalid("page: nothing to lay out"))?;
    #[cfg(feature = "raster")]
    let decoded = ready.decoded;
    #[cfg(feature = "raster")]
    let sizer = |node: usize, source: &otf_treeframe_nodes::ImageSource| {
        decoded
            .size(node, source)
            .ok_or_else(|| Error::invalid("image: not decoded"))
    };
    #[cfg(not(feature = "raster"))]
    let sizer = no_raster_sizer;
    let cancel = options.token();
    let mut layout_options = LayoutOptions::new(options.width, options.height)
        .image_size(&sizer)
        .max_text_work(options.max_text_work)
        .cancel(cancel.clone());
    layout_options.text_cache = text;
    let page = layout(tree, &ready.styles, &resources.fonts, &layout_options)?;
    #[cfg(feature = "raster")]
    let sizes = ImageSizes {
        sizes: decoded
            .images
            .iter()
            .map(|(node, d)| (*node, (d.width as f32, d.height as f32)))
            .collect(),
        named: decoded.named,
    };
    #[cfg(not(feature = "raster"))]
    let sizes = ImageSizes::default();
    let access = AccessTree::with_focus(tree, ready.styles.as_slice(), focus);
    let mut registry = Registry::new();
    let scene = paint(&page.styles, &page.root, &sizes, &mut registry, &cancel)?;
    #[cfg(feature = "raster")]
    let images = registry
        .images()
        .iter()
        .filter_map(|node| decoded.images.get(node).cloned())
        .collect();
    #[cfg(not(feature = "raster"))]
    let images = Vec::new();
    Ok(Frame {
        scene,
        fonts: registry.fonts().to_vec(),
        images,
        page,
        paths: node_paths(tree),
        access,
        ids: Ids::default(),
        #[cfg(any(feature = "raster", feature = "svg"))]
        cancel,
    })
}

/// Without `raster`, images cannot be read.
#[cfg(not(feature = "raster"))]
pub(crate) fn no_raster_sizer(
    _: usize,
    _: &otf_treeframe_nodes::ImageSource,
) -> Result<(f32, f32), Error> {
    Err(Error::unsupported("images need the `raster` feature"))
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
