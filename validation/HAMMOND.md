# Hammond B-3 and Leslie 122

## Listen and measure

Run these from the repository root on macOS or Linux. The lab uses the app’s Rust synthesizer without opening an audio device.

```sh
cargo run --release --bin lab -- hammond listen
cargo run --release --bin lab -- hammond 48000 64
cargo test --release --lib organ::
```

The first command writes nine stereo WAVs to `target/hammond/` at 48 kHz. They retain the levels that the engine produced. The single-drawbar examples are much quieter than the chords. Set a comfortable level with **Leslie** first.

| File | What to listen for |
| --- | --- |
| `dry.wav`, `lush.wav` | The same 8.2-second passage at MIDI velocity 84, with the notes in each chord nine milliseconds apart. |
| `contacts.wav` | Four attacks on each A, from A2 to A5. The speed of the fingers changes the click. The held 8′ tone stays level. |
| `percussion.wav` | C4 and A4 overlap, then repeat with 20, 100 and 350 ms of silence between them. Listen to the third harmonic on the second note. |
| `scanner.wav` | B5 goes from straight to C1. A chord then moves from C1 to C3 and finally V3. |
| `leslie.wav` | Hold a chord across both manuals and the pedals. Switch to Tremolo at 1.65 s and back to Chorale at 5.55 s. The scanner and room are off. |
| `pedals.wav` | Follow the 16′ drawbar down through C2 to A0 and back. The lowest fundamental is 13.75 Hz. Small speakers mainly reproduce its overtones. |
| `swell.wav` | The expression pedal closes and opens. At 4.1 s Run goes off for 340 ms, then the motor catches the turning shaft. |
| `presets.wav` | D♯ to G♯ on a held chord, first on the upper manual and then on the lower. Listen for the Trumpet at 1.8 s and the rounder Tibia Clausa at 5.4 s. |

When comparing builds, match integrated loudness with **one constant gain per file**. Adjusting each note separately would conceal differences in the bass, percussion and swell. To check a file with FFmpeg, run

```sh
ffmpeg -i target/hammond/lush.wav -af ebur128=peak=true -f null -
```

## Reverse keys

