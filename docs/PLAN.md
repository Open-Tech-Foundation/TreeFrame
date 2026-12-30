# TreeFrame — Plan

What gets built, in what order, and how we know it is done. Behaviour is in
[SPEC.md](SPEC.md) and is not repeated here.

No time estimates. Work is ordered tasks; a milestone is done when its checks
pass. Tick a task in the same change that finishes it.

| Milestone | Result | Status |
|---|---|---|
| [M0](#m0-foundations) | Repository and checks | — |
| [M1](#m1-the-move) | The four crates and the front door, moved from Typeset with their history | — |
| [M2](#m2-accessibility-tree) | The accessibility tree as an output | Done |
| [M3](#m3-document-and-apply) | `Document` and `apply`, same output as `compose` | Done |
| [M4](#m4-first-release) | First release, in the org's release round | — |
| [Later](#later) | Live use: reusing work across updates, layers, damage | — |

**Typeset switches in M1, in the same release round.** Its own repository makes
the change; this repository provides the crates. The browser switches its local
link from Typeset's crates to these after M1.

---

## M0: Foundations

- [x] Licence (Apache-2.0), `README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/`
- [x] Workspace: edition 2024, `rust-version = "1.98.1"`, `unsafe_code = "forbid"`,
      `missing_docs = "deny"`, the org's clippy and rustfmt settings, as in Typeset
- [x] `tasks.toml` with `fmt`, `clippy`, `test`, `doc`, `deny`, `msrv` and `ci`; CI
      runs `tsr ci`
- [x] The `fuzz` task, which comes with the fuzz targets (M1)
- [x] `deny.toml` allowing only the dependencies of D11
- [x] `otf-treeframe-*` in `../scripts/link-local.sh`

**Done when:** `tsr ci` passes on an empty workspace: one crate with no code, as
Cargo refuses a workspace with no members.

## M1: The move

- [x] Move `otf-typeset-tree`, `-style`, `-layout` and `-paint` to
      `otf-treeframe-nodes`, `-style`, `-layout` and `-paint` **with their git
      history**, renamed, with no Typeset names left in their API
- [x] The front door `otf-treeframe`: `compose`, `validate` and `validate_json`,
      image and SVG output, from the generic parts of `otf-typeset`
- [x] Error codes become `ERR_TREEFRAME_*` (D10)
- [x] Propose answers to [Q1](DECISIONS.md#d12-fields-text-the-caller-fills-in)
      and [Q2](DECISIONS.md#d13-paginaters-divides-at-the-list-of-pieces)
- [x] Split `paginate.rs` (D13) and replace the page nodes with fields (D12)
- [x] Move the checks that belong here, with their tasks: the Tailwind reference
      and fixture checks, the Lucide icon data, the SVG check, the Chrome
      comparison, `paint:deps`, the fuzz targets with their seeds, the benchmarks
      that measure layout and painting
- [x] Move Typeset's PLAN §3–§5 and §7 into SPEC.md here, and generate
      `SUPPORTED.md` here
- [x] `tsr typeset:check`: Typeset's goldens on these crates, in a copy
- [ ] List in Typeset what stays there, and take over `scripts/typeset/` with its 9
      page tests (its own change, in its repository)
- [ ] Typeset builds on these crates through the local link (its own change, in
      its repository)

**Done when:**
- every test that passed in Typeset passes here, or in Typeset if it stays there;
- Typeset's PNG, SVG and PDF goldens are byte-identical, without regenerating
  them, and its veraPDF check passes;
- `otf-treeframe-paint` builds with no PDF, Pixels or renderer crate in its tree;
- every fuzz target runs with a reach of at least 20%.

## M2: Accessibility tree

- [x] The API ([D14](DECISIONS.md#d14-the-accessibility-trees-api))
- [x] `role` and the `aria-*` attributes D14 lists; any other is an error with a hint
- [x] Build it: roles, names, states and reading order from the tree and its styles,
      bounds from the walk that paints
- [x] An adapter from it to PDF's tags, in `scripts/typeset/`: Typeset's tagged PDFs stay
      byte-identical
- [x] Tests: headings, lists, tables with scopes and spans, figures with and
      without `alt`, links, other languages, decoration, reading order that
      differs from painting order

Typeset takes the adapter over when it switches, in its own repository.

**Done when:** Typeset's PDF tagging reads only the accessibility tree, and the
tests above pass.

## M3: Document and apply

- [x] Stable node identity across updates
- [x] Focus, set through `Document` and passed on by the accessibility tree
- [x] `Document::new`, `apply(changes)` (text, attributes, styles, children added,
      removed and moved) and `compose`
- [x] A test of random edits: after each edit, the outputs equal a fresh
      `compose` of the same tree, byte for byte
- [x] A frame benchmark: a typical interface screen with one small change, timing
      update, layout and paint. It reports; it sets no target yet

**Done when:** the random-edit test passes over at least 10,000 edits, and the
benchmark is committed with its first numbers.

## M4: First release

- [x] Public API documented, with examples; README with what it does and does not
- [x] Changelog complete for 0.1.0
- [x] `release.toml`, the release workflow and `tsr publish:dry-run`, as in the other
      repositories
- [ ] Released in the org's release round, before Typeset

**Done when:** the release round's checks pass.

## Template features

What an agent may be asked to make decides what is here: cards, invoices, certificates,
charts, tickets, labels, posters, CVs, slides and menus ([D22](DECISIONS.md)). It does not
hold up the first release: what is done by then is in it.

1. **Values and backgrounds**
   - [x] Image backgrounds with size, position and repeat, several layers, gradient text,
     conic and repeating gradients, Oklch gradients
   - [x] `calc()`, `min()`, `max()`, `clamp()`
   - [ ] `color-mix()`, `data:` image URLs
   - [ ] `var()`
2. **Layout**
   - [ ] Grid `auto-fit`, auto rows and flow, named areas, `place-*`, `justify-items`
   - [ ] `aspect-ratio`, `order`, `visibility`, `display: contents`, logical margins and
     padding, `object-position`, every `object-fit`, the `ch` unit
   - [ ] `col`, `dl`, `del` and `time` tags
3. **Text**
   - [ ] Underlines that leave room for letters, and their offset; `text-indent`,
     `tab-size`, balanced titles, text outlines, list marker position
   - [ ] Aligned digits, font features, small caps
4. **SVG**
   - [ ] Text, gradients, dashes, `transform`, opacity, `use`, clip paths, markers, patterns
   - [ ] SVG files as images
5. **Transforms and shapes**
   - [ ] `transform` and its origin, `clip-path`, `outline`, elliptical corners
6. **Effects**
   - [ ] `blur()`, `grayscale()`, `brightness()` and the like, `backdrop-filter`

When someone asks: `float`, columns, vertical text, automatic hyphens, ruby,
`border-image`, subgrid. Not planned: stylesheets, animation, sticky boxes, 3D, form
controls.

**Done when,** for each batch: it follows the CSS specifications and is checked against
Chrome, `style` objects and Tailwind classes both have it, what is left out is an error with
a hint, and `tsr compare` counts its features.

## Later

- Areas of different sizes in one layout: a first page, mixed orientations
  ([Q4](DECISIONS.md#q4-areas-of-different-sizes)).
- Reusing work across updates: dirty tracking, styles and layout cached per node.
- Layers and damage areas in the outputs, for the compositor that 2D-Engine will
  provide.
- What the browser's interface asks for, as it builds on this project.
