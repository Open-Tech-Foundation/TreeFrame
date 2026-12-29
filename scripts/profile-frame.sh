#!/usr/bin/env bash
# Where layout's time goes in `tsr bench:frame`'s frames, by function: the
# share of samples each is running in (self) and each is anywhere on the
# stack of (total). gdb stops the program some hundred times a second and
# reads its stack, so it needs no rights that perf would.
#
#   scripts/profile-frame.sh [samples]
#
# Needs gdb with Python. The shares are good to about 2 points.
set -euo pipefail
cd "$(dirname "$0")/.."

dir=target/profile-frame
mkdir -p "$dir"
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none \
    cargo build -q --release -p otf-treeframe --example frame --target-dir "$dir"
node --input-type=module -e 'import { screen } from "./bench/screen.mjs"; console.log(JSON.stringify(screen))' >"$dir/tree.json"
SAMPLES="${1:-2000}" gdb -q -batch -nx -ex 'set debuginfod enabled off' \
    -ex 'source scripts/profile-frame.py' \
    --args "$dir/release/examples/frame" "$dir/tree.json" 100000 2>"$dir/gdb.log" |
    sed -n '/^ *self  of/,$p' || { tail "$dir/gdb.log" >&2; exit 1; }
