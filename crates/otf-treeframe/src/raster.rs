//! [`Frame::to_image`] and [`Renderer`]: a frame drawn by 2D-Engine's CPU
//! renderer and encoded by Pixels.

use otf_2d_engine_cpu::{CpuRenderer, ImageView, PixelFormat, Pixmap, RenderParams};
use otf_2d_engine_geom::Affine;
use otf_pixels::{ChannelOrder, EncodeOptions, Format, Image};
use otf_treeframe_nodes::{Error, Limit};

use crate::{Color, Frame};

/// An image file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageFormat {
    /// PNG, lossless.
    Png,
    /// JPEG at a quality from 1 to 100. It has no alpha: give a background.
    Jpeg {
        /// 1 to 100.
        quality: u8,
    },
    /// WebP at a quality from 1 to 100.
    WebP {
        /// 1 to 100.
        quality: u8,
    },
    /// AVIF at a quality from 1 to 100.
    Avif {
        /// 1 to 100.
        quality: u8,
    },
    /// No file: the pixels, RGBA 8 bits a channel in sRGB with straight
    /// alpha, row after row with no gaps.
    Rgba,
}

/// How to write a [`Frame`] as an image.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ImageOptions {
    /// The file format. Default PNG.
    pub format: ImageFormat,
    /// How hard PNG output is compressed, 0 (stored) to 9 (smallest); the
    /// pixels are the same at every level. A lower one is faster and the
    /// file larger. `None`, the default, is Pixels' own choice: 7. Other
    /// formats do not use it.
    pub png_compression: Option<u8>,
    /// Device pixels per CSS px. Default 1; 2 renders a 1200 × 630 card as
    /// 2400 × 1260 pixels.
    pub scale: f32,
    /// What the frame is drawn on; `None` leaves it transparent. Default
    /// white.
    pub background: Option<Color>,
    /// The most pixels the output may have. Default 64 million.
    pub max_output_pixels: u64,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            png_compression: None,
            scale: 1.0,
            background: Some(Color::WHITE),
            max_output_pixels: crate::DEFAULT_MAX_OUTPUT_PIXELS,
        }
    }
}

impl ImageOptions {
    /// A PNG at scale 1, on white.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the format.
    #[must_use]
    pub fn format(mut self, format: ImageFormat) -> Self {
        self.format = format;
        self
    }

    /// Sets how hard PNG output is compressed, from 0 (stored) and 1
    /// (fastest) to 9 (smallest): see
    /// [`png_compression`](Self::png_compression).
    #[must_use]
    pub fn png_compression(mut self, level: u8) -> Self {
        self.png_compression = Some(level);
        self
    }

    /// Sets the device-pixel ratio.
    #[must_use]
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the background; `None` is transparent.
    #[must_use]
    pub fn background(mut self, background: Option<Color>) -> Self {
        self.background = background;
        self
    }

    /// The format and options Pixels encodes with.
    pub(crate) fn encoding(&self) -> Result<(Format, EncodeOptions), Error> {
        let quality = |q: u8| {
            EncodeOptions::with_quality(q).map_err(|e| Error::invalid(format!("quality: {e}")))
        };
        // Out of range is an error for every format.
        let png = match self.png_compression {
            None => EncodeOptions::default(),
            Some(level) => EncodeOptions::default()
                .with_compression_level(level)
                .map_err(|_| {
                    Error::invalid(format!("PNG compression level {level}, not 0 to 9"))
                })?,
        };
        Ok(match self.format {
            ImageFormat::Png => (Format::Png, png),
            ImageFormat::Jpeg { quality: q } => (Format::Jpeg, quality(q)?),
            ImageFormat::WebP { quality: q } => (Format::WebP, quality(q)?),
            ImageFormat::Avif { quality: q } => (Format::Avif, quality(q)?),
            ImageFormat::Rgba => (Format::Raw, EncodeOptions::default()),
        })
    }

    /// What is wrong with the options for a frame of this size, in order:
    /// the quality or level, the scale, the output's pixels.
    pub(crate) fn problems(&self, width: f32, height: f32) -> Vec<Error> {
        let mut problems: Vec<Error> = self.encoding().err().into_iter().collect();
        let scale = self.scale;
        if !(scale.is_finite() && scale > 0.0) {
            problems.push(Error::invalid(format!("scale {scale}")));
            return problems;
        }
        let (width, height) = output_size(width, height, scale);
        if width * height > self.max_output_pixels as f64
            || width > f64::from(u32::MAX)
            || height > f64::from(u32::MAX)
        {
            problems.push(Error::limit_exceeded(
                Limit::OutputPixels,
                usize::try_from(self.max_output_pixels).unwrap_or(usize::MAX),
            ));
        }
        problems
    }
}

