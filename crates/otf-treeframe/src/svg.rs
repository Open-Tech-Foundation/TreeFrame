//! [`Frame::to_svg`]: a frame written as an SVG 1.1 document by 2D-Engine's
//! SVG writer.

use std::borrow::Cow;

use otf_2d_engine_geom::Size;
use otf_2d_engine_svg::{EncodedImage, SvgError, Unsupported, render_svg as write_svg};
use otf_treeframe_nodes::Error;

use crate::{DecodedImage, Frame};

/// How to write a [`Frame`] as SVG.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct SvgOptions {
    /// Put before every ID the SVG makes up (for gradients and clips), so
    /// several SVGs can share one HTML page. Empty, or an XML name.
    pub id_prefix: String,
}

impl SvgOptions {
    /// No ID prefix.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the ID prefix.
    #[must_use]
    pub fn id_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.id_prefix = prefix.into();
        self
    }
}

impl Frame {
    /// The frame as an SVG 1.1 document, with no ID prefix. See
    /// [`to_svg_with`](Self::to_svg_with).
    ///
    /// # Errors
    ///
    /// As [`to_svg_with`](Self::to_svg_with).
    pub fn to_svg(&self) -> Result<String, Error> {
        self.to_svg_with(&SvgOptions::new())
    }

    /// The frame as an SVG 1.1 document.
    ///
    /// Text is written as glyph outlines, so the SVG needs no font. Images are
    /// `data:` URIs: a PNG or JPEG source as it came, others as PNG. The frame
    /// has no background; what the tree paints is all there is. The same
    /// tree, resources and options always give the same bytes.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` for an ID prefix that is not an XML name;
    /// `ERR_TREEFRAME_UNSUPPORTED` for what SVG 1.1 cannot express (a colour
    /// glyph, a conic gradient); `ERR_TREEFRAME_CANCELLED` once composing's token is cancelled.
    pub fn to_svg_with(&self, options: &SvgOptions) -> Result<String, Error> {
        self.cancel.check()?;
        let fonts: Vec<_> = self.fonts.iter().map(|face| face.font.clone()).collect();
        let files = self
            .images
            .iter()
            .map(file)
            .collect::<Result<Vec<_>, Error>>()?;
        let images: Vec<EncodedImage<'_>> = files
            .iter()
            .zip(&self.images)
            .map(|(bytes, image)| EncodedImage::new(bytes, image.width, image.height))
            .collect();
        let svg = otf_2d_engine_svg::SvgOptions::new()
            .with_fonts(&fonts)
            .with_images(&images)
            .with_id_prefix(&options.id_prefix);
        let extent = Size::new(f64::from(self.width()), f64::from(self.height()));
        self.cancel.check()?;
        write_svg(&self.scene, extent, &svg).map_err(error)
    }
}

/// An image as a file the SVG can embed: its source when that displays as
/// stored, else its pixels as PNG.
fn file(image: &DecodedImage) -> Result<Cow<'_, [u8]>, Error> {
    if let Some(file) = &image.file {
        return Ok(Cow::Borrowed(file));
    }
    png(image).map(Cow::Owned)
}

#[cfg(feature = "raster")]
fn png(image: &DecodedImage) -> Result<Vec<u8>, Error> {
    use otf_pixels::{ChannelOrder, EncodeOptions, Format, Image};
    let (width, height, stride) = (image.width, image.height, image.width as usize * 4);
    Image::from_srgb_premultiplied(width, height, stride, ChannelOrder::Rgba, &image.pixels)
        .and_then(|i| i.output(Format::Png, EncodeOptions::default()).bytes())
        .map_err(|e| Error::invalid(format!("encoding an image for SVG: {e}")))
}

/// Without `raster` no image is decoded, so none reaches here.
#[cfg(not(feature = "raster"))]
fn png(_: &DecodedImage) -> Result<Vec<u8>, Error> {
    Err(Error::unsupported("images (the `raster` feature)"))
}

fn error(e: SvgError) -> Error {
    match e {
        SvgError::Unsupported { feature, .. } => {
            let e = Error::unsupported(format!("{feature} in SVG output"));
            if feature == Unsupported::ConicGradient {
                e.with_hint(Some(
                    "SVG has linear and radial gradients only: use one of those, or write an image.",
                ))
            } else {
                e
            }
        }
        SvgError::InvalidIdPrefix => Error::invalid("the SVG ID prefix is not an XML name"),
        other => Error::invalid(format!("writing SVG: {other}")),
    }
}
