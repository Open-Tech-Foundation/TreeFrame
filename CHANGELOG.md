# Changelog

All notable changes to the `otf-treeframe` crates are documented in this file. The crates
release in lockstep: one version, one set of notes.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-30

The first release. Nodes, styles, layout and painting come from
[Typeset](https://github.com/Open-Tech-Foundation/Typeset), with their history and tests;
pages and PDF stay there.

### Added
- **otf-treeframe:** `compose` lays out a tree of HTML-like tags, styled with `style`
  objects or Tailwind classes, and paints it. Its `Frame` has the boxes, the 2D-Engine
  scene, the element at a point, and the frame as PNG, JPEG, WebP, AVIF, raw pixels or
  SVG. Images, SVG, Tailwind and the bundled fonts are features.
- **otf-treeframe:** `validate` and `validate_json` list every problem in a tree at once.
- **otf-treeframe:** `Document` keeps a tree and changes it. `apply` takes a list of
  `Change`s (text, attributes, styles, nodes inserted, removed and moved) and makes all or
  none, and `compose` gives exactly the frame of a new tree. Every node keeps its
  `NodeId`, and `set_focus` says which has the focus. Text that did not change is not laid
  out again.
- **otf-treeframe:** the accessibility tree: `Frame::access` says what a frame means
  (roles, names, states, languages, reading order), and `Frame::places` where each part is
  and what it reads.
- **otf-treeframe-nodes:** the input tree, its strict JSON reader, limits, and errors that
  name the node, with a hint: `ERR_TREEFRAME_UNSUPPORTED`, `_INVALID`, `_LIMIT` and
  `_CANCELLED`. `LiveTree` is the tree a `Document` keeps.
- **otf-treeframe-nodes:** `role` and nine `aria-*` attributes on every element, `img` and
  `svg`. Other `aria-*` attributes are errors with a hint.
- **otf-treeframe-style:** base styles as browsers have them, or Tailwind's preflight;
  `style` objects; and Tailwind 4.3.5's classes.
- **otf-treeframe-style:** a hint on each common CSS property and value that is refused,
  such as `transform`, `float` and `display: contents`. The values are gaps of a new kind,
  `GapKind::Value`, listed in `docs/SUPPORTED.md`.
- **otf-treeframe-style, otf-treeframe-paint:** backgrounds in layers, each an image or a
  gradient with its own size, position, repeat, origin and clip, as `style` properties, the
  `background` shorthand and Tailwind classes. Conic and repeating gradients, and blending
  in Oklch. `background-clip: text` and `-webkit-text-fill-color`, for gradient text.
- **otf-treeframe-style:** `calc()`, `min()`, `max()` and `clamp()` wherever a length, a
  percentage, a number or an angle is, in `style` objects and Tailwind classes
  (`w-[calc(100%-40px)]`). `Length::Calc` is what layout resolves; `Length` is `Clone`, no
  longer `Copy`, and `Length::at` gives its px.
- **otf-treeframe-layout:** block, inline, flex, grid and table layout, and positioning,
  left to right and right to left. Lines are in whole pixels, as in Chrome.
- **otf-treeframe-layout:** `fragment` and `layout_fixed` cut a layout into pieces, for
  pages. `LayoutOptions::fields` fills in text that only the caller knows, such as page
  numbers (`Text::Field`).
- **otf-treeframe-layout:** `max_text_work`, also an option of `compose`: a paragraph that
  takes more steps to lay out is an `ERR_TREEFRAME_LIMIT`.
- **otf-treeframe-paint:** `paint` draws a layout into a scene, and `element_at`,
  `AccessTree` and `Places` read the same layout. `paint_tagged` takes a `Tagger`, which
  names the tags for a tagged PDF.
- **otf-treeframe:** `Renderer` draws many frames as images, keeping the letters it has
  drawn. Each image is the one `Frame::to_image` gives.
- Requirements: Rust 1.98.1, and an x86-64-v3 or 64-bit ARM CPU. Older CPUs are not supported.
- `tsr bench` measures the time and memory a social card takes, against Satori and Takumi,
  for the README's table.
- `tsr compare` draws many features with TreeFrame, Takumi, Satori and Chrome, and writes
  the README's scores and `bench/compare/COMPARISON.md`. The CSS specifications decide what
  is right, also where Chrome does not follow them. The scores count the features that real
  templates use: `tsr usage` finds them in 300 public ones.

### Changed from Typeset 0.2
- Error codes are `ERR_TREEFRAME_*`, not `ERR_TYPESET_*`.
- Fields take the place of the `PageNumber` and `PageCount` nodes, and `fragment` and
  `layout_fixed` that of `layout_pages`.
- `white-space`, `word-break` and `overflow-wrap` are each element's own inside a
  paragraph, `break-spaces` wraps at its spaces, and `word-spacing` and `text-align-last`
  are new `style` properties.
- Shadows, opacity and other effects on small elements draw much faster in a large image:
  2D-Engine 0.9 gives a layer only the room its content needs. No pixel changes.
- PNG files are smaller (Pixels 0.12). One whose every pixel is opaque
  has no alpha channel. No pixel changes.
- Dashed and dotted borders have whole dashes and dots, the same at every corner, closer
  together than before.
- A glyph that is a bitmap in its font is an error with a hint; it was left out.
- Text moves by less than a pixel, to where Chrome has it, and what is below a line of only
  an image by up to 3 px.
- An inline element with its own `dir` has its padding, border and margin on the sides its
  direction puts them when it wraps, and no space before its end widens a line.
- `validate` and image output report bad image options after the tree's problems, not before.
- Glyph runs in the scene say their letter spacing, so a PDF keeps spaced words whole.

### Fixed since Typeset 0.2
- A repeated `thead` or `tfoot` lost the `border-spacing` between it and the rows.
- A space after preserved text was dropped.
- A line of only kept spaces, or of only an empty padded element, had no height.
- `overflow-wrap: break-word` made boxes narrower than their longest word.
- A dashed or dotted border was solid unless all four sides were alike.
- Content in a table cell with its own `height` was at the top, not where `vertical-align`
  puts it, and `text-top`, `text-bottom` and lengths on a cell were not its baseline.
- A gradient under a border that shows it ran on, where it should start again.
