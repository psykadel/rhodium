# Stage 73 listening and measurements

This report covers the earlier 73-key revision. The [Stage 88 report](STAGE88.md) covers the current app. Running the commands below compares the original engine with the current checkout.

The revised Stage 73 model follows the attack and decay of the reference Stage 73 more closely than the engine at `db848a2`. Its second and third harmonics still differ from the reference, especially in the bass. These measurements establish specific improvements. Perceptual equivalence and the latency of a physical MIDI piano remain unverified.

## Listen

Run the commands below to generate three mono, 24-bit WAVs in `dist/`. Both engines play the same [original MIDI performance](performance.rs), including note-off velocities, repeated notes and half-pedaling. One constant gain per render matches integrated loudness to −22 LUFS. No compression, per-note adjustment, amplifier or reference audio is mixed in.

- **Rhodium-Before.wav** and **Rhodium-After.wav** play the same 25.73-second passage.
- **Rhodium-Comparison.wav** alternates original then revised in each pair. Listen for the low E at three strengths (0.00, 2.54, 4.98 seconds), repeated B3 (7.98), the bell on E5 and G6 (13.24), then a sustained chord and its release (20.48).

The unadjusted passage measured −32.8 LUFS before and −32.5 LUFS after. In a separate check, the revised engine rendered the six comparison excerpts at 44.1, 48 and 96 kHz. Each excerpt’s RMS level stayed within 0.01 dB across the three rates.

## The 1977 Stage 73

