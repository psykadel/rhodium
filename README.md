# Rhodium

Rhodium is a standalone MIDI instrument for macOS. Play a [physically modeled Rhodes Mark I](MODEL.md), a sampled grand piano or a Hammond B-3 with a Leslie 122. On all three instruments, a 3D camera follows your playing. X-ray shows how the Rhodes and organ make sound.

<p align="center">
  <a href="art/screenshots/rhodes.png"><img src="art/screenshots/rhodes.png" width="49%" alt="Rhodium’s Rhodes screen showing the 88-key Mark I and instrument selector"></a>
  <a href="art/screenshots/grand-piano.png"><img src="art/screenshots/grand-piano.png" width="49%" alt="Rhodium’s Grand Piano screen showing the Yamaha C5 with its lid open"></a>
</p>

## Play

Connect a MIDI piano and open **Rhodium.app**. If your piano supports USB audio return and Rhodium finds a matching output, you’ll hear Rhodium through the piano.

With **MIDI only**, Rhodium plays through the sound output selected on your Mac. If you also hear the piano’s own sound, turn off **Local Control** on the piano. Turn it back on to play the piano on its own.

Move the mouse or press a Mac key to reveal the controls. Press **⌘,** for settings.

| Key | Instrument |
| --- | --- |
| **1** | Rhodes |
| **2** | Grand Piano |
| **3** | Local — return control to your piano |
| **4** | Hammond B3 |

The Rhodes is ready immediately. Drag the two knobs on the instrument to adjust volume and bass. For the grand, select **Download sounds** once (790 MB). It then works offline.

In **Keyboard** mode, play with **A W S E D F T G Y H U J K**. You can click the on-screen keys in either mode. Press **⌘K** to switch cameras.

<details>
<summary>A hidden instrument</summary>

Type **JUMP** in the Rhodium window, with at most two seconds between letters. The stage goes black and a live spectrum follows an eight-voice brass synth. The cyan edge shows what you’re playing now. The older notes recede toward the sunset.

Play a short chord, then a sustained one. Each key starts two pairs of detuned saw waves. One oscillator in each pair begins to waver as you hold the note. When you let go, the room rings longer on the right.

Play with the Mac keys above, a connected MIDI keyboard or by dragging across the window. **Z** and **X** shift the Mac keys down and up an octave. Press **Esc** or type the code again to return to your instrument.

[How we matched the brass sound to a keyboard recording](validation/JUMP.md)

</details>

## Hammond B3 with Leslie 122

Select **Hammond B3** beside **Grand Piano**. Hold a chord and press **Space** or click the half-moon switch to change between Chorale and Tremolo. Choose **X-ray** in settings or press **⌘K** to open the speaker cabinet. Switch speeds while holding a chord and watch the treble horn accelerate ahead of the heavier bass rotor.

<p align="center">
  <a href="art/screenshots/organ.png"><img src="art/screenshots/organ.png" width="49%" alt="Hammond B-3 in walnut with two manuals, pedalboard and matching Leslie 122"></a>
  <a href="art/screenshots/organ-xray.jpg"><img src="art/screenshots/organ-xray.jpg" width="49%" alt="Hammond B-3 showing the tonewheel pickup, drawbar levels, scanner and open Leslie cabinet"></a>
</p>

Open [**settings**](art/screenshots/organ-settings.png) with **⌘,** or the icon beside **Local**. Drag **Scanner**, **Percussion**, **Leslie** or **Room** up or down. Hover to see a value. Use **Play on** to choose the upper manual, lower manual or pedals. Open **Drawbars & switches** for the full registrations and hardware switches.

A dot marks an edited preset. Select the preset again to reset both manuals, the pedals, switches, speaker, room and **Play on**. Double-click a drawbar or dial to reset that control. Rhodium saves the organ separately from the pianos.

