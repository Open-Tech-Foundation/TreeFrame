#!/usr/bin/env bash
# otf-treeframe-paint makes scenes for callers that draw them themselves: it
# must not bring in a PDF or SVG writer, a renderer or an image decoder.
# `cargo tree` with every feature, target and kind of dependency, so none
# comes in through a feature or a test either.
set -euo pipefail

cd "$(dirname "$0")/.."
tree="$(cargo tree -p otf-treeframe-paint --all-features --target all -e all --prefix none --format '{p}')"
# An empty list would pass for the wrong reason.
grep -q '^otf-2d-engine-scene ' <<<"$tree" || { echo "✗ cargo tree lists no otf-2d-engine-scene" >&2; exit 1; }
found="$(grep -oE '^(otf-pdf[a-z0-9-]*|otf-pixels[a-z0-9-]*|otf-2d-engine-(svg|cpu|raster|testing)|otf-treeframe) ' <<<"$tree" | sort -u || true)"
if [ -n "$found" ]; then
    echo "✗ otf-treeframe-paint depends on:" >&2
    sed 's/^/    /' <<<"$found" >&2
    exit 1
fi
echo "✓ otf-treeframe-paint has no writer, renderer or decoder"
