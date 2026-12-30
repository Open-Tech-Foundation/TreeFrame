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
([D13](#d13-paginaters-divides-at-the-list-of-pieces)).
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

As built in M3 (2026-12-29):
- **Changes are data,** not calls on nodes, so they can come from another thread or
  process, and are made all or none.
- **On an error the changes are taken back** one by one. A copy of the tree to fall back
  on would cost as much as the tree for each update.
- **A place is "before this child",** as in the DOM. An index would mean another place
  after each change in the same list.
- **Every `apply` checks the whole tree,** and every `compose` does all the work again
  but the text (D16). `tsr bench:frame` says what that costs; the rest is for later (D9).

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

## D12: Fields: text the caller fills in
2026-12-29, answered Q1 (nodes that only make sense on pages). `PageNumber` and
`PageCount` leave TreeFrame. In their place the tree has one general inline node, a
**field**: a name, and no text of its own.

- **Nodes:** `Text::Field(name)`. The JSON reader takes the names the caller allows
  (`Tree::from_json_with` and `Fields::new(["PageNumber", "PageCount"])`) and refuses any other `type` as it does
  now, so with no names given `PageNumber` is `ERR_TREEFRAME_UNSUPPORTED`.
  Typeset's JSON does not change, and `json_schema` takes the same names.
- **Layout:** an option gives a field's text from its name, its number among the fields
  and, in a `fixed` box, the area it is laid out for. The result says which piece of
  text each field is, as `Placeholder` did. A field nothing gives a text is an error
  at its node, as an image nothing gives a size is; so it is in `compose`, which has
  no such option.
- **Typeset** fills them in, and keeps the loop that lays out again until the numbers
  stop changing (at most three passes).

*Why:* the code already worked this way but for the names. The box tree made a
placeholder an ordinary text item with a number; only `Text`, the reader, the schema
and `PageNumbers` said "page".
*Rejected:* Typeset converting its own nodes to text first. Typeset would need its own
copy of the tree type and of the JSON reader, since a `PageNumber` can be any depth
inside elements that hold TreeFrame nodes; the whole tree would be copied for each
pass and once for each page with a numbered footer; and node paths in errors would
change, as a `#text` in a field's place renumbers its siblings.

## D13: `paginate.rs` divides at the list of pieces
2026-12-29, answered Q2 (where `paginate.rs` divides). TreeFrame chooses where content
breaks and cuts it; Typeset decides what an area is and what else goes on a page. By
the parts of the file as it was:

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
- `fragment(&page, height, next)`: the flow of one layout, cut into pieces `height`
  tall. Before each piece it calls `next` with the piece's number and the side its
  break asks for (`left` or `right`; `recto` and `verso` are resolved by the root's
  direction), if any. `next` can refuse, with an error of the caller's own type, which
  is how the caller limits them: `Limit::Pages` is no longer TreeFrame's.
- `layout_fixed(…, &page, area)`: the `fixed` boxes for one area, laid out again when
  they hold fields.
- `LayoutOptions::fixed_area`, a rectangle, replaces `margins`: where `fixed` boxes are
  placed. The default is the frame, as in CSS.

**Typeset's side** is `layout_pages` as it was, with the margins an argument of its own,
the tree reader that knows its two fields, and an error type that adds
`ERR_TYPESET_LIMIT`. Until Typeset switches, `scripts/typeset/` holds that code for
`tsr typeset:check`, which applies it to a copy.

*Limits:* every area has the same size, as before ([Q4](#q4-areas-of-different-sizes)).
*Tests:* of the 26 in `tests/pages.rs`, 17 stay, in `tests/breaks.rs`. These 9 go back
to Typeset, and run in `scripts/typeset/tests/pages.rs` until then:
`the_area_sits_inside_the_margins`, `side_breaks_add_a_blank_page_when_needed`,
`recto_and_verso_follow_the_direction`,
`a_side_break_before_the_first_box_sets_the_first_page_side`,
`page_numbers_count_blank_pages`, `fixed_boxes_repeat_on_the_whole_sheet`,
`page_placeholders_are_filled_in`, `the_page_count_is_limited` and
`margins_must_be_finite_and_not_negative`.
*Rejected:* blank pages here, behind an option: TreeFrame would need to know left from
right pages. Cutting in Typeset from a list of break points: `Slice` was over a fifth of the
file, works on layout's private parts, and the browser would need its own to print.

## D14: The accessibility tree's API
2026-12-29, answered Q3. Accepted with one change: what a caller sets comes through the
standard `role` and `aria-*` attributes, not a property of our own.

**Two parts: what the tree means, and where it is.** Both in `otf-treeframe-paint`.

```rust
/// From the tree and its styles, before layout: a caller can check it alone.
let access = AccessTree::new(&tree, styles);
access.root();                        // AccessId: numbered in reading order
access.get(id) -> Option<&AccessNode>;
access.nodes(), access.walk();        // Step::Enter(id) and Step::Leave(id)
access.name(id) -> Cow<str>;          // aria-label, alt, or the text inside
access.of(element) -> Option<AccessId>; // by the index `Fragment` and `Hit` use

/// From one frame, or one piece of a fragmented one: the walk that paints.
let places = Places::new(&access, &page.styles, &root);
places.bounds(id) -> Option<Rect>;    // CSS px, transforms applied; None: not here
places.text(id) -> Option<&str>;      // as laid out, fields filled in
```

`Frame` gives both: `access()` and `places()`.

- **`AccessNode`** has the role, parent, children, element, language, `alt`, `href`, a
  cell's scope and spans, and the `aria-*` attributes. `inline` says it is part of a line
  of text; `apart`, that something left out (an icon) stands before it there.
- **Roles** are WAI-ARIA's, as an enum: `Document` (the root), `Heading(1..=6)`, `Paragraph`, `List`,
  `ListItem`, `Table`, `Caption`, `RowGroup(Head | Body | Foot)`, `Row`, `Cell`,
  `ColumnHeader`, `RowHeader`, `Link`, `Image`, `Figure`, `Code`, `Blockquote`,
  `Article`, `Region`, `Navigation`, `Complementary`, `Main`, `Banner`, `ContentInfo`,
  `Separator`. Three are not ARIA's: `Text`, one text node; `Marker`, a list item's
  number or bullet; and `Run`, text beside boxes with no element of its own, which a
  reader takes as one paragraph.
- **What is left out:** `display: none`, images that say they are decoration
  (`alt=""`), and drawings without `alt`, which `undescribed()` lists for a caller's
  checks. An element with no role (`div`, `span`) has no node; what it holds is its
  parent's. It gets a `Generic` one when it has a label or state, its own language in a
  line of text, or is a box in one. A list or table with `display: inline` is none.
- **Order** is the tree's, never painting's. A box that repeats (`thead` at a break, a
  `fixed` box) is one node; copies have no bounds.
- **Tagging content:** `paint_tagged` takes a `Tagger`, which gives the scene's tag for a
  node, so PDF's names leave this repository. Typeset's adapter makes PDF's elements from
  the roles: `H1`, `P` for `Paragraph` and `Run`, `Lbl` and `LBody` for a list item,
  `Span` between other elements, no row groups in PDF/A-1.

**Roles, labels and states a caller sets** are attributes of any element, `img` or `svg`:
- `role`, one name. It replaces the tag's meaning; `none` takes it away.
- `aria-label`, `aria-description`, `aria-hidden`, and the states `aria-disabled`,
  `aria-checked`, `aria-expanded`, `aria-selected`, `aria-pressed` and `aria-current`.
- Any other `aria-*` is `ERR_TREEFRAME_UNSUPPORTED`, with a hint. So is a role that needs
  a value we do not read (`slider`, `progressbar`).

TreeFrame passes them on; it never acts on them. Focus is not an attribute: it comes
through the `Document` API (M3).

*Why:* Typeset checks a document's structure without laying it out, so meaning cannot
wait for the walk. Bounds can only come from it, and there is one set for each piece.
This narrows [D6](#d6-outputs-layout-scene-hit-testing-accessibility-tree)'s "one walk":
position comes from it, meaning does not. ARIA's names are the ones the browser maps
from already.

*Rejected:* an `access` property of our own, where JSX, HTML and UIDF already have the
standard names. PDF's types as roles, as now: there is no button in PDF, and `LBody` means
nothing to a screen reader. One tree with bounds in it: it would need a layout first,
and a copy for each page. A callback for each node in place of a tree: an operating
system asks for any node at any time.

*Left for later:* relations by `id` (`labelledby`, `controls`), live announcements, and
places of single characters for carets and selection, which come with the browser's
work. Stable identity across updates is M3's.

*Checked:* the adapter, in `scripts/typeset/` until Typeset switches, gives the PDFs
Typeset's tests write byte for byte (`tsr typeset:check`).

## D15: Text as Fonts lays it out, in whole pixels
2026-12-30. Changes Typeset's output, for its switch to take over.

- **Whole pixels:** Fonts' `whole_pixels` replaces our own rounding, which only covered
  lines with `line-height: normal`. Every line now has its text where Chrome has it.
  *Why:* templates are written and checked in browsers. All 17 goldens it moves came
  closer to Chrome's rendering (`tsr chrome:check` prints how close).
- **A line of only an object** is as high as its paragraph's font makes it. The bundled
  font that has a glyph for our placeholder character no longer sets it. This moves what
  is below by up to 3 px, to where Chrome prints it (`tsr chrome:print`).
- **By element, not by paragraph:** `white-space`, `word-break`, `overflow-wrap` and
  `word-spacing` are each element's own, as Fonts takes them by span.
- **Lines that Chrome has and we did not:** one of nothing but kept spaces, and one of an
  empty inline element with a margin, padding or a border at its sides.
- **`overflow-wrap: break-word`** no longer makes content narrower where its least width
  counts (CSS Text 3 §5.5).
- **`max_text_work`** is Fonts' `max_work`, for each paragraph. The default is Fonts': it
  is over three times what the longest text it shapes needs.

*Left out:* under subpixel positioning, Chrome on Linux moves a pixel from some fonts'
ascent to their descent. No other platform does.
*Checked:* `tests/text.rs` against positions measured in Chrome
(`tsr chrome:text`). `scripts/typeset/moved.txt` lists each file of Typeset's that moves.

## D16: Text is kept from one frame to the next
2026-12-30. Ahead of the rest of D9, as text was nearly all of layout's time
(`tsr bench:profile`).

- **What:** each paragraph as Fonts laid it out, and the fonts matched for its text. The
  key is all that Fonts is given: text, spans, inline boxes, options and fonts. A
  `Document` keeps what its last frame used, no more; `compose` keeps nothing.
- **Never seen:** a frame is byte for byte that of a new document. `tests/document.rs`
  compares them after random edits, and after other fonts, sizes and limits.
- **Finished lines, not Fonts' prepared `Paragraph`:** that one borrows its text and
  fonts, so it cannot be kept beside them without `unsafe`. The cost is that text whose
  width changes is prepared again.

*Rejected:* a cache in `Fonts` or a global one, which would be shared state; keeping more
than the last frame, which needs a limit to choose.

## D17: Modern CPUs only
2026-12-30. x86-64-v3 or 64-bit ARM. The README says which CPUs those are.

- **A documented requirement, with no check when it runs.** Cargo has no way for a library
  to set its users' CPU, so a program that wants AVX2 throughout asks for it when it is built.
- *Why:* the organisation supports no legacy systems, and plain loops built for these CPUs
  need no `unsafe` to be fast.
- *Cost:* a program built for x86-64-v3 stops without a message on an older CPU.

*Rejected:* a check at the start, which needs a part built for older CPUs; x86-64-v2, whose
only gain is machines from before 2013 and low-end chips.

## D18: A renderer that can be kept
2026-12-30. `Renderer::to_image(&frame, &options)`, beside `Frame::to_image`.

- **The caller keeps it**, one for each thread, and it keeps the letters it has drawn.
  `Frame::to_image` makes a new one each time, as before.
- *Why:* a server that makes social cards draws the same letters for every image.
  `tsr bench:stages` says what it saves.
- *Cost:* memory until it is dropped, up to 2D-Engine's limits for letters, and nothing
  gained on the first image.
- **Not for Typeset or the browser:** they draw `Frame::scene` with 2D-Engine themselves,
  and keep its renderer.

*Rejected:* one kept inside the crate, which would be global state; one kept in `Frame` or
`Resources`, which are shared and do not change.

## D19: The specification decides, Chrome checks
2026-12-30. Where a CSS specification says what to draw, TreeFrame draws that, also where
Chrome does not.

- **Chrome is the check** for all else: what CSS leaves open (dash lengths, how rows share
  height, whole-pixel lines) and what it says and Chrome does.
- **A difference on purpose cites its rule.** `tsr compare` has these under "Rules Chrome
  breaks": it judges every library, Chrome too, by the picture the rule asks for, and
  fails when Chrome starts to keep one.
- *Changed by it:* content in a cell with its own `height`, `text-top` and the like on
  cells, one dashed or dotted side among others, symmetrical corners of dashes, and
  gradients under a see-through border.

*Rejected:* Chrome's picture as the definition of right. It would copy its bugs, and
change with its versions.

## D20: Takumi's crate, for the benchmark only
2026-12-31. `bench/takumi` depends on `takumi`, at the version of its npm package, and on
`serde_json`.

- *Why:* called from Node, a process has Node's memory too. TreeFrame is called from Rust,
  so Takumi is measured from Rust as well. Its npm package stays in the table, as what a
  Node program gets.
- **A project of its own**, outside the workspace, never published. TreeFrame's crates, its
  `Cargo.lock` and D11 do not change. It is built with Rust 1.101, as Takumi asks.

*Rejected:* taking Node's memory off the npm package's: an estimate where it can be
measured.

## D21: Real templates decide which features count
2026-12-31. TreeFrame is for templates that people and AI agents write, not for web pages.

- **The scores count what at least 1% of 300 public templates use:** social cards,
  invoices and reports, and templates in agent skills, one from each repository, chosen by
  a script (`bench/usage/`). What the rest use stays in COMPARISON.md, outside the scores.
- **The number to raise** is the share of those templates with nothing TreeFrame refuses or
  draws wrong.
- **How styles are written does not count:** stylesheets, `@media`, `::before` and Tailwind
  classes are ways to write the same drawing, and have a table of their own.
- *Why:* a list made by hand is either a browser's, or one we pick to look good.
- *Limits:* social cards on GitHub are mostly written for Satori, so they use what it has.
  Features are found by patterns in the source, which can miss some.

*Rejected:* the full list of CSS features as the goal; leaving out features because we do
not have them.

## D22: Features come in batches, by what an agent may be asked to make
2026-12-31. Adds to D21: what 300 templates use today is not all that a template may need.

- **Six batches** ([PLAN](PLAN.md#template-features)) go by the kinds of thing people ask
  for. The counts of D21 set the order.
- **The scores count a batch's features too, from the start of that batch,** however rare
  they are and whether TreeFrame draws them or not.
- `var()` comes last in its batch: Tailwind's colours, the theme and the caller's own
  language do most of its work.
- *Why:* rare features such as a conic gradient make a whole kind of template, here a pie
  chart. A score without them would hide what we lack.

*Rejected:* only what the sample uses; everything a browser has.

## Proposed

*None.*

## Open questions

### Q4: Areas of different sizes
For later, when a caller needs it: a first page with a taller header, or portrait and
landscape pages in one document. `fragment` cuts every piece to one height. Pieces of
different heights fit its API (`next` would return one). Different widths do not: the
content after a break has to be laid out again at the new width, from the middle of a
box.