- **Lush** is the starting sound for a new setup. Upper B pairs `888600000` with C3 chorus, soft fast third-harmonic percussion, a slow Leslie and 38% room. Try upper A♯ for a brighter gospel sound with the 1′ drawbar. The lower manual and pedals stay off the scanner.
- **Dry** uses `888000000` straight from the console with percussion, chorus, Leslie and room off. Choose **Chorale** or **Tremolo**, press **Space**, or move the half-moon switch to bring the Leslie back in.

<details>
<summary>How we chose the Lush registration</summary>

We compared the jazz, blues and gospel registrations in [setBfree](https://deb.debian.org/debian/pool/main/s/setbfree/) (`default.pgm` and `popular.pgm`) with the B-3 banks in [Bristol](https://deb.debian.org/debian/pool/main/b/bristol/) (memories 3 and 19). The three full drawbars in `888000000` give the lead its body. Bringing the 4′ up to 6 adds an octave at about half the amplitude of a full drawbar. The upper A♯ bank puts the 1′ at 6 instead, where percussion cannot take its contact.

Lush leaves space for the attack by using the slower Leslie speed and a short room return. The lower A♯ bank (`008530000`) leaves the low register to the pedals. Select lower B (`838000000`) for left-hand bass.

</details>

- In the normal view, drag the case or background to orbit the model. Double-click the background to resume tracking. While tracking, double-click to pin or release the close-up.
- Rhodium extends both B-3 manuals to **88 playable keys** each, from A0 to C8 (MIDI 21–108). Play any of them by MIDI or click the 3D keys. The twelve reverse-color keys at the left of each manual are separate preset controls. Bass notes leave your registration intact.
- **Play on** routes the Mac keyboard and MIDI channel 1 to the selected part. Channels 2 and 3 always play the lower manual and pedals. The pedal part accepts all 88 MIDI notes. Outside the 25 physical pedals (C2–C4), the model moves the nearest matching pedal by octave while the audio and X-ray label follow the note you played. Below C2, electronic dividers keep the 16′ pedal sound an octave below the 8′ sound.
- Drag the drawbars on the console or in settings. On each manual, **C** cancels the sound, **C♯** through **A** recall [fixed registrations](validation/HAMMOND.md#reverse-keys), and **A♯** and **B** select separate sets of nine drawbars. The pedals have their own 16′ and 8′ drawbars.
- Turning up **Percussion** selects upper **B** and uses its 1′ contact. Choose second or third harmonic, normal or soft level and fast or slow decay. Release every upper key before the next accent. A short gap gives a lighter accent as the circuit recharges. The **Scanner** dial controls the upper manual. In **Switches**, you can share the selected V1–V3 or C1–C3 mode between Swell and Great.
- The direct and Leslie outputs are calibrated against the matching Rhodes presets. Use the expression pedal (CC11) for phrasing or the console’s Soft switch for quieter playing. CC1 switches to Tremolo at 64. For a pitch dip, hold a chord and flick **Run** off and back on. If the wheels stop, turn on **Run** and hold **Start** for about five seconds.

In X-ray, play a note and move a drawbar. The pickup rack lights up **gold** for the upper manual and pedals, **blue** for the lower manual. Several keys can share a pickup. The magnified 8′ wheel turns in slow motion so you can see its teeth pass the magnet. Play across octaves to see the tooth count change. The traces show the pickup signal and the mix.

Try **Dry** and play the same key gently, then quickly. Nine contacts under the key connect to the spinning tonewheels at slightly different times. Your touch changes the click at the start of the note. Use the expression pedal to change the level as you hold it.

The engine synthesizes 91 shared tonewheels without samples. It models the pickup coils, vibrato scanner, tube amplifiers and the sound traveling from each rotor to the microphones. The [Hammond report](validation/HAMMOND.md) explains the approximations and includes listening checks. These screenshots use the app’s drawing code with substitute fonts on Linux.

The [editable Blender scene](art/Hammond%20B-3.blend) has camera markers for the full instrument (frame 1), manuals (46) and open cabinet (91). Five more cameras inspect the tonewheel, pickup rack, scanner, horn and bass rotor. To rebuild the scene and the articulated mesh in `assets/organ.r3d`, run `blender -b -t 4 -P art/organ.py` from the repository root with Blender 4.3.

## Rhodes X-ray

Choose **X-ray** in Rhodes settings (⌘,) and play a note. [Watch the hammer strike a steel tine](art/screenshots/xray-action.webp) and see the tine vibrate in front of the magnetic pickup. The camera follows your playing and widens for chords. When several notes arrive together, the close-up follows the strongest strike.

Hold the sustain pedal and lift your fingers. On the harp, **gold** marks held keys and **blue** marks notes ringing under the pedal. Release the pedal to see the felt dampers stop the tines.

The close-up slows and magnifies the motion. Sound and key response stay in real time. Press **⌘K** or click **X-ray** again to return to your previous camera. Rhodium remembers the setting between launches.

<p align="center">
  <a href="art/screenshots/xray.png"><img src="art/screenshots/xray.png" width="80%" alt="Rhodes X-ray view with a labeled hammer, tine, pickup and damper above the open harp. Gold marks held keys and blue marks notes sustained by the pedal."></a>
</p>

## Sound and touch

The Rhodes starts with **Lush**. Choose **Dry** for the direct signal. Drag **Preamp**, **Modulation**, **Delay** or **Reverb** up or down. Double-click a knob to reset it or select a preset to reset all four.

The grand piano starts in **Recital**. Choose **Studio** for a closer sound or **Concert Hall** for a longer decay. Drag **Ambience** down to zero for the original piano sound. Double-click to restore the room’s default.

**Automatically Adjust Feel** is on by default for the Rhodes. As you play over MIDI, Rhodium learns your keyboard’s response. The gold dot on the dimmed **Touch** slider shows how a medium strike responds. Turn automatic adjustment off to return to your saved manual setting.

Move **Touch** toward **Light** for stronger attacks with less effort. The numbers show incoming and played velocity. Rhodium remembers the setting for each piano and instrument. Double-click the slider to restore its default.

Rhodium automatically saves MIDI strike counts for the last 12 sessions in `~/Library/Logs/Rhodium/Touch/`. The logs stay on your Mac and contain no audio, note sequences or device names.

## Build

On an Apple Silicon Mac running macOS 13 or later, install Rust and Xcode Command Line Tools. Run `./build.sh` to create `dist/Rhodium.app`.

## Test

With Rust on macOS or Linux, run the tests and measure the Rhodes, Hammond and brass synth at 48 kHz with 64-frame buffers. These commands run without an audio device.

```sh
cargo test --release --lib
cargo run --release --bin lab -- live 48000 64 score
cargo run --release --bin lab -- hammond 48000 64
cargo run --release --bin lab -- jump 48000 64
```

Run `cargo run --release --bin lab -- hammond listen` to render nine stereo WAV files in `target/hammond/`. Start with `leslie.wav` to hear the two rotors change speed, then compare the same passage in `dry.wav` and `lush.wav`.

Run `cargo run --release --bin lab -- jump listen` to hear a low octave, a short attack and a chord fading into the room. The three stereo WAV files go in `target/jump/`.

On macOS, `cargo run --release --bin rhodium -- --self-test` checks MIDI routing and switching between the Rhodes and organ without opening an audio device. It plays all 88 keys on each Hammond part in Dry and Lush, verifies the sound and X-ray key state, and reports the time to process 64 frames.

The [Rhodes report](validation/REGULATION.md) covers regulation, level-matched previews, comparisons with recorded notes and timing.

## License

[MIT](LICENSE) · [Accurate-Salamander](https://www.ir.isas.jaxa.jp/~cyamauch/AccurateSalamander/) recordings and preset under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) · [Credits](CREDITS.txt)
