# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The project's specification, plan and decisions.
- The workspace, its tasks (`tasks.toml`), CI and the licence and advisory gate.
- `otf-treeframe-nodes`, `-style`, `-layout` and `-paint`, moved from Typeset 0.3's
  `otf-typeset-tree`, `-style`, `-layout` and `-paint` with their history and tests.
- `otf-treeframe`: `compose` lays a tree out and paints it, and its `Frame` has the
  boxes, the scene, the element at a point, and the frame as PNG, JPEG, WebP, AVIF,
  raw pixels or SVG. `validate` and `validate_json` list every problem at once. From
  Typeset's `otf-typeset`, less pages and PDF.
- Errors have `ERR_TREEFRAME_*` codes: `UNSUPPORTED`, `INVALID`, `LIMIT` and `CANCELLED`
  (Typeset's were `ERR_TYPESET_*`).
- Fuzz targets for the JSON reader and for everything after it, and checks against
  Tailwind, Lucide, the SVG 1.1 DTD and Chrome, from Typeset.
- `tsr bench`: times a social card against Satori and Takumi, and writes the README's table.
- `tsr typeset:check`: runs Typeset's tests on these crates, in a copy, and compares its
  PNG, SVG and PDF files with those it writes without them.
- Fields: text the caller fills in at layout (`Text::Field`, `Tree::from_json_with`,
  `LayoutOptions::fields`), in place of Typeset's `PageNumber` and `PageCount` nodes.
- `fragment` and `layout_fixed` in `otf-treeframe-layout`, in place of `layout_pages`:
  they cut a layout into pieces, and what makes them pages (margins, blank pages, page
  numbers, the page limit) stays in Typeset.
- `tsr bench:stages`: the time each stage of the social card takes, from the tree to
  the PNG, at three PNG levels.
- The accessibility tree: `Frame::access` says what a frame means (roles, names, states,
  languages, reading order) and `Frame::places` where each part is and what it reads. In
  `otf-treeframe-paint`, `AccessTree` needs no layout and `Places` takes any piece of one.
- `role` and nine `aria-*` attributes on every element, `img` and `svg`. Other `aria-*`
  attributes are errors with a hint.
- `paint_tagged` takes a `Tagger`, which names the tags of the accessibility tree's nodes,
  in place of a PDF `Structure`.
- `Document`: keeps a tree and changes it. `apply` takes a list of `Change`s (text,
  attributes, styles, nodes inserted, removed and moved) and makes all or none, and
  `compose` gives exactly the frame of a new tree. Every node keeps its `NodeId`, which
  `Frame::node_id`, `access_node` and `access_id` give. `LiveTree` in
  `otf-treeframe-nodes` is the tree by itself.
- Focus: `Document::set_focus`, passed on by `AccessTree::focus`.
- `tsr bench:frame`: the time a frame of an interface takes after a small change, with its
  first numbers in `bench/frame.json`.
- Fonts 0.12, 2D-Engine 0.8 and Pixels 0.11. The bundled fonts are used where they are
  compiled in, with no copy on the heap.
- `white-space`, `word-break` and `overflow-wrap` are each element's own inside a
  paragraph, `break-spaces` wraps at its spaces, and `word-spacing` and `text-align-last`
  are new `style` properties (D15).
- Glyph runs in the scene say their letter spacing, so a PDF keeps spaced words whole.
- `max_text_work`, an option of `compose` and `layout`: a paragraph that takes more steps
  to lay out is an `ERR_TREEFRAME_LIMIT` with a hint.
- An inline element with its own `dir` has its padding, border and margin on the sides its
  direction puts them when it wraps, and no space before its end widens a line.
- Lines are in whole pixels as in Chrome, whatever their `line-height`: text moves by less
  than a pixel, and a line of only an image is no longer too high (D15).
- Fixed: a repeated `thead` or `tfoot` lost the `border-spacing` between it and the rows.
- The API docs build without warnings in every set of features; `tsr doc` builds them without
  the default ones too.
- `tsr chrome:print`: the PDFs of `typeset:check` against Chrome's print.
- Fixed: a space after preserved text was dropped; a line of only kept spaces, or of only
  an empty padded element, had no height; and `overflow-wrap: break-word` made boxes
  narrower than their longest word.
- A `Document` keeps its last frame's text, laid out, and the fonts matched for it: a new
  frame lays out only the text that changed. The result is the same (D16).
  `otf-treeframe-layout` has it as `TextCache`.
- `tsr bench:profile`: where layout's time goes in `bench:frame`'s frames, by function.
- Mask tiles are drawn where they lie, without the detour that 2D-Engine's SVG output
  needed before 0.7.
- Image output hands the renderer's pixels to Pixels as they are, which takes sRGB
  premultiplied by alpha since 0.10; the conversion here is gone.
