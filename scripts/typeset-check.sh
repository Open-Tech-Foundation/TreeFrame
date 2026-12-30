#!/usr/bin/env bash
# Typeset on these crates against Typeset as it is: its PNG goldens must hold,
# and every SVG and PDF its tests write must be the same bytes. The files that
# a decision here moves are in scripts/typeset/moved.txt, with why and the
# bytes they must have now; a file that moves without being there fails, and
# so does one there that does not. Works on copies under target/; Typeset
# itself is only read.
#
#   scripts/typeset-check.sh          build both, run Typeset's own tests
#   scripts/typeset-check.sh --moved  and write the list and the goldens anew;
#                                     look at each before committing it
#
# OTF_TYPESET says where Typeset is (default: next to this repository) and
# OTF_TYPESET_REV which commit to take, the last one on its own crates by
# default. OTF_PDF says where PDF is.
set -euo pipefail
unset OTF_BLESS
moved="${1:-}"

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

# raise <Cargo.toml>...: the released org crates in the versions this repository
# asks for, so that each is there once.
raise() {
    local name version
    while read -r name version; do
        sed -i -E "s/^($name[a-z-]* = (\{ version = )?)\"[^\"]+\"/\1\"$version\"/" "$@"
    done < <(sed -nE 's/^(otf-(fonts|2d-engine-draw|pixels)) = \{ version = "([^"]+)".*/\1 \3/p' "$root/Cargo.toml" |
        sed 's/otf-2d-engine-draw/otf-2d-engine/')
    local testing
    testing="$(sed -nE 's/^otf-2d-engine-testing = .*rev = "([0-9a-f]+)".*/\1/p' "$root/crates/otf-treeframe/Cargo.toml")"
    sed -i -E "s/^(otf-2d-engine-testing = .*rev = )\"[0-9a-f]+\"/\1\"$testing\"/" "$@"
}

# PDF, which Typeset writes with, is not released on those versions yet: 0.7.0
# with nothing but the versions it asks for raised.
pdf() {
    rm -rf "$work/pdf"
    git clone -q --no-tags --no-checkout "$(cd "${OTF_PDF:-$root/../PDF}" && pwd)" "$work/pdf"
    git -C "$work/pdf" checkout -q --detach 957abb7
    raise "$work/pdf/Cargo.toml"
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
    raise Cargo.toml crates/*/Cargo.toml
    sed -i -E "s/^(otf-pdf = \{ version = )\"[^\"]+\"/\1\"0.7.0\"/" Cargo.toml
    cat >>Cargo.toml <<PATCH

[patch.crates-io]
$(for crate in "$work"/pdf/crates/*; do echo "${crate##*/} = { path = \"$crate\" }"; done)
$(sed -n '/^\[patch\./,$p' "$root/Cargo.toml")
PATCH
    sed -i -E '/^name = "otf-typeset-/,/^$/ s/^version = .*/version = "0.1.0"/
        s/otf-typeset-tree/otf-treeframe-nodes/; s/otf-typeset-(style|layout|paint)/otf-treeframe-\1/' Cargo.lock
    grep -rlE 'otf[-_]typeset[-_]|ERR_TYPESET_' crates | xargs sed -i -E '
        s/otf([-_])typeset[-_]tree/otf\1treeframe\1nodes/g
        s/otf([-_])typeset[-_](style|layout|paint)/otf\1treeframe\1\2/g
        s/ERR_TYPESET_/ERR_TREEFRAME_/g'
    # Typeset's side of D12 and D13, until it makes the switch itself.
    cp -r "$root"/scripts/typeset/{src,tests} crates/otf-typeset/
    git apply "$root/scripts/typeset/switch.patch"
    # The goldens that move: this repository's own, and those of pages. Only
    # those Typeset has: a document new here is none of its.
    [ "$moved" = --moved ] ||
        find "$root"/crates/otf-treeframe/tests/golden "$root"/scripts/typeset/golden -name '*.png' |
        while read -r f; do
            [ ! -e "crates/otf-typeset/tests/golden/${f##*/}" ] || cp "$f" crates/otf-typeset/tests/golden/
        done
}

# tests <name> <cargo test arguments>: Typeset's tests in that copy. Run from
# there "before" would take the local links of this repository, if it has any
# (../scripts/link-local.sh), and would not be Typeset as it is.
tests() {
    local name="$1"
    shift
    local from="$work/$name"
    [ "$name" = after ] || from=/
    (cd "$from" && CARGO_TARGET_DIR="$work/target-$name" \
        cargo test --manifest-path "$work/$name/Cargo.toml" -p otf-typeset --no-fail-fast "$@") >"$work/$name.log" 2>&1
}

copy before
copy after
pdf
(switch)
rm -rf "$work"/target-{before,after}/tmp

# Before, the tests that write files; after, all of them but the reference,
# whose files name the codes and TreeFrame.
tests before --test golden --test pdf --test accessible &
before=$!
[ "$moved" != --moved ] || export OTF_BLESS=1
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

# list: "<sha256>  <file>" of every golden, SVG and PDF of a side.
list() {
    (cd "$1" && find . -name '*.png' -printf 'golden/%P\n' | sort | while read -r f; do
        echo "$(sha256sum <"${f#golden/}" | cut -d' ' -f1)  $f"
    done)
    (cd "$2" && find . \( -name '*.svg' -o -name '*.pdf' \) -printf '%P\n' | sort | xargs -d '\n' sha256sum)
}
golden=crates/otf-typeset/tests/golden
list "$work/before/$golden" "$work/target-before/tmp" >"$work/before.sums"
list "$work/after/$golden" "$work/target-after/tmp" >"$work/after.sums"
for kind in png svg pdf; do
    # An empty list would pass for the wrong reason.
    grep -q "\.$kind\$" "$work/before.sums" || { echo "✗ the tests wrote no $kind" >&2; exit 1; }
done
diff <(cut -c67- "$work/before.sums") <(cut -c67- "$work/after.sums") >&2 ||
    { echo "✗ the two sides write other files" >&2; exit 1; }

# What moved, against what is listed.
list="$root/scripts/typeset/moved.txt"
comm -13 <(sort "$work/before.sums") <(sort "$work/after.sums") | sort -k2 >"$work/moved.sums"
if [ "$moved" = --moved ]; then
    { sed '/^[^#]/d' "$list"; cat "$work/moved.sums"; } >"$work/moved.txt"
    cp "$work/moved.txt" "$list"
    # The page goldens, which this repository has no document for.
    for f in $(sed -nE 's/^[0-9a-f]+  golden\///p' "$list"); do
        [ -e "$root/crates/otf-treeframe/tests/golden/$f" ] ||
            cp "$work/after/$golden/$f" "$root/scripts/typeset/golden/$f"
    done
fi
diff <(sed '/^#/d' "$list") "$work/moved.sums" >&2 ||
    { echo "✗ files moved that scripts/typeset/moved.txt does not have so (< listed, > moved)" >&2; exit 1; }
for kind in png svg pdf; do
    all="$(grep -c "\.$kind\$" "$work/before.sums")"
    listed="$(grep -c "\.$kind\$" "$work/moved.sums" || true)"
    echo "✓ $all ${kind^^} files: $((all - listed)) the same bytes, $listed moved as listed"
done
