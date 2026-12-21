# Stage 88 listening and measurements

Rhodium models the electrical output of a Mark I. The [instrument model](../MODEL.md) extends the original 73 keys to A0–C8. Measurements on the shared range guided the extension. The fifteen extra notes have estimated regulation. No Rhodes recordings play in the app.

## Listen

`sh validation/preview.sh` renders [one performance](score.rs) through both presets. The two 24-bit WAVs in `target/studio-preview/` have the same 105 strikes, pedal motion and timing. Each file has a single level adjustment to −19 LUFS. **Dry** matches the jack sample for sample before that adjustment. **Lush** adds preamp, modulation, delay and reverb. Listen for the soft opening, harder strikes around 15–19 seconds and the decay of the last chord.

Add `--compare-touch` to make a third file, `Rhodium-Touch.wav`. The same phrase plays in Lush at Natural and again at +3 starting at 7.5 seconds. Both passes use the same gain. Their difference in loudness is part of the change in touch.

Two passages of [J3PO’s performance](https://www.youtube.com/watch?v=-pnBR0Ec7yc) guided the stereo movement and balance. The upper voice has a rounded attack followed by a pronounced pitch sweep. The returns become clearer between chords. The two passages had a modulation rate near 0.90 Hz and side-to-mid levels of −7.7 and −9.4 dB. The original Rhodium passage measures −7.7 dB with Lush. Side and mid are the difference and sum of the channels, each divided by two. The performances and recording chains differ. These measurements cannot identify the original control settings or establish a perceptual match.

## Dry sound

The [1977 Stage 73 recordings](https://sfzinstruments.github.io/pianos/jrhodes3d/) cover 15 pitches and 65 strikes. [Jeff Learman’s notes](https://github.com/sfzinstruments/jlearman.jRhodes3d#sampling-details) describe a harp signal with EQ and level edits. The comparison uses the recordings as distributed. Many of these takes informed the fit, so these are calibration errors. Eleven velocity layers were initially set aside. Their results have since been inspected.

The [analyzer](../src/bin/voicing.rs) uses the same [method](VOICING.md#method) for the [previous 73-key model](voicing-after.csv) and [current model](voicing-88.csv). It accounts for the different pickup winding groups when measuring phase. The additional treble score measures relative energy in the 1–2, 2–4 and 4–8 kHz bands over the first 0–12 and 5–41 ms. It takes the RMS of the six level differences with a floor of −55 dB.

| Median absolute error or distance | Stage 73 | Stage 88 | Takes closer / usable |
| --- | ---: | ---: | ---: |
| Attack spectrum | 0.0877 | 0.0724 | 52 / 65 |
| Treble at attack, dB | 6.13 | 3.50 | 57 / 65 |
| First peak, ms | 0.068 | 0.068 | 29 / 65 |
| Pitch, cents | 0.317 | 0.331 | 30 / 65 |
| Harmonic spectrum | 0.0293 | 0.0270 | 36 / 65 |
| Second harmonic phase, degrees | 16.44 | 17.74 | 28 / 65 |
| Second harmonic level, dB | 1.37 | 1.45 | 28 / 65 |
| Third harmonic level, dB | 1.82 | 1.02 | 34 / 65 |
| Fourth and higher harmonics, dB | 1.04 | 0.42 | 38 / 65 |
| Level change by 1.35 s, dB | 0.25 | 0.19 | 39 / 62 |
| Level change by 2.35 s, dB | 0.41 | 0.24 | 45 / 62 |
| Level change by 4.35 s, dB | 0.53 | 0.38 | 39 / 58 |
| Level change by 8.35 s, dB | 0.48 | 0.34 | 32 / 48 |
| Level change by 12.35 s, dB | 0.76 | 0.45 | 22 / 36 |
| Level change by 16.35 s, dB | 1.04 | 0.58 | 10 / 17 |

On [six notes](https://github.com/jstolberg/rhodes/tree/dedf7156f159c85e1c43802cb0764497d0f361fb/examples) from [Matt Blostein’s Mark I](https://www.pianobook.co.uk/packs/matts-fender-rhodes/), attack distance fell from 0.1300 to 0.1233 at estimated velocities 36 and 110. Three attacks improved. The median second harmonic error remains 9.55 dB. Varying both velocity estimates by −16, −8, 0, +8 and +16 gave closer attacks in 17 of 30 comparisons, with a slightly higher median distance overall (0.1368 to 0.1385). Each recording appears five times in this sensitivity check.

## Motion and release

The first two upper bending frequencies of F1 and first three of F3 are within 1.54% of [Cantarini’s measured ratios, Table 8.6](https://iris.univpm.it/retrieve/ea0b5546-9fd2-4318-8085-c1dd40f2c7e1/Tesi_Cantarini.pdf#page=141). The model’s lower F3 transient measures 101.99 Hz with 135.50 dB/s loss, compared with 102.5 Hz and 138 dB/s. Its sustained F3 rings longer, losing 5.49 dB/s against 12 dB/s in the study.

The [release analysis](damping.rs) uses eleven fades in [Daan Herweg’s 1975 Stage performance](https://www.fenderrhodes.com/pianos/mark1a.html). It measures pitch relative to the note before release and elapsed time from a 3 dB drop. Each fade is compared with four simulated strikes. Overlapping notes and unknown release speeds limit the precision of the [44 comparisons at each level](release-88.csv).

| Drop | Median timing error, 73 → 88 | Median pitch change error, 73 → 88 |
| --- | ---: | ---: |
| 12 dB | 2.51 → 1.51 ms | 9.74 → 9.54 cents |
| 21 dB | 2.77 → 2.53 ms | 18.65 → 9.76 cents |

## Touch and timing

At 44.1 and 48 kHz, every key increased in energy from each MIDI velocity to the next, measured 10–200 ms after the strike at natural touch. The separate hammer sweep checked 135,168 repeats across those rates. The initial Rhodes setting for recognized Yamaha pianos keeps velocities 1–32 unchanged and maps 92 to about 110.

With **Automatically Adjust Feel** enabled, the [response](../MODEL.md#matching-a-midi-keyboard-to-the-rhodes) gradually changes with varied MIDI input. Run `./build.sh test --release --bin rhodium feel` to check all 16,383 positive velocity steps at representative calibration limits, learning rates, bypass, independent profiles and persistence. The tests use synthetic strikes. Assessing the perceived weight of a real keyboard requires playing it.

Rhodium automatically logs MIDI strike counts for both instruments. `./build.sh run --release --bin lab -- touch` estimates how the nine manual settings alone would affect the most recent local session. It uses rounded strike counts and separates Rhodes from grand. The played rows include any active calibration. The app stores no audio, note order, event times or device names in those logs.

The [onset check](response.rs) measures time from a timestamped note event to 1% of that strike’s peak in the first 100 ms. At 48 kHz across [616 strikes](response-88.csv), median and 99th percentile arrival were 0.188 and 0.792 ms for Dry, 0.271 and 1.312 ms for Lush. Keyboard scanning, USB transport, audio buffers and speakers are outside this measurement.

The same program checks mono playback at 44.1 kHz using all 88 keys at velocities 36, 68, 92 and 112 with Touch +3. It starts each attack at 16 points in the modulation cycle. Across 5,632 strikes in Lush, averaging the channels reduced energy in the first 208 ms by a median 0.42 dB and a maximum 3.35 dB relative to mean stereo power. At a fixed key and velocity, stereo levels varied by up to 4.17 dB over the cycle.

The [host timing run](playing-88.csv) plays the score with Lush, Touch +3 and the velocity counters enabled. Events arrive at the next callback boundary. Offline wall times on Apple Silicon include scheduling delays. At 48 kHz, one block took 1.534 ms against a 1.333 ms budget. The other 111,425 blocks finished within their budgets.

| Sample rate | Frames | Budget, ms | Musical passage p99, ms | Repeated 88-key chords p99, ms |
| --- | ---: | ---: | ---: | ---: |
| 32 kHz | 64 | 2.000 | 0.903 | 1.013 |
| 44.1 kHz | 64 | 1.451 | 0.730 | 0.849 |
| 48 kHz | 64 | 1.333 | 0.640 | 0.759 |
| 96 kHz | 128 | 1.333 | 0.730 | 0.886 |
| 192 kHz | 256 | 1.333 | 0.821 | 0.961 |

A second run across all five rates had one late block at 48 kHz (1.708 ms). Five further passes at 48 kHz and 64 frames had two late blocks, at different moments in the score (10.895 s and 7.003 s). Across the seven 48 kHz passes, 4 of 170,100 blocks exceeded 1.333 ms. The 99th percentile ranged from 0.619 to 0.641 ms. These offline timings include other activity on the computer and do not measure audible dropouts.

The [separate stress run](timing-88.csv) includes seven cases per rate, ending with four simultaneous 88-key strikes per second. Of 120,365 blocks, three ran late holding all keys at 32 kHz and one ran late with half pedal at 192 kHz.

The signed app also ran through CoreMIDI and muted BlackHole output at 48 kHz with a 512-frame buffer. All 95 basic and 197 stress callbacks completed with zero processing overruns. It detected 88 keys, sustain and release. A virtual MIDI destination received Local Control off and back on. Physical key-to-speaker latency remains unmeasured.

## Solver convergence

The [solver comparison](solver-88.csv) uses all 88 keys at initial velocities 36, 80 and 120. The second strike during sustain has strength 0.74. Each entry measures difference energy relative to the finer simulation in dB at 44.1 kHz. A more negative result indicates closer agreement between step sizes.

| Interval | Live 8× vs 20× median | 8× vs 20× worst | 20× vs 40× median |
| --- | ---: | ---: | ---: |
| First strike | −90.16 | −70.64 | −107.22 |
| Repeated strike | −88.69 | −64.25 | −105.90 |
| Damper return | −90.90 | −68.33 | −107.56 |

## Reproduce

Use Rust and FFmpeg on macOS. The video also requires a macOS OpenGL context. Follow the [recording setup](VOICING.md#reproduce) to download the references for `sh validation/voicing.sh`. Its before column uses the archived original commit. The Stage 73 column above uses the later calibration preserved in `voicing-after.csv`.

```sh
sh validation/preview.sh --compare-touch
./build.sh test --release --bin rhodium studio_film -- --ignored --test-threads=1
./build.sh test --release --bin rhodium studio_timing -- --ignored --nocapture --test-threads=1
./build.sh test --release --all-features --lib -- --include-ignored --nocapture
./build.sh build --release --bin lab
for v in 36 80 120
do
    target/release/lab compare "$v"
done
for pair in '32000 64' '44100 64' '48000 64' '96000 128' '192000 256'
do
    set -- $pair
    target/release/lab live "$1" "$2" 5
done
rustc --edition=2021 -O --extern rhodium=target/studio-preview/librhodium.rlib \
    validation/response.rs -o target/studio-preview/response
target/studio-preview/response
target/studio-preview/response --mono
```