The [jRhodes3d collection](https://sfzinstruments.github.io/pianos/jrhodes3d/) supplied 65 available mono recordings of 15 pitches. [Jeff Learman describes](https://github.com/sfzinstruments/jlearman.jRhodes3d#sampling-details) taking the signal from the harp, boosting the treble, cutting low mids and adjusting levels. Those choices limit conclusions about absolute loudness, harmonic balance and front-panel loading. The fit considered uncertainty in the EQ. These scores compare directly to the distributed recordings without compensating EQ.

The first fit used 37 recordings. An early check on B1, G3, E5 and G6 revealed poor interpolation, so those 17 takes informed key adjustment. Eleven other velocity layers were kept out of that fit. The original engine had already used all 65 takes. Treat this table as a comparison on the target instrument.

| Median error, lower is closer | Original | Revised | Closer / usable |
|---|---:|---:|---:|
| Attack spectrum, distance | 0.1271 | 0.0877 | 61 / 65 |
| First peak after onset, ms | 0.431 | 0.068 | 58 / 65 |
| Pitch, cents | 0.431 | 0.317 | 52 / 65 |
| Harmonic balance, distance | 0.0520 | 0.0293 | 47 / 65 |
| Second harmonic phase, degrees | 128.18 | 16.44 | 48 / 65 |
| Second harmonic level, dB | 1.02 | 1.37 | 32 / 65 |
| Third harmonic level, dB | 1.65 | 1.82 | 33 / 65 |
| Fourth and higher harmonics, dB | 2.65 | 1.04 | 35 / 65 |
| Level change by 1.35 s, dB | 0.76 | 0.25 | 50 / 62 |
| Level change by 2.35 s, dB | 1.22 | 0.41 | 46 / 62 |
| Level change by 4.35 s, dB | 1.65 | 0.53 | 51 / 58 |
| Level change by 8.35 s, dB | 2.72 | 0.48 | 41 / 48 |
| Level change by 12.35 s, dB | 2.90 | 0.76 | 26 / 36 |
| Level change by 16.35 s, dB | 6.68 | 1.04 | 13 / 17 |

[Original results by take](voicing-before.csv) · [Revised results by take](voicing-after.csv)

Median second and third harmonic level errors increased. Their mean errors fell from 2.17 to 1.57 dB and from 2.72 to 1.99 dB as some large misses shrank. The two softer F1 attacks, the second E5 layer and the softest G6 attack moved farther from the reference. Ten of the eleven reserved velocity layers improved on attack spectrum.

## Other instruments

**Independent notes.** Six [public WAV excerpts](https://github.com/jstolberg/rhodes/tree/dedf7156f159c85e1c43802cb0764497d0f361fb/examples) from [Matt Blostein’s direct recording of a Mark I 73](https://www.pianobook.co.uk/packs/matts-fender-rhodes/) were excluded from tuning. The files sound at MIDI 40, 70 and 88. At estimated velocities 36 and 110, all six attacks moved closer. Median attack distance fell from 0.1738 to 0.1299. Harmonic balance improved on four of six. The median second harmonic error remained large at 10.12 dB.

Varying the assumed velocities by −16, −8, 0, +8 and +16 gave closer attacks in 28 of 30 comparisons. Both exceptions were E2 at +16. Each recording appears five times in this sensitivity check. Unknown recording polarity excludes the signed peak and phase comparisons.

**Release.** Eleven fades from [Daan Herweg’s 1975 Stage performance](https://www.fenderrhodes.com/pianos/mark1a.html) guided the felt model. For each fade, [the analyzer](damping.rs) tracks the fundamental against its local pitch before release. The time origin is the 3 dB drop. A simulated 250 ms note at each of four velocities gives 44 comparisons. The performance has no MIDI timestamps and contains overlapping notes.

| Fall from local level | Median timing error, ms | Median pitch change error, cents |
|---|---:|---:|
| 12 dB | 4.44 → 2.51 | 105.38 → 9.74 |
| 21 dB | 3.25 → 2.77 | 157.73 → 18.65 |

**Mechanical measurements.** Relative to each instrument’s fundamental, the first two upper bending frequencies on F1 and first three on F3 are within 1.55% of [Cantarini’s laser measurements, Table 8.6](https://iris.univpm.it/retrieve/ea0b5546-9fd2-4318-8085-c1dd40f2c7e1/Tesi_Cantarini.pdf#page=141). The simulated F3 lower transient is 101.99 Hz with 134.98 dB/s loss, compared with 102.5 Hz and 138 dB/s. The sustained F3 decays more slowly at 4.71 dB/s versus 12 dB/s. That fork test measures displacement from 20 to 220 ms at 0.63 strength. The target piano’s neighboring keys favor slower loss.

## Method

The [Rust analyzer](../src/bin/voicing.rs) renders each take from rest at 44.1 kHz with Volume at 80% and Bass Boost at full. Estimated jRhodes3d layer velocities are 120, 100, 80, 59 and 36. Onset is the first crossing of 1% of peak amplitude.

- Attack distance averages the Euclidean distance between unit-length magnitude vectors on an auditory frequency scale, using Hann windows spanning 0–12, 5–41 and 20–140 ms. The first peak follows winding polarity within the first 0.30 cycle. Its timing measures waveform shape after onset. It cannot measure MIDI latency.
- Pitch uses a consensus of partials near the nominal series. Harmonic distance compares unit-length vectors of up to 42 harmonics. Both scores average usable windows centered at 0.10, 0.35, 0.80, 1.35 and 2.35 seconds. Harmonic levels at 0.10 seconds are relative to the fundamental, floored at −55 dB. Phase uses the wrapped second harmonic phase minus twice the fundamental phase.
- Level change uses 120 ms RMS windows relative to 0.10 seconds. Measurements stop when a window is missing, the reference has dropped more than 45 dB or its harmonic component falls more than 12 dB below the total. Longer holds therefore describe fewer, mostly lower notes. Blank cells are excluded. Ties do not count as closer.

## Responsiveness

At both 44.1 and 48 kHz, all 73 keys grew louder at every step from MIDI velocity 1 to 127. This covers 18,542 strikes measured by RMS from 10 to 200 ms. All 112,128 repeat tests made contact with a moving tine. Those tests vary the initial strike, the return time and the second strike, including repeats at velocity 1.

The [original seven-pitch exercise](solver-refined.csv) had a worst live-to-20× RMS residual of −76.98 dB. Extending it to all 73 keys at MIDI velocities 36, 80 and 120 gave 219 trials with three intervals each. The table measures the signal difference relative to the finer solution at 44.1 kHz. A more negative number means closer agreement.

| Interval | 8× vs 20× median | 8× vs 20× worst | 20× vs 40× median |
|---|---:|---:|---:|
| Attack | −93.33 dB | −72.75 dB | −102.44 dB |
| Repeat during sustain | −95.52 dB | −68.88 dB | −105.27 dB |
| Damper return | −98.45 dB | −69.80 dB | −111.68 dB |

On Apple M3, [the 73-key stress run](timing-refined.txt) at 44.1 kHz and eight internal steps per frame took 0.975 ms at the 99th percentile against a 1.451 ms budget. All 1,600 blocks finished within budget. The [musical passage](timing-performance.csv) with 64-frame buffers had no late blocks at 44.1 or 48 kHz. At 96 kHz one of 38,595 blocks exceeded budget, and at 192 kHz four of 77,190 did. Repeated full-keyboard chords also exceeded budget at these two higher rates. Offline wall time includes scheduling delays.

The muted CoreMIDI and BlackHole check ran at 48 kHz with 512-frame buffers. The app processed 94 basic and 199 stress callbacks with zero processing overruns. It detected all 73 keys, sustain and release. The virtual destination received Local Control off and back on.

## Reproduce

Use a Git checkout containing `db848a2`, Rust and FFmpeg. The second piano and release recording are optional. Reference audio stays under the ignored `target/` directory.

```sh
sh validation/fetch.sh
sh validation/external.sh
curl -fsSL https://www.fenderrhodes.com/audio/mark1a-stage-1975-normal.mp3 -o target/research/herweg.mp3
ffmpeg -nostdin -v error -y -i target/research/herweg.mp3 -ar 44100 -ac 1 -f f32le target/herweg.f32
sh validation/voicing.sh
sh validation/listen.sh
target/voicing-report/after/perform --timing
./build.sh test --release --all-features --lib -- --include-ignored --nocapture
./build.sh build --release --bin lab
target/release/lab compare
for v in 36 80 120
do
    target/release/lab compare "$v" > "target/voicing-report/solver-$v.csv"
done
target/release/lab
```

The paired measurements, velocity checks and release trajectories are written to `target/voicing-report/`. The listening files contain only output from the two Rust engines.
