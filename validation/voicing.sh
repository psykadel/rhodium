#!/bin/sh
# Offline. Run fetch.sh first, and optionally external.sh for the second piano.
# Compare the current engine with the original or a specified Git revision.
set -eu
cd "$(dirname "$0")/.."
if test "$#" -gt 1; then
    echo "Usage: sh validation/voicing.sh [baseline-revision]" >&2
    exit 2
fi
if test -x .toolchain/cargo/bin/rustc; then
    export CARGO_HOME="$PWD/.toolchain/cargo" RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
baseline=${1-db848a2b2fdea1e86790aca3687fb29526211cab}
old=$(git rev-parse --verify --end-of-options "$baseline^{commit}")
echo "Comparing $old with the working tree" >&2
out=target/voicing-report
mkdir -p "$out/before" "$out/after"
git archive "$old" src | tar -xf - -C "$out/before"
set -- target/research
if test -d target/research/external; then
    set -- "$@" target/research/external
fi
for stage in before after; do
    dir="$out/$stage"
    src=src/lib.rs
    if test "$stage" = before; then src="$dir/src/lib.rs"; fi
    rustc --edition=2021 -O -C codegen-units=1 --crate-type rlib --crate-name rhodium "$src" -o "$dir/librhodium.rlib"
    rustc --edition=2021 -O -C lto=thin --extern rhodium="$dir/librhodium.rlib" src/bin/voicing.rs -o "$dir/voicing"
    "$dir/voicing" "$@" >"$out/$stage.csv" 2>"$out/$stage-summary.csv" || {
        cat "$out/$stage-summary.csv" >&2
        exit 1
    }
    echo "$stage"
    cat "$out/$stage-summary.csv"
    if test -d target/research/external; then
        "$dir/voicing" --velocity-check target/research/external >"$out/$stage-velocity.csv"
    fi
    rustc --edition=2021 -O -C lto=thin --extern rhodium="$dir/librhodium.rlib" validation/damping.rs -o "$dir/damping"
    release=--archived
    if test -s target/herweg.f32; then release=target/herweg.f32; fi
    "$dir/damping" "$release" >"$out/$stage-damping.csv"
done
