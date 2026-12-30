# TreeFrame — Specification

**What** the project does. Why is in [DECISIONS.md](DECISIONS.md), and when in
[PLAN.md](PLAN.md).

Status: **draft.** §3 to §5 and §9 describe the code as it moved from Typeset's
`docs/PLAN.md` §3 to §5 and §7. The full lists of tags, properties, classes, limits
and refusals are in [SUPPORTED.md](SUPPORTED.md), generated from the engine's tables.

---

## 1. Scope

Turn a tree of styled elements into laid-out, painted boxes:

```
tree ──► styles ──► layout ──► paint ──► 2D-Engine scene
```

**Users:** Typeset (documents and PDF), the OTF Web Browser's own interface (tabs,
address bar, menus), image generation (social cards, badges), and later app
frameworks.

**It is not:**
- **A document engine.** No page sizes, margins, page numbers, headers and
  footers, or PDF. Those are Typeset's.
- **A web engine.** No HTML or CSS parsing, no cascade of stylesheets, no
  JavaScript. Web pages use the browser's own engine.
- **A renderer.** It stops at a scene. 2D-Engine rasterises it, writes SVG, and
  later composites it; otf-pdf writes it into a PDF.
- **A UI framework.** No components, state, events, focus or animation. It gives
  a framework what it needs underneath: layout, a scene, hit-testing and an
  accessibility tree (§7).

## 2. Crates

| Crate | Holds | From Typeset | Depends on |
|---|---|---|---|
| `otf-treeframe-nodes` | Node types, node paths, limits, errors, the JSON reader, cancelling | `otf-typeset-tree` | nothing outside |
| `otf-treeframe-style` | Style objects, base styles, theme, computed styles; Tailwind classes behind the `tailwind` feature | `otf-typeset-style` | `-nodes` |
| `otf-treeframe-layout` | Box tree; block, inline, flex, grid, table and positioned layout; fragmentation into given areas | `otf-typeset-layout` | `-nodes`, `-style`, otf-fonts |
| `otf-treeframe-paint` | Painting into a scene; the element at a point; the accessibility tree | `otf-typeset-paint` | the above, 2D-Engine scene and draw |
| `otf-treeframe` | Front door: `compose`, `Document`, `validate`, image and SVG output | parts of `otf-typeset` | the above; Pixels, 2D-Engine CPU and SVG behind features |

- Every crate forbids `unsafe`.
- `otf-treeframe-paint` never depends on a renderer, a PDF crate or Pixels. A
  check fails the build if one creeps in.

## 3. Input

A tree, built directly in Rust or read from JSON by our own reader, with limits.

```jsonc
{ "type": "div", "className": "flex gap-4 p-6", "style": { "width": 320 },
  "id": "totals", "children": [
    { "type": "#text", "text": "Total" },
    { "type": "img", "src": "logo", "className": "h-8" },
    { "type": "a", "href": "#totals", "children": [] } ] }
```

- **Node kinds:** container (any tag), text, image (`img`), vector
  (`svg` with `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`,
  `polygon` and `g`, styled by `fill`, `stroke`, `stroke-width`, `viewBox`). This covers inline
  icon sets such as Lucide, which agents use constantly.
- **Tags:** default styles for `div p span h1–h6 ul ol li table thead tbody
  tfoot tr th td caption a img strong em b i u s small sub sup br hr code pre section
  article header footer nav main aside figure figcaption blockquote address
  mark`, from the base styles (§4). Any other tag is an error.
- **`src`:** a key into `resources.images`, or the bytes themselves.
- **`a href`:** `https://…`, `mailto:…` and `tel:…` become links, checked
  for shape (a `mailto:` holds addresses and `?name=value` headers, RFC 6068;
  a `tel:` a global `+` number or a local one with `phone-context`, RFC 3966);
  `#id` jumps to the node with that `id`. Other schemes are unsupported.
