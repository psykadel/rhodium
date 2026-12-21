#!/bin/sh
# Two 24-bit stereo previews from one performance. No device I/O.
set -eu
cd "$(dirname "$0")/.."
compare=false
if [ "${1:-}" = --compare-touch ]; then
    shift
    if [ "$#" -ne 0 ]; then
        echo "Use --compare-touch by itself." >&2
        exit 2
    fi
    compare=true
fi
if test -x .toolchain/cargo/bin/rustc; then
    export CARGO_HOME="$PWD/.toolchain/cargo" RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export LC_ALL=C
out=target/studio-preview
mkdir -p "$out"
rustc --edition=2021 -O -Ccodegen-units=1 --crate-name rhodium \
    --crate-type rlib src/lib.rs -o "$out/librhodium.rlib"
rustc --edition=2021 -O -Ccodegen-units=1 --extern rhodium="$out/librhodium.rlib" \
    validation/studio.rs -o "$out/studio"
"$out/studio" "$out" "$@"

meter() {
    ffmpeg -hide_banner -nostdin -f f32le -ar 44100 -ac "$2" -i "$out/$1.f32" \
        -af "$3,ebur128=peak=true:framelog=verbose" -f null - 2>"$out/$1.level"
    awk '$1=="I:" {i=$2} $1=="Peak:" {p=$2}
        END {if (i=="" || p=="" || i<=-70) exit 1; print i, p}' "$out/$1.level"
}

dry='pan=stereo|c0=c0|c1=c0'
wet='aformat=channel_layouts=stereo'
meter jack 1 "$dry" >"$out/dry.txt"
meter lush-st 2 "$wet" >"$out/lush.txt"
# Aim for -19 LUFS, lowering both targets if either peak needs more room.
target=$(awk 'BEGIN {t=-19} {limit=$1-$2-1.2; if (limit<t) t=limit}
    END {print t}' "$out/dry.txt" "$out/lush.txt")
gain() {
    awk -v target="$target" '{printf "%.1f", target-$1}' "$out/$1.txt"
}
encode() {
    ffmpeg -nostdin -v error -y -f f32le -ar 44100 -ac "$3" -i "$out/$2.f32" \
        -af "$4,volume=$(gain "$1")dB" -c:a pcm_s24le "$out/Rhodium-$5.wav"
}
encode dry jack 1 "$dry" Dry
encode lush lush-st 2 "$wet" Lush
echo "Matched to $target LUFS in $out"

if [ "$compare" = true ]; then
    # Keep identical gain across the two touches so their dynamics survive.
    mkdir -p "$out/natural"
    "$out/studio" "$out/natural" --touch 0
    phrase='atrim=start=13.01:end=19.76,asetpts=PTS-STARTPTS,afade=t=in:d=0.12,afade=t=out:st=6.58:d=0.17'
    ffmpeg -nostdin -v error -y \
        -f f32le -ar 44100 -ac 2 -i "$out/natural/lush-st.f32" \
        -f f32le -ar 44100 -ac 2 -i "$out/lush-st.f32" \
        -filter_complex "[0:a]${phrase},apad=pad_dur=0.75[n];[1:a]${phrase}[l];[n][l]concat=v=0:a=1,volume=$(gain lush)dB[ab]" \
        -map "[ab]" -c:a pcm_s24le "$out/Rhodium-Touch.wav"
    echo "Rhodium-Touch.wav plays Natural, then +3 at 7.5 s"
fi
