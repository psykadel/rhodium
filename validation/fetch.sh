#!/bin/sh
# Run from project root. Each original FLAC is only used by the offline validator.
set -eu
mkdir -p target/research
cd target/research
for key in 029__F1 035__B1 040__E2 045__A2 050__D3 055__G3 059__B3 062__D4 065__F4 071__B4 076__E5 081__A5 086__D6 091__G6 096__C7; do
    case "$key" in
        071*|076*) layers='1 2 4 5';;
        08*|09*) layers='2 4 5';;
        *) layers='1 2 3 4 5';;
    esac
    for i in $layers; do
        name=A_${key}_$i
        if ! test -s "$name.flac"; then
            curl -fsSL --retry 2 "https://raw.githubusercontent.com/sfzinstruments/jlearman.jRhodes3d/4508215a0ec6613a2af19d6f4dc7b329e0e7bba0/jRhodes3d-mono/$name.flac" -o "$name.flac.part"
            mv "$name.flac.part" "$name.flac"
        fi
        # Include long sustains for the final 16.35 s measurement.
        ffmpeg -nostdin -v error -xerror -y -i "$name.flac" -ar 44100 -ac 1 -t 17 -f f32le "$name.raw"
    done
done
