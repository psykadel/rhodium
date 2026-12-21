# Rhodium verification report

This report describes the original engine at `db848a2`. See the [Stage 73 revision](VOICING.md) and [current Stage 88 measurements](STAGE88.md).

**Build 0.1.0 · Apple M3 · macOS 27.3 · arm64**

The standalone app ran through Apple’s MIDI and audio services with virtual devices and muted output. It passed the 73-key host exercise. No physical MIDI piano was connected. The model approximates one documented Stage 73. Perceptual equivalence, absolute output voltage and imperceptible key-to-speaker delay remain unverified.

## Recording evidence

The primary reference is [Jeff Learman’s account of his 1977 Stage 73](https://github.com/sfzinstruments/jlearman.jRhodes3d#sampling-details), recorded circa 2006. I analyzed 65 available mono FLAC files covering 15 pitches at up to five strengths, pinned to repository revision `4508215a0ec6613a2af19d6f4dc7b329e0e7bba0`. The recordings have treble emphasis, low-mid EQ and noise reduction. They came from the internal harp output. They cannot identify the passive controls or absolute output level. No FLAC files, decoded audio, samples, synthesis libraries or third-party mapping code are packaged in the instrument.

The first pass used 48 takes on 11 pitches. I reserved all 17 takes from B1, G3, E5 and G6 before fitting. Layer numbers 1 to 5 were assigned estimated MIDI velocities 120, 100, 80, 59 and 36, respectively. The original forces and timing are unknown. Each model take starts from rest at 80% volume and full bass. The initial model, revision before the reserved comparison and shipped version are recorded separately.

### Median absolute errors

| Comparison | Takes | Pitch, cents | First loss, dB | Second harmonic, dB | Third harmonic, dB | Peak vs fundamental, dB |
|---|---:|---:|---:|---:|---:|---:|
| Initial model, calibration | 48 | 0.34 | 1.24 | 3.14 | 6.36 | 2.71 |
| Revised model, calibration | 48 | 0.33 | 0.62 | 1.71 | 2.79 | 2.02 |
| **Revised model, previously unseen pitches** | **17** | **0.67** | **2.23** | **10.49** | **10.12** | **0.78** |
| Shipped model, original calibration | 48 | 0.33 | 0.63 | 0.94 | 2.22 | 1.77 |
| Shipped model, former holdout after refitting | 17 | 0.43 | 0.39 | 2.39 | 2.74 | 1.83 |

**The independent comparison exposed substantial harmonic errors.** Once the four reserved pitches informed the final revision, they became calibration material. The last two rows measure fit. No untouched isolated notes from the selected piano remain. The second-harmonic error still reaches 27.71 dB on B1 and the third-harmonic error reaches 38.46 dB in the original calibration group. Very weak harmonics and near-cancellations make relative errors large. The final fit also worsened the peak-versus-fundamental result on the former holdout. The softest F1 take differs by 21.84 cents.

Changes included reducing excessive transfer into higher bending modes, adjusting touch response, estimating pickup feedback, calibrating pitch and losses, and fitting bounded pickup offsets and hammer-speed multipliers. [Fit results](fit.txt) give MIDI key, normalized offset, speed multiplier and fitting cost. The offline search uses a coarser four-substep single-fork solver and a capped absolute error over two harmonic ratios and the peak relative to the fundamental. It penalizes large parameter departures. The selected constants are embedded in the Rust source. The other 58 keys use interpolation or extrapolation with deterministic manufacturing tolerances.

### How to read the CSVs

[Calibration observations](calibration.csv) · [Initial model](initial.csv) · [Second pass](round2.csv) · [Shipped calibration predictions](live.csv) · [Reserved observations](holdout.csv) · [Original independent predictions](predictions.csv) · [After refitting](refit.csv)

Pitch is estimated by tracking phase with 270 ms Hann windows starting 120 ms into a take. The first loss is the change in fundamental level between windows centered at 0.35 and 1.35 s. The second spans 1.35 to 2.35 s. Negative loss means growth. The score tool excludes second-window losses above 70 dB from that metric, including three C7 tails that fall to the analysis floor. Early harmonic levels are relative to the fundamental in a 150 ms window starting at 20 ms. The peak statistic subtracts that fundamental level from the largest absolute sample in the first 15,000 frames. The recordings are unevenly mastered, so the scoring excludes absolute gain. These features leave important aspects of touch, phase, release and timbre untested.

## Independent checks on different instruments

**Mechanical response.** [Cantarini, Table 8.6](https://iris.univpm.it/retrieve/ea0b5546-9fd2-4318-8085-c1dd40f2c7e1/Tesi_Cantarini.pdf#page=141) reports two F3 vibration components on a Mark I Stage. The study does not establish the same instrument or even the same key count. See the [associated research record](https://iris.univpm.it/handle/11566/286030). Rhodium’s isolated fork test projects each modeled mode at the tip from 20 to 220 ms after a 0.63 strength strike. It excludes the pickup circuit and other keys.

| F3 component | Published Hz | Model Hz | Published loss, dB/s | Model loss, dB/s |
|---|---:|---:|---:|---:|
| Sustained | 175.8 | 174.97 | 12 | 2.80 |
| Lower transient | 102.5 | 99.74 | 138 | 131.42 |

The sustained component rings considerably longer than in this study. The primary 1977 recordings on neighboring keys support slower loss. Changing every F3 parameter to match this other piano would mix two instruments. The lower response is a reduced-order estimate. [Muenster and Pfeifle](https://www.conforg.fr/isma2014/cdrom/data/articles/000062.pdf#page=4) also distinguish tone bar motion from the internal pickup measurement.

**Performance context.** [Daan Herweg’s archived 1975 Stage 73 performance](https://www.fenderrhodes.com/pianos/mark1a.html) was kept out of fitting. [Frame measurements](phrase.csv) give median power-weighted spectral centroids of 470 Hz on the archive and 333 Hz on the original Rhodium demo. Median frame crest factors are 8.41 and 9.38 dB. Each analysis used 4,096-sample Hann windows with 50% overlap and an RMS gate 40 dB below the clip peak. Notes, dynamics and recording paths differ. This comparison describes two performances and cannot establish accuracy. No blinded listeners were recruited. A controlled same-performance comparison would be needed to support an indistinguishability claim.

## Timing and stability

- The packaged app passed a hidden AppKit window and timer test. The app’s normal graphics path also produced the interface preview with an illustrative chord.
- With a temporary CoreMIDI source, an isolated MIDI destination and muted BlackHole 2ch at 48 kHz and 512 frames, the final host run processed 95 basic callbacks and 195 stress callbacks. It detected all 73 notes, sustain, three re-strikes across the keyboard, release to silence and CC122 Off followed by On. No callback processing time exceeded the block duration. This test bypasses the original device matcher and hardware buffer request. It measures callback execution and does not detect every possible hardware underrun.
- [Offline 64-frame tests](timing.txt) at 44.1 kHz ran 1,600 blocks per condition. The live 10× setting had a median of 0.731 ms, 99th percentile of 0.787 ms and maximum of 1.076 ms with 73 keys against a 1.451 ms budget. One single-note wall-clock outlier of 2.744 ms exceeded budget. The offline benchmark runs without real-time scheduling. At 16× the full-keyboard test exceeded budget 25 times. The 10× setting leaves more margin than 12× for device and operating system work. The safety knee engaged on extreme simultaneous strikes. No test samples reached full scale in this sweep.
- [Numerical convergence](solver.csv) compares 10× with 20× and 20× with 40× on seven pitches. Each exercise has a hard attack, re-strike while ringing and pedal release. Live-to-20× RMS residuals were at least 44.7 dB below the 20× signal in these windows. Halving the time step again reduced residuals about 6 dB. All share the same physical assumptions.
- [Velocity sweep](velocities.txt) covers all 73 notes at velocities 1, 20, 36, 50, 59, 70, 80, 90, 100, 110, 120 and 127. Each row gives the MIDI key followed by rounded RMS levels in dBFS over frames 501–8819. No successive step dropped by more than 0.8 dB.
- Thirteen tests passed, including beam convergence, the F3 probe, attack and decay measurement on a known signal, note and sustain behavior, control response, sample rates, MIDI running status, FFT, routing and key hit testing. Clippy passed with warnings treated as errors. Ad hoc signing and validation succeeded before and after ZIP extraction.

**Physical hardware remains untested.** No hardware piano was listed by CoreMIDI or Core Audio. Actual device labels, USB MIDI details, USB speaker return, half-pedal curve, unplug and sleep recovery, hardware handling of Local Control, and full press-to-sound latency require a connected instrument. A physical latency test needs a common time reference for the key event and speaker output. Neither a buffer duration nor a software benchmark measures that delay.

## Reproduce from the project root

The normal build and engine tests work offline. The following optional commands use curl and FFmpeg only for reference data preparation. The generated recording files remain in the ignored target directory.

```sh
sh validation/fetch.sh
target/release/compare target/research > target/calibration-check.csv
target/release/compare target/research --holdout > target/holdout-check.csv
diff validation/calibration.csv target/calibration-check.csv
diff validation/holdout.csv target/holdout-check.csv
curl -fsSL https://www.fenderrhodes.com/audio/mark1a-stage-1975-normal.mp3 -o target/research/herweg.mp3
ffmpeg -v error -y -i target/research/herweg.mp3 -ar 44100 -ac 1 -f f32le target/herweg.f32
./build.sh run --release --features calibration --bin fit
sh validation/measure.sh
target/release/score validation/holdout.csv validation/predictions.csv
./build.sh test --release f3_motion -- --nocapture
```

Build once with `./build.sh` before running the commands above. Repeating the measurements refreshes the live CSVs, demo and timing results. The initial and pre-refit predictions are historical records.
