//! The CSS core alone: base styles and `style` objects, in every build, with
//! or without the `tailwind` feature.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_nodes::{Error, ErrorCode, Tree};
use otf_treeframe_style::{
    Base, BorderStyle, BoxSizing, ComputedStyle, Display, FontStyle, FontWeight, Length,
    LengthAuto, LineHeight, ListStyleType, Media, Size, Styles, TextAlign, Theme, compute,
};

fn compute_with(json: &str, base: Base) -> Result<Styles, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    compute(&tree, &Theme::new(), base, Media::new(800.0, 600.0))
}

fn browser(json: &str) -> Vec<ComputedStyle> {
    let styles = compute_with(json, Base::Browser).unwrap();
    styles.iter().cloned().collect()
}

fn tag(tag: &str) -> ComputedStyle {
    browser(&format!(
        r#"{{"type":"div","children":[{{"type":"{tag}"}}]}}"#
    ))
    .swap_remove(1)
}

fn margins(s: &ComputedStyle) -> (LengthAuto, LengthAuto) {
    (s.margin_top.clone(), s.margin_bottom.clone())
}

fn px(v: f32) -> LengthAuto {
    LengthAuto::Length(Length::Px(v))
}

/// The HTML spec's sizes and margins: §15.3.6 (headings), §15.3.3 (flow
/// content).
#[test]
fn headings_and_paragraphs() {
    for (name, size, margin) in [
        ("h1", 2.0, 0.67),
        ("h2", 1.5, 0.83),
        ("h3", 1.17, 1.0),
        ("h4", 1.0, 1.33),
        ("h5", 0.83, 1.67),
        ("h6", 0.67, 2.33),
    ] {
        let s = tag(name);
        let (Length::Px(got), LengthAuto::Length(Length::Px(m))) = (&s.font_size, &s.margin_top)
        else {
            panic!("{name}: {:?} {:?}", s.font_size, s.margin_top)
        };
        assert!((got - 16.0 * size).abs() < 0.01, "{name}: {got}");
        assert!((m - got * margin).abs() < 0.01, "{name}: {m}");
        assert_eq!(s.font_weight, FontWeight::Weight(700), "{name}");
    }
    assert_eq!(margins(&tag("p")), (px(16.0), px(16.0)));
    assert_eq!(tag("p").font_weight, FontWeight::Weight(400));
    let quote = tag("blockquote");
    assert_eq!(margins(&quote), (px(16.0), px(16.0)));
    assert_eq!(
        (quote.margin_left, quote.margin_right),
        (px(40.0), px(40.0))
    );
    assert_eq!(margins(&tag("section")), (px(0.0), px(0.0)));
    assert_eq!(tag("address").font_style, FontStyle::Italic);
}

