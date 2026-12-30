//! TreeFrame's side of `tsr compare` (bench/compare): renders every tree of a
//! folder, and writes each picture or the error beside it.
//!
//! `compare <folder> <width> <height> <key>=<image>... <font>...`

use std::error::Error;
use std::path::Path;

use otf_treeframe::{ComposeOptions, ImageFormat, ImageOptions, Resources, Tree, compose};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let folder = next()?;
    let size = (next()?.parse()?, next()?.parse()?);
    let mut resources = Resources::new();
    for arg in args {
        match arg.split_once('=') {
            Some((key, path)) => {
                resources.add_image(key, std::fs::read(path)?);
            }
            None => {
                resources.add_font(std::fs::read(arg)?)?;
            }
        }
    }
    let draw = |json: &[u8]| {
        let tree = Tree::from_json(json)?;
        let raw = ImageOptions::new().format(ImageFormat::Rgba);
        compose(&tree, &resources, &ComposeOptions::new(size))?.to_image(&raw)
    };
    // The first case in every format, for the table of files.
    let folder = Path::new(&folder);
    let tree = Tree::from_json(&std::fs::read(folder.join("000.json"))?)?;
    let frame = compose(&tree, &resources, &ComposeOptions::new(size))?;
    for (name, format) in [
        ("png", ImageFormat::Png),
        ("jpeg", ImageFormat::Jpeg { quality: 80 }),
        ("webp", ImageFormat::WebP { quality: 80 }),
        ("avif", ImageFormat::Avif { quality: 80 }),
    ] {
        let file = frame.to_image(&ImageOptions::new().format(format))?;
        std::fs::write(folder.join(format!("format-{name}")), file)?;
    }
    std::fs::write(folder.join("format-svg"), frame.to_svg()?)?;
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json") {
            match draw(&std::fs::read(&path)?) {
                Ok(pixels) => std::fs::write(path.with_extension("rgba"), pixels)?,
                Err(e) => std::fs::write(path.with_extension("txt"), e.to_string())?,
            }
        }
    }
    Ok(())
}
