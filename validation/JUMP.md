# JUMP brass

![A live chord traces a cyan ridge that fades to violet and pink against a striped sunset](../art/screenshots/jump.png)

Type **JUMP** in the Mac window. Play a low octave, add a short chord, then hold the chord and listen to the beating. The cyan line follows the mono sum of the stereo output, with bass on the left. Each row behind it represents 25 ms of history. **Esc** returns to the previous instrument.

Rhodium plays eight notes at once across MIDI 21–108. Key velocity acts as an on/off switch. Pitch bend spans two semitones each way, CC1 adds vibrato and CC64 holds notes. **Z** and **X** shift the Mac keys by up to three octaves in either direction.

## Listening checks

These commands use the same Rust synth as the app. They run on Linux and macOS without an audio device.

```sh
cargo run --release --bin lab -- jump listen
cargo run --release --bin lab -- jump 48000 64
cargo test --release --lib jump::
```

The first command writes three 48 kHz stereo WAVs to `target/jump/`. In `octave.wav`, listen for the bass swelling behind the initial edge. In `attack.wav`, the high notes should speak immediately. In `release.wav`, listen for the sound moving to the right as it fades. The second command reports stereo balance, decay and the time to render eight voices and publish the spectrum at the specified sample rate and buffer size.

## Fitting the sound

[Eddie Van Halen described getting the sound on an Oberheim OB-Xa](https://www.guitarworld.com/artists/eddie-van-halen-looks-back-van-halen-1984-album-5150-studios). Our acoustic reference was a player’s 30-second keyboard video. Its stereo track preserves differences between the channels that the [earlier mono analysis](https://github.com/psykadel/rhodium/blob/8711772/validation/JUMP.md) lost. The keyboard, effects and recording chain all contribute to the result. Rhodium generates every sample live. The recording, transcription and comparison renders stay out of the repository.

### Tuning and stereo placement

An OB-Xa voice has two oscillators. The [service manual](https://synthfool.com/docs/Oberheim/Oberheim_OBXa/oberheim_obxa_service_manual_3.pdf) describes separate pitch and tracking adjustments for each. We tracked groups of harmonics in 43 chord attacks and timed the sharp edges of bass cycles to estimate how tuning changes across octaves.

To model the combined sound of the keyboard and recording chain, Rhodium blends two independently tuned pairs of saws per key. One pair sits mostly on the left. The other is audible in both channels. The upper pairs average about 10 cents sharp relative to A440, with 14–21 cents between the two saws in a pair. Centering each pair on concert pitch would lose the tuning offset we heard in the video.

With two low notes held, five different upper tunings recurred. Rhodium cycles through seven voices and keeps an eighth available for overlaps. Each voice retains its tuning and oscillator phases between strikes. The two layers can arrive a few milliseconds apart, with some of both audible from the start.

### Tone and motion

The [OB-Xa owner’s manual](https://manualzz.com/doc/6363139/oberheim-ob-xa-polyphonic-synthesizer-owners-manual) describes independent oscillator modulation and a four-pole filter. Each key has two precomputed waveforms that capture the change in harmonic levels and timing as the filter opens. The high harmonics briefly rise above their sustained level. On a held note, a 5.35 Hz triangle starts to move the first saw in each pair after about 105 ms. The motion grows during a long hold and eases back as new notes arrive.

### Release, space and output

We measured the direct fade in 27 short releases and the room in the gaps and after the last chord. The left return is brighter and shorter. The right carries more bass and rings longer. A [time-varying feedback matrix](https://doi.org/10.1121/1.4928394) spreads energy across delay lines so a held note leaves a smooth tail. The direct sound reaches the output without waiting for the room.

The synth [averages a soft saturation curve over each sample interval](https://www.dafx.de/paper-archive/details/vem_XXF5qBbfiWOH2RVVAA) to reduce aliasing. Filtering just the distortion controls the low difference tone that two high pitches can produce. The same low pitch played on a bass key retains its level.

## Comparison with the video

We estimated note onsets and releases from the video, then played the same timings through both versions at 48 kHz. We varied the starting phases over 32 passes.

The largest change was stereo width. Across the measured passage, the difference between the channels (side) sat **3.67 dB below** their sum (mid) in the recording. The 0.5.0 synth averaged 11.25 dB below and the revision averaged 3.77 dB below.

The table shows mean absolute differences from the recording in individual windows. Smaller values are closer.

| Measurement over 327 successive 90 ms windows | [0.5.0](https://github.com/psykadel/rhodium/tree/8711772) | Revised |
| --- | ---: | ---: |
| Stereo spectral balance | 2.41 dB | 1.75 dB |
| Mono spectral balance | 2.55 dB | 2.26 dB |
| Side spectral balance | 3.95 dB | 2.26 dB |
| Side-to-mid level ratio | 7.18 dB | 1.97 dB |
| Left/right correlation | 0.43 | 0.20 |
| Level envelope after a single gain adjustment | 1.38 dB | 1.21 dB |

For each window we used a Hann window and a 16,384-point FFT. We divided each band’s power by the total across the measured bands before converting to dB. Stereo uses the mean of the left and right powers. Mid and side use the sum and difference of the channels. Band edges in Hz were 20, 110, 230, 480, 900, 1,500, 2,200, 3,000, 4,200, 5,600, 7,200, 9,200 and 10,900. The level envelope uses 20 Hz–16 kHz. The ratio and correlation use the unwindowed samples.

To check sensitivity to the estimated timings, we shifted groups of nearby events by a random amount and added a smaller independent shift to each key. We tried standard deviations of 3.5 and 8.5 ms for the groups, with 14 passes each. Across the full clip, both stereo and mono spectral error fell in all 28 comparisons with 0.5.0.

We also compared 15 short chords in three voicings over a held bass octave. We tried 576 combinations of oscillator phases and bass hold times per voicing. The first 60 ms got closer in both stereo and mono. The next 135 ms were slightly less accurate in mono.

| Spectral balance error | Stereo 0.5.0 | Stereo revised | Mono 0.5.0 | Mono revised |
| --- | ---: | ---: | ---: | ---: |
| First 60 ms | 2.28 dB | 1.90 dB | 2.54 dB | 2.49 dB |
| 60–195 ms | 1.88 dB | 1.72 dB | 2.09 dB | 2.21 dB |
| Full 195 ms | 1.71 dB | 1.41 dB | 1.88 dB | 1.91 dB |

Individual strikes differ even when the player repeats the same voicing. In the recording, the average difference between pairs of strikes was 1.95 dB in mono. The earlier synth varied by 1.53 dB and the revision by 1.87 dB. Comparing the average tone of each voicing in mono, error fell from 0.92 to 0.58 dB.

Across 18 starts of the [Hammond calibration passage](HAMMOND.md), both versions averaged −25.6 LUFS. The comparison describes the fit to one compressed recording. The player’s exact key timings, oscillator phases and original studio signal are unknown.

## Real-time checks

The synth builds both waveforms for a key in one inverse FFT when the audio device opens. The room uses exact-length buffers for fixed delays. At 48 kHz on x86-64 Linux, the synth and its buffers occupied 1.71 MB, down from 2.03 MB in 0.5.0. These sizes exclude allocator overhead.

We counted allocations and frees while holding all eight voices, repeating keys, bending pitch, switching sustain and clearing the instrument at six rates from 32 to 192 kHz. Both counts stayed at zero. Use the lab timing command above to check the buffer budget on your own machine. It includes the spectrum feed and excludes the audio driver and display.
