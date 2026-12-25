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

*None.*

## Open questions

### Q1: Nodes that only make sense on pages
Typeset's tree has `PageNumber`, which is filled in per page. TreeFrame has no
pages. Options: TreeFrame accepts caller-defined inline nodes whose text the
caller supplies per area; or Typeset keeps its own node kinds and converts them
before handing the tree over. The agent doing the move proposes one with what the
code needs; the maintainer decides.

### Q2: Where `paginate.rs` divides
D5 puts fragmentation here and pages in Typeset. The exact line in today's code
(blank pages for left and right breaks, fixed elements repeated on each page,
page counters) is proposed during the move, with what each side's API becomes.

### Q3: The accessibility tree's API
Its shape (roles, names, states, relations, bounds, how a caller walks it) is
proposed in M2, from what Typeset's PDF tagging and the browser's screen reader
work (its M10) need.
