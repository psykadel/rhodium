# Rhodium

Rhodium is a standalone MIDI instrument for macOS. Play a [physically modeled Rhodes Mark I](MODEL.md) or a sampled grand piano. Both have 88 keys and a 3D camera that follows your playing.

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

The Rhodes is ready immediately. Drag the two knobs on the instrument to adjust volume and bass. For the grand, select **Download sounds** once (790 MB). It then works offline.

In **Keyboard** mode, play with **A W S E D F T G Y H U J K**. You can click the on-screen keys in either mode. Press **⌘K** to switch cameras.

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

## Test the Rhodes

With Rust on macOS or Linux, run the engine tests and time a 105-strike performance through Lush at 48 kHz with 64-frame buffers. Neither command opens an audio device.

```sh
cargo test --release --lib
cargo run --release --bin lab -- live 48000 64 score
```

See [Rhodes regulation and playback checks](validation/REGULATION.md) for level-matched previews, comparisons with recorded notes and the limits of the timing tests.

## License

[MIT](LICENSE) · [Accurate-Salamander](https://www.ir.isas.jaxa.jp/~cyamauch/AccurateSalamander/) recordings and preset under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) · [Credits](CREDITS.txt)
