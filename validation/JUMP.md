# JUMP brass

![A live chord traces a cyan ridge that fades to violet and pink against a striped sunset](../art/screenshots/jump.png)

Type **JUMP** in the Mac window. Try a short chord, then hold it. Listen for the bright edge settling into a steadier, beating tone. The front line shows the spectrum of the stereo output folded to mono, with bass on the left. Each row behind it represents 25 ms of history.

## Choosing the sound

The [OB-Xa hardware overview](https://github.com/zsombornagy/analog-synth/blob/d6cbf6c59bbe1ebeffa76a3f0f317e2f99d9631f/docs/originals/oberheim-ob-xa.md) describes the separate voice cards, two oscillators per voice, switchable filter and fixed key response. Accounts differ on the exact Oberheim model used in the studio. This patch targets an eight-voice OB-Xa. It uses synthesis throughout. We didn’t have an isolated studio reference to measure a match.

Two reconstructions differ on the second oscillator. [Synther’s summary of Andy Jones’s MusicRadar recipe](https://github.com/CDucloux/Synther/blob/54cf53953ca22d60bb70a22b4632f1b484746430/site/src/content/lessons/en/synth-brass.mdx) puts it an octave up, with the two saws detuned about five cents each way. A [Minilogue XD adaptation](https://github.com/CDucloux/Synther/blob/54cf53953ca22d60bb70a22b4632f1b484746430/sounds/minilogue-xd/jump-brass.yaml) keeps them in the same octave and uses chorus and delay.

We tried both spacings with the same filter, envelopes and effects. With 40 repeated middle Cs at 48 kHz, the middle 80% of attack levels spanned 2.4 dB with the octave pair and 4.9 dB with both saws at the same pitch. We chose the octave pair to keep the attack consistent while the upper saw beats against the lower saw’s second harmonic. These figures use the first 50 ms of each note in mono.

## Patch

| Stage | Setting |
| --- | --- |
| Oscillators | Free-running 8′ and 4′ band-limited saws, mixed 58 to 46. Each card has its own tuning, slow drift, pan and envelope timing. |
| Filter | Four-pole resonant low-pass with half keyboard tracking. On middle C the nominal cutoff rises from 1.74 to 7.74 kHz in 10 ms, then settles near 3 kHz. |
| Amplifier | 3.6 ms attack, 83 ms decay time constant, 81% sustain, 26 ms release time constant. Key velocity acts as an on/off gate. |
| Output | 12 Hz AC coupling, stereo chorus around 14 and 19 ms, dark reflections at 86 and 113 ms, then the existing Studio room. |
| Performance | Eight voices, MIDI 21–108, pitch bend ±2 semitones, CC1 vibrato and CC64 sustain. Z and X shift the typing keyboard up to three octaves either way. |

## Checks

The middle-C spectral centroid fell from 2.17 kHz over the first 50 ms to 1.16 kHz from 500 to 1,000 ms. On the same 8.2-second velocity-84 passage used for [Hammond calibration](HAMMOND.md), the synth measured −25.3 LUFS, Rhodes Lush −23.2 and Hammond Lush −26.1.

Run `cargo test --release --lib jump::` to check oscillator tuning, attack, sustain, note ownership, voice stealing, pitch bend, all 88 keys, spectrum position and return to idle. The audio callback only publishes samples to a ring buffer. The display thread computes the Hann-windowed FFT and draws the 192 bands.