- **`alt`:** on `img` and `svg` (HTML's `svg` has none): what it shows, in
  words; `""` says it is decoration. **`scope`:** on `th`, as in HTML. Both
  are for the accessibility tree (§6).
- **`role`** and **`aria-*`:** on any container, `img` and `svg`, for the accessibility
  tree; they change no drawing. `role` takes one ARIA role. The attributes read are
  `aria-label`, `aria-description`, `aria-hidden`, `aria-disabled`, `aria-checked`,
  `aria-expanded`, `aria-selected`, `aria-pressed` and `aria-current`; `true` and `false`
  may be booleans or strings. Any other `aria-*`, or a role not listed in
  [SUPPORTED.md](SUPPORTED.md), is an unsupported error with a hint.
- **`dir`:** `"ltr"`, `"rtl"` or `"auto"`, inherited, `ltr` when no node
  sets it. It sets the base direction of the paragraphs inside (and CSS
  `direction`: `text-start`, logical classes such as `ps-*` and `space-x-*`,
  flex rows and block placement follow it), and decides whether `rtl:` and
  `ltr:` classes apply. `auto` takes the direction of the first strong
  character of the text inside, skipping nodes with their own `dir`, as
  HTML does; it suits user-supplied text such as names. On an inline
  element it isolates the text, as HTML does: what is inside does not
  reorder what is around it.
- **`lang`:** a BCP 47 tag (`en`, `he-IL`, `sr-Latn`), checked for shape,
  inherited. It is its text's language for otf-fonts (language forms, line
  breaks), each span having its own, and for `text-transform`, which reads a word across elements (CSS Text 3 §1.5; Chrome maps each alone).
  The root's is the document's language.
- **Fields:** text the caller fills in at layout, such as a page number. A field is a
  node whose `type` is one of the names the caller gives the reader; it has no other
  property. With no names given, which is the default, such a `type` is an error like
  any other. `otf-treeframe-layout` asks the caller for each field's text by its name,
  its number in the tree and the area it is for (§5). A field that gets none is an
  error at its node, and `compose` gives none.

## 4. Styles

- **The core is a CSS subset,** written as style objects on each element. It
  works with no Tailwind.
- **Tailwind classes** (`className`) are an optional layer, the `tailwind`
  feature, that turns classes into the same style values. Classes are checked
  against Tailwind's own output.
- **A theme** (colours, fonts, spacing, breakpoints, colour scheme) and **base
  styles** (Tailwind's preflight, or the HTML spec's defaults).
- Anything not supported is an error that names the node and the property or
  class, with a hint. Nothing is ignored silently.

**Base styles** (`base`, an option of every output):
- **`Base::Browser`**, the default: the HTML spec's UA stylesheet (§15.3).
  Headings are large and bold, paragraphs, lists and quotations have
  margins, `ul` nests disc, circle and square, `ol` counts, links with an
  `href` are blue and underlined, and boxes are `content-box`. The root has
  no margin of its own. One rule is not the
  spec's but Chrome's and Firefox's: a `font-family` of exactly `monospace`
  starts from 13 px, and sizes that only follow their parent's (`em`, `%`,
  none) scale by 13/16 with it.
- **`Base::Tailwind`**: Tailwind's preflight over it, which its classes are
  written for: no margins or list markers, `border-box`, 0 px solid borders.
- In both, nothing breaks right after a heading, and `th` takes an
  alignment set above it, as browsers have it.

**The CSS core** is every property in [SUPPORTED.md](SUPPORTED.md), in `style`
objects. It is complete without Tailwind: with the `tailwind` feature off,
a non-empty `className` is `ERR_TREEFRAME_UNSUPPORTED` with a hint. CI builds
and tests that (`tsr test:css`).

**List markers** hang outside the item (`list-style-position: inside` is
unsupported): bullets are shapes at the size and place Chrome draws them,
numbers (decimal, alpha, roman) are text ending a space before the item.

**Value syntax and variants:**
- Arbitrary values (`w-[120px]`, `text-[#0f766e]`) and the `/` opacity
  modifier (`text-green-600/20`) are supported.
- Breakpoint variants (`md:`, `lg:`) are checked against the width the tree is laid
  out in, and `print:` always applies.
- `dark:` applies when the `color_scheme` option is `Dark` (default
  `Light`), the core's `prefers-color-scheme`. The scheme sets no colour
  itself, and the image background stays what its option says.
- `hover:`, `focus:` and the other state variants are errors.
- Units: CSS px (1/96 in) and `rem` = 16 px; the default spacing step is
  0.25 rem.
- `calc()`, `min()`, `max()` and `clamp()` work wherever a length, percentage, number or
  angle does, nested too, with `+`, `-`, `*`, `/` and `pi`. In a class, operators need no
  spaces around them. A result out of a property's range is the nearest value in it. Other
  math functions, such as `round()`, are errors with a hint.

