# Stage 88

The current scene shares its 88-key outline with the grand. Both models end at a full-width C8. See the [scene report](final_report.md) for dimensions, lighting passes and verification.

## Earlier Stage 73 study

The goal is a black, full-screen, three-quarter playing view plus an editable exterior asset. Keep the audio engine unchanged. The app renders articulated meshes with baked Cycles lighting at the authored angle. The first camera shows the legs and pedal. Keep the keys readable.

Reference [1977 instrument](https://www.ebay.com/itm/317840851123) shows a softly arched ABS hood, off-center silver script to the right, a central raised badge, bright fluted aluminum rail, left inset two-knob plate, red felt, dark cheeks, cream keys, rounded black case, corner protectors and splayed chrome legs. The camera is high enough to see the keys. Estimated outer width 1.17 m, height 0.88 m and depth 0.57 m, 43 white keys across 1.015 m. Include all four feet, braces, pedal and rod. Build visible external hardware, including rear details. The inside of the closed lid is outside the view.

Review overall proportions, highlights against pure black, labels and finish at key distance, resting and depressed parts, linkage anchors and live visual responsiveness. Preserve source, separate moving assemblies, native scene, playback assets, preview, integration and numerical checks. No arbitrary polygon target.

The first layout clipped a front foot and the large grazing light bleached the black hood. Reframing, a lower lamp and reflection cards recovered the silhouette and gave the chrome tubes continuous highlights. Checked the Stage, Keyboard, Plaque and Rear renders in target/studio/detail-view. The rear needs more clearance at the feet, and the pot numbers need to sweep upward around the knob. The next build changes the hood lighting, corners, lettering and vinyl finish.

The final pass moved the rear camera back, corrected the number sweep, shaped the protective corners and adjusted surface relief. The default view fits all four feet and the pedal. The keyboard view frames all 73 keys. The source scene is saved at rest. Frames 6 and 24 hold an E major ninth voicing. Frame 30 returns to rest.

The first app prototype darkened depressed keys uniformly. Comparing it to the same chord in Cycles showed too much dimming and a thin outline at the former key edge. Separate contact passes for alternating natural keys and the accidentals now light the changing surfaces. A small margin carries changes in indirect light across the former edge. The final model, moving parts and native full-screen build passed the checks described in [the report](final_report.md).
