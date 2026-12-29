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

## Hammond B3 with Leslie 122

Select **Hammond B3** beside **Grand Piano**. Hold a chord and press **Space** or click the half-moon switch to change between Chorale and Tremolo. Choose **X-ray** in settings or press **⌘K** to open the speaker cabinet and watch the horn and bass rotor change speed independently.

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
- Play either 61-key manual or the 25 pedals directly. **Play on** routes the Mac keyboard and MIDI channel 1 to the selected part. Channels 2 and 3 always play the lower manual and pedals. The manuals use MIDI notes 36–96, the pedals 36–60 and the reverse preset keys 24–35.
- Drag the drawbars on the console or in settings. On each manual, **C** cancels the sound, **C♯** through **A** recall fixed registrations, and **A♯** and **B** select separate sets of nine drawbars. The pedals have their own 16′ and 8′ drawbars.
- Turning up **Percussion** selects upper **B** and uses its 1′ contact. Choose second or third harmonic, normal or soft level and fast or slow decay. Release every upper key before the next accent. The **Scanner** dial controls the upper manual. In **Switches**, you can share the selected V1–V3 or C1–C3 mode between Swell and Great.
- The direct and Leslie outputs are calibrated against the matching Rhodes presets. Use the expression pedal (CC11) for phrasing or the console’s Soft switch for quieter playing. CC1 switches to Tremolo at 64. The organ starts running. If the motor stops, turn on **Run** and hold **Start** for about five seconds.

The engine synthesizes 91 shared tonewheels without samples. X-ray shows the pickup and mix signals alongside a magnified tonewheel and vibrato scanner. The wheel moves in slow motion so you can see the teeth pass the pickup. The fixed registrations, scanner circuit and rotor response are approximations. These screenshots use the app’s drawing code with substitute fonts on Linux.

The [editable Blender scene](art/Hammond%20B-3.blend) has camera markers for the full instrument (frame 1), manuals (46) and open cabinet (91). To rebuild the scene and the articulated mesh in `assets/organ.r3d`, run `blender -b -t 4 -P art/organ.py` from the repository root with Blender 4.3.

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

With Rust on macOS or Linux, run the engine tests and time a 105-strike Rhodes performance through Lush at 48 kHz with 64-frame buffers. Neither command opens an audio device.

```sh
cargo test --release --lib
cargo run --release --bin lab -- live 48000 64 score
```

On macOS, `cargo run --release --bin rhodium -- --self-test` also checks MIDI routing and switching between the Rhodes and organ without opening an audio device.

See [Rhodes regulation and playback checks](validation/REGULATION.md) for level-matched previews, comparisons with recorded notes and the limits of the timing tests.

## License

[MIT](LICENSE) · [Accurate-Salamander](https://www.ir.isas.jaxa.jp/~cyamauch/AccurateSalamander/) recordings and preset under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) · [Credits](CREDITS.txt)
