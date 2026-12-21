#!/bin/sh
# Render identical MIDI against the two libraries built by voicing.sh.
set -eu
cd "$(dirname "$0")/.."
if test -x .toolchain/cargo/bin/rustc; then
    export CARGO_HOME="$PWD/.toolchain/cargo" RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export LC_ALL=C
out=target/voicing-report
mkdir -p dist

# One constant gain per complete performance. No limiter or note-by-note changes.
match_level() {
    ffmpeg -nostdin -hide_banner -f f32le -ar 44100 -ac 1 -i "$1" \
        -af ebur128=peak=true:framelog=verbose -f null - 2>"$1.level"
    gain=$(awk '$1=="I:" {i=$2} $1=="Peak:" {p=$2}
        END {if (i=="" || p=="" || p-i>21) exit 1; printf "%.1f", -22-i}' "$1.level")
    ffmpeg -nostdin -v error -y -f f32le -ar 44100 -ac 1 -i "$1" \
        -af "volume=${gain}dB" -c:a pcm_s24le "$2"
}

for stage in before after; do
    dir="$out/$stage"
    test -s "$dir/librhodium.rlib" || { echo 'Run sh validation/voicing.sh first.' >&2; exit 1; }
    rustc --edition=2021 -C lto=thin -O --extern rhodium="$dir/librhodium.rlib" validation/performance.rs -o "$dir/perform"
    "$dir/perform" >"$dir/music.f32"
    "$dir/perform" --touch >"$dir/touch.f32"
    match_level "$dir/music.f32" "$dir/Performance.wav"
    match_level "$dir/touch.f32" "$dir/Touch.wav"
done

# The six breaks are in silence after releases. Alternate original and revised.
start=0
for end in 1.27 2.49 3.99 6.62 10.24 13.89; do
    for stage in before after; do
        ffmpeg -nostdin -v error -ss "$start" -to "$end" -i "$out/$stage/Touch.wav" -f s24le -
    done
    start=$end
done >"$out/alternating.s24"
ffmpeg -nostdin -v error -y -f s24le -ar 44100 -ac 1 -i "$out/alternating.s24" -c:a pcm_s24le "$out/Comparison.wav"
cp "$out/before/Performance.wav" dist/Rhodium-Before.wav
cp "$out/after/Performance.wav" dist/Rhodium-After.wav
cp "$out/Comparison.wav" dist/Rhodium-Comparison.wav
