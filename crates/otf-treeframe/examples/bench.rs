//! TreeFrame's side of `tsr bench` (bench/run.mjs): renders one tree over and
//! over, and prints the times and the output's size as JSON.
//!
//! `bench <tree.json> <seconds> <out> <font>...`, or `<n>x` for seconds: `n`
//! renders, and the process's peak memory in kB.

use std::error::Error;
use std::time::{Duration, Instant};

use otf_treeframe::{ComposeOptions, Resources, Tree, compose};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let (json, seconds, out) = (next()?, next()?, next()?);
    let json = std::fs::read(json)?;
    let mut resources = Resources::new();
    for font in args {
        resources.add_font(std::fs::read(font)?)?;
    }
    // Reading the JSON counts: the JavaScript libraries are given objects.
    let render = || -> Result<Vec<u8>, otf_treeframe::Error> {
        let tree = Tree::from_json(&json)?;
        compose(&tree, &resources, &ComposeOptions::new((1200.0, 630.0)))?.to_png()
    };
    if let Some(n) = seconds.strip_suffix('x') {
        let mut output = Vec::new();
        for _ in 0..n.parse()? {
            output = render()?;
        }
        std::fs::write(out, &output)?;
        println!("{{\"peak\": {}}}", peak()?);
        return Ok(());
    }
    let budget = Duration::from_secs_f64(seconds.parse()?);
    // As bench/engine.mjs measures: a warm-up, then at least three renders.
    let start = Instant::now();
    let mut output = render()?;
    while start.elapsed() < budget / 4 {
        output = render()?;
    }
    let mut times = Vec::new();
    let start = Instant::now();
    while times.len() < 3 || start.elapsed() < budget {
        let one = Instant::now();
        output = render()?;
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
