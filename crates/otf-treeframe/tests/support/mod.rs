//! From a tree to a file in one call, with the options of both steps in one
//! builder: what most tests here want.
#![allow(dead_code)]

use std::ops::{Deref, DerefMut};

use otf_treeframe::{
    Base, CancelToken, Color, ColorScheme, ComposeOptions, Error, ImageFormat, Resources, Tree,
    ValidateOptions, compose,
};

/// A4 upright in CSS px: 210 × 297 mm.
pub const A4: (f32, f32) = (793.7008, 1122.5197);

/// [`ComposeOptions`] and [`otf_treeframe::ImageOptions`].
#[derive(Clone)]
pub struct ImageOptions {
    pub compose: ComposeOptions,
    pub image: otf_treeframe::ImageOptions,
}

impl ImageOptions {
    pub fn new(size: (f32, f32)) -> Self {
        Self {
            compose: ComposeOptions::new(size),
            image: otf_treeframe::ImageOptions::new(),
        }
    }

    fn with(
        mut self,
        set: impl FnOnce(otf_treeframe::ImageOptions) -> otf_treeframe::ImageOptions,
    ) -> Self {
        self.image = set(self.image);
        self
    }

    pub fn base(mut self, base: Base) -> Self {
        self.compose = self.compose.base(base);
        self
    }

    pub fn color_scheme(mut self, scheme: ColorScheme) -> Self {
        self.compose = self.compose.color_scheme(scheme);
        self
    }

    pub fn cancel(mut self, cancel: CancelToken) -> Self {
        self.compose = self.compose.cancel(cancel);
        self
    }

    pub fn format(self, format: ImageFormat) -> Self {
        self.with(|i| i.format(format))
    }

    pub fn png_compression(self, level: u8) -> Self {
        self.with(|i| i.png_compression(level))
    }

    pub fn scale(self, scale: f32) -> Self {
        self.with(|i| i.scale(scale))
    }

    pub fn background(self, background: Option<Color>) -> Self {
        self.with(|i| i.background(background))
    }
}

impl Deref for ImageOptions {
    type Target = otf_treeframe::ImageOptions;

    fn deref(&self) -> &Self::Target {
        &self.image
    }
}

impl DerefMut for ImageOptions {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.image
    }
}

impl From<&ImageOptions> for ValidateOptions {
    fn from(o: &ImageOptions) -> Self {
        ValidateOptions::new(o.compose.clone()).image(o.image.clone())
    }
}

impl From<ImageOptions> for ValidateOptions {
    fn from(o: ImageOptions) -> Self {
        Self::from(&o)
    }
}

pub fn render_image(tree: &Tree, r: &Resources, o: &ImageOptions) -> Result<Vec<u8>, Error> {
    compose(tree, r, &o.compose)?.to_image(&o.image)
}

/// [`ComposeOptions`] and [`otf_treeframe::SvgOptions`].
#[derive(Clone)]
pub struct SvgOptions {
    pub compose: ComposeOptions,
    pub svg: otf_treeframe::SvgOptions,
}

impl SvgOptions {
    pub fn new(size: (f32, f32)) -> Self {
        Self {
            compose: ComposeOptions::new(size),
            svg: otf_treeframe::SvgOptions::new(),
        }
    }

    pub fn base(mut self, base: Base) -> Self {
        self.compose = self.compose.base(base);
        self
    }

    pub fn color_scheme(mut self, scheme: ColorScheme) -> Self {
        self.compose = self.compose.color_scheme(scheme);
        self
    }

    pub fn cancel(mut self, cancel: CancelToken) -> Self {
        self.compose = self.compose.cancel(cancel);
        self
    }

    pub fn id_prefix(mut self, prefix: &str) -> Self {
        self.svg = self.svg.id_prefix(prefix);
        self
    }
}

pub fn render_svg(tree: &Tree, r: &Resources, o: &SvgOptions) -> Result<String, Error> {
    compose(tree, r, &o.compose)?.to_svg_with(&o.svg)
}
