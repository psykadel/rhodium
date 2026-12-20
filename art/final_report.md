# Rhodium · Stage 73 and Yamaha C5

[Rhodes scene](Stage%2073.blend) · [Yamaha C5 scene](Yamaha%20C5.blend) · [Watch the silent motion study](../dist/Performance.mp4) · [Full view](../dist/Interface.png) · [Keyboard view](../dist/Keyboard.png)

## Stage 73 reference and scope

I used [photographs of a 1977 Stage 73](https://www.ebay.com/itm/317840851123) to guide the exterior profile, control panel, script placement, materials and hardware. The visual reference and the research recordings are separate sources. The proportions, wear, lettering, key travel, camera perspective and finishes are estimates. This is a closed-lid exterior. The internal action and harp are outside the visual model. The instrument has no measured CAD scan or claim of dimensional identity.

The scene uses metres. The case is about 1.17 m across before handles. It has a moulded hood, grained black case, notched cream keytops, tapered black keys, felt strip, fluted rail, dimensional lettering, knurled controls, input jack, handle grips, latches, hinges, protective corners, adjustable chrome legs, braces, pedal and linkage. The lettering is converted to geometry. The saved file needs no external textures or fonts.

## Stage 73 scene

The scene was built in Blender 5.2.1. The Stage camera looks down from the front left and the Keyboard camera looks more steeply onto the action. Rear and Plaque are inspection cameras. The exported model contains 515 objects and 419,104 triangles. The keys are individually named by MIDI note from Key 028 through Key 100. Each has a pivot, travel and angular limit. The timeline is a short rig demonstration at 60 frames per second. At frames 1 and 30 the keys are up. At 6 and 24 the pedal and six keys are down.

Blender Agent Studio rendered the inspection views, the two production cameras, the animation poses and the contact lighting. The optional geometry checker was unavailable. The separate [native Blender checks](check.py) reopened the saved file and evaluated all 30 frames. All four feet and the pedal sole touch the ground, the treadle clears the floor by at least 8.297 mm and the rod lifts 6 mm. Key travel is 9.107–9.530 mm in the model. See [computed checks](checks.json) and [export statistics](scene.json). These checks cover selected contacts and movement. They are not a general collision or manufacturing certification.

## Yamaha C5

The nominal closed dimensions of 149 × 200 × 101 cm, 88 keys, three pedals and polished black finish follow [Yamaha’s C5 specifications](https://jp.yamaha.com/products/musical_instruments/pianos/grand_pianos/c5m/specs.html). A [photographed C5](https://www.coachhousepianos.co.uk/product/yamaha-c5-grand-piano-c1989/) guided the silhouette and hardware. The case curves, cast frame, string layout, music desk, decals, lid angle, action travel and other details are artistic estimates. The artwork makes no claim about the exact piano used for the Salamander recordings.

The editable [scene](Yamaha%20C5.blend) has a raised lid with prop and hinge hardware, bent rim, soundboard, visible strings, dampers and tuning pins, tapered legs with six brass wheels and articulated pedals. Concert and Manual are the two production cameras. Belly and Lyre give additional inspection views. The [export](c5-scene.json) contains 1,706 objects and 290,946 triangles. Frames 7–39 hold a chord and the damper pedal. Frame 46 returns to rest.

[Saved-scene checks](c5-checks.json) verified 88 independent keys with 9.181–9.791 mm of modeled travel, three pedal pivots, all six wheel contacts, the 60-frame demonstration and framing. [Blender Agent Studio inspection](c5-inspection.json) reported no issues after a seam cleanup on the desk, casting and pedal surrounds. The [fallboard lettering](c5_work.md#fallboard-lettering) was rebuilt from measured proportions and checked from both camera angles. These are visual assets with open surfaces, including studio reflection cards.

![Concert and Manual views at rest and during a chord](review/c5-poses.png)

## Live rendering

Rust builds visibility buffers for two 3200 × 2000 Cycles projections of each instrument. Additional lighting passes capture alternating white keys and the black keys at full travel. The renderer moves the meshes, interpolates the contact lighting, and uses native macOS OpenGL for depth-tested camera movement. Highlights, indirect light and reflections are baked. Occluded surfaces, including the reflected keys, can differ from a fresh path trace. On a Mac without the GPU context the keys still move and the app uses the two fixed angles.

At rest the view travels a slow forward-facing arc. Nearby attacks retain weight for roughly a second, while held notes continue to influence framing. The camera follows the weighted centre of recent notes. It gradually widens the frame toward the ends of the keyboard and for two-handed chords. Damped movement limits pan speed during register changes. Pauses shorter than 3.8 seconds keep the close view. On macOS 14 and newer a display link requests 60 fps. A timer supplies frames if the link is unavailable. The renderer updates only texture rows affected by moving geometry. Click picking projects a ray back through the moving camera onto the keyboard. The selector is independent of MIDI activity.

The audio callback sends physical hold state, strike sequence, velocity and pedal positions through atomics. A short visual latch captures fast taps between frames. All scene loading, drawing and camera work happens outside the audio callback. Ordinary MIDI gives only approximate finger position between key-down and release.

## Stage 73 shading comparison

The first prototype had excessively dark keytops. These three 860 × 310 crops show the same held chord, starting at pixel (490, 734) in the 2240 × 1400 close view. The first app render, the independent Cycles frame and the final app render are shown in order.

![Initial uniform shading](review/first.png)

![Cycles reference at frame 6](review/cycles.png)

![Final application rendering](review/final.png)

The mean absolute difference from the Cycles reference fell from 7.10 to 2.02 levels per 8-bit RGB channel in this crop. RMS difference fell from 18.02 to 3.98. The comparison measures fidelity to the authored Blender scene. There was no physical piano available for comparison. The contact passes use a different combination of keys from the comparison chord.

## Verification

- Release tests check picking for all 161 keys across the two instruments, visible changes at full depression, exact pixel and depth restoration, velocity, brief taps, held notes and release. Further tests cover an extreme bass-to-treble change, wide chords and the return to idle.
- Projecting the full exported meshes at three-second intervals over the 720-second idle cycle gave minimum clearances of 2.85% for the Rhodes and 6.83% for the grand, relative to the corresponding frame dimension.
- The muted virtual MIDI test clicked Local, confirmed release of the session and recorded Local Control Off followed by On. This verifies the messages sent to a virtual destination. A physical keyboard and its end-to-end latency remain untested.
- The [silent 40-second motion study](../dist/Performance.mp4) uses the live renderer and scripted performance events for both instruments at 60 frames per second. A separate controller check simulated alternating leaps at 30, 60 and 120 fps. The peak focus speed stayed under 0.10 metres per second at all three rates. The separate [offline grand test](../validation/GRAND.md) also runs the actual sample player.

![Frames from the performance study](review/sequence.png)

## Reproduction

The included assets are sufficient for the ordinary Rust build. The following optional commands run from the source root. The native validation command reads the saved scene. The preview command requires FFmpeg.

```sh
blender --background --factory-startup --disable-autoexec 'art/Stage 73.blend' --python-exit-code 1 --python art/check.py
blender --background --factory-startup --disable-autoexec 'art/Yamaha C5.blend' --python-exit-code 1 --python art/check_c5.py
./build.sh test --release --bin rhodium film -- --ignored --nocapture
```

To rebuild the art from scratch in a working copy, run Blender in background mode with **art/stage.py**. This overwrites the native scene and the mesh export. The generator uses macOS supplemental fonts. Render frame 1 with Blender Agent Studio at 3200 × 2000, cameras Stage then Keyboard, Cycles Metal, final denoising, 58 samples. Copy those renders into **assets/stage.png** and **assets/keys.png**.

Run **art/bake.py** on the saved scene to create **target/studio/bake.blend**. Render frames 1–3 in the same two cameras, at the same dimensions, 42 samples, into **target/studio/contact**. Keep Blender Agent Studio's output names, such as **camera-01_frame-000001.png**. Repack and rebuild.

```sh
./build.sh test --release --bin rhodium pack_light_maps -- --ignored
./build.sh
```

For the C5, run **art/c5.py** in Blender. Render Concert and Manual at 3200 × 2000, 48 samples, saving the results as **assets/c5.png** and **assets/c5-keys.png**. Run **art/bake.py** on the saved C5 to generate **target/studio/c5-bake.blend**. Render frames 1–3 at 25 samples in both cameras into **target/studio/c5-contact** and run the following commands.

```sh
./build.sh test --release --bin rhodium pack_grand_light_maps -- --ignored
./build.sh
```
