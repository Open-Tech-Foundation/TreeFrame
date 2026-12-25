# TreeFrame — Specification

**What** the project does. Why is in [DECISIONS.md](DECISIONS.md), and when in
[PLAN.md](PLAN.md).

Status: **draft.** The code exists in Typeset today (`otf-typeset-tree`, `-style`,
`-layout`, `-paint`) and moves here in M1. Today's behaviour is described in
Typeset's `docs/PLAN.md` §3–§5 and §7 and `docs/SUPPORTED.md`; those sections move
here with the code and replace the pointers below. Where this spec and Typeset's
current behaviour differ, the difference is a decision to record, not a silent
change.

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

The tree: element nodes (any supported tag), text, images and inline vector
graphics (`svg` and its shapes), with `className`, `style`, `id`, `dir`, `lang`,
`alt`, `href` and `scope`. Built directly in Rust or read from JSON by our own
reader, with limits.

*Moves from Typeset `docs/PLAN.md` §3 in M1.* Node kinds that only make sense on
pages (Typeset's `PageNumber`) are an [open question](DECISIONS.md#open-questions).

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

*Moves from Typeset `docs/PLAN.md` §4 and `docs/SUPPORTED.md` in M1.*

## 5. Layout

Block and inline layout with text from otf-fonts (shaping, bidi, line breaking,
whole-pixel metrics), flexbox, grid, tables, relative, absolute and fixed
positioning, `z-index`, overflow clipping and transforms.

**Fragmentation:** layout can flow content through a sequence of areas of given
sizes, honouring `break-*`, orphans and widows, repeated table headers and boxes
cut at a break. Which areas, and what goes around them, is the caller's: Typeset
makes them pages.

*Moves from Typeset `docs/PLAN.md` §5 in M1.*

## 6. Outputs

| Output | What it is |
|---|---|
| **Layout** | Each box with its element, position and size |
| **Scene** | A 2D-Engine scene, plus the fonts and images its handles name; handles can be shared between scenes |
| **Hit-testing** | `element_at(x, y)`: the topmost element there, in paint order, respecting clips, transforms and rounded corners |
| **Accessibility tree** | Each element's role, name (text, `alt`), states, reading order and bounds. No platform API and no PDF: callers map it (Typeset to PDF tags, the browser to the operating system) |
| **Image and SVG** | Helpers on the scene: PNG, JPEG, WebP or AVIF through Pixels; SVG through 2D-Engine |

Painting, hit-testing and the accessibility tree are made by one walk of the laid
out boxes, so they always agree.

## 7. Entry points

- **`compose(tree, resources, options)`:** style, lay out and paint once, and
  return the outputs. For documents, images and anything static.
- **`Document`:** keeps the tree. `apply(changes)` updates it (text, attributes,
  children), and `compose` returns the outputs again.

Both run the same code. **The outputs after any `apply` are exactly those of a
fresh `compose` of the same tree.** A test of random edits holds this.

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
- **Cancelling** with a `CancelToken`, checked between nodes and images.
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