**Hints, validation and the reference:**
- Every known gap is in a table with a hint: tags and attributes in
  `otf-treeframe-nodes`, classes, variants, `style` properties, their values
  and what only layout refuses in `otf-treeframe-style`. Errors carry the hint, render
  errors included.
- `validate` runs every check the tree, its computed styles, the images
  and the fonts decide, in the order rendering makes them, but collects
  every problem instead of stopping: options, styles, images, then what
  layout checks before measuring (table structure and collapsed borders,
  `vertical-align` on inline boxes,
  masks on inline elements, SVG paint and paths, text with no font), and last
  what is wrong with an image's own options. The first
  diagnostic is always the error `compose` returns. A test replays the
  fuzz corpus to keep them in step, and the render fuzz target asserts it.
- Only what needs the layout or the painted scene is left to rendering: a paragraph past
  `max_text_work`, more layers inside each other than 2D-Engine takes (256), and what SVG
  1.1 cannot express.

**Compositing** (CSS Compositing 1, Masking 1, Filter Effects 1):
- A stacking context is an isolated group. It gets a layer when something in
  it blends, so a blend stops at `isolate`, a `z-index`, opacity, a
  transform, a filter or a mask, and passes through plain clips.
- Opacity, blending, isolation and `drop-shadow()` on an inline element
  apply to all it holds as one, over every line. A mask there is an error,
  as is an absolute box inside such an element.
- `drop-shadow()` takes the blur's standard deviation, `text-shadow` a blur
  radius, twice that. Text casts its shadow as if opaque, whatever its own
  colour's alpha.
- **Backgrounds** (CSS Backgrounds 3): up to 16 layers, each a gradient or an image by its
  key, with their own size, position, repeat, origin and clip. A list shorter than the
  images' repeats. An image starts on the padding box and goes on under a border that
  shows it. `background-attachment` is not read: nothing scrolls.
- **Gradients** (CSS Images 3 and 4): linear, radial and conic, repeating or not, blended in
  sRGB, Oklab or Oklch (by the shorter way round the hues). SVG output has no conic
  gradients: one is an error there.
- **`background-clip: text`** cuts a background to the text inside the element, with its
  decorations, whatever its colour and opacity. The text of absolute and fixed boxes in it
  does not count, nor, for an inline element, that of the inline blocks in it.
  `-webkit-text-fill-color` paints the text instead of `color`.
- One `background-blend-mode`, `mask-size`, `mask-position` and so on
  applies to every layer; lists of them are not read.
- **Dashed and dotted borders:** each side in its own style. A side has a whole number of
  dashes (twice as long as wide, three times under 3 px) or round dots, one at each end,
  about a width apart.
- A glyph that is a bitmap in its font (`CBDT`, `sbix`) is an
  `ERR_TREEFRAME_UNSUPPORTED`; colour glyphs are drawn from `COLR`.

## 5. Layout

Block and inline layout with text from otf-fonts (shaping, bidi, line breaking,
whole-pixel metrics), flexbox, grid, tables, relative, absolute and fixed
positioning, `z-index`, overflow clipping and transforms.

**Layout:**
- **Block and inline:** margins, padding and borders. Text lines come from
  otf-fonts' rich-text layout. Inline images and inline-blocks sit on the
  line as atoms.
- **Line heights:** a font's ascent and descent, and the space above its text, are whole
  pixels, as in Chrome; a line's height is not rounded where `line-height` sets it.
- **Lines:** `white-space`, `word-break`, `overflow-wrap`, `letter-spacing` and
  `word-spacing` are each element's own; between two elements, the `white-space` of the one
  around both decides whether a line can end. `text-align-last` aligns a paragraph's last
  line and each line before a `br`. A line with nothing on it but kept spaces, or an empty
  inline element with a margin, padding or border at its sides, is still a line.
- **`dir` on an inline element** isolates its text, and its start edge is on its own start
  side: the right in right-to-left, on its first line.
- **Work:** a paragraph takes at most `max_text_work` steps, a few seconds by default;
  more is `ERR_TREEFRAME_LIMIT`.
- **Flex:** the full single-line and wrapping algorithm, including `grow`,
  `shrink`, `basis` and `gap`.
- **Grid (simple):** fixed, `fr` and `auto` tracks; `gap`; column and row
  spans; items placed in order; `justify-content` and `align-content`
  place the tracks. No named areas and no subgrid.
