//! Text against Chrome's own layout of it: where each character is, and how
//! high lines are, for the cases `scripts/chrome/text.mjs` lists and
//! measures. `OTF_CHROME_TEXT=<file>` checks another file it wrote.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe::{Base, Theme, Tree};
use otf_treeframe_layout::{Content, Fonts, Fragment, LayoutOptions, layout};
use otf_treeframe_style::{Media, compute};

const TEXT: &str = include_str!("fixtures/chrome-text.json");
const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

/// Chrome keeps 1/64 px, and a line adds several.
const NEAR: f32 = 0.1;

/// Each character that is not a space: where its box starts, its top and its
/// height, in the order of the text.
fn chars(f: &Fragment, x: f32, y: f32, out: &mut Vec<[f32; 3]>) {
    let (x, y) = (x + f.rect.x, y + f.rect.y);
    if let Content::Text(text) = &f.content {
        let mut found = Vec::new();
        for line in &text.layout.lines {
            for run in &line.runs {
                let span = &text.spans[run.span.unwrap()];
                let (above, below) = span.content_area();
                for g in &run.glyphs {
                    let at = g.cluster as usize;
                    if !text.text[at..].starts_with(char::is_whitespace) {
                        found.push((at, [x + g.x, y + run.baseline - above, above + below]));
                    }
                }
            }
        }
        found.sort_by_key(|(at, _)| *at);
        out.extend(found.into_iter().map(|(_, c)| c));
    }
    for child in &f.children {
        chars(child, x, y, out);
    }
}

/// The case's own box: the second element.
fn find(f: &Fragment) -> Option<&Fragment> {
    if f.node == Some(1) {
        return Some(f);
    }
    f.children.iter().find_map(find)
}

/// What differs in one case, if anything.
fn differs(case: &serde_json::Value, fonts: &Fonts) -> Option<String> {
    let json = format!(
        r#"{{"type": "div", "style": {{"width": 400}}, "children": [{}]}}"#,
        case["tree"]
    );
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let media = Media::new(400.0, 1000.0);
    let styles = compute(&tree, &Theme::new(), Base::Browser, media).unwrap();
    let page = layout(&tree, &styles, fonts, &LayoutOptions::new(400.0, 1000.0)).unwrap();
    let own = find(&page.root).unwrap();
    let mut ours = Vec::new();
    chars(own, -own.rect.x, -own.rect.y, &mut ours);
    let numbers = |v: &serde_json::Value| -> Vec<f32> {
        let list = v.as_array().unwrap().iter();
        list.map(|n| n.as_f64().unwrap() as f32).collect()
    };
    let theirs: Vec<_> = case["chars"]
        .as_array()
        .unwrap()
        .iter()
        .map(numbers)
        .collect();
    let (size, their_size) = ([own.rect.width, own.rect.height], numbers(&case["size"]));
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < NEAR);
    let first = ours.iter().zip(&theirs).position(|(a, b)| !near(a, b));
    let same = near(&size, &their_size) && ours.len() == theirs.len() && first.is_none();
    (!same).then(|| {
        let at = first.unwrap_or(0);
        format!(
            "{}: size {size:?}, Chrome's {their_size:?}; {} characters, Chrome's {}; number {at} {:?}, Chrome's {:?}",
            case["name"], ours.len(), theirs.len(), ours.get(at), theirs.get(at)
        )
    })
}

#[test]
fn text_is_where_chrome_puts_it() {
    let file = std::env::var("OTF_CHROME_TEXT").map(|f| std::fs::read_to_string(f).unwrap());
    let json = file.as_deref().unwrap_or(TEXT);
    let cases: Vec<serde_json::Value> = serde_json::from_str(json).unwrap();
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    let wrong: Vec<String> = cases.iter().filter_map(|c| differs(c, &fonts)).collect();
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}
