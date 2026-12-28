# Rhodium · Stage 88 and Yamaha C5

[Rhodes scene](Stage%2088.blend) · [Yamaha C5 scene](Yamaha%20C5.blend)

## Stage 88 exterior

[Photographs of a 1977 Stage 73](https://www.ebay.com/itm/317840851123) guided the exterior profile, control panel, script placement, materials and hardware. The visual reference and the research recordings are separate sources. The proportions, wear, lettering, key travel, camera perspective and finishes are estimates. The Blender file contains the closed-lid exterior. X-ray adds the action and harp separately.

The [earlier 73-key scene](Stage%2073.blend) provides the case details. The 88-key case is about 1.38 m across before handles. The nine additional naturals add 212.4 mm to its width. The spacing of the keys, lettering and controls stays unchanged. It has a moulded hood, grained black case, notched cream keytops, tapered black keys, felt strip, fluted rail, dimensional lettering, knurled controls, input jack, handle grips, latches, hinges, protective corners, adjustable chrome legs, braces, pedal and linkage. The lettering is converted to geometry. The saved file needs no external textures or fonts.

## Stage 88 scene

The scene was built in Blender 5.2.1. The Stage camera looks down from the front left and the Keyboard camera looks more steeply onto the action. Rear and Plaque are inspection cameras. The exported model contains 530 objects and 400,224 triangles. The keys are individually named by MIDI note from Key 021 through Key 108. Each has a pivot, travel and angular limit. The timeline is a short rig demonstration at 60 frames per second. At frames 1 and 30 the keys are up. At 6 and 24 the pedal and six keys are down.

Blender Agent Studio inspected the expanded scene. The [native Blender checks](check.py) reopened the saved file and evaluated all 30 frames. All four feet and the pedal sole touch the ground, the treadle clears the floor by at least 8.297 mm and the rod lifts 6 mm. Key travel is 9.107–9.530 mm in the model. See [computed checks](checks.json) and [export statistics](scene.json). These checks cover selected contacts and movement. They are not a general collision or manufacturing certification.

## Rhodes X-ray

The [side view](xray.py) enlarges one action above the [open harp](xray_harp.py). The two models share the same hammer pivot, damper lift and tine bend. Tine lengths, clearances and vibration are exaggerated for the illustration. The blue curves indicate the interaction with the pickup. They do not measure field strength. Gold and blue highlights on the harp distinguish key presses from pedal sustain.

Each moving group has its own Cycles lighting pass. Adjacent parts cast shadows and appear in reflections. The renderer moves the lit geometry, so those reflections stay fixed as the hammer rises. The harp uses simpler silhouettes and keeps fine details such as screw slots in the lighting map.

Run these commands from the repository root with Blender 4.3 to regenerate the two meshes and textures. The packaged app reads the exported assets directly.

```sh
blender -b --factory-startup --python-exit-code 1 -P art/xray.py -- bake
blender -b --factory-startup --python-exit-code 1 -P art/xray_harp.py -- bake
cp target/xray/studio/action.png target/xray/studio/action.r3d assets/
cp target/xray/studio/harp/harp.png target/xray/studio/harp/harp.r3d assets/
```

On macOS, `cargo run --release -- --xray` writes a [preview](screenshots/xray.png) to `target/xray.png`. It captures middle C just after impact, with four notes sustained by the pedal.

## Yamaha C5

The nominal closed dimensions of 149 × 200 × 101 cm, 88 keys, three pedals and polished black finish follow [Yamaha’s C5 specifications](https://jp.yamaha.com/products/musical_instruments/pianos/grand_pianos/c5m/specs.html). A [photographed C5](https://www.coachhousepianos.co.uk/product/yamaha-c5-grand-piano-c1989/) guided the silhouette and hardware. The case curves, cast frame, string layout, music desk, decals, lid angle, action travel and other details are artistic estimates. The artwork makes no claim about the exact piano used for the Salamander recordings.

The editable [scene](Yamaha%20C5.blend) has a raised lid with prop and hinge hardware, bent rim, soundboard, visible strings, dampers and tuning pins, tapered legs with six brass wheels and articulated pedals. Concert and Manual are the two production cameras. Belly and Lyre give additional inspection views. The [export](c5-scene.json) contains 1,706 objects and 290,850 triangles. Frames 7–39 hold a chord and the damper pedal. Frame 46 returns to rest.

[Saved-scene checks](c5-checks.json) verified 88 independent keys with 9.181–9.791 mm of modeled travel, three pedal pivots, all six wheel contacts, the 60-frame demonstration and framing. [Blender Agent Studio inspection](c5-inspection.json) reported no issues after a seam cleanup on the desk, casting and pedal surrounds. The [fallboard lettering](c5_work.md#fallboard-lettering) was rebuilt from measured proportions and checked from both camera angles. These are visual assets with open surfaces, including studio reflection cards.

![Concert and Manual views at rest and during a chord](review/c5-poses.png)

### C5 lid support

The two props used to appear in the lighting projected onto the lid, strings and plate as well as on the rods themselves. When the camera turned, each surface carried a different fragment of the extra support. The [lid bake](c5_lid.py) separates the background, long prop and folded prop for both cameras. Only primary visibility changes, preserving the shadows and indirect lighting. The [renderer](../src/mac/ui/stage/lid.rs) uses the original meshes and keeps the complete fixed view for the software fallback.

The [camera check](../validation/lid.rs) samples the upper support at 40 positions for each second of the 144-second yaw and tilt cycle. It checks for a continuous highlight on the shaft and a second displaced highlight on the lid while keys move. The comparison covers the full idle yaw range in 16 seconds, then shows the pivot through the Manual camera. The detail shots change the framing and magnification while keeping the same viewpoint.

## Keyboard ends

Both scenes use the [same keyboard outline](keybed.py) from A0 to C8. An accidental cuts into the neighboring white keys only when that accidental exists. C8 has a single full-width top all the way back to the fallboard. Both saved-scene checks verify its outline.

## Live rendering

Rust builds visibility buffers for two 3200 × 2000 Cycles projections of each instrument. Lighting passes capture alternating white keys, the black keys, all white keys together and the full keyboard at full travel. Each adjacent pair of white keys shares the lighting along its inner edges. The intervening black key selects the raised or depressed lighting as it moves. The renderer moves the meshes, interpolates the contact lighting, and uses native macOS OpenGL for depth-tested camera movement. Highlights, indirect light and reflections are baked. Occluded surfaces, including the reflected keys, can differ from a fresh path trace. On a Mac without the GPU context the keys still move and the app uses the two fixed angles.

At rest the view travels a slow forward-facing arc. Nearby attacks retain weight for roughly a second, while held notes continue to influence framing. The camera follows the weighted centre of recent notes. It gradually widens the frame toward the ends of the keyboard and for two-handed chords. Damped movement limits pan speed during register changes. Pauses shorter than 3.8 seconds keep the close view. On macOS 14 and newer a display link requests 60 fps. A timer supplies frames if the link is unavailable. The renderer updates only texture rows affected by moving geometry. Click picking projects a ray back through the moving camera onto the keyboard. The selector is independent of MIDI activity.

The audio callback sends physical hold state, strike sequence, velocity and pedal positions through atomics. A short visual latch captures fast taps between frames. All scene loading, drawing and camera work happens outside the audio callback. Ordinary MIDI gives only approximate finger position between key-down and release.

## Key travel

Each black key has a separate texture for its top and front, built from the rest image and the lighting pass with the surrounding white keys down. It moves with the key. At a grazing angle the sides can occupy less than a pixel in the original projection. The GPU shades these faces according to their height above the adjacent white key. When a key moves, the software renderer also restores the depth of newly visible stationary keys, including keys farther across the keyboard.

The [visual checks](../validation/key_views.rs) cover both instruments and lenses. Eleven combinations of raised, partly pressed and fully pressed keys exercise every black key at the centre and both ends of the camera arc. The check compares the colour inside each visible black key against its projected mesh. A separate check verifies that D hides C-sharp when E-flat and E are pressed in the bass. On macOS with OpenGL and FFmpeg, the following command also writes 210 close-up views of E-flat to six sheets in `target/key-views/`.

```sh
./build.sh test --release --bin rhodium key_views -- --include-ignored --nocapture --test-threads=1
```

## Earlier Stage 73 shading comparison

The first prototype had excessively dark keytops. These three 860 × 310 crops show the same held chord, starting at pixel (490, 734) in the 2240 × 1400 close view. The first app render, the independent Cycles frame and the final app render are shown in order.

![Initial uniform shading](review/first.png)

![Cycles reference at frame 6](review/cycles.png)

![Final application rendering](review/final.png)

The mean absolute difference from the Cycles reference fell from 7.10 to 2.02 levels per 8-bit RGB channel in this crop. RMS difference fell from 18.02 to 3.98. The comparison measures fidelity to the authored Blender scene. There was no physical piano available for comparison. The contact passes use a different combination of keys from the comparison chord.

## Verification

- Release tests check picking for all 176 keys across the two instruments, visible changes at full depression, exact pixel and depth restoration, velocity, brief taps, held notes and release. Further tests cover an extreme bass-to-treble change, wide chords and the return to idle.
- Projecting the full exported meshes at three-second intervals over the 720-second idle cycle gave minimum clearances of 3.73% for the Rhodes and 6.83% for the grand, relative to the corresponding frame dimension.
- The muted virtual MIDI test clicked Local, confirmed release of the session and recorded Local Control Off followed by On. This verifies the messages sent to a virtual destination. A physical keyboard and its end-to-end latency remain untested.
- The original 40-second motion study below used the live renderer and scripted performance events for both instruments at 60 frames per second. A separate controller check simulated alternating leaps at 30, 60 and 120 fps. The peak focus speed stayed under 0.10 metres per second at all three rates. The separate [offline grand test](../validation/GRAND.md) also runs the actual sample player.

![Frames from the performance study](review/sequence.png)

## Reproduction

The included assets are sufficient for the ordinary Rust build. The following optional commands run from the source root. The native validation command reads the saved scene. The preview command requires FFmpeg.

```sh
blender --background --factory-startup --disable-autoexec 'art/Stage 88.blend' --python-exit-code 1 --python art/check.py
blender --background --factory-startup --disable-autoexec 'art/Yamaha C5.blend' --python-exit-code 1 --python art/check_c5.py
./build.sh test --release --bin rhodium mac::ui::stage::tests::film -- --exact --ignored --nocapture
```

To rebuild the art from scratch in a working copy, run Blender in background mode with **art/stage.py**. This overwrites the native scene and the mesh export. The generator uses macOS supplemental fonts. Render frame 1 with Blender Agent Studio at 3200 × 2000, cameras Stage then Keyboard, Cycles Metal, final denoising, 58 samples. Copy those renders into **assets/stage.png** and **assets/keys.png**.

Run **art/bake.py** on the saved scene to create **target/studio/bake.blend**. Render frames 1–5 in the same two cameras, at the same dimensions, 42 samples, into **target/studio/contact**. Keep Blender Agent Studio's output names, such as **camera-01_frame-000001.png**. Repack and rebuild.

```sh
./build.sh test --release --bin rhodium pack_light_maps -- --ignored
./build.sh
```

For the C5, run **art/c5.py** in Blender. Render Concert and Manual at 3200 × 2000, 48 samples, saving the results as **assets/c5.png** and **assets/c5-keys.png**. Run **art/bake.py** on the saved C5 to generate **target/studio/c5-bake.blend**. Render frames 1–5 at 25 samples in both cameras into **target/studio/c5-contact** and run the following commands.

```sh
./build.sh test --release --bin rhodium pack_grand_light_maps -- --ignored
./build.sh
```

For the lid, run **art/c5_lid.py** on the original C5 in a fresh background Blender process. Render **target/lid/layers.blend** to **target/lid/passes** with Blender Agent Studio, cameras Concert then Manual, frames 1–3, 3200 × 2000, Cycles Metal, 48 samples, final OpenImageDenoise and RGBA PNG. Keep the scene’s AgX Medium High Contrast look and −0.32 EV exposure. The six passes took about 75 seconds on an M3 with Blender 5.2.1 LTS. Run the script again on the original scene with FFmpeg on the path to pack **assets/c5-lid.rgb**.

```sh
blender --background --factory-startup --disable-autoexec --threads 2 'art/Yamaha C5.blend' --python-exit-code 1 --python art/c5_lid.py -- pack
./build.sh test --release --bin rhodium no_second_c5_prop -- --ignored
./build.sh test --release --bin rhodium film_c5_lid -- --ignored
```

The last command records 600 offscreen frames at 30 fps to **target/lid/orbit.mp4**. It uses the same OpenGL rendering path as the app and opens no audio device.