/// The pixels a frame of this size takes at `scale`.
fn output_size(width: f32, height: f32, scale: f32) -> (f64, f64) {
    let pixels = |side: f32| (f64::from(side) * f64::from(scale)).ceil();
    (pixels(width), pixels(height))
}

impl Frame {
    /// The frame as a PNG, at scale 1, on white.
    ///
    /// # Errors
    ///
    /// As [`to_image`](Self::to_image).
    pub fn to_png(&self) -> Result<Vec<u8>, Error> {
        self.to_image(&ImageOptions::new())
    }

    /// The frame drawn and encoded. For many images, keep a [`Renderer`].
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` for a scale that is not finite and positive, a
    /// quality outside 1 to 100 or a PNG compression level above 9;
    /// `ERR_TREEFRAME_LIMIT` past [`ImageOptions::max_output_pixels`];
    /// `ERR_TREEFRAME_CANCELLED` once composing's token is cancelled.
    pub fn to_image(&self, options: &ImageOptions) -> Result<Vec<u8>, Error> {
        Renderer::new().to_image(self, options)
    }
}

/// Draws frames as images, keeping the letters it has drawn for the next one.
///
/// Every image is byte for byte what [`Frame::to_image`] gives. The first
/// takes as long; those after it are faster where they repeat letters of the
/// same font, size and position within a pixel. Keep the [`Resources`] too:
/// a font added again is another font.
///
/// It holds at most 24 MB of letters, and the buffers its largest image
/// needed, until it is dropped. It draws one frame at a time: keep one for
/// each thread.
///
/// ```
/// use otf_treeframe::{ComposeOptions, ImageOptions, Renderer, Resources, Tree, compose};
///
/// let (resources, mut renderer) = (Resources::new(), Renderer::new());
/// for name in ["Ada", "Grace"] {
///     let tree = Tree::from_json(
///         format!(r##"{{"type": "p", "children": [{{"type": "#text", "text": "{name}"}}]}}"##)
///             .as_bytes(),
///     )?;
///     let frame = compose(&tree, &resources, &ComposeOptions::new((240.0, 120.0)))?;
///     let png = renderer.to_image(&frame, &ImageOptions::new())?;
///     assert_eq!(png, frame.to_png()?);
/// }
/// # Ok::<(), otf_treeframe::Error>(())
/// ```
///
/// [`Resources`]: crate::Resources
#[derive(Debug, Default)]
pub struct Renderer(CpuRenderer);

impl Renderer {
    /// One that has drawn nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// `frame` drawn and encoded, as [`Frame::to_image`] does it.
    ///
    /// # Errors
    ///
    /// As [`Frame::to_image`]. The renderer can be used again after one.
    pub fn to_image(&mut self, frame: &Frame, options: &ImageOptions) -> Result<Vec<u8>, Error> {
        frame.cancel.check()?;
        if let Some(e) = options
            .problems(frame.width(), frame.height())
            .into_iter()
            .next()
        {
            return Err(e);
        }
        let (format, encode) = options.encoding()?;
        let (pixmap, width, height) = self.pixels(frame, options)?;
        frame.cancel.check()?;
        let image = Image::from_srgb_premultiplied(
            width,
            height,
            width as usize * 4,
            ChannelOrder::Rgba,
            &pixmap.into_data(),
        )
        .map_err(|e| Error::invalid(format!("encoding: {e}")))?;
        image
            .output(format, encode)
            .bytes()
            .map_err(|e| Error::invalid(format!("encoding: {e}")))
    }

    /// The frame's pixels: RGBA, encoded sRGB premultiplied by alpha.
    fn pixels(
        &mut self,
        frame: &Frame,
        options: &ImageOptions,
    ) -> Result<(Pixmap, u32, u32), Error> {
        let (width, height) = output_size(frame.width(), frame.height(), options.scale);
        let (width, height) = (width as u32, height as u32);
        // The renderer reads the same `Font`s the shaper did: no second parse.
        let fonts: Vec<_> = frame.fonts.iter().map(|face| face.font.clone()).collect();
        let views: Vec<ImageView<'_>> = frame
            .images
            .iter()
            .map(|i| ImageView::new(&i.pixels, i.width, i.height, PixelFormat::Rgba8Premul))
            .collect();
        let mut pixmap = Pixmap::new(width, height, PixelFormat::Rgba8Premul);
        let mut params: RenderParams<'_> = RenderParams::new(width, height);
        params.base_color = options.background.unwrap_or(Color::TRANSPARENT);
        params.transform = Affine::scale(f64::from(options.scale));
        params.fonts = Some(&fonts);
        params.images = Some(&views);
        self.0
            .render(&frame.scene, &mut pixmap.as_target(), &params)
            .map_err(|e| Error::invalid(format!("rendering: {e}")))?;
        Ok((pixmap, width, height))
    }
}
