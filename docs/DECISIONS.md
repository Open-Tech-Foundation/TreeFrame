# TreeFrame — Decisions

Each decision, why, and what was rejected. New ones are appended; replaced ones
are marked, not deleted.

- **Accepted:** approved by the maintainer.
- **Proposed:** recommended while writing the documents. **Not approved yet**, and
  nothing may be built on it until it is.

Decisions carried over from Typeset name their Typeset section (`Typeset PLAN §8`).
[Open questions](#open-questions) are at the end.

---

## Accepted

## D1: One project for laying out and painting a tree
2026-12-26. Typeset's tree, style, layout and paint crates move here. They are not
about documents: the browser draws its interface with them, and images and apps
need them without pages or PDF. Typeset keeps what is about documents (pages,
headers and footers, numbering, PDF) and builds on this project.
*Rejected:* keeping them in Typeset, which makes the browser depend on a document
engine; a painter-only split, which leaves the tree, styles and layout behind.

## D2: The name TreeFrame
2026-12-26. A tree goes in, a frame comes out. Crates are `otf-treeframe-*`; the
input crate is `-nodes`, so no crate is called `treeframe-tree`.
*Rejected:* Render (too generic, and this project does not rasterise), Compose and
View (generic), Frame (the browser already uses the word for iframes and
animation frames), SceneBuilder (a 2D-Engine type), names from printing history.

## D3: Moved with history, behaviour unchanged
2026-12-26. Code moves from Typeset with its git history and its tests. Typeset's
PNG, SVG and PDF goldens stay byte-identical, and its tagged PDFs still pass
veraPDF. Any change in behaviour during the move needs its own entry here.
*Rejected:* a rewrite; changing behaviour while moving, which hides regressions.

## D4: The CSS subset is the core; Tailwind is a layer
2026-12-26, from Typeset 0.2. Style objects always work. Tailwind classes are the
`tailwind` feature and produce the same style values, checked against Tailwind's
own output.
*Rejected:* Tailwind as the only way to style; a stylesheet cascade, which is the
browser's page engine's job.

## D5: Fragmentation here, pages in Typeset
2026-12-26. Flowing content through areas of given sizes, with `break-*`, orphans
and widows, repeated table headers and boxes cut at a break, is part of CSS layout
and stays here. Page sizes, margins, left and right pages, blank pages, page
numbers and fixed headers and footers are Typeset's. Where Typeset's
`paginate.rs` divides between the two is settled during the move
([Q2](#q2-where-paginaters-divides)).
*Rejected:* all fragmentation in Typeset, which would duplicate layout there.

## D6: Outputs: layout, scene, hit-testing, accessibility tree
2026-12-26. One walk of the laid-out boxes makes the scene, answers `element_at`
and builds the accessibility tree, so they cannot disagree. The accessibility tree
holds meaning only (roles, names, states, order, bounds). Mapping it to PDF tags
is Typeset's; to an operating system's accessibility API, the browser's or an app
framework's.
*Rejected:* tagging tied to PDF, as in Typeset's `structure.rs` today; platform
accessibility code here.

## D7: Stops at a scene
2026-12-26. Painting produces a 2D-Engine scene. Rasterising, SVG writing and,
later, compositing are 2D-Engine's; PDF writing is otf-pdf's, through Typeset.
The paint crate depends on no renderer, so every reader of 2D-Engine scenes
(the CPU renderer, the SVG and PDF writers, a GPU renderer later) draws the same
scene. Image and SVG output are small helpers in the front door, behind features.
*Rejected:* a renderer inside this project.

## D8: One engine, two entry points
2026-12-26. `compose()` lays out and paints once; a kept `Document` takes
`apply(changes)`. Both run the same code, and an update must give exactly what a
fresh `compose` gives. The first release only needs the API; reusing work across
updates comes later.
*Rejected:* separate static and live engines, which would draw the same tree
differently over time.

## D9: Live use at 60 frames a second is designed for, built later
2026-12-26. The rules in SPEC §7 (stable node identity, cacheable layout, layers,
damage) hold from the first release. Dirty tracking, caches across updates and
layers come in a later milestone. The compositor and tile cache are 2D-Engine's;
the frame loop, window and input belong to the browser or an app framework.
*Rejected:* building the live path now; a compositor in this project.

## D10: Its own error codes
2026-12-26. Errors use `ERR_TREEFRAME_*` codes with the node path and a hint.
Typeset passes them through unchanged and adds `ERR_TYPESET_*` only for pages and
PDF. Typeset 0.3 is a breaking release, so its users see the new codes once.
*Rejected:* keeping `ERR_TYPESET_*` here, which names the wrong project.

## D11: Dependencies
2026-12-26, from Typeset PLAN §8. Our own crates only at run time: otf-fonts,
2D-Engine (scene, draw; CPU and SVG for the output helpers), otf-pixels (image
decoding and encoding). Tailwind's data is generated into the source, and
`icu_casemap` comes with `text-transform`, as in Typeset. The test harness may use
reference tools that never ship.
*Rejected:* any new dependency without an entry here.

## Proposed

## D12: Fields: text the caller fills in
2026-12-29, answers [Q1](#q1-nodes-that-only-make-sense-on-pages). `PageNumber` and
`PageCount` leave TreeFrame. In their place the tree has one general inline node, a
**field**: a name, and no text of its own.

- **Nodes:** `Text::Field(name)`. The JSON reader takes the names the caller allows
  (`Fields::new(["PageNumber", "PageCount"])`) and refuses any other `type` as it does
  now, so with no names given `PageNumber` is `ERR_TREEFRAME_UNSUPPORTED`.
  Typeset's JSON does not change, and `json_schema` takes the same names.
- **Layout:** an option gives a field's text from its name, its number among the fields
  and, in a `fixed` box, the area it is laid out for. The result says which piece of
  text each field is, as `Placeholder` does today.
- **Typeset** fills them in, and keeps the loop that lays out again until the numbers
  stop changing (at most three passes).

*Why:* the code already works this way but for the names. The box tree makes a
placeholder an ordinary text item with a number; only `Text`, the reader, the schema
and `PageNumbers` say "page".
*Rejected:* Typeset converting its own nodes to text first. Typeset would need its own
copy of the tree type and of the JSON reader, since a `PageNumber` can be any depth
inside elements that hold TreeFrame nodes; the whole tree would be copied for each
pass and once for each page with a numbered footer; and node paths in errors would
change, as a `#text` in a field's place renumbers its siblings.

## D13: `paginate.rs` divides at the list of pieces
2026-12-29, answers [Q2](#q2-where-paginaters-divides). TreeFrame chooses where content
breaks and cuts it; Typeset decides what an area is and what else goes on a page. By
the parts of today's file:

| Part of `paginate.rs` | Goes to |
|---|---|
| Break points and how hard each is to take; orphans, widows, `break-*` (`Walk`, `Candidate`) | TreeFrame |
| Choosing breaks, room for repeated headers and cloned edges (`Plan::new`) | TreeFrame |
| Cutting boxes, text and collapsed borders (`Slice`) | TreeFrame |
| Which side a page is on, the first page's side, blank pages (`PageSide`, `Range::blank`) | Typeset |
| `fixed` boxes copied to each page (`Plan::build`) | Typeset |
| Filling in page numbers and laying out again (`layout_pages`, `Plan::numbers`) | Typeset, with D12 |
| `max_pages` and its error | Typeset (`ERR_TYPESET_LIMIT`) |

**TreeFrame's API**, in `otf-treeframe-layout`:
- `fragment(&laid, height, next) -> Vec<Fragment>`: the flow of one layout, cut into
  pieces `height` tall. Before each piece it calls `next` with the piece's number and
  the side its break asks for (`left`, `right`, `recto` or `verso`, resolved by the
  root's direction), if any. `next` can refuse, which is how the caller limits them.
- `layout_fixed(&laid, area)`: the `fixed` boxes alone, laid out again for one area,
  for fields that differ by page.
- `LayoutOptions::fixed_area`, a rectangle, replaces `margins`: where `fixed` boxes are
  placed. The default is the frame, as in CSS.

**Typeset's side** keeps `layout_pages` with its signature: margins to `fixed_area`,
`next` counting pages and noting where a blank one goes, then `fixed` boxes on each.

*Limits:* every area has the same size, as today. Areas of different heights fit this
API later (`next` would return one); different widths need a new layout for each.
*Tests:* of the 26 in `tests/pages.rs`, the 9 about margins, sides, blank pages,
numbers, `fixed` boxes and the page limit go back to Typeset; the other 17 stay. The
gate is `tsr typeset:check`.
*Rejected:* blank pages here, behind an option: TreeFrame would need to know left from
right pages. Cutting in Typeset from a list of break points: `Slice` is over a fifth of the
file, works on layout's private parts, and the browser would need its own to print.

## Open questions

### Q1: Nodes that only make sense on pages
Typeset's tree has `PageNumber`, which is filled in per page. TreeFrame has no
pages. Options: TreeFrame accepts caller-defined inline nodes whose text the
caller supplies per area; or Typeset keeps its own node kinds and converts them
before handing the tree over. **Proposed:**
[D12](#d12-fields-text-the-caller-fills-in). The maintainer decides.

### Q2: Where `paginate.rs` divides
D5 puts fragmentation here and pages in Typeset. The exact line in today's code
(blank pages for left and right breaks, fixed elements repeated on each page,
page counters) is proposed during the move, with what each side's API becomes.
**Proposed:** [D13](#d13-paginaters-divides-at-the-list-of-pieces). The maintainer decides.

### Q3: The accessibility tree's API
Its shape (roles, names, states, relations, bounds, how a caller walks it) is
proposed in M2, from what Typeset's PDF tagging and the browser's screen reader
work (its M10) need.