- **Table:** fixed and automatic column widths, `colspan` and
  `rowspan` (0 is to the end of the row group), and captions above or below
  the grid, as wide as the table and outside its border and background.
  Both border models: collapsing (preflight's default; borders on the
  table, row groups, rows and cells merge per CSS 2 §17.6.2.1) and separate
  with `border-spacing`. `thead` first and `tfoot` last; cells stretch to
  their row and align their content by `vertical-align` (middle by default),
  whatever their own `height`; `text-top`, `sub`, lengths and the like mean `baseline`.
  Height that a spanning cell or the table's own `height` adds is shared as
  Chrome shares it (measured: `row_heights_are_shared_as_in_chrome`). The
  backgrounds of rows and row groups show behind their cells only, a
  spanning cell showing those of the row it starts in. Rows a cell spans
  stay in one area when they fit; past that the cell goes on with its rows.
  A caption stays with its table's first or last rows. A grid may have a
  million cells, columns times rows; columns that only a `colspan` makes
  are dropped, as in browsers.
  A `tr` directly in a `table` gets an implied `tbody`, as HTML's parser
  gives it. Not yet, each an `ERR_TREEFRAME_UNSUPPORTED`: `col` and
  `colgroup` (and Tailwind's `table-column*`); table parts outside a table; other misplaced table content (text, a
  block, or a cell where a row or group belongs); dashed and dotted
  collapsed borders. Collapsed outer borders lie wholly inside the table's
  box, as in CSS Tables 3 and browsers (CSS 2.1 §17.6.2 put half of each
  outside): a table with 1 px collapsed borders around two 20 px cells
  measures 43 px. Cells meet in the middle of
  the lines between them, and lines are drawn on whole pixels, as in Chrome.
  Column widths are Chromium's algorithm (`table_layout_utils.cc`, CSS Tables
  3 §3.9.3), also for `colspan`, percentages and columns with a width.
  `scripts/chrome/tables.mjs` measures tables in Chrome for the front door's `tests/tables.rs`;
  with `--random` it measures random ones for a sweep. One Chrome quirk is
  left out: a collapsing table with no border at all on the right of a row
  takes the next row's left one for it.

**Fragmentation:** a layout can be cut into pieces of a given height, all the same
(`fragment` in `otf-treeframe-layout`). What the pieces are, and what goes around them,
is the caller's: Typeset makes them pages.

- **How:** the flow is laid out once at the area's width, then cut at break points:
  between lines, and between in-flow siblings (blocks, flex column items, grid rows,
  table rows). A table row, a `thead` or `tfoot`, an inline block, a flex row, an image
  or a transformed box moves whole; a box taller than an area breaks inside it as a
  last resort, and is cut through if nothing else fits. A margin at a break is dropped.
- **Lines:** orphans and widows default to 2. Headings keep with the next block
  (`break-after: avoid`).
- **Tables:** `thead` and `tfoot` repeat in each area, and a row stays whole unless it
  is taller than one. The `border-spacing` beside a repeated one is there as well.
- **Explicit breaks** come from `break-before`, `-after` and `-inside`.
- **Boxes cut by a break** have no border, radius or padding at the cut, and run to
  the end of the area, as Chrome draws them (`box-decoration-break: slice`, the
  default). With `clone` each piece has its own, and the content makes room for them.

- **Sides:** a break to `left`, `right`, `recto` or `verso` is a break like any other;
  the caller is told the side, before each piece, and decides what to do about it.
- **A limit** on the number of pieces is the caller's: it can refuse each one, and the
  work stops there.
- **`fixed` boxes** are not in the pieces. The caller gets them for each area, with that
  area's fields (`layout_fixed`), placed in the frame or in a larger rectangle around
  it (`fixed_area`), such as a page with its margins.

## 6. Outputs

| Output | What it is |
|---|---|
| **Layout** | `Frame::layout`: each box with its element, position and size |
| **Scene** | `Frame::scene`: a 2D-Engine scene, plus the fonts and images its handles name; handles can be shared between scenes; glyph runs say their letter spacing |
| **Hit-testing** | `element_at(x, y)`: the topmost element there, in paint order, respecting clips, transforms and rounded corners |
| **Accessibility tree** | `access()`: each part's role, name, states and language, in reading order. `places()`: its bounds and the text it shows. No platform API and no PDF: callers map it (Typeset to PDF tags, the browser to the operating system) |
| **Image and SVG** | `Frame::to_image` and `to_svg`, helpers on the scene: PNG, JPEG, WebP or AVIF through Pixels; SVG through 2D-Engine. A `Renderer`, kept by the caller, gives the same images and keeps the letters it has drawn for the next |

