# JUMP brass

![A live chord traces a cyan ridge that fades to violet and pink against a striped sunset](../art/screenshots/jump.png)

Type **JUMP** in the Mac window. Hold a chord and listen for the beating between two saw waves. Release it to hear the room decay. The cyan line follows the stereo output folded to mono, with bass on the left. Each row behind it represents 25 ms of history. **Esc** returns to the previous instrument.

## Fitting the recorded instrument

The target was a 30-second keyboard performance supplied for calibration. The analysis track was mono at 24 kHz. We matched pitch, harmonic balance and decay within that recording. Stereo placement is a design choice. The recording, rendered comparisons and transcription are excluded from the app and repository.

The [previous patch](https://github.com/psykadel/rhodium/blob/ace4811/validation/JUMP.md) followed the KVR OB-Xd preset. That preset bends the second oscillator on each attack, moves both pitches together at 1.75 Hz and settles to a separation of about seven cents. In the recording the pitch pairs were steadier and farther apart.

- **Tuning.** We measured separate harmonic peaks in held chords around 3.6, 10.8, 13.5, 25 and 28 seconds. For each note we excluded partials that overlapped other upper notes and converted peak positions to cents relative to A440 tuning. Across eight voices, the first oscillator sits between −1.4 and +3.4 cents and the second between +16.3 and +19.8 cents. The resulting separation is about 14–21 cents. Both oscillators run freely at the same octave. CC1 adds vibrato.
- **Tone.** We fitted the spectral balance of sustained chords against the output of the old synth. A broad cut near 975 Hz and lift near 2.87 kHz give the middle register its bite. Two low-pass sections roll off the top near 9 kHz. The oscillator tables include the complex gain at each harmonic. Higher bends crossfade to a second table with fewer harmonics to avoid aliasing.
- **Attack and release.** The direct sound reaches full level in about 6 ms and releases with a 7 ms time constant. The final chord around 29 seconds drops quickly, then decays by roughly 30 dB per second in the midrange. A dedicated room return uses quiet early reflections and a longer diffuse tail. The measured level 500–550 ms after release was about 26 dB below the held sound. The previous patch was 36 dB down and the revision about 25 dB down.

Rhodium generates each note in Rust. It supports MIDI 21–108, eight voices, pitch bend ±2 semitones and CC64 sustain. Key velocity acts as a gate. **Z** and **X** shift the Mac keys by up to three octaves in either direction.

## Comparison

For a separate check, we measured 15 short attacks in three parts of the performance. Each comparison used the same held bass octave and upper chord as the corresponding excerpt. We repeated each voicing with eight different oscillator starting positions to account for free-running phase.

| Mean absolute difference in relative band levels | Previous | Revised |
| --- | ---: | ---: |
| First 60 ms | 3.16 dB | 2.46 dB |
| 60–195 ms | 3.36 dB | 2.10 dB |

Both versions were rendered at 48 kHz, summed to mono and resampled to 24 kHz. For each time window we applied a Hann window and an 8,192-point FFT. We divided each band's power by the sum across the measured bands, converted to dB, then averaged the absolute differences over bands, attacks and oscillator starts. Band edges in Hz were 20, 110, 230, 480, 900, 1,500, 2,200, 3,000, 4,200, 5,600, 7,200, 9,200 and 10,900. The numbers describe spectral balance. Timing, phase and the player’s articulation also affect the perceived match.

Run `cargo test --release --lib jump::` for regression checks on tuning, modulation, high harmonics, release, note ownership, voice stealing, all 88 keys and the display. On the [Hammond calibration passage](HAMMOND.md) the revised synth measured −25.4 LUFS, between Rhodes Lush at −23.2 and Hammond Lush at −26.1.
