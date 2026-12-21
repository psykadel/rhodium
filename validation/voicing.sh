#!/bin/sh
# Offline. Run fetch.sh first, and optionally external.sh for the second piano.
# Compare exactly the same score and analyses on the original and current engines.
set -eu
cd "$(dirname "$0")/.."
if test -x .toolchain/cargo/bin/rustc; then
    export CARGO_HOME="$PWD/.toolchain/cargo" RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
old=db848a2b2fdea1e86790aca3687fb29526211cab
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
    if test -s target/herweg.f32; then
        rustc --edition=2021 -O -C lto=thin --extern rhodium="$dir/librhodium.rlib" validation/damping.rs -o "$dir/damping"
        "$dir/damping" target/herweg.f32 >"$out/$stage-damping.csv"
    fi
done