Painting, hit-testing and the accessibility tree's bounds are made by one walk of the
laid-out boxes, so they always agree.

**What the accessibility tree says** comes from the tree and its styles, before layout:
- **Roles** are ARIA's: the element's own, or what `role` says. Text, a list item's
  marker, and text beside boxes (`Run`) are nodes too. `div` and `span` are not, unless
  they have a label or state, their own language, or are a box in a line of text.
- **Left out:** `display: none`, `aria-hidden`, an image with `alt=""`, and an `svg` with
  no `alt` or label. The last are listed, for a caller that checks.
- **Reading order** is the tree's, whatever paints first.
- **A name** is the `aria-label`; else the `alt`; else, for headings, links, buttons,
  cells and the like, the text inside; for a table or figure, its caption.
- **A box that repeats** on a later piece (`thead`, `fixed`) is one node, and has bounds
  only where it is first.

## 7. Entry points

- **`compose(tree, resources, options)`:** style, lay out and paint once, and
  return the outputs, as a `Frame`. For documents, images and anything static.
- **`Document`:** keeps the tree. `apply(changes)` updates it, and `compose` returns the
  outputs again.

Both run the same code. **The outputs after any `apply` are exactly those of a
fresh `compose` of the same tree.** A test of random edits holds this.

**`Document`:**
- **Identity:** every node, text included, has a `NodeId`. It stays the same through
  every change, moves too, and is never given to another node. A `Frame` says which node
  each box and each part of the accessibility tree is (`node_id`, `access_node`,
  `access_id`).
- **Changes:** set a text node's text; set or take away an attribute, from its text as in
  JSON, or one `style` property; insert a node with all it holds, before a child or last;
  remove one; move one. A tag cannot change. An `svg`'s shapes are not nodes: insert a new
  `svg`.
- **All or none:** `apply` makes a list of changes in order. The tree they leave is
  checked by the rules and limits a new one is; on an error it is as it was. Classes and
  `style` values are checked by `compose` and `validate`, as for a new tree.
- **Focus:** `set_focus` puts it on an element, and `access().focus()` passes it on. It
  changes no drawing. It moves with its element, and is lost when that is removed. The
  element is in the accessibility tree even if it would mean nothing otherwise, unless it
  is not displayed or is `aria-hidden`.

**Rules that keep live use possible** (60 frames a second is later work, not a
feature of the first release):
- every node has a stable identity across updates;
- layout results can be cached per node;
- paint can put content in separate layers;
- `compose` on a `Document` can report which areas changed.

## 8. Resources

Fonts and images come from the caller, as bytes or decoded values. A small set of
bundled fonts (OFL) is behind the `bundled-fonts` feature and never replaces a
caller's font by name. No system fonts, no I/O.

## 9. Limits and errors

- No I/O, no `unsafe`, no panic on any input. The JSON reader, the style parser
  and layout are fuzzed.
- **Limits, each with a default and an error that names it:** nodes, depth, text
  bytes, image size, decoded image pixels, output pixels, layout work.
- **Cancelling** with a `CancelToken`, checked between nodes while computing styles,
  laying out and painting, and between images. Rasterising and encoding one image runs
  to its end.
- **Stack:** layout and painting recurse once per level of nesting. The default depth
  limit, 128, fits a 2 MiB thread stack in a release build (4 MiB in debug).
- **Errors** have a stable code (`ERR_TREEFRAME_*`), the node path, the property
  or class at fault, a message and a hint. `validate` returns every problem
  rendering would meet before layout, in the order rendering meets them.
- **Text stays text.** Nothing in it is parsed as markup.

## 10. Conformance

- **Chrome:** golden templates rendered by Chrome and by TreeFrame stay within a
  set difference; positions of boxes and `element_at` are compared with Chrome's.
- **Tailwind:** every supported class is checked against Tailwind's own output.
- **SVG output** validates against the SVG 1.1 DTD.
- Goldens are byte-identical across runs, and a moved golden is explained.
