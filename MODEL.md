# From hammer to output jack

Rhodium plays all 88 notes of a Mark I Stage, A0 to C8. The shared E1–E7 range keeps the scale of the original 73-key model. Its main reference is [Jeff Learman’s 1977 Stage 73](https://github.com/sfzinstruments/jlearman.jRhodes3d#sampling-details). Those recordings have EQ and editing and were taken before the front controls. The [88-key layout](https://www.fenderrhodes.com/pianos/mark1a.html) and wiring guide the extension. The outer notes use estimated voicing.

The Rust engine calculates every strike and change in flux. Only the electrical signal reaches the output. **Dry** plays that signal directly. **Lush** adds stereo processing after the output jack. Neither path plays Rhodes samples, acoustic key noise or an amplifier and speaker simulation. The [sampled grand](validation/GRAND.md) has its own signal path.

## Action and damping

- **Touch.** MIDI velocity sets the speed at escapement. Optional CC88 supplies extra velocity bits. CC19 can adjust the launch acceleration. The [response curve](src/midi.rs) leaves velocities through 32 unchanged. A blend of powers relates key speed to hammer speed, with different leverage, minimum throw and endpoint response across the keyboard.
- **Impact.** The [factory setup](https://www.fenderrhodes.com/service-manuals/1979/ch4.html) guides strike position, escapement and [tip grades](https://www.fenderrhodes.com/service/hammer-tips.html). A 6–9 g effective hammer compresses the tip over an estimated 1.54 mm patch. Bulk elasticity, a Hertz force proportional to compression raised to the power 3/2, velocity loss and a relaxing spring determine the force. A damped internal mass represents the brief ring of the tip. In the bass its fitted frequency falls from 3.83 kHz at F1 to 2.50 kHz at B1 and 1.55 kHz at E2. Below F1 the model tapers the moving mass to half its F1 value at A0. This is an extrapolation. Harder blows engage more of the tip. The model scales its effective mass once at each strike, using the kinetic energy relative to a 2 m/s blow. The mass is bounded at twice that reference value. The reaction acts on the hammer and tine during contact. These are effective properties inferred from the electrical attack.
- **Repetition.** The hammer begins near contact because the player has already moved a physical key. A second blow meets the current position and velocity of the tine. A receding tine can outrun the hammer and meet it on its return. The solver accounts for partial steps at contact and release, permits compression only, and follows rebound for up to 40 ms.
- **Release.** A [leaf spring and felt](https://www.fenderrhodes.com/service/dampers.html) load the vibrating tine. A mixture of cubic and fifth-power stiffness models the way more felt engages as it compresses. Effective return times are 23–30 ms. Note-off velocity changes the initial return speed, with zero and 64 neutral. CC64 limits damper travel continuously and can catch a fading note. Full lift begins at 96.

## Matching a MIDI keyboard to the Rhodes

The [Rhodes service manual](https://www.fenderrhodes.com/service-manuals/1979/ch4.html) describes how hammer tips and escapement vary from bass to treble, and how a technician can regulate the action for a player. [Steve Woodyard’s notes](https://www.fenderrhodes.com/service/escapement.html) describe the effect on light and heavy strokes. Rhodium keeps that variation in the [hammer model](src/fork.rs). It can change the sound produced by a strike, while the keyboard itself determines the weight and travel under the fingers.

The softest recorded layer is assigned MIDI velocity 36. Below it, the action blends from a separate minimum launch speed into the fitted curve. This keeps a light bass touch quiet while retaining the force of harder strikes. The original recordings have level edits, so this part of the curve follows the instrument’s previous dynamic range.

**Automatically Adjust Feel** calibrates incoming Rhodes note-ons before manual Touch and hammer launch. The idea of matching corresponding dynamics on two actions follows [Fontana and colleagues, section 2.3](https://avanzini.di.unimi.it/downloads/publications/fontana_smc15.pdf#page=3). Rhodium estimates two points from playing instead of asking for a calibration exercise. Its medium and hard targets, around 80 and 119 on the modeled velocity scale, are voicing choices. The original Stage has no MIDI velocity scale.

The [estimator](src/mac/settings/feel.rs) looks at batches of at least 192 incoming strikes. It rejects narrow ranges, uniform repetitions and isolated outliers. The median and 98th percentile guide a smooth curve, with greater weight on the upper reach. Each batch can shift the two input points by at most 0.375 and 0.5 velocity units. Velocities through 32 and full force stay fixed. The controller profile stores only those two fitted points. Switching the feature off suspends learning and bypasses the fit. The next connection restores the last completed fit for that MIDI source. The grand, mouse and typing keyboard bypass this step.

## Tine, tone bar and harp

The [tapered steel tine](src/beam.rs) uses an Euler–Bernoulli beam with nominal modulus 200 GPa, density 7,850 kg/m³ and shaft diameter 1.59 mm. Two integration points distribute the tuning spring mass over its winding.

A Rayleigh–Ritz calculation integrates mass and stiffness over 256 sections in ten clamped-free basis functions. Cholesky reduction and Jacobi rotations yield the modes. The solver keeps bending modes up to 37 kHz. It projects each shape separately at the strike patch and pickup. [Cantarini and colleagues](https://doi.org/10.1121/10.0002002) provide independent measurements of the mounted fork.

A rotation in mass coordinates couples the tine and tone bar. The lowest seven notes omit this resonating bar. A second, slightly detuned bending plane permits sideways motion. Large excursions soften the restoring force. Linear loss, speed-dependent drag and loss proportional to squared deflection let a hard strike settle into a slower decay.

[The shared harp](src/harp.rs) has 26 effective resonances from 43.8 Hz to 5.21 kHz. Their frequencies, losses and spatial weights approximate peaks recurring across the recordings. Each hammer drives them through the same coefficients used to sense their motion at contact. They affect the pickup through a linearized flux gradient. Weak common velocity coupling transfers motion between free forks.

Recordings of middle and upper notes show low resonances below the fundamental. Their coupling grows quadratically along the harp, with spatial nodes for each pair of modes. The 225 and 506 Hz pair has a steeper rise towards the treble. The [voicing check](src/bin/voicing.rs) measures the level below the fork on B3 and higher in three overlapping windows from 20 to 300 ms. It includes any recording noise in that band.

Tuning, damping, hammer response and pickup geometry vary along the harp. The model interpolates between calibration points and applies small, fixed tolerances to unmeasured keys. Repeat strikes vary with the motion already present.

## Pickups and controls

Following [Pfeifle’s pickup analysis](https://dafx17.eca.ed.ac.uk/papers/DAFx17_paper_79.pdf#page=3), both bending planes affect flux. The field approximation uses a central ridge and two recessed shoulders on one pole. Bending shortens the axial reach of the tip. A weaker term represents the shaft in the wider field. The same analytic gradients give the magnetic forces on the tine.

The [88-key wiring diagram](https://cdn.shopify.com/s/files/1/0666/2821/files/Fender_Rhodes_Pickup_Wiring_Diagrams_REVC_5_APR18.jpg?1959047353935727946) shows two pickup strings. A0–B6 uses twelve pairs and seventeen triples. C7–C8 uses a triple, three pairs and four singles. Coils within each group are parallel. The groups connect in series with alternating polarity. The upper string feeds the common load through 4.7 nF.

The [pickup model](src/pickup.rs) includes currents circulating inside each group and the currents feeding the jack. [David Morrin’s 1973 Stage 88 measurements](https://sites.google.com/site/davidmorrinoldsite/home/trouble/trouble-keyboards/rhodes) imply 180 Ω and 73.2 mH per coil from the main lead. The split inductance and 510 Hz turnover of the [lossy core](https://www.gitec-forum-eng.de/wp-content/uploads/2022/08/Pickup-Wizard-V1.0-.pdf#page=5) are estimates.

The time derivative of flux drives the [passive circuit](src/jack.rs). A 50 kΩ reverse-taper Bass Boost control bridges a 47 nF capacitor. A 10 kΩ Volume pot feeds a high-impedance input. See [Stage control documentation](https://retrolinear.com/stage-piano-controls.html). The tapers and absolute output scale remain estimates.

## Lush

[J3PO’s 1973 Mark I performance](https://www.youtube.com/watch?v=-pnBR0Ec7yc) guided the sound. The recording identifies the effects chain. The controls below are original approximations of its character.

| Control | Initial setting | Signal processing |
| --- | ---: | --- |
| [Preamp](src/studio/preamp.rs) | 56% | Broad midrange lift, asymmetric saturation, a gentle treble shelf and a transformer with nonlinear magnetizing current |
| [Modulation](src/studio/vibe.rs) | 68% | Four unequal [optical phase stages](https://www.dafx.de/paper-archive/2019/DAFx2019_paper_31.pdf) per side, sweeping at 0.895 Hz with a 55 ms phase offset between the control signals |
| [Delay](src/studio/space.rs) | 36% | Filtered stereo repeats around 305 and 402 ms with gentle variation in delay time |
| [Reverb](src/studio/space.rs) | 48% | Sixteen feedback paths, frequency-dependent loss and two [scattering stages](https://arxiv.org/abs/1912.08888) |

The delay and reverb returns ease back during a strong chord. The control phase offset leaves the direct attack in place. Preset changes take 24 ms. Once Dry settles, each output channel is identical to the jack signal.

## Real-time rendering

The mechanics and magnetic feedback run at least 320,000 times per second. Live playback uses eight steps per frame at 44.1 kHz and seven at 48 kHz. The network takes two trapezoidal half-steps per mechanical step. A Blackman-windowed sinc filter follows the nonlinear pickup. Its delay is six output frames, about 0.136 ms at 44.1 kHz. A safety knee above 0.86 full scale limits extreme simultaneous attacks.

Four adjacent keys share a block of calculations. Each retains its own motion and articulation. At a fixed half pedal the solver reuses the unloaded pad positions once every arm in a block has stopped moving. The felt force still follows each tine at every step. The audio callback consumes timestamped events from fixed-capacity queues. Drawing, device discovery, file writes and memory allocation stay outside this loop.

The physical key trajectory, individual tip and felt properties, hysteresis, three-dimensional field maps, coil tolerances and full case vibration remain unmeasured. See [measurements and limits](validation/REGULATION.md) for recording comparisons, solver convergence and timing.
