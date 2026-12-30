<div align="center">

# TreeFrame

***JSX and a CSS subset to laid-out, painted frames, Tailwind included: pure Rust, for screen, image, SVG or PDF***

[crates.io](https://crates.io/crates/otf-treeframe) | [Docs](https://docs.rs/otf-treeframe) | [What is supported](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SUPPORTED.md) | [Specification](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SPEC.md) | [Plan](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/PLAN.md) | [Decisions](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/DECISIONS.md)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> You describe what to draw as a tree of HTML tags, styled with CSS properties
> (`style` objects) or Tailwind classes. TreeFrame lays it out the way a browser
> would and paints it into a 2D scene: an image, an SVG, a frame of an
> interface, or the content of a page for Typeset to turn into a PDF. The tree
> comes as JSON (what a JSX runtime produces) or is built in Rust.

```
JSX ──► tree ──► styles ──► layout ──► paint ──► scene ──► PNG · SVG · screen · PDF
(your    nodes    computed   boxes and  2D-Engine   2D-Engine, otf-pdf
 JS)              per node   positions
```

```rust
use otf_treeframe::{Base, ComposeOptions, Resources, Tree, compose};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;

    let card = Tree::from_json(br##"{"type": "div",
        "className": "flex h-full flex-col justify-between bg-indigo-600 p-16 text-white",
        "children": [{"type": "h1", "className": "text-7xl font-bold",
                      "children": [{"type": "#text", "text": "Hello, TreeFrame"}]}]}"##)?;

    // Tailwind's classes are written for its own resets.
    let options = ComposeOptions::new((1200.0, 630.0)).base(Base::Tailwind);
    let frame = compose(&card, &resources, &options)?;
    std::fs::write("card.png", frame.to_png()?)?; // or frame.to_svg()?, or frame.scene()
    let hit = frame.element_at(600.0, 300.0); // which element is under the pointer
    assert!(hit.is_some());
    Ok(())
}
```

> [!NOTE]
> **Pre-1.0.** The API can change between minor versions; see the
> [changelog](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/CHANGELOG.md). The code comes from
> [Typeset](https://github.com/Open-Tech-Foundation/Typeset), with its history and
> tests.

## Why TreeFrame

| Need | How TreeFrame meets it |
| --- | --- |
| 🎨 **Write it like the web** | HTML tags with the defaults browsers give them, and CSS properties in `style` objects; layout matches what Chrome draws, and is compared with it. |
| 🌬️ **Tailwind, if you want it** | Tailwind classes, checked class by class against the CSS Tailwind itself generates; a feature you can leave out. |
| 🧩 **One tree, every output** | The same tree becomes a PNG, an SVG, a frame on screen or the pages of a PDF; painting stops at a 2D-Engine scene, which 2D-Engine draws or writes as SVG and otf-pdf writes into a PDF. |
| 🖱️ **Ready for interfaces** | The element at a point, an accessibility tree, and a kept `Document` you update instead of rebuilding. |
| 🦀 **Pure Rust** | No browser, no Node, no C libraries; fonts, drawing and images come from the Open Tech Foundation's own crates. |
| 🔒 **Safe on hostile input** | `unsafe` is forbidden; limits on input size, depth, nodes and pixels; every parser is fuzzed; a `CancelToken` stops work from another thread. |
| 🚫 **Nothing silently dropped** | An unsupported class or property is an error that names it and the node, with a hint. |
| 🔁 **Deterministic** | The same input gives the same scene and the same bytes. |

## What it is not

| Not | Use instead |
| --- | --- |
| A document engine (page sizes, headers and footers, page numbers, PDF) | [Typeset](https://github.com/Open-Tech-Foundation/Typeset), which builds on TreeFrame |
| A web engine (HTML and CSS parsing, stylesheets, JavaScript) | A browser; the OTF Web Browser has its own engine for web pages |
| A renderer | [2D-Engine](https://github.com/Open-Tech-Foundation/2D-Engine) draws the scene; [otf-pdf](https://github.com/Open-Tech-Foundation/PDF) writes it into a PDF |
| A UI framework (components, state, events) | A framework on top; TreeFrame gives it layout, a scene, hit-testing and an accessibility tree |

## Compared with other libraries

### Features

<!-- compare:start (written by `tsr compare`; do not edit) -->
|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| **Features drawn right** | **82 of 111** | **110 of 111** | **97 of 111** |
| The same, by how many templates use each | 92% | 100% | 94% |
| Templates with nothing it draws wrong or refuses | 42% | 95% | 63% |
| Drawn wrong or left out, with no error | ❌ 2 | ❌ 1 | ❌ 14 |
| Refused with an error | 27 | 0 | 0 |
| Mistakes in a tree it reports | ✅ 6 of 6 | ❌ 0 of 6 | ❌ 2 of 6 |
| File formats it writes | 5 of 9 | 8 of 9 | 1 of 9 |

Right, by group (✅ all, ⚠️ half or more, ❌ fewer):

|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| Layout | ⚠️ 27 of 35 | ✅ 35 of 35 | ✅ 35 of 35 |
| Tables and lists | ✅ 10 of 10 | ✅ 10 of 10 | ❌ 2 of 10 |
| Text | ⚠️ 21 of 28 | ⚠️ 27 of 28 | ⚠️ 22 of 28 |
| Colour and backgrounds | ❌ 4 of 9 | ✅ 9 of 9 | ✅ 9 of 9 |
| Borders and effects | ⚠️ 16 of 19 | ✅ 19 of 19 | ✅ 19 of 19 |
| Transforms | ❌ 0 of 2 | ✅ 2 of 2 | ✅ 2 of 2 |
| Images and SVG | ⚠️ 4 of 8 | ✅ 8 of 8 | ✅ 8 of 8 |

The features are those that at least 1% of 300 public templates use (100 social cards, 100 invoices, reports, certificates, 100 templates in agent skills), counted by a script. Whether a template has nothing drawn wrong goes by these features one at a time, not by drawing the template. How its styles are written does not count.

**Where TreeFrame is ahead:**

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| table | 26% | ✅ right | ✅ right | ⚠️ differs (19.49%) |
| cells are centred by default | 25% | ✅ right | ✅ right | ⚠️ differs (57.47%) |
| border-collapse | 23% | ✅ right | ✅ right | ❌ ignored |
| vertical-align in cells | 12% | ✅ right | ✅ right | ❌ ignored |
| colspan and rowspan | 9% | ✅ right | ✅ right | ❌ ignored |
| colour emoji (COLR font) | 4% | ✅ right | ❌ ignored | ❌ ignored |
| border-spacing | 4% | ✅ right | ✅ right | ❌ ignored |
| text-shadow | 2% | ✅ right | ✅ right | ⚠️ differs (0.39%) |
| text-shadow, blurred | 2% | ✅ right | ✅ right | ⚠️ differs (0.32%) |
| table-layout: fixed | 2% | ✅ right | ✅ right | ❌ ignored |
| height on a cell | 2% | ✅ right | ✅ right | ❌ ignored |
| sub / sup | 1% | ✅ right | ✅ right | ⚠️ differs (0.37%) |

**Where TreeFrame falls short:**

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| var() | 33% | ❌ refused | ✅ right | ✅ right |
| transform: rotate() scale() | 14% | ❌ refused | ✅ right | ✅ right |
| grid: repeat(auto-fit, minmax()) | 11% | ❌ refused | ✅ right | ✅ right |
| several backgrounds | 9% | ❌ refused | ✅ right | ✅ right |
| min() / max() / clamp() | 9% | ❌ refused | ✅ right | ✅ right |
| background-size, position, repeat | 9% | ❌ refused | ✅ right | ✅ right |
| aspect-ratio | 8% | ❌ refused | ✅ right | ✅ right |
| svg: text | 8% | ❌ refused | ✅ right | ✅ right |
| svg: strokes and dashes | 7% | ❌ refused | ✅ right | ✅ right |
| justify-items / justify-self | 6% | ❌ refused | ✅ right | ✅ right |
| font-variant-numeric | 5% | ❌ refused | ✅ right | ✅ right |
| calc() | 5% | ❌ refused | ✅ right | ✅ right |
| text-decoration: underline | 4% | ⚠️ differs (0.96%) | ✅ right | ⚠️ differs (0.44%) |
| text-wrap: balance | 3% | ❌ refused | ✅ right | ✅ right |
| background-image: url() | 3% | ❌ refused | ✅ right | ✅ right |
| background-clip: text | 3% | ❌ refused | ✅ right | ✅ right |
| color-mix() | 3% | ❌ refused | ✅ right | ✅ right |
| filter: grayscale(), brightness() | 3% | ❌ refused | ✅ right | ✅ right |
| float | 2% | ❌ refused | ✅ right | ✅ right |
| text-underline-offset | 2% | ❌ refused | ✅ right | ✅ right |
| margin-inline / padding-block | 2% | ❌ refused | ✅ right | ✅ right |
| text-indent | 2% | ❌ refused | ✅ right | ✅ right |
| transform-origin | 2% | ❌ refused | ✅ right | ✅ right |
| svg: linearGradient | 2% | ❌ refused | ✅ right | ✅ right |
| repeating-linear-gradient | 2% | ❌ refused | ✅ right | ✅ right |
| backdrop-filter | 2% | ❌ refused | ✅ right | ✅ right |
| svg: transform on g | 2% | ❌ refused | ✅ right | ✅ right |
| decoration colour, style, thickness | 1% | ⚠️ differs (1.32%) | ✅ right | ⚠️ differs (2.03%) |
| clip-path: polygon() | 1% | ❌ refused | ✅ right | ✅ right |

**How styles are written:**

| Styles written as | Templates that do | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| a stylesheet with class selectors | 62% | – | ✅ | ✅ |
| ::before with content | 23% | – | ✅ | ✅ |
| @media (min-width) | 22% | – | ✅ | ✅ |
| Tailwind classes | 7% | ✅ | ✅ | ✅ |

This is a choice, not a score. TreeFrame takes `style` objects and Tailwind classes: Tailwind's breakpoints do what `@media` does with a width, and an element of its own what `::before` does.

A picture is right when at most 0.3% of its pixels are not as in the picture the CSS specifications ask for. Chrome draws that picture; where Chrome breaks a rule, the specification wins.

Drawn 2026-12-30 with TreeFrame 0.1.0, Takumi 2.25.1, Satori 0.67.2 (its SVG drawn by resvg-js 2.6.2) and Google Chrome 159.0.8154.112. Templates counted 2026-12-30.
<!-- compare:end -->

[Every feature, library by library](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/bench/compare/COMPARISON.md).

### Speed and memory

<!-- bench:start (written by `tsr bench`; do not edit) -->
| Template | Library | Called from | Median time | Peak memory, 1 image | Peak memory, 100 images | File |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Social card, 1200 × 630 | **TreeFrame** | Rust | 17.7 ms | 18.0 MB | 25.1 MB | 42 kB |
|  | Takumi 2.25.1 | Rust | 2.29 ms | 18.4 MB | 22.5 MB | 33 kB |
|  | Takumi 2.25.1 | Node | 2.41 ms | 70.8 MB | 76.8 MB | 33 kB |
|  | Satori 0.67.2 + resvg-js 2.6.2 | Node | 20.1 ms | 155 MB | 521 MB | 36 kB |

Memory is the whole process's. Of those called from Node, 52.6 MB is Node by itself.

Measured 2026-12-30 on Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz, Node v26.15.0.
<!-- bench:end -->

The same template in every library, from its tree to a PNG file, each in a
process of its own, with its default settings and fonts loaded once
beforehand. TreeFrame is called from Rust and its time includes reading the
tree from JSON. So is Takumi, in the same way, and its npm package from Node, where
Satori runs.
[bench/](https://github.com/Open-Tech-Foundation/TreeFrame/tree/main/bench) has
the template and the script.

### Reproduce these results

These tables are written by the scripts that measure them. You need Rust
(from rustup, and its 1.101 toolchain for Takumi), Node 24 or later, [tsr](https://tsr.opentechf.org), and Chrome or Chromium for the features:

```sh
git clone https://github.com/Open-Tech-Foundation/TreeFrame
cd TreeFrame
tsr compare   # the features: a few seconds once built; pictures in target/compare/index.html
tsr usage     # which features 300 public templates use: a minute the first time, to download them
tsr bench     # the speed and memory: on Linux, on a machine doing nothing else
```

The libraries' versions are pinned in `bench/package.json`. Chrome is the one you have
(`CHROME` says where), so another version of it may give slightly different percentages.
Times depend on the machine.

## What it does

| Area | |
| --- | --- |
| 📐 **Layout** | Block flow with collapsing margins; inline text with real shaping, bidi and line breaking (through [otf-fonts](https://github.com/Open-Tech-Foundation/Fonts)); flexbox; grid; tables; `relative`, `absolute` and `fixed` positioning and `z-index`; left to right and right to left (`dir`, `rtl:`) |
| ✂️ **Fragmentation** | A layout cut into pieces of a given height, with `break-*`, orphans and widows, and repeated table headers and footers, for pages (in `otf-treeframe-layout`) |
| 🎨 **Style** | `style` objects of CSS properties over base styles: plain HTML's, or Tailwind's preflight; a theme with a colour scheme |
| 🌬️ **Tailwind** | Utilities with breakpoints, `dark:`, arbitrary values and theme overrides |
| 🖌️ **Painting** | Borders, rounded corners, box and text shadows, rings, gradients, masks, blend modes, opacity, transforms, text decorations, images with `object-fit`, and inline SVG |
| 🖱️ **Hit-testing** | The topmost element at a point, in paint order, through clips, transforms and rounded corners |
| ♿ **Accessibility** | Roles, names, states, reading order and bounds of every element, for PDF tags or a screen reader |

What is not in these is an error, not a guess:
[SUPPORTED.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SUPPORTED.md)
lists every tag, property and class it takes, and what to use in place of common
ones it does not. Where drawing differs from a browser's,
[SPEC.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SPEC.md)
says so.

## Built for

| Project | What TreeFrame is for in it |
| --- | --- |
| [**Typeset**](https://github.com/Open-Tech-Foundation/Typeset) | Documents: it adds pages, headers and footers, numbering and PDF output on top. Its layout and painting became TreeFrame, and it is moving to these crates |
| **OTF Web Browser** | Its own interface: tabs, the address bar and menus. Web pages use the browser's own engine |

## Install

```sh
cargo add otf-treeframe
```

All features are on by default:

| Feature | Adds |
| --- | --- |
| `tailwind` | Tailwind's classes in `className`, and its default theme; without it a `className` is an error |
| `raster` | PNG, JPEG, WebP and AVIF output and images in the tree, through [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu) and [otf-pixels](https://crates.io/crates/otf-pixels) |
| `svg` | SVG output, through [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg) |
| `bundled-fonts` | Noto Sans and symbols compiled in, for text your fonts lack |

Without any feature, `compose` still gives the layout, the 2D-Engine scene,
hit-testing and the accessibility tree.

TreeFrame never reads system fonts or files: fonts and images come from you.

### Requirements

| | |
| --- | --- |
| **Rust** | 1.98.1 or newer, as for the other OTF graphics crates (2D-Engine, Fonts, Pixels, PDF, Typeset) |
| **CPU, x86** | x86-64-v3, which has AVX2: Intel Core from 2013 (Haswell), AMD from 2015 (Excavator, and every Ryzen). Many Pentium, Celeron and Atom chips made since lack it |
| **CPU, ARM** | Any 64-bit ARM |

Older CPUs are not supported. Nothing checks for one: TreeFrame may still run there,
but we do not test it or fix problems with it. A virtual machine can hide AVX2 from its
guest; giving it the host's CPU type shows it.

If you build a program for x86 servers or desktops, build all of it for these CPUs:

```sh
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release
```

That program stops with an illegal instruction on an older CPU, so tell its users.

## Crates

| Crate | Role |
| --- | --- |
| [`otf-treeframe`](https://crates.io/crates/otf-treeframe) | **Start here.** `compose`, `Document`, `validate`, image and SVG output |
| [`otf-treeframe-paint`](https://crates.io/crates/otf-treeframe-paint) | Laid-out boxes to a 2D-Engine scene, the element at a point, the accessibility tree; no renderer |
| [`otf-treeframe-layout`](https://crates.io/crates/otf-treeframe-layout) | The box tree, layout and fragmentation |
| [`otf-treeframe-style`](https://crates.io/crates/otf-treeframe-style) | Base styles, `style` objects and Tailwind classes to computed styles |
| [`otf-treeframe-nodes`](https://crates.io/crates/otf-treeframe-nodes) | The input tree: node types, the JSON reader, limits and errors |

## Design

| Pillar | In one line |
| --- | --- |
| **Tree in, frame out** | Styles, layout and paint, and nothing before or after them: no parsing of HTML, no rasterising. |
| **One walk** | The scene, hit-testing and the accessibility tree's positions come from one walk of the boxes, so they always agree. |
| **One engine, two entry points** | `compose` once, or keep a `Document` and `apply` changes; an update gives exactly what a fresh `compose` gives. |
| **Built for live use** | Stable node identity, layout cacheable per node, paint that can use layers, damage reporting; text is reused across frames, the rest comes later. |
| **Own the stack** | Text from otf-fonts, scenes from 2D-Engine, images from otf-pixels. The few other crates come in through these, such as HarfRust, Skrifa and ICU4X for text. |

## Documentation

| Doc | Purpose |
| --- | --- |
| [SUPPORTED.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SUPPORTED.md) | Every tag, property and class it takes, for writing trees |
| [SPEC.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/SPEC.md) | What it does: input, styles, layout, outputs, entry points, limits |
| [DECISIONS.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/DECISIONS.md) | Each decision, what was rejected, and the open questions |
| [PLAN.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/PLAN.md) | Milestones and their checks |
| [CHANGELOG.md](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/CHANGELOG.md) | What changed, per release |

## Develop

```sh
tsr ci        # fmt, clippy, tests, docs
tsr deny      # licences, advisories, duplicate crates
tsr fuzz      # a short run of every fuzz target (nightly + cargo-fuzz)
```

Tasks are defined in `tasks.toml` and run with [tsr](https://tsr.opentechf.org).
`tsr --list` shows the rest: the Tailwind, SVG and Chrome checks, the benchmark and
the check against Typeset.

## License

Apache-2.0 — see [LICENSE](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/LICENSE) and [NOTICE](https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/NOTICE).