A console owner can rewire the preset board. We used the standard Hammond A-102 registrations listed in [setBfree 0.8.17](https://deb.debian.org/debian/pool/main/s/setbfree/) (`default.pgm`, programs 64–72 and 82–90) as a reference for this B-3. We could not confirm the original wiring of a particular B-3. The names describe combinations of tonewheels. Each digit gives the setting of one drawbar, from 16′ on the left to 1′ on the right.

| Key | Upper manual | Lower manual |
| --- | --- | --- |
| C♯ | Stopped Flute `005320000` | Cello `004545440` |
| D | Dulciana `004432000` | Flute and String `004432220` |
| D♯ | French Horn `008740000` | Clarinet `007373430` |
| E | Salicional `004544222` | Salicional `004544222` |
| F | Flutes 8′ and 4′ `005403000` | Great without reeds `006644322` |
| F♯ | Oboe Horn `004675300` | Open Diapason `005642200` |
| G | Swell Diapason `005644320` | Full Great `006845433` |
| G♯ | Trumpet `006876540` | Tibia Clausa `008030000` |
| A | Full Swell `327645222` | Full Great with 16′ `427866244` |

The drawbar editor and the full X-ray view show the selected voice. To check one, set the A♯ bank to the listed digits, hold a chord and alternate between A♯ and the fixed key. The sound should stay the same. C cancels the manual. Upper B uses the other drawbar bank and can also engage percussion.

## Signal checks

The second lab command takes a sample rate in Hz and a buffer size in frames. It measures the audio output, except for rotor speeds, which it reads from the same state that drives X-ray. Both columns below use the same measurements at 48 kHz. The starting engine is `79be7eb`.

| Measurement | Starting engine | Revised engine |
| --- | ---: | ---: |
| Worst pitch error against 60 Hz gearing | 2.665 cents | <0.001 cent |
| Pickups or dividers over 0.001 cent off | 14 of 94 | 0 of 94 |
| 16′ pedal fundamentals above −70 dBFS below C2 | 0 of 15 | 15 of 15 |
| Percussion to −60 dB, slow / fast | 4.979 / 1.278 s | 4.001 / 1.001 s |
| Fast vs slow, estimated initial level | +0.01 dB | +3.60 dB |
| Soft vs normal percussion | −5.77 dB | −6.01 dB |
| Second accent, 20 ms vs 350 ms rest | 0.00 dB | −4.66 dB |
| Second accent, 100 ms vs 350 ms rest | 0.00 dB | −0.10 dB |
| V1, V2, V3 at A4, upper quartile of pitch change | +0.39%, +0.67%, +1.00% | +0.50%, +0.74%, +1.49% |
| C1 chorus vs bypass at B5 | −8.87 dB | +0.25 dB |
| Swell, heel vs toe at A2 / A6 | −25.68 / −29.02 dB | −25.37 / −30.48 dB |
| A4 after 250 ms with Run off | Below −80 dBFS | 410.8 Hz |
| Tremolo at A6, left microphone, 5th to 95th percentile pitch shift | −2.95% to +2.23% | −2.30% to +2.42% |
| Dry / Lush phrase, integrated loudness | −31.8 / −26.1 LUFS | −31.8 / −26.1 LUFS |

These are checks against mechanical ratios, circuit targets and the previous synthesizer. We had no isolated recordings from a particular B-3 and 122 for a listening match. Real units vary with regulation, wear, replacement parts and microphone placement.

**Tuning.** With only the 8′ drawbar open, switch to 4′ for the six pitches above the keyboard. Measure phase advance between Hann windows 64 cycles apart against an independent table of gear ratios and tooth counts. E4 is 329.55 Hz and the high C on a 192-tooth wheel is 4189.09 Hz. Equal temperament gives different answers. At 32, 44.1, 48, 64, 88.2, 96, 176.4 and 192 kHz, every measured frequency was within 0.001 cent of the gearing. The highest wheel’s level varied by less than 0.01 dB.

**Drawbars.** The contact tests isolate each of the 20 active drawbars across all 88 inputs and eight nonzero settings. They check the sounding terminal, octave foldback, voltage and release. In a separate 48 kHz sweep of those 14,080 combinations through the Dry output, the smallest step up was 2.42 dB. The largest difference from the transformer tap ratios was 0.091 dB. To repeat the sweep, hold each note and advance one drawbar at a time. Wait 35 ms after each change, then measure the fundamental with a Hann window lasting 60 ms or 6.5 cycles, whichever is longer. Compare each level with the same drawbar at 8.

**Percussion.** Play C3 with all nine upper drawbars in. Measure the borrowed G4 in two 50 ms windows away from the contact transient. Extrapolate the decay slope to −60 dB and back to the attack. For recovery, trigger the second note at the same shaft position while varying the release of the first. Two overlapping notes share the remaining charge.

**Scanner and cabinet.** Track the phase of A4 through each vibrato depth and compare the energy of B5 through C1 with the same key straight from the console. The original fixed delay caused a deep cancellation there. The cabinet test follows A6 through one virtual microphone while the horn approaches full speed. One second after switching to fast, the horn reaches 372 rpm and the drum 169 rpm. Six seconds after switching back, they reach 40 and 59 rpm.

**Mono playback.** Averaging the two microphone channels reduced the RMS level of `lush.wav` by 0.36 dB, down from 1.17 dB in the starting engine. Isolated pitches can still dip as the horn turns. In five-second holds at Chorale speed with room and scanner off, the largest loss across 94 pitches was 3.97 dB at about 1,480 Hz. Over a short 50 ms window the loss reached 16.46 dB near the crossover. These figures compare mono RMS to the square root of the mean power of the two channels.

## From key to speaker

- [Generator](../src/organ/generator.rs) — Twelve synchronized phases drive 91 wheels. The last seven rims have 192 teeth on the F through B shafts. Each pickup has a periodic voltage with harmonic levels and phases shaped by the rim and filter. Slight eccentricity changes the magnetic gap. A pole can pick up the other wheel on its shaft and neighboring leads on the terminal strip. The estimated strip layout groups the leads in fourths.
- [Key contacts](../src/organ/contacts.rs) — Each manual key has nine springs. Make, rebound and break retain their timing to 1/256 of a sample. The click comes from connecting moving voltages to the buses. The test for contact timing integrates a constant input over each edge, including rebound, on all 88 keys at four speeds. The effective times agree within 0.25 µs across five device rates.
- **Drawbars and pedals** — Wires on the same terminal share a load. The estimated full-draw source-to-wire resistance ratio is 1:8. Tap counts of 6, 8, 11, 16, 22, 32, 45 and 64 approximate the matching transformer. The early patent is a proxy for the lowest three taps. Rhodium extends both manuals and the pedal input to 88 keys. Three divided pitches supply A0 through B0. Twelve more keep the 16′ pedals an octave below 8′. The physical pedalboard retains its 25 notes.
- [Percussion](../src/organ/percussion.rs) — Upper B diverts the 1′ contacts for a single trigger, borrows the 4′ or 2⅔′ bus and mixes it after the scanner. Normal reduces the sustained upper drawbars by about 4.3 dB. Soft preserves them and halves the accent. The 22 ms recharge, 0.68 ms switching response, 200 Hz coupling and 5.8 kHz upper corner are estimates.
- [Scanner](../src/organ/scanner.rs) — A 16-plate pickup sweeps up and down a distributed inductance and capacitance line at 412 rpm. V1, V2 and V3 use a third, half or all of the line’s 1.09 ms delay. Chorus mixes in the undelayed signal. The simulation uses 33 numerical sections, overlapping plate weights and an internal rate of at least 88.2 kHz.
- [Motor](../src/organ/motor.rs) — The generator can catch a shaft still turning at 83% speed. Otherwise it needs the starter. The preamp supply drains independently of the shaft. The roughly 4.5-second coast and 4.8-second restart are estimates.
- [Amplification](../src/organ/amplifier.rs) — A biased voltage stage precedes the swell pedal. Bass compensation around 260 Hz leaves more low end at the heel. A balanced driver and saturating transformer feed the direct output. The Leslie adds a push-pull power stage with a 55 ms supply recovery. Drive levels and response curves are estimates. These nonlinear stages run at twice the device rate below 64 kHz.
- [Leslie 122](../src/organ/leslie.rs) — An 800 Hz crossover feeds a 15-inch woofer and a compression driver. The horn and drum turn in opposite directions at 40–400 and 36–342 rpm. Each microphone receives the moving source and a damped back-panel reflection. A little treble escapes around the stationary throat. The [fractional delays](../src/organ/leslie/delay.rs) account for motion during sound travel. Effective radii of 184 and 90 mm, the microphone angles, dispersion and cabinet response are estimates.

## Timing

The first middle C sample above −70 dBFS arrived after 0.15 ms in Dry and 0.96 ms in Lush at 48 kHz. This excludes MIDI, device buffering and the operating system.

The lab times synthesis of a sustained eight-note chord across three parts, then Lush with all 264 inputs held. Each run renders five seconds without pacing. A 64-frame buffer lasts 1,333 µs at 48 kHz. The table gives the median of ten runs on an x86-64 Linux cloud machine. The last column counts late buffers across all ten revised runs.

| Case | Starting median | Revised median | Revised 99th percentile | Over budget / 37,500 |
| --- | ---: | ---: | ---: | ---: |
| Dry | 30.2 µs | 19.4 µs | 293 µs | 87 |
| Lush | 46.4 µs | 50.2 µs | 726 µs | 198 |
| All 264 | 48.6 µs | 83.4 µs | 1,345 µs | 465 |

The full load costs more, particularly when many distinct pickups contribute. Both builds occasionally missed the budget on the shared machine. The timer includes host interruptions and excludes MIDI decoding, graphics and the device. Run the lab and play the instrument on the target Mac to check real-time performance there.

### MIDI playback

On macOS, `cargo run --release --bin rhodium -- --self-test` plays each of the 528 combinations of key, part and factory setting through the MIDI decoder and player. It clears the previous room tail, checks the attack and the key state published to X-ray, then releases the note. It reports the median and 99th percentile for processing 64 frames at 44.1 kHz. These measurements include note events and exclude the time spent clearing the room. The test runs without opening an audio device.

We also exercised the player on Linux with the Apple device calls removed and a simulated clock. An eight-second passage used 160 key presses, 1,510 expression messages and, in Lush, eight Leslie speed changes. At each of the eight rates in the tuning test, the output matched sample for sample across 31-frame, 512-frame, irregular and standard buffers. No allocations or frees occurred while processing the stream.

In a separate timing run the Linux harness waited until each buffer was due. The timer covered the player call, including MIDI decoding and publishing the X-ray state. It excluded the wait and any delay waking up. Each arrow runs from the starting engine to the revision. Times are the medians of four runs. The last two columns give counts across all four runs.

| Preset and rate | Frames | Budget | Median | 99th percentile | Over budget | Calls per build |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dry 48 kHz | 64 | 1,333 µs | 45.7 → 43.4 µs | 1,119 → 1,085 µs | 206 → 195 | 24,000 |
| Lush 44.1 kHz | 64 | 1,451 µs | 90.4 → 122.4 µs | 1,290 → 2,045 µs | 184 → 360 | 22,048 |
| Lush 48 kHz | 64 | 1,333 µs | 91.0 → 115.7 µs | 2,104 → 1,946 µs | 445 → 537 | 24,000 |
| Lush 96 kHz | 128 | 1,333 µs | 181.3 → 189.7 µs | 2,486 → 2,308 µs | 790 → 798 | 24,000 |
| Lush 192 kHz | 256 | 1,333 µs | 349.4 → 351.3 µs | 3,171 → 3,500 µs | 1,639 → 1,599 | 24,000 |

Both builds missed deadlines under pacing, particularly at higher rates. Interruptions could occur during a call, and this machine did not run a real-time Core Audio thread. The numbers describe this host and workload. They cannot establish a dropout rate on macOS.

### Extended playback

We rendered an hour of playing offline at both 44.1 and 48 kHz, with 39,021 key presses per run. A ten-minute run at 192 kHz added 6,503. Each minute started with a reset of the contacts and effect tails, then a reference chord and overlapping notes on all three parts. The registration, scanner, expression pedal and Leslie speed changed during play. Every quarter of a second, the key state sent to X-ray matched the notes held by the test. Neither channel clipped. Nine seconds after the final release, both were below −120 dBFS.

The shafts and scanner kept turning through the resets. Once a second we compared each rotor angle with the integral of its expected speed. The horn and drum stayed within 0.0001° of the model, and the scanner within 0.17° of a constant 412 rpm. This tests numerical drift. Belt slip and motor tolerances on a real cabinet can produce much larger differences.

## Reference points

- The [sources table for @audio/synth-tonewheel 0.2.1](https://www.npmjs.com/package/@audio/synth-tonewheel/v/0.2.1#sources) summarizes the Hammond service manual’s generator sections 5-5 and 5-12, Table III, percussion sections 5-47 through 5-52 and *The Hammond Vibrato*. It also cites Hammond’s 1934 patent 1,956,350, page 12, and the *Hammond-Leslie FAQ* 1.4.2. We used the secondary table for these references.
- [setBfree 0.8.17 in Debian](https://deb.debian.org/debian/pool/main/s/setbfree/) provides a cross-check for the 60 Hz ratios, percussion levels, bus assignments, compartment coupling and solder-strip layout. See the man page, the comments in `cfg/default.cfg` and the hardware tables in `src/tonegen.c`.
- The [rotary speaker notes for @audio/effect-rotary 0.2.1](https://www.npmjs.com/package/@audio/effect-rotary/v/0.2.1) and the setBfree configuration describe separate horn and drum speeds, inertia and an 800 Hz crossover. Rhodium’s speeds, time constants and microphone placement are its own calibration.
