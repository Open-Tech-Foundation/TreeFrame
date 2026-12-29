#!/usr/bin/env bash
# Typeset on these crates against Typeset as it is: its PNG goldens must hold
# without being written anew, and every SVG and PDF its tests write must be
# the same bytes. Works on copies under target/; Typeset itself is only read.
#
#   scripts/typeset-check.sh          build both, run Typeset's own tests
#
# OTF_TYPESET says where Typeset is (default: next to this repository) and
# OTF_TYPESET_REV which commit to take, the last one on its own crates by
# default.
set -euo pipefail
unset OTF_BLESS

root="$(cd "$(dirname "$0")/.." && pwd)"
typeset="$(cd "${OTF_TYPESET:-$root/../Typeset}" && pwd)"
rev="${OTF_TYPESET_REV:-79402eb2f77e91cbaf6f4911d99d4f56fc48143f788375e95e98c2b21a33f5e9}"
work="$root/target/typeset-check"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$((($(nproc) + 1) / 2))}"
mkdir -p "$work"

# copy <name>: Typeset at `rev` in $work/<name>, as committed.
copy() {
    rm -rf "${work:?}/$1"
    git clone -q --no-tags --no-checkout "$typeset" "$work/$1"
    git -C "$work/$1" checkout -q --detach "$rev"
}

# Typeset on the crates of this repository: its own four are gone, and names
# and error codes follow. Its golden documents keep every letter they draw.
switch() {
    cd "$work/after"
    rm -r crates/otf-typeset-{tree,style,layout,paint}
    sed -i -E '/^    "crates\/otf-typeset-(tree|style|layout|paint)",$/d
        s#^otf-typeset-tree = .*#otf-treeframe-nodes = { path = "'"$root"'/crates/otf-treeframe-nodes" }#
        s#^otf-typeset-(style|layout) = .*#otf-treeframe-\1 = { path = "'"$root"'/crates/otf-treeframe-\1", default-features = false }#
        s#^otf-typeset-paint = .*#otf-treeframe-paint = { path = "'"$root"'/crates/otf-treeframe-paint" }#' Cargo.toml
    sed -i -E '/^name = "otf-typeset-/,/^$/ s/^version = .*/version = "0.1.0"/
        s/otf-typeset-tree/otf-treeframe-nodes/; s/otf-typeset-(style|layout|paint)/otf-treeframe-\1/' Cargo.lock
    grep -rlE 'otf[-_]typeset[-_]|ERR_TYPESET_' crates | xargs sed -i -E '
        s/otf([-_])typeset[-_]tree/otf\1treeframe\1nodes/g
        s/otf([-_])typeset[-_](style|layout|paint)/otf\1treeframe\1\2/g
        s/ERR_TYPESET_/ERR_TREEFRAME_/g'
    # Typeset's side of D12 and D13, until it makes the switch itself.
    cp -r "$root"/scripts/typeset/{src,tests} crates/otf-typeset/
    git apply "$root/scripts/typeset/switch.patch"
}

# tests <name> <cargo test arguments>: Typeset's tests in that copy.
tests() {
    local name="$1"
    shift
    (cd "$work/$name" && CARGO_TARGET_DIR="$work/target-$name" \
        cargo test -p otf-typeset --no-fail-fast "$@") >"$work/$name.log" 2>&1
}

copy before
copy after
(switch)
rm -rf "$work"/target-{before,after}/tmp

# Before, the tests that write files; after, all of them but the reference,
# whose files name the codes and TreeFrame.
tests before --test golden --test pdf --test accessible &
before=$!
tests after --lib --test accessible --test cancel --test golden --test hits --test icons \
    --test pages --test pdf --test render --test roles --test stack --test style_only --test svg --test tables --test validate &
after=$!
status=0
wait "$before" || { echo "✗ Typeset on its own crates fails:" >&2; status=1; }
wait "$after" || { echo "✗ Typeset on these crates fails:" >&2; status=1; }
for name in before after; do
    awk -v name="$name" '/^test result/ { passed += $4; failed += $6 }
        END { printf "%s: %d tests passed, %d failed\n", name, passed, failed }' "$work/$name.log"
done
[ "$status" = 0 ] || { grep -hE '^error|^test .*FAILED|panicked at' -A6 "$work"/{before,after}.log | head -60 >&2; exit 1; }

# The goldens compared with are the committed ones.
git -C "$work/after" diff --quiet -- crates/otf-typeset/tests/golden
echo "✓ $(ls "$work/after/crates/otf-typeset/tests/golden" | wc -l) PNG goldens hold, unchanged"

for kind in svg pdf; do
    (cd "$work/target-before/tmp" && find . -name "*.$kind" -print0 | sort -z | xargs -0 sha256sum) >"$work/$kind.sums"
    count="$(wc -l <"$work/$kind.sums")"
    # An empty list would pass for the wrong reason.
    [ "$count" -gt 0 ] || { echo "✗ the tests wrote no $kind" >&2; exit 1; }
    [ "$count" = "$(find "$work/target-after/tmp" -name "*.$kind" | wc -l)" ] || { echo "✗ another number of $kind files" >&2; exit 1; }
    (cd "$work/target-after/tmp" && sha256sum --check --quiet "$work/$kind.sums")
    echo "✓ $count ${kind^^} files are the same bytes"
done
