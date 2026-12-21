#!/bin/sh
# Six original recordings of Matt Blostein's piano, for offline comparison only.
# This fetches no instruments, model data or third-party code.
set -eu
cd "$(dirname "$0")/.."
mkdir -p target/research/external
cd target/research/external
base=https://raw.githubusercontent.com/jstolberg/rhodes/dedf7156f159c85e1c43802cb0764497d0f361fb/examples
take() {
    file=$1.wav
    if ! test -s "$file"; then
        url=$(printf '%s' "$file" | sed 's/#/%23/g')
        curl -fsSL --retry 2 "$base/$url" -o "$file.part"
        test "$(git hash-object "$file.part")" = "$2"
        mv "$file.part" "$file"
    fi
    test "$(git hash-object "$file")" = "$2"
    ffmpeg -nostdin -v error -y -i "$file" -ar 44100 -ac 1 -t 5 -f f32le "$1.raw"
}
take E1-p fbd4d27892e307e04e28445c8063dd65653370b7
take E1-f 575b74ea6d586a0dffc0ceb5250ca4a82921d56f
take 'A#3-p' 3b481c147c660e46351568de73f3f0db8954a9b4
take 'A#3-f' 8eb5ca06d5a4abec636969bd4873a8363dd57546
take E5-p d359815348e4a5f1a369c1d37f156c76e2a6e2f2
take E5-f 8133412d3bf1fa319af638ce9417527dd6d0acab
