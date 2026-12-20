#!/bin/sh
# Run after validation/fetch.sh from the repository root.
set -eu
./build.sh build --release --bins
bins=target/release
"$bins/lab" >validation/timing.txt
"$bins/lab" sweep >validation/velocities.txt
"$bins/lab" takes
"$bins/compare" target/Live >validation/live.csv
"$bins/compare" target/Live --holdout >validation/refit.csv
"$bins/score" validation/calibration.csv validation/live.csv
"$bins/score" validation/holdout.csv validation/refit.csv
"$bins/lab" compare >validation/solver.csv
mkdir -p dist
"$bins/lab" demo
if test -f target/herweg.f32; then
    ffmpeg -v error -y -i dist/Rhodium.wav -f f32le target/rhodium.f32
    "$bins/phrase" target/herweg.f32 target/rhodium.f32 >validation/phrase.csv
fi
