# Grand Piano playback and verification

## Source

The [Accurate-Salamander Project](https://www.ir.isas.jaxa.jp/~cyamauch/AccurateSalamander/) supplies the recordings and live SFZ configuration. Rhodium selects the stable 6.3 Accurate bank and its recommended flat live preset. It downloads the [unaltered archive](https://archive.org/download/httpswww.ir.isas.jaxa.jpcyamauchaccuratesalamander/AccurateSalamanderGrandPianoV6.3_48khz24bit_flac.zip) on request. The [license and credits](../CREDITS.txt) are also included in the app.

The archive is 790,483,327 bytes. Its SHA-1 matched the publisher mirror’s [metadata](https://archive.org/metadata/httpswww.ir.isas.jaxa.jpcyamauchaccuratesalamander). Rhodium pins the verified file’s SHA-256 digest before extraction.

`5f22c5ab11820782d76bdc96a235d94648cc7db804b6d9bcd1ba8241d24de3d9`

## Playback choices

This Rust sampler is specific to the live 6.3 preset. It reads the SFZ note ranges, gain, velocity regions, offsets, tuning, attack, release, alternate resonance mappings and release decay parameters. The player implements the preset's pedal curves and controller behavior in code. It does not aim to play arbitrary SFZ files. Core Audio decodes the FLAC data to float stereo at each file's native sample rate. The playback engine uses precomputed 16-tap polyphase windowed-sinc kernels and up to 384 simultaneous voices. Sample lookup, interpolation, envelopes and summing happen in the audio callback. File reads, decompression and preset construction run separately.

The following defaults enable all recorded components. These are Rhodium’s choices. The original SFZ files are preserved. The project suggests enabling the release and resonance controls and ships auxiliary layers off by default.

| MIDI CC | Function | Initial value |
| --- | --- | --- |
| 7 / 10 | Volume / pan | 100 / 64 |
| 20 | Sampled release | 96 |
| 21 | Hammer noise | 38 |
| 22 | Pedal noise | 34 |
| 23 | Pedal resonance | 127 |
| 24 | Strike attenuation | 0 |
| 64 / 66 / 67 | Sustain / sostenuto / soft | 0 |
| 72 / 99 | Release length / velocity tracking | 0 |

The half-pedal response uses the two separate curves for the main and resonance voices. A note played at velocity one is silent. Release triggers use elapsed note time. For the main layer the top 19 notes retain a long release without a damper. The stereo output has headroom for chords and a soft peak guard above 0.90. Controller response, interpolation and voice allocation can sound different from a third-party SFZ player.

## Grand piano ambience

The direct stereo signal stays in place. Rhodium calculates early reflections from the dimensions of three virtual rooms and uses 16 coupled delay lines for the diffuse tail. Fixed delays preserve pitch. Both the bass and treble decay faster than the midrange. The rooms are original designs, with no additional recordings or downloads.

The following measurements use a stereo impulse at 48 kHz. The decay estimate extrapolates the drop from −5 to −35 dB in the 500 Hz and 1 kHz octave bands. The level change compares the same seven bars with and without each room at its default setting.

| Room | Ambience | First reflection | Midrange decay | RMS change |
| --- | ---: | ---: | ---: | ---: |
| Studio | 22% | 11.5 ms | 0.7 s | +0.07 dB |
| Recital (default) | 42% | 20.0 ms | 1.7 s | +0.14 dB |
| Concert Hall | 56% | 27.6 ms | 2.4 s | +0.36 dB |

Room changes crossfade for 180 ms. Dial changes take 32 ms. At zero, all 657,600 stereo frames of the original 24-bit preview matched exactly. MIDI All Sound Off clears the room and the notes together.

## Observations

- Downloaded and verified the official archive in an isolated build directory. A separate first-use test clicked the selector and download button in the app state with a partial archive, resumed the remaining 2,483,327 bytes over HTTPS, verified the digest, unpacked the files, and switched to Grand Piano without relaunching. A fresh process loaded offline in roughly 2.6–3.6 seconds on this Mac. The normal application library was not populated by testing.
- Decoded all 641 FLACs, totaling 327,444,092 stereo frames. Checked finite samples, complete mapping of velocities 2–127, and nonzero output for one strike per layer on all 88 keys at 44.1 kHz. Also checked silent velocity, release trigger, pedal resonance and switching away without hanging voices.
- Rendering one second of 88 simultaneous notes with sustain at 48 kHz used about 82 ms in an offline run with 259 voices. This is processing cost, not performance latency.
- [Grand Piano.wav](../dist/Grand%20Piano.wav) contains an original 13.7-second performance through the player. It is stereo 24-bit PCM at 48 kHz and peaks at about −9.4 dBFS. Tests did not play through the speakers.
- A separate offline run loaded a copy of the installed sounds in 4.09 seconds including the C5 scene. During the stereo render it verified the held bass and melody, damper position, close camera and final release, then selected Local, Rhodes and Grand Piano. The packaged app passed the muted virtual MIDI and audio test. Physical MIDI devices, USB speaker return and end-to-end latency remain unverified.

## Repeating the checks

These opt-in tests use separate test libraries under **target/grand**. Each can download a copy of the bank if its fixture is absent. The first one also generates the stereo preview.

```sh
./build.sh test --release --bin rhodium first_use -- --ignored --nocapture
./build.sh test --release --bin rhodium trial_install -- --ignored --nocapture
```

With the first-use bank already present, run `./build.sh test --release --bin rhodium grand_ambience_preview -- --ignored --nocapture` offline. The stereo files go to `target/ambience/`. In `Rooms.wav` the same phrase repeats every five seconds, starting dry and continuing through Studio, Recital and Concert Hall.
