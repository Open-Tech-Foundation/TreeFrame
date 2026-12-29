//! `tsr bench:frame` (bench/frame.mjs): the time a new frame takes after a
//! small change to a screen, stage by stage. Prints the times in ms as JSON.
//!
//! `frame <tree.json> <seconds>`

use std::error::Error;
use std::hint::black_box;
use std::time::{Duration, Instant};

use otf_treeframe::{
    AccessTree, Base, CancelToken, Change, ComposeOptions, Document, Resources, Tree,
};
use otf_treeframe_layout::{LayoutOptions, TextCache, layout};
use otf_treeframe_paint::{ImageSizes, Registry, paint};
use otf_treeframe_style::{Media, compute};

const SIZE: (f32, f32) = (1440.0, 900.0);

/// The stages in the order they run.
const STAGES: [&str; 6] = ["update", "styles", "layout", "paint", "access", "compose"];

type Times = [Vec<f64>; STAGES.len()];

fn time<T>(times: &mut Vec<f64>, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = black_box(f());
    times.push(start.elapsed().as_secs_f64() * 1000.0);
    out
}

/// One frame: an order's state changes, its word and its colours.
fn frame(
    document: &mut Document,
    kept: &TextCache,
    resources: &Resources,
    n: usize,
    times: &mut Times,
) -> Result<(), Box<dyn Error>> {
    let (w, h) = SIZE;
    let [update, styles, layouts, paints, access, whole] = times;
    let state = document.find("state").ok_or("no state")?;
    let word = *document.children(state).first().ok_or("no text")?;
    let (text, colours) = if n.is_multiple_of(2) {
        ("Shipped", "bg-indigo-100 text-indigo-800")
    } else {
        ("Paid", "bg-green-100 text-green-800")
    };
    let class = format!("rounded-full px-2 text-xs {colours}");
    time(update, || {
        document.apply([
            Change::text(word, text),
            Change::attribute(state, "className", class),
        ])
    })?;
    let tree = document.tree();
    let computed = time(styles, || {
        compute(tree, &resources.theme, Base::Tailwind, Media::new(w, h))
    })?;
    let page = time(layouts, || {
        // Text is kept from the last frame, as the document does.
        let options = LayoutOptions::new(w, h).text_cache(kept);
        layout(tree, &computed, &resources.fonts, &options)
    })?;
    time(paints, || {
        let mut registry = Registry::new();
        let (sizes, cancel) = (ImageSizes::default(), CancelToken::new());
        paint(&page.styles, &page.root, &sizes, &mut registry, &cancel)
    })?;
    time(access, || AccessTree::new(tree, computed.as_slice()));
    // The same in one call, with its checks and the nodes' identities.
    let options = ComposeOptions::new(SIZE).base(Base::Tailwind);
    time(whole, || document.compose(resources, &options))?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let json = std::fs::read(next()?)?;
    let budget = Duration::from_secs_f64(next()?.parse()?);
    let resources = Resources::new();
    let kept = TextCache::new();
    let mut document = Document::new(Tree::from_json(&json)?);
    let mut nodes = 0;
    let mut stack = vec![document.root()];
    while let Some(id) = stack.pop() {
        nodes += 1;
        stack.extend(document.children(id));
    }
    let mut run = |budget: Duration| -> Result<Times, Box<dyn Error>> {
        let mut times = Times::default();
        let start = Instant::now();
        let mut n = 0;
        while n < 3 || start.elapsed() < budget {
            frame(&mut document, &kept, &resources, n, &mut times)?;
            n += 1;
        }
        Ok(times)
    };
    // A warm-up first.
    run(budget / 4)?;
    let times: Vec<String> = (STAGES.iter().zip(run(budget)?))
        .map(|(name, t)| format!("\"{name}\": {t:?}"))
        .collect();
    println!(
        "{{\"nodes\": {nodes}, \"width\": {}, \"height\": {}, \"times\": {{{}}}}}",
        SIZE.0,
        SIZE.1,
        times.join(", ")
    );
    Ok(())
}
