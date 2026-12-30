//! `tsr bench:stages` (bench/stages.mjs): where the time from a tree to a PNG
//! goes. Runs each stage by itself, over and over, and prints the times in ms
//! as JSON.
//!
//! `stages <tree.json> <seconds> <font>...`

use std::error::Error;
use std::hint::black_box;
use std::time::{Duration, Instant};

use otf_2d_engine_cpu::{CpuRenderer, PixelFormat as Target, Pixmap, RenderParams};
use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, PixelFormat};
use otf_treeframe::{
    Base, CancelToken, Color, ComposeOptions, ImageFormat, ImageOptions, Renderer, Resources, Tree,
    compose,
};
use otf_treeframe_layout::{LayoutOptions, layout};
use otf_treeframe_paint::{ImageSizes, Registry, paint};
use otf_treeframe_style::{Media, compute};

const SIZE: (f32, f32) = (1200.0, 630.0);
const PIXELS: (u32, u32) = (1200, 630);

/// The stages and what they are checked against, in the order they run.
#[derive(Default)]
struct Times(Vec<(String, Vec<f64>)>);

impl Times {
    /// Runs `f`, adding its time to `name`'s.
    fn time<T>(&mut self, name: &str, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let out = black_box(f());
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some((_, times)) => times.push(ms),
            None => self.0.push((name.to_owned(), vec![ms])),
        }
        out
    }
}

/// One round: every stage once, each given what the one before made. Gives
/// the size of the PNG at each level.
fn round(json: &[u8], resources: &Resources, t: &mut Times) -> Result<Vec<usize>, Box<dyn Error>> {
    let (w, h) = SIZE;
    let tree = t.time("read", || Tree::from_json(json))?;
    let styles = t.time("styles", || {
        compute(&tree, &resources.theme, Base::Browser, Media::new(w, h))
    })?;
    let page = t.time("layout", || {
        layout(&tree, &styles, &resources.fonts, &LayoutOptions::new(w, h))
    })?;
    let scene = t.time("paint", || {
        let mut registry = Registry::new();
        let (sizes, cancel) = (ImageSizes::default(), CancelToken::new());
        paint(&page.styles, &page.root, &sizes, &mut registry, &cancel)
    })?;

    // The same by one call each, which the stages have to add up to.
    let options = ComposeOptions::new(SIZE);
    let frame = t.time("compose", || compose(&tree, resources, &options))?;
    let fonts: Vec<_> = frame.fonts().iter().map(|f| f.font.clone()).collect();
    t.time("rasterise", || {
        let mut pixmap = Pixmap::new(PIXELS.0, PIXELS.1, Target::Rgba8Premul);
        let mut params: RenderParams<'_> = RenderParams::new(PIXELS.0, PIXELS.1);
        params.base_color = Color::WHITE;
        params.fonts = Some(&fonts);
        CpuRenderer::new()
            .render(&scene, &mut pixmap.as_target(), &params)
            .map(|_| pixmap)
    })?;
    // Rasterising, and the pixels given straight alpha for Pixels.
    let rgba = ImageOptions::new().format(ImageFormat::Rgba);
    let straight = t.time("pixels", || frame.to_image(&rgba))?;
    // The same by a renderer that has drawn these letters before.
    let mut renderer = Renderer::new();
    renderer.to_image(&frame, &rgba)?;
    if t.time("kept", || renderer.to_image(&frame, &rgba))? != straight {
        return Err("a kept renderer gives another image".into());
    }

    let mut sizes = Vec::new();
    // Filtering and compressing together: how much Pixels filters depends on the level.
    for level in [0, 1, 7] {
        let descriptor = ImageDescriptor::new(PIXELS.0, PIXELS.1, PixelFormat::Rgba8)?;
        let image = Image::from_raw(descriptor, straight.clone())?;
        let encode = EncodeOptions::default().with_compression_level(level)?;
        let png = t.time(&format!("encode{level}"), || {
            image.output(Format::Png, encode).bytes()
        })?;
        let whole = ImageOptions::new().png_compression(level);
        let same = t.time(&format!("whole{level}"), || {
            compose(&Tree::from_json(json)?, resources, &options)?.to_image(&whole)
        })?;
        if png != same {
            return Err(format!("level {level}: the stages give another file").into());
        }
        sizes.push(png.len());
    }
    let default = frame.to_png()?.len();
    if default != sizes.last().copied().unwrap_or_default() {
        return Err("level 7 is not the default any more".into());
    }
    Ok(sizes)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let (json, seconds) = (std::fs::read(next()?)?, next()?);
    let budget = Duration::from_secs_f64(seconds.parse()?);
    let mut resources = Resources::new();
    for font in args {
        resources.add_font(std::fs::read(font)?)?;
    }
    // A warm-up, then at least three rounds.
    let start = Instant::now();
    let mut sizes = round(&json, &resources, &mut Times::default())?;
    while start.elapsed() < budget / 4 {
        sizes = round(&json, &resources, &mut Times::default())?;
    }
    let (mut times, mut rounds) = (Times::default(), 0);
    let start = Instant::now();
    while rounds < 3 || start.elapsed() < budget {
        round(&json, &resources, &mut times)?;
        rounds += 1;
    }
    let times: Vec<String> = times
        .0
        .iter()
        .map(|(name, t)| format!("\"{name}\": {t:?}"))
        .collect();
    println!(
        "{{\"sizes\": {sizes:?}, \"times\": {{{}}}}}",
        times.join(", ")
    );
    Ok(())
}