#[test]
fn lists_nest() {
    let li = r#"{"type":"li"}"#;
    let inner = format!(r#"{{"type":"ul","children":[{li}]}}"#);
    let middle = format!(r#"{{"type":"ul","children":[{{"type":"li","children":[{inner}]}}]}}"#);
    let s = browser(&format!(
        r#"{{"type":"ul","children":[{{"type":"li","children":[{middle}]}}]}}"#
    ));
    // ul li ul li ul li
    assert_eq!(s[1].display, Display::ListItem);
    let types: Vec<_> = [1, 3, 5].map(|i| s[i].list_style_type).to_vec();
    assert_eq!(
        types,
        [
            ListStyleType::Disc,
            ListStyleType::Circle,
            ListStyleType::Square
        ]
    );
    assert_eq!(margins(&s[0]), (px(16.0), px(16.0)));
    assert_eq!(margins(&s[2]), (px(0.0), px(0.0)), "nested lists have none");
    assert_eq!(s[0].padding_left, Length::Px(40.0));
    let s = browser(&format!(r#"{{"type":"ol","dir":"rtl","children":[{li}]}}"#));
    assert_eq!(s[1].list_style_type, ListStyleType::Decimal);
    assert_eq!(s[0].padding_right, Length::Px(40.0), "the start side");
    assert_eq!(s[0].padding_left, Length::Px(0.0));
}

#[test]
fn links_and_cells() {
    let s = browser(
        r##"{"type":"div","children":[
            {"type":"a","href":"https://example.com/"}, {"type":"a"}]}"##,
    );
    assert_ne!(s[1].color, s[0].color, "a link is blue");
    assert_eq!(s[2].color, s[0].color, "an a without href is not a link");
    let table = r#"{"type":"table","style":{ALIGN},"children":[{"type":"tr","children":[{"type":"th"},{"type":"td"}]}]}"#;
    let s = browser(&table.replace("ALIGN", ""));
    let th = s
        .iter()
        .find(|s| s.font_weight == FontWeight::Weight(700))
        .unwrap();
    assert_eq!(th.text_align, TextAlign::Center);
    assert_eq!(th.padding_top, Length::Px(1.0));
    let s = browser(&table.replace("ALIGN", r#""textAlign":"right""#));
    let th = s
        .iter()
        .find(|s| s.font_weight == FontWeight::Weight(700))
        .unwrap();
    assert_eq!(
        th.text_align,
        TextAlign::Right,
        "th takes an alignment set above it"
    );
}

/// `font-family: monospace` alone starts from 13 px. Every size is what
/// Chrome computes for the same HTML.
#[test]
fn monospace_starts_from_13_px() {
    let code = |style: &str, children: &str| {
        format!(r#"{{"type":"code","style":{{{style}}},"children":[{children}]}}"#)
    };
    let span = |style: &str| format!(r#"{{"type":"span","style":{{{style}}}}}"#);
    let under = |tag: &str, style: &str, child: &str| {
        format!(r#"{{"type":"{tag}","style":{{{style}}},"children":[{child}]}}"#)
    };
    let plain = code("", "");
    // The last node's font size.
    let cases = [
        (plain.clone(), 13.0),
        (under("div", "", &plain), 13.0),
        // Once, however deep.
        (under("pre", "", &plain), 13.0),
        (under("h1", "", &plain), 26.0),
        (under("div", r#""fontSize":"150%""#, &plain), 19.5),
        // A set size stays, set above it or on it.
        (under("div", r#""fontSize":20"#, &plain), 20.0),
        (under("div", r#""fontSize":"1rem""#, &plain), 16.0),
        (code(r#""fontSize":20"#, ""), 20.0),
        (
            code(r#""fontSize":20"#, &span(r#""fontFamily":"serif""#)),
            20.0,
        ),
        // A relative one scales.
        (code(r#""fontSize":"1em""#, ""), 13.0),
        (code(r#""fontSize":"50%""#, ""), 6.5),
        (code("", &span(r#""fontSize":"2em""#)), 26.0),
        (code("", r#"{"type":"small"}"#), 13.0 / 1.2),
        // Leaving monospace undoes it.
        (code("", &span(r#""fontFamily":"sans-serif""#)), 16.0),
        // Exactly the one generic name, in any case.
        (span(r#""fontFamily":"MONOSPACE""#), 13.0),
        (span(r#""fontFamily":"monospace, monospace""#), 16.0),
        (span(r#""fontFamily":"Arial, monospace""#), 16.0),
    ];
    for (json, want) in cases {
        let Length::Px(got) = browser(&json).pop().unwrap().font_size else {
            panic!("{json}");
        };
        assert!((got - want).abs() < 0.001, "{json}: {got}, not {want}");
    }
    // `em` lengths follow the computed size.
    assert_eq!(margins(&tag("pre")), (px(13.0), px(13.0)));
    // Tailwind's base keeps 16 px.
    let s = compute_with(&under("div", "", &plain), Base::Tailwind).unwrap();
    assert_eq!(s.get(1).unwrap().font_size, Length::Px(16.0));
}

/// `Base::Tailwind` is in every build: the preflight's resets.
#[test]
fn the_tailwind_base_resets() {
    let json =
        r#"{"type":"div","children":[{"type":"p"},{"type":"ul","children":[{"type":"li"}]}]}"#;
    let s = compute_with(json, Base::Tailwind).unwrap();
    let s: Vec<_> = s.iter().collect();
    assert_eq!(margins(s[1]), (px(0.0), px(0.0)));
    assert_eq!(s[3].list_style_type, ListStyleType::None);
    assert_eq!(s[1].box_sizing, BoxSizing::BorderBox);
    assert_eq!(browser(json)[1].box_sizing, BoxSizing::ContentBox);
    assert_eq!(Base::default(), Base::Browser);
}

/// CSS's initial border is `medium none`: a style alone draws 3 px, a width
/// alone nothing.
#[test]
fn borders_start_medium_none() {
    let one = |style: &str| browser(&format!(r#"{{"type":"div","style":{{{style}}}}}"#)).remove(0);
    let s = one(r#""borderStyle":"solid""#);
    assert_eq!(
        (s.border_top_style, s.border_top_width),
        (BorderStyle::Solid, Length::Px(3.0))
    );
    let s = one(r#""borderWidth":4"#);
    assert_eq!(
        (s.border_top_style, s.border_top_width),
        (BorderStyle::None, Length::Px(0.0))
    );
}

#[test]
fn list_and_box_properties() {
    let s = browser(
        r#"{"type":"div","style":{"boxSizing":"border-box","listStyle":"square outside"},
            "children":[{"type":"p"}]}"#,
    );
    assert_eq!(s[0].box_sizing, BoxSizing::BorderBox);
    assert_eq!(s[1].box_sizing, BoxSizing::ContentBox, "not inherited");
    assert_eq!(s[1].list_style_type, ListStyleType::Square, "inherited");
    let e = compute_with(
        r#"{"type":"ul","style":{"listStylePosition":"inside"}}"#,
        Base::Browser,
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.hint().is_some(), "{e}");
}

#[test]
fn marker_text() {
    let text = |t: ListStyleType, n| t.text(n).unwrap();
    assert_eq!(text(ListStyleType::Decimal, 10), "10. ");
    assert_eq!(text(ListStyleType::LowerAlpha, 1), "a. ");
    assert_eq!(text(ListStyleType::LowerAlpha, 27), "aa. ");
    assert_eq!(text(ListStyleType::UpperAlpha, 26), "Z. ");
    assert_eq!(text(ListStyleType::LowerRoman, 1994), "mcmxciv. ");
    assert_eq!(text(ListStyleType::UpperRoman, 4), "IV. ");
    // Past 3999 roman numerals fall back to decimal (CSS Counter Styles 3).
    assert_eq!(text(ListStyleType::UpperRoman, 4000), "4000. ");
    assert_eq!(ListStyleType::Disc.text(1), None);
}

#[cfg(not(feature = "tailwind"))]
#[test]
fn a_class_name_needs_the_feature() {
    let e = compute_with(r#"{"type":"div","className":"p-4"}"#, Base::Browser).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.to_string().contains("\"p-4\""), "{e}");
    assert!(e.hint().unwrap().contains("`style`"), "{:?}", e.hint());
    assert!(compute_with(r#"{"type":"div","className":""}"#, Base::Tailwind).is_ok());
}

/// Common CSS that TreeFrame has not, or not yet.
const REFUSED: &[(&str, &str)] = &[
    ("transform", "rotate(4deg)"),
    ("transform", "none"),
    ("transform-box", "fill-box"),
    ("clip-path", "circle(50%)"),
    ("clip", "auto"),
    ("writing-mode", "vertical-rl"),
    ("text-orientation", "upright"),
    ("object-position", "top"),
    ("border-image", "none"),
    ("border-image-source", "none"),
    ("hyphens", "auto"),
    ("all", "unset"),
    ("zoom", "2"),
    ("font", "16px sans-serif"),
    ("font-variant", "small-caps"),
    ("font-variant-caps", "small-caps"),
    ("font-kerning", "none"),
    ("font-stretch", "condensed"),
    ("font-optical-sizing", "auto"),
    ("font-variation-settings", r#""wght" 500"#),
    ("font-synthesis", "none"),
    ("font-size-adjust", "0.5"),
    ("text-rendering", "auto"),
    ("-webkit-font-smoothing", "antialiased"),
    ("text-size-adjust", "none"),
    ("text-wrap", "balance"),
    ("text-wrap", "nowrap"),
    ("white-space-collapse", "preserve"),
    ("text-justify", "auto"),
    ("text-emphasis", "dot"),
    ("line-break", "strict"),
    ("tab-size", "4"),
    ("quotes", "none"),
    ("counter-reset", "a"),
    ("counter-increment", "a"),
    ("unicode-bidi", "isolate"),
    ("-webkit-line-clamp", "2"),
    ("-webkit-box-orient", "vertical"),
    ("-webkit-text-stroke", "1px red"),
    ("paint-order", "stroke"),
    ("text-decoration-skip-ink", "none"),
    ("text-underline-position", "under"),
    ("overflow-x", "hidden"),
    ("overflow-y", "hidden"),
    ("overflow", "auto"),
    ("overflow", "scroll"),
    ("overflow", "clip"),
    ("contain", "layout"),
    ("container-type", "inline-size"),
    ("content-visibility", "auto"),
    ("visibility", "hidden"),
    ("visibility", "collapse"),
    ("image-rendering", "pixelated"),
    ("object-fit", "scale-down"),
    ("empty-cells", "hide"),
    ("grid", "none"),
    ("grid-template", "none"),
    ("grid-area", "a"),
    ("grid-column", "1 / 3"),
    ("grid-row", "2"),
    ("grid-auto-columns", "1fr"),
    ("grid-auto-rows", "1fr"),
    ("grid-auto-flow", "dense"),
    ("place-items", "center"),
    ("place-content", "center"),
    ("justify-items", "center"),
    ("justify-self", "center"),
    ("margin-inline", "4px"),
    ("margin-block", "4px"),
    ("padding-inline", "4px"),
    ("padding-block", "4px"),
    ("inset-inline", "0"),
    ("inset-inline-start", "0"),
    ("inline-size", "4px"),
    ("block-size", "4px"),
    ("min-inline-size", "4px"),
    ("max-block-size", "4px"),
    ("border-inline", "1px solid red"),
    ("border-block", "1px solid red"),
    ("border-inline-start", "1px solid red"),
    ("border-start-start-radius", "4px"),
    ("border-style", "groove"),
    ("border-style", "ridge"),
    ("border-style", "inset"),
    ("outline", "1px solid red"),
    ("outline-offset", "2px"),
    ("column-count", "2"),
    ("column-rule", "1px solid red"),
    ("columns", "2"),
    ("page-break-after", "always"),
    ("page-break-before", "always"),
    ("page-break-inside", "avoid"),
    ("page", "a"),
    ("-webkit-box-decoration-break", "clone"),
    ("-webkit-mask-image", "linear-gradient(red, blue)"),
    ("background-attachment", "fixed"),
    ("background-position-x", "center"),
    ("background-repeat-y", "repeat"),
    ("background", "url(a.png) fixed"),
    ("background-image", "image-set(url(a.png) 1x)"),
    ("background-image", "cross-fade(url(a), url(b))"),
    ("display", "contents"),
    ("display", "flow-root"),
    ("display", "inline-grid"),
    ("display", "inline-table"),
    ("display", "inline-flex"),
    ("display", "ruby"),
    ("display", "run-in"),
    ("display", "-webkit-box"),
    ("display", "block flex"),
    ("position", "sticky"),
    ("position", "-webkit-sticky"),
    ("filter", "blur(4px)"),
    ("filter", "brightness(0.5)"),
    ("filter", "url(#a)"),
    ("filter", "grayscale(1)"),
    ("backdrop-filter", "blur(4px)"),
    ("float", "left"),
    ("shape-outside", "none"),
    ("width", "round(1px, 2px)"),
    ("width", "var(--x)"),
    ("color", "var(--x)"),
    ("width", "10ch"),
    ("width", "2ex"),
    ("width", "50cqw"),
    ("width", "fit-content(10px)"),
    ("width", "stretch"),
    ("font-size", "larger"),
    ("font-size", "medium"),
    ("color", "color-mix(in srgb, red, blue)"),
    ("color", "light-dark(red, blue)"),
    ("color", "lab(50% 1 1)"),
    ("color", "lch(50% 1 1)"),
    ("color", "hwb(1 1% 1%)"),
    ("color", "color(display-p3 1 0 0)"),
    ("grid-template-columns", "subgrid"),
    (
        "grid-template-columns",
        "repeat(auto-fit, minmax(100px, 1fr))",
    ),
    ("grid-template-columns", "repeat(auto-fill, 100px)"),
    ("grid-template-columns", "[a] 1fr"),
    ("grid-template-columns", "fit-content(20px)"),
    ("grid-template-rows", "masonry"),
    ("aspect-ratio", "1"),
    ("order", "1"),
    ("color", "initial"),
    ("color", "unset"),
    ("color", "revert"),
    ("text-align", "match-parent"),
    ("text-transform", "full-width"),
    ("rotate", "x 45deg"),
    ("scale", "1 1 1"),
    ("translate", "1px 1px 1px"),
    ("perspective", "10px"),
    ("offset-path", "none"),
    ("mix-blend-mode", "plus-darker"),
    ("flex-flow", "row wrap"),
    ("justify-content", "left"),
    ("align-items", "first baseline"),
    ("list-style-type", "lower-greek"),
    ("list-style-type", r#""-""#),
    ("list-style-image", "none"),
    ("initial-letter", "2"),
    ("font-style", "oblique 10deg"),
    ("--x", "1"),
    ("fill-rule", "evenodd"),
    ("stroke-dasharray", "2"),
    ("stroke-linecap", "round"),
    ("anchor-name", "--a"),
    ("position-anchor", "--a"),
    ("view-transition-name", "a"),
    ("hanging-punctuation", "first"),
    ("color-scheme", "dark"),
    ("forced-color-adjust", "none"),
    ("print-color-adjust", "exact"),
    ("-webkit-print-color-adjust", "exact"),
    ("interpolate-size", "allow-keywords"),
    ("user-drag", "none"),
    ("overflow-anchor", "none"),
    ("overscroll-behavior", "none"),
    ("scrollbar-width", "none"),
    ("-webkit-tap-highlight-color", "red"),
    ("border-radius", "4px / 8px"),
    ("text-indent", "2em"),
    ("ruby-position", "over"),
    ("math-style", "compact"),
    ("max-lines", "2"),
    ("margin-trim", "block"),
    ("object-view-box", "none"),
    ("corner-shape", "squircle"),
    ("font-style", "oblique"),
    ("break-after", "always"),
    ("object-fit", "none"),
    ("width", "min(100%, 20ch)"),
    ("width", "1.5cqmin"),
    ("margin", "0 2ch"),
    ("border-top-left-radius", "4px 8px"),
    ("mix-blend-mode", "plus-lighter"),
    ("align-items", "safe center"),
];

/// What the hints say to write instead.
const INSTEAD: &[(&str, &str)] = &[
    ("rotate", "90deg"),
    ("scale", "1.2 1"),
    ("translate", "4px 4px"),
    ("overflow", "hidden"),
    ("overflow", "visible"),
    ("border-radius", "50%"),
    ("mask-image", "linear-gradient(red, transparent)"),
    (
        "background-image",
        "linear-gradient(red 0%, red 50%, blue 50%, blue 100%)",
    ),
    ("background-image", "radial-gradient(red, blue)"),
    ("background-image", "url(a.png)"),
    ("background-position", "right 10px top"),
    ("background-repeat", "repeat no-repeat"),
    ("white-space", "nowrap"),
    ("white-space", "pre-wrap"),
    ("line-clamp", "2"),
    ("opacity", "0"),
    ("display", "none"),
    ("display", "block"),
    ("display", "inline-block"),
    ("display", "flex"),
    ("display", "grid"),
    ("display", "table"),
    ("position", "relative"),
    ("position", "absolute"),
    ("break-before", "page"),
    ("break-after", "page"),
    ("break-inside", "avoid"),
    ("box-decoration-break", "clone"),
    ("flex-direction", "row"),
    ("flex-wrap", "wrap"),
    ("filter", "drop-shadow(0 1px 2px black)"),
    ("object-fit", "contain"),
    ("object-fit", "cover"),
    ("object-fit", "fill"),
    ("min-width", "10px"),
    ("max-width", "50%"),
    ("grid-template-columns", "repeat(3, minmax(0, 1fr))"),
    (
        "grid-template-columns",
        "min-content max-content auto 1fr 10px",
    ),
    ("grid-column", "1 / -1"),
    ("grid-row", "span 2"),
    ("border-style", "solid"),
    ("border-style", "dashed"),
    ("border-style", "dotted"),
    ("border-style", "double"),
    ("color", "#123456"),
    ("color", "rgb(1 2 3)"),
    ("color", "hsl(1 1% 1%)"),
    ("color", "oklab(0.7 0.1 0.1)"),
    ("color", "oklch(0.7 0.1 200)"),
    ("font-size", "1.2em"),
    ("font-size", "0.83em"),
    ("font-style", "italic"),
    ("text-transform", "uppercase"),
    ("text-transform", "lowercase"),
    ("text-transform", "capitalize"),
    ("mix-blend-mode", "screen"),
    ("mix-blend-mode", "lighten"),
    ("justify-content", "flex-start"),
    ("justify-content", "flex-end"),
    ("align-items", "baseline"),
    ("align-items", "center"),
    ("list-style-type", "disc"),
    ("list-style-type", "circle"),
    ("list-style-type", "square"),
    ("list-style-type", "decimal"),
    ("list-style-type", "lower-alpha"),
    ("list-style-type", "upper-alpha"),
    ("list-style-type", "lower-roman"),
    ("list-style-type", "upper-roman"),
    ("list-style-type", "none"),
    ("width", "100%"),
    ("width", "min-content"),
    ("width", "max-content"),
    ("width", "fit-content"),
    ("width", "2rem"),
    ("text-shadow", "0 1px 2px black"),
    ("overflow-wrap", "anywhere"),
    ("border-top-left-radius", "4px"),
    ("margin-left", "4px"),
];

fn declare(name: &str, value: &str) -> Result<Styles, Error> {
    let style = style_object(name, value);
    compute_with(
        &format!(r#"{{"type":"div","style":{style}}}"#),
        Base::Browser,
    )
}

/// `{"name":"value"}`.
fn style_object(name: &str, value: &str) -> String {
    format!(r#"{{"{name}":"{}"}}"#, value.replace('"', "\\\""))
}

#[test]
fn refused_css_has_a_hint() {
    let bare: Vec<String> = REFUSED
        .iter()
        .filter_map(|(name, value)| {
            let e = declare(name, value).expect_err(name);
            e.hint().is_none().then(|| format!("{name}: {value}: {e}"))
        })
        .collect();
    assert!(bare.is_empty(), "no hint:\n{}", bare.join("\n"));
}

#[test]
fn what_hints_suggest_works() {
    for (name, value) in INSTEAD {
        if let Err(e) = declare(name, value) {
            panic!("{name}: {value}: {e}");
        }
    }
}

#[test]
fn a_typo_gets_no_hint_about_something_else() {
    for (name, value) in [
        ("display", "flexx"),
        ("align-items", "strech"),
        ("color", "rde"),
        ("width", "10xp"),
        ("width", "inch"),
        ("position", "absolut"),
        ("grid-template-columns", "minmax(10px)"),
        ("color", "oklab(a b)"),
        ("background-image", "linear-gradient(rgb(1, 2, 3), rde)"),
        ("colour", "red"),
    ] {
        let e = declare(name, value).unwrap_err();
        assert_eq!(e.hint(), None, "{name}: {value}");
    }
}

#[test]
fn math_is_read_wherever_a_value_is() {
    for (name, value) in [
        ("width", "calc(100% - 4px)"),
        ("maxWidth", "min(100%, 600px)"),
        ("fontSize", "clamp(24px, 5vw, 48px)"),
        ("padding", "calc(1rem / 2) max(5%, 10px)"),
        ("margin", "calc(-1 * 4px) auto"),
        ("inset", "calc(50% - 10px)"),
        ("lineHeight", "calc(1.2 * 1.1)"),
        ("letterSpacing", "calc(-0.02em)"),
        ("opacity", "calc(1 / 3)"),
        ("flex", "1 1 calc(50% - 8px)"),
        ("flexGrow", "calc(1 + 1)"),
        ("gap", "calc(1em + 2px)"),
        ("borderRadius", "calc(1rem - 2px)"),
        ("border", "calc(1px * 2) solid red"),
        ("rotate", "calc(1turn / 8)"),
        ("translate", "calc(-50% + 4px) 0"),
        ("scale", "calc(3 / 4)"),
        ("boxShadow", "0 calc(2px + 2px) 4px red"),
        (
            "background",
            "url(a) calc(100% - 8px) 4px / calc(50% - 1px) no-repeat",
        ),
        (
            "backgroundImage",
            "linear-gradient(calc(45deg * 2), red calc(50% - 1px), blue calc(50% + 1px))",
        ),
        (
            "gridTemplateColumns",
            "minmax(0, calc(50% - 4px)) repeat(2, 1fr) min(9%, 40px)",
        ),
        ("verticalAlign", "calc(10% + 1px)"),
    ] {
        if let Err(e) = declare(name, value) {
            panic!("{name}: {value}: {e}");
        }
    }
}

#[test]
fn math_that_is_refused_says_why() {
    for (value, says) in [
        ("calc(100%-4px)", "need a space on both sides"),
        ("min(10ch, 50%)", "`10ch` is no number"),
        (
            "clamp(1px, 2px)",
            "clamp() takes a least, a value and a most",
        ),
        ("calc(100% - 4)", "it mixes numbers, lengths or angles"),
        ("calc(4)", "is not a length"),
        ("calc(1px / 0)", "it divides by zero"),
    ] {
        let e = declare("width", value).unwrap_err();
        assert!(e.to_string().contains(says), "{value}: {e}");
    }
}

#[test]
fn font_relative_math_is_known_when_styles_are_computed() {
    let s = browser(
        r#"{"type":"div","style":{"fontSize":"20px"},"children":[{"type":"p","style":
        {"fontSize":"calc(1em + 25%)","width":"calc(2em + 1vw)","marginTop":"max(1em, 10px)",
         "lineHeight":"calc(100% + 5px)"}}]}"#,
    );
    let p = &s[1];
    assert_eq!(p.font_size, Length::Px(25.0));
    assert_eq!(p.width, Size::Length(Length::Px(58.0)));
    assert_eq!(p.margin_top, px(25.0));
    assert_eq!(p.line_height, LineHeight::Length(Length::Px(30.0)));
}

#[test]
fn a_hint_is_for_the_value_written() {
    for (name, value, says) in [
        ("display", "contents", "into the parent"),
        (
            "filter",
            "drop-shadow(0 0 2px red) blur(4px)",
            "only filter",
        ),
        ("width", " ROUND(9px, 4px) ", "`calc()`"),
        ("maxWidth", "60ch", "px, rem, em or %"),
        ("transform", "rotate(4deg)", "`rotate`"),
        ("gridTemplateColumns", "repeat(auto-fit, 9px)", "`repeat(3"),
    ] {
        let e = declare(name, value).unwrap_err();
        assert!(
            e.hint().unwrap_or_default().contains(says),
            "{name}: {value}: {e}"
        );
    }
}
