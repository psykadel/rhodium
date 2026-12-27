# Rhodes regulation and playback checks

[Revision 4e3effb](https://github.com/psykadel/rhodium/commit/4e3effb) adjusts the hammer tips, pickup spacing, harp coupling and energy loss of the Stage 88. The largest measured change was at the very start of a note. Across 65 recorded strikes, the mean error in hammer impact fell from 6.53 to 4.13 dB. The mean error fell at 13 of the 15 pitches. A lower error means a closer match to this particular instrument and recording chain.

## Listen

Run the commands below to make `dist/Rhodium-Comparison.wav`. Each phrase plays first with [cb3dfd9](https://github.com/psykadel/rhodium/commit/cb3dfd9), then with the revision. The three opening pairs play E2 at velocities 36, 80 and 120. They are followed by B3 restrikes under sustain, treble notes, then a chord with a partial pedal release. Each full pass uses one gain adjustment to −22 LUFS, preserving dynamics between notes. The two standalone performances in `dist/` use the same approach.

## Stage 73 comparison

The [measurements](regulation.csv) use the same [analyzer](../src/bin/voicing.rs) for both versions, with the Live engine at 44.1 kHz. The [1977 Stage 73 recordings](https://sfzinstruments.github.io/pianos/jrhodes3d/) have EQ and level edits. The five estimated MIDI velocities are 36, 59, 80, 100 and 120. The calibration uses 54 strikes across 15 pitches from F1 to C7. The remaining 11 velocity layers were excluded from this adjustment, though their results were known from earlier work. The keys outside the recorded range are extrapolations.

All columns below measure error. Arrows run from the old version to the revision. The last column counts strikes with strictly smaller error out of those with usable observations. A recording that ends early or falls below the measurement floor cannot support a late decay estimate.

| Measure | Mean | Median | Closer |
| --- | ---: | ---: | ---: |
| Hammer impact, dB | 6.53 → 4.13 | 4.87 → 3.30 | 52 / 65 |
| Treble at attack, dB | 3.66 → 2.64 | 3.50 → 2.51 | 55 / 65 |
| Attack distance | 0.0829 → 0.0758 | 0.0724 → 0.0625 | 47 / 65 |
| First peak, ms | 0.183 → 0.186 | 0.068 → 0.068 | 12 / 65 |
| Low ringing, dB | 3.77 → 2.86 | 3.37 → 2.57 | 23 / 35 |
| Pitch, cents | 0.513 → 0.490 | 0.331 → 0.368 | 38 / 65 |
| Harmonic distance | 0.0616 → 0.0563 | 0.0270 → 0.0296 | 42 / 65 |
| Second harmonic phase, degrees | 23.53 → 23.55 | 17.74 → 17.80 | 31 / 65 |
| Second harmonic level, dB | 1.71 → 1.44 | 1.45 → 1.04 | 41 / 65 |
| Third harmonic level, dB | 1.85 → 1.71 | 1.02 → 1.01 | 39 / 65 |
| Fourth and higher, dB | 1.22 → 1.15 | 0.42 → 0.33 | 29 / 65 |
| Decay at 1.35 s, dB | 0.278 → 0.271 | 0.194 → 0.193 | 30 / 62 |
| Decay at 2.35 s, dB | 0.367 → 0.350 | 0.240 → 0.249 | 32 / 62 |
| Decay at 4.35 s, dB | 0.502 → 0.484 | 0.377 → 0.340 | 36 / 58 |
| Decay at 8.35 s, dB | 0.490 → 0.420 | 0.339 → 0.276 | 28 / 48 |
| Decay at 12.35 s, dB | 1.122 → 0.959 | 0.451 → 0.367 | 27 / 36 |
| Decay at 16.35 s, dB | 2.275 → 2.186 | 0.582 → 0.427 | 10 / 17 |

Hammer impact compares the first 6 ms in the 1–2, 2–4 and 4–8 kHz bands with the body of that note at 10–190 ms. Treble at attack instead compares those bands as a fraction of total power over 0–12 and 5–41 ms. For B3 and above, low ringing measures the power from 35 Hz up to 40% of the fundamental, capped at 195 Hz. It uses 120 ms windows centered at 80, 150 and 240 ms. These three scores use the root mean square of level differences across their respective bands and windows. The measurement floor is −60 dB for impact and −55 dB for treble and ringing. The [methods](VOICING.md#method) explain the dimensionless spectral distances and level measurements. Pitch and harmonic distance both improved on average and had slightly larger median errors.

### Sample rates

A second comparison rendered 8.6 seconds per strike with Live at 32, 44.1, 48, 88.2, 96, 176.4 and 192 kHz. The analysis converted each simulated signal to 44.1 kHz with a polyphase FIR filter (Kaiser window, β = 10) and left the recordings unchanged. The 44.1 kHz control reproduced every reported observation through 8.35 seconds.

Across the seven rates, the Stage 73 mean errors fell by 36.6–36.8% for hammer impact, 27.8% for treble at attack and 14.3% for decay at 8.35 seconds. The count of strikes closer on impact was 51 or 52 out of 65. Only the D3 strike at velocity 120 changed direction, with less than 0.06 dB separating the versions on that take.

### Checks outside the calibration

- **Eleven other velocity layers.** Eight had closer attacks and eight had closer impact levels. Median impact error fell from 5.88 to 3.75 dB. All seven eligible notes improved on low ringing. Decay at 8.35 s was mixed. Four of eight improved and the median error rose from 0.34 to 0.47 dB.
- **Six strikes on a second Mark I.** At the estimated velocities of 36 and 110, [Matt Blostein’s piano](https://www.pianobook.co.uk/packs/matts-fender-rhodes/) gave a closer median impact level (7.96 to 6.25 dB) and a larger median attack distance (0.1233 to 0.1272). Second harmonic error rose from 9.55 to 11.58 dB. Shifting both velocity estimates by −16, −8, 0, +8 and +16 improved the median attack distance in four of five comparisons. The second harmonic was farther away in all five. The small set and unknown strike speeds limit conclusions about other pianos.
- **Release.** The [archived observations](release-88.csv) cover 11 releases, each checked at four simulated strengths. At a 12 dB drop, median timing error went from 1.51 to 1.49 ms and pitch error from 9.54 to 8.86 cents. At 21 dB the figures were 2.53 to 2.60 ms and 9.76 cents in both versions. Both engines rendered the notes afresh.

## Touch and signal onset

The [onset check](response.rs) tries seven strengths on every key at seven sample rates from 32 to 192 kHz. All 4,312 strikes reached 1% of peak within 1.50 ms in both Dry and Lush. At 48 kHz the Dry median stayed at 0.188 ms and the 99th percentile went from 0.792 to 0.771 ms. Lush stayed at 0.271 ms with the 99th percentile going from 1.312 to 1.292 ms. MIDI transport, audio buffers, converters and speakers add their own delays.

The mono check covered 5,632 strikes in Lush. Median loss on summing to mono stayed at 0.42 dB. Maximum loss changed from 3.35 to 3.33 dB. The largest stereo level variation over the modulation cycle changed from 4.17 to 4.19 dB.

All 22,352 natural-touch strikes at 44.1 and 48 kHz passed the level check. Energy from 10 to 200 ms increased at every step from MIDI 1 to 127 on each of the 88 keys. The largest step rose from 0.435 to 0.465 dB. The smallest range on any key increased from 23.70 to 23.95 dB. The separate test of 135,168 repeated blows also passed.

The 48 kHz sweep also covered the eight other Touch settings through the MIDI queue and decoder, for 100,584 strikes across all nine settings including Natural. Every step still increased the measured level. The largest step was 0.620 dB on MIDI key 35 from velocity 48 to 49 at Touch +4. All eight additional curves preserved the input at velocities 1–32 and 127.

For high-resolution MIDI, the decoder combines a nonzero note-on velocity (1–127) and the seven extra bits from CC88. A separate 48 kHz run rendered both sides of each rollover at CC19 values 0, 64 and 127 on all 88 keys. It also tested every supported high-resolution strike velocity (128–16,383) with neutral CC19 on MIDI keys 24, 29, 35, 40, 59, 72, 87 and 108. All 33,264 rollover pairs and 130,040 adjacent pairs in the eight full sweeps increased in level. The largest step changed from 0.00339 to 0.00362 dB. The [engine tests](../src/lib.rs) retain four short examples.

## Solver accuracy

The Live engine uses eight integration steps per sample at 44.1 kHz. The [comparison](../src/bin/lab.rs) measures the difference in output relative to a finer simulation of the same piano. Each interval covers all 88 keys with initial velocities 36, 80 and 120. The repeated blow always uses 74% strength. A more negative number means a smaller residual. This test measures numerical agreement separately from the fit to recordings.

| Interval | Median, 8 vs 20 steps, dB | Worst, 8 vs 20 steps, dB | Revised median, 20 vs 40 steps, dB |
| --- | ---: | ---: | ---: |
| Attack | −90.17 → −90.71 | −70.64 → −67.28 | −107.57 |
| Repeat | −88.69 → −90.26 | −64.25 → −67.90 | −107.06 |
| Damped | −90.90 → −92.45 | −68.33 → −69.13 | −108.72 |

All three medians improved. The worst attack residual grew by 3.36 dB. The new maximum occurred on C5 (MIDI 72) at velocity 120.

## Playback cost

These are offline runs on a shared Linux VM with an AMD EPYC 9V45. Both engines used Rust 1.101.0, the same release options, one pinned logical CPU and the same [test driver](../src/bin/lab.rs). Each pass constructed a fresh engine, then rendered the [105 strikes](score.rs) through Touch +3 and Lush. The timed work includes timestamped MIDI, synthesis and effects. The build order varied across trials. Over 24 starts per version, median instrument setup fell from 74.0 to 5.8 ms. This excludes the effects and the rest of the app.

The table gives medians across eight passes at 48 kHz and four per other rate. The 99th percentile (p99) is computed within each pass. The last column counts all buffers exceeding their duration as a percentage of all buffers at that rate.

| Sample rate | Frames | Budget, µs | Median, µs | p99, µs | Over budget |
| --- | ---: | ---: | ---: | ---: | ---: |
| 32 kHz | 64 | 2,000 | 927 → 919 | 1,989 → 2,088 | 1.32% → 1.15% |
| 44.1 kHz | 64 | 1,451 | 747 → 740 | 1,548 → 1,542 | 1.34% → 1.38% |
| 48 kHz | 64 | 1,333 | 652 → 644 | 1,147 → 1,122 | 0.67% → 0.63% |
| 96 kHz | 128 | 1,333 | 778 → 754 | 1,426 → 1,453 | 1.40% → 1.40% |
| 192 kHz | 256 | 1,333 | 841 → 820 | 1,482 → 1,484 | 1.61% → 1.46% |

The revised 48 kHz performance exceeded the 1,333 µs budget on 1,227 of 194,400 buffers, down from 1,306. The p99 of individual revised passes ranged from 961 to 1,472 µs. At four other rates both versions had at least one pass with p99 above budget. These elapsed times include scheduler delays. They do not establish glitch-free playback or predict an Apple Silicon deadline.

A repeat with native CPU instructions on the same host showed how much the slow buffers can vary. For the 48 kHz performance, the median changed from 561 to 562 µs and p99 rose from 1,691 to 2,109 µs. The fraction over budget rose from 2.04% to 2.12%. At the four other rates, p99 fell with the revision. This comparison used a separate series of runs.

### Buffer size

A later round of 48 kHz native tests varied only the buffer size. Each row covers four passes of the performance per version with the build order balanced. The revised 64-frame p99 was 1,066 µs in this series, compared with 2,109 µs earlier. Even the same workload on this VM can give very different tail timings.

| Frames | Buffer duration, ms | Revised median, µs | Over budget, original → revised |
| ---: | ---: | ---: | ---: |
| 32 | 0.67 | 275 | 0.51% → 0.51% |
| 64 | 1.33 | 547 | 0.64% → 0.57% |
| 128 | 2.67 | 1,107 | 0.63% → 0.68% |
| 256 | 5.33 | 2,258 | 0.28% → 0.23% |
| 512 | 10.67 | 4,410 | 0.31% → 0.13% |

Larger buffers cost latency. Rhodium’s preferred size at 48 kHz remains 64 frames.

### Stress tests

Eight separate 48 kHz trials used the same buffers. The median cost fell from 3.25 to 0.20 µs while idle, 84.6 to 82.3 µs on one note and 813 to 782 µs under half pedal. When striking all 88 notes four times per second the median fell from 667 to 657 µs, but p99 rose from 1,257 to 1,528 µs. Late buffers rose from 264 to 498 out of 24,000 in this case.

### Interleaved CPU checks

To reduce the effect of changing host load, a separate Linux benchmark linked both engines into one process. The engines rendered the same passages in groups of 16 buffers at 48 kHz and 64 frames. Each group used a randomized order. The table gives the median paired percentage change in thread CPU time, using each group’s median after discarding the first two buffers. The test ran three times per compiler setting, each with the performance and three 60-second stress cases. The native build used the host’s fused multiply-add instructions. These are x86 measurements.

| Case | Standard build | Native build |
| --- | ---: | ---: |
| 105-strike performance | −0.76% | −1.31% |
| Seven keys with half pedal | −4.25% | −4.59% |
| Hold all 88 keys | +0.57% | +1.43% |
| Strike all 88 keys four times per second | +0.96% | +0.51% |

The largest load was the buffer containing 88 simultaneous attacks. Across 723 such buffers per version, median CPU time was 1,455 µs in both standard builds, over budget. In native builds the medians were 1,092 → 1,098 µs and 67 → 78 of the 723 attack buffers ran late. Small typical differences and variable tail timings warrant testing on the intended Mac and audio interface.

A separate 48 kHz check struck one, five or ten keys four times per second. Each combination of key count and CC64 value (0, 48 or 127) ran for 32 seconds with 128 attacks at velocity 92 and a 180 ms hold. All nine median attack times were below budget in both builds. The most demanding case was ten keys with half pedal. Its median attack time fell from 1,194 to 1,189 µs in standard builds and from 1,036 to 989 µs in native builds. Without pedal, ten keys in the native build took 523 → 550 µs. Of 1,152 attack buffers per version, 45 → 48 ran late in standard builds and 25 → 24 in native builds.

### Continuous playback

The [long test](soak.rs) played 108 passes on one instance of each engine without resetting between passes. Each run covered 61.2 minutes of simulated audio, 11,340 strikes and 2,754,000 buffers at 48 kHz. It varied the Touch setting, volume, bass and effects. Both runs registered every strike with no stuck keys, queue overflows, allocations or deallocations during playback. Both dry and stereo outputs reached digital silence after the final 16 seconds of decay.

Median buffer time across passes was 633 → 624 µs. The proportion over budget was 1.46% → 1.03%. Individual passes varied considerably. The revised engine’s median p99 rose from 1,033 µs in the first quarter to 1,646 µs in the last quarter while the median buffer time changed from 620 to 629 µs. The two long tests ran at different times on the shared host, so the difference in late buffers cannot be attributed to the code alone.

The revised native build also completed 14 passes at 192 kHz with 256-frame buffers. All 1,470 strikes registered, with no playback heap traffic and silence after release. Median buffer time was 631 µs. Median p99 was 1,507 µs, and 4,820 of 357,000 buffers (1.35%) ran late.

## Reproduce

Use a checkout containing `cb3dfd9`, current stable Rust, Git, curl and FFmpeg. The headless checks work on Linux and macOS. The two fetch scripts download isolated reference notes under `target/research/`. The release check can use archived observations without downloading a performance.

```sh
cargo test --locked --release --all-features
cargo test --locked --release --lib -- --ignored --test-threads=1 --nocapture
sh validation/fetch.sh
sh validation/external.sh
sh validation/voicing.sh cb3dfd9
sh validation/listen.sh
sh validation/preview.sh --compare-touch
```

The CSV files in `target/voicing-report/` give per-take errors and medians. For the Stage 73 rows exclude `group=external`. Omit empty cells from both versions. A strict decrease counts as a closer match. The `velocity` rows are the 11 strikes omitted from this calibration.

Run the following after the preview script to check onset, mono compatibility, allocation and timing. The last command runs 108 passes on one instrument. Use two for a short check. The [Stage 88 notes](STAGE88.md#reproduce) cover the older measurements and the macOS host.

```sh
cargo build --locked --release --bin lab
for velocity in 36 80 120
do
    target/release/lab compare "$velocity" > "target/voicing-report/solver-$velocity.csv"
done
target/release/lab live 48000 64 score
target/release/lab live 48000 64 5
for tool in response soak
do
    rustc --edition=2021 -O --extern rhodium=target/studio-preview/librhodium.rlib \
        "validation/$tool.rs" -o "target/studio-preview/$tool"
done
target/studio-preview/response
target/studio-preview/response --mono
target/studio-preview/soak 108
```
