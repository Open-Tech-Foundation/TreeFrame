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
