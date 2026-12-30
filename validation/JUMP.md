# JUMP brass

![A live chord traces a cyan ridge that fades to violet and pink against a striped sunset](../art/screenshots/jump.png)

Type **JUMP** in the Mac window. Hold a chord and listen for a brief pitch sweep settling into slow beating. The cyan line follows the actual stereo output folded to mono, with bass on the left. Each row behind it represents 25 ms of history. **Esc** returns to the previous instrument.

## Reference

We rendered isolated test tones with the [KVR Brass Synths Jump preset](https://github.com/zynthian/zynthian-data/blob/2975b5ef01b516875a75d3cfdb208646b511a930/presets/lv2/Obxd_003-KVR_Brass_Synths.presets.lv2/003-KVR_Brass_Synths_Jump.ttl) in the [Web Audio Modules build of OB-Xd](https://github.com/webaudiomodules/wam-examples/tree/2179e50cf7bbc1f038a6e423651d9915505621f8/packages/obxd). The measurements below describe that independently programmed preset. We had no isolated studio track or hardware patch dump for the recording.

The first Rhodium version used an octave pair and a four-pole filter that closed substantially after the attack. In the reference, both oscillators contribute to the fundamental and the upper harmonics remain bright. The most pronounced movement at the start of a note is in the second oscillator’s pitch.

## Fitting the patch

At 48 kHz, we muted each oscillator in turn and disabled the pitch modulation paths separately. We measured the phase of the fundamental to estimate tuning and modulation, its amplitude for the envelopes, and the levels of the harmonics relative to a sawtooth for the filter. The reference sounded one octave below its MIDI input, so we sent it notes 12 semitones higher to keep Rhodium at concert pitch.

| Stage | Setting in Rhodium |
| --- | --- |
| Oscillators | Two free-running saws at equal level, about 7.15 cents apart. Eight rotating voices vary slightly in pitch and timing. |
| Pitch envelope | The second oscillator climbs about 102 cents above its resting pitch in 10 ms, then falls with a 23.35 ms time constant. |
| Shared motion | A 1.752 Hz sine moves both oscillators about ±8.3 cents. CC1 adds faster vibrato. |
| Filter | Two-pole response fitted at 19.15 kHz with Q 0.554 at 48 kHz. Each note’s wavetable includes the filter gain and phase at each partial. A second table fades out the highest partials on upward bends. |
| Amplifier | 15.5 ms attack, full sustain and a 20.95 ms release time constant. Velocity acts as a gate. |
| Stereo | Alternating pan positions with less separation than the preset. The Recital room adds a short return. The first version’s chorus and delay are off. |

Rhodium generates every note in Rust. It ships no OB-Xd code, preset files or reference audio. MIDI 21–108, ±2 semitones of pitch bend and CC64 sustain are supported. **Z** and **X** move the Mac keys by up to three octaves in either direction.

## Independent check

After fitting, we tested ten additional pitches (MIDI 41, 49, 53, 58, 62, 67, 71, 75, 81 and 86). Each note played for two seconds with one second of release. We measured the mono sum with a Hann window up to 16 kHz. Lower values mean the harmonic balance was closer to the OB-Xd reference.

| Mean absolute difference | First version | Revised |
| --- | ---: | ---: |
| Attack, first 100 ms | 3.76 dB | 2.01 dB |
| Sustain, 300–1,950 ms | 7.87 dB | 1.39 dB |
| Sustained energy above 4 kHz | 15.74 dB | 1.39 dB |

We normalized each window by its total power and compared the first three harmonics separately, then groups 4–5, 6–8, 9–13, 14–24 and 25–40. We included bands within 40 dB of the reference’s total power. This check measures spectral balance. It does not score the stereo image, room or resemblance to the record.

Run `cargo test --release --lib jump::` for regression checks on oscillator motion, upper harmonics, release, note ownership, voice stealing, all 88 keys, the spectrum and its return to idle. On the [Hammond calibration passage](HAMMOND.md) the revision measured −25.0 LUFS, between Rhodes Lush at −23.2 and Hammond Lush at −26.1.
