//! Takumi's side of `tsr bench` (../run.mjs) from Rust, doing what TreeFrame's
//! does (crates/otf-treeframe/examples/bench.rs): one tree from JSON to a PNG
//! over and over, with Takumi's default features and shared cache.
//!
//! `bench-takumi <tree.json> <seconds> <out> <font>...`, or `<n>x` for seconds:
//! `n` renders, and the process's peak memory in kB.
#![forbid(unsafe_code)]

use std::error::Error;
use std::time::{Duration, Instant};

use takumi::prelude::{FontResource, Fonts, OutputFormat, RenderOptions, Viewport};
use takumi::{render, write_image};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let (json, seconds, out) = (next()?, next()?, next()?);
    let json = std::fs::read(json)?;
    let mut fonts = Fonts::default();
    for font in args {
        fonts.register(FontResource::new(std::fs::read(font)?))?;
    }
    let once = || -> Result<Vec<u8>, Box<dyn Error>> {
        let options = RenderOptions::builder()
            .viewport(Viewport::new((1200, 630)))
            .node(serde_json::from_slice(&json)?)
            .fonts(&fonts)
            .build();
        let mut png = Vec::new();
        write_image(&render(options)?, &mut png, OutputFormat::Png)?;
        Ok(png)
    };
    if let Some(n) = seconds.strip_suffix('x') {
        let mut output = Vec::new();
        for _ in 0..n.parse()? {
            output = once()?;
        }
        std::fs::write(out, &output)?;
        println!("{{\"peak\": {}}}", peak()?);
        return Ok(());
    }
    let budget = Duration::from_secs_f64(seconds.parse()?);
    let start = Instant::now();
    let mut output = once()?;
    while start.elapsed() < budget / 4 {
        output = once()?;
    }
    let mut times = Vec::new();
    let start = Instant::now();
    while times.len() < 3 || start.elapsed() < budget {
        let one = Instant::now();
        output = once()?;
        times.push(one.elapsed().as_secs_f64() * 1000.0);
    }
    std::fs::write(out, &output)?;
    println!("{{\"times\": {times:?}, \"bytes\": {}}}", output.len());
    Ok(())
}

/// The most memory this process has had at once, in kB. Linux only.
fn peak() -> Result<u64, Box<dyn Error>> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"));
    let kb = line.and_then(|l| l.split_whitespace().next());
    Ok(kb.ok_or("no VmHWM")?.parse()?)
}
