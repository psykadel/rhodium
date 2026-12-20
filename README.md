# Rhodium

Rhodium is a standalone MIDI instrument for macOS. Play a physically modeled Rhodes Mark I Stage 73 or a sampled grand piano. The camera follows your playing on the Rhodes and Yamaha C5 models.

## Play

Connect a MIDI piano and open **Rhodium.app**. Rhodium uses a matching USB audio output when available and falls back to the Mac’s default output.

Move the mouse or press a Mac key to reveal the controls. Press **⌘,** to choose **MIDI** or **Keyboard** input.

| Key | Instrument |
| --- | --- |
| **1** | Rhodes |
| **2** | Grand Piano |
| **3** | Local — return control to your piano |

The Rhodes is ready immediately. For the grand, select **Download sounds** once (790 MB). It then works offline.

In Keyboard mode, play with **A W S E D F T G Y H U J K**. You can click the on-screen keys in either mode. Drag the Rhodes knobs to adjust volume and bass. Press **⌘K** to switch cameras.

## Build

On an Apple Silicon Mac running macOS 13 or later, install Rust and Xcode Command Line Tools. Run `./build.sh` to create `dist/Rhodium.app`.

## License

[MIT](LICENSE) · [Accurate-Salamander](https://www.ir.isas.jaxa.jp/~cyamauch/AccurateSalamander/) recordings and preset under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) · [Credits](CREDITS.txt)
