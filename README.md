# TreeFrame

Lay out and paint a tree of elements (from JSX or JSON), styled with a CSS subset
and optional Tailwind classes, into a 2D scene for any renderer.

Render JSX with plain styles or Tailwind classes to PNG, SVG or a 2D scene, in
pure Rust. No browser, no JavaScript, no system fonts.

```
JSX ──► tree ──► styles ──► layout ──► paint ──► scene ──► PNG · SVG · screen · PDF
(your    nodes    computed   boxes and  2D-Engine   (any renderer)
 JS)              per node   positions
```

- **Input:** a tree of elements, as JSON or Rust values. A JSX runtime builds it;
  TreeFrame runs no JavaScript.
- **Styles:** a CSS subset as style objects, plus Tailwind classes through the
  optional `tailwind` feature, with a theme.
- **Layout:** block, inline text (real shaping, bidi and line breaking through
  [otf-fonts](https://github.com/Open-Tech-Foundation/Fonts)), flexbox, grid,
  tables and positioning.
- **Outputs:** a [2D-Engine](https://github.com/Open-Tech-Foundation/2D-Engine)
  scene, hit-testing (the element at a point) and an accessibility tree. PNG and
  SVG helpers are included.

Used by [Typeset](https://github.com/Open-Tech-Foundation/Typeset) for documents
and PDF, and by the OTF Web Browser for its own interface.

**Status:** being set up. The code moves here from Typeset; see
[docs/PLAN.md](docs/PLAN.md).

## Docs

| | |
|---|---|
| [docs/SPEC.md](docs/SPEC.md) | What it does |
| [docs/DECISIONS.md](docs/DECISIONS.md) | Why |
| [docs/PLAN.md](docs/PLAN.md) | What is built, in what order |

## Licence

Apache-2.0.
