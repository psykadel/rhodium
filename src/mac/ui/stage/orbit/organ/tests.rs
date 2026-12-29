use super::*;

#[test]
fn keys_stops_and_tabs_are_reachable_after_resizing() {
    let mut rig = ConsoleRig::new();
    for (time, xray, w, h) in [
        (0., false, W, H),
        (10., false, 784., 280.),
        (30., false, 784., 280.),
        (10., true, 784., 280.),
        (30., true, 784., 490.),
        (0., true, W, H),
    ] {
        rig.tracking.time = time;
        let b = rect(0., 0., w, h);
        rig.layout(b, xray, Panel::default(), Motion::default());
        rig.step(0.05, Panel::default(), Motion::default(), xray, true);
        let (o, z) = rig.fit(b);
        let pointer = |p: Point| {
            let at = pt(o.x + z * p.x, o.y + z * p.y);
            assert!((0. ..w).contains(&at.x) && (55. ..h).contains(&at.y));
            rig.to_stage(at, b)
        };
        for id in 1..STOPS {
            let (manual, n) = key(id);
            assert_eq!(key_id(manual, n), id);
            let p = rig.key_front(manual, n);
            assert!(
                matches!(rig.pick(pointer(p)),Some(Hit::Key(i,k)) if (i,k)==(manual,n)),
                "missed manual {manual}, key {n}, X-ray {xray}"
            );
        }
        for id in STOPS..COVER {
            let part = &rig.model.parts[id];
            let coords = &rig.model.posed[part.points.clone()];
            let mut center = coords
                .iter()
                .fold([0.; 3], |sum, v| add(sum, v.xyz, 1. / coords.len() as f32));
            if id < TABS {
                // Aim at the grip. The rod can be hidden inside the case.
                center = add([center[0], 0.098, 0.887], part.slide, part.value);
            }
            let p = rig.lens.project(center);
            assert_eq!(
                rig.picked_id(pointer(p)),
                Some(id),
                "missed part {id}, X-ray {xray}"
            );
        }
    }
}

#[test]
fn orbit_moves_the_projection_and_a_depressed_key_stays_pickable() {
    let mut rig = ConsoleRig::new();
    let p = Panel::default();
    let n = 60;
    let id = key_id(0, n);
    let m = Motion {
        held: [1 << (n - LOW), 0, 0],
        last: (0, n),
        ..Default::default()
    };
    let before = rig.key_front(0, n);
    rig.step(0.05, p, m, false, true);
    let down = rig.key_front(0, n);
    assert!(down.y > before.y + 2.);
    rig.orbit(-158., 48.);
    let after = rig.key_front(0, n);
    assert!((after.x - down.x).hypot(after.y - down.y) > 20.);
    assert_eq!(rig.picked_id(after), Some(id));
    let locked = rig.lens.camera;
    rig.step(0.05, p, Motion::default(), false, false);
    assert!(locked == rig.lens.camera);
    assert_eq!(rig.model.parts[id].value, 0.);
    rig.toggle();
    rig.step(0.05, p, m, false, false);
    assert!(locked != rig.lens.camera);
}

#[test]
fn open_cabinet_exposes_separate_audio_driven_rotors() {
    let mut rig = ConsoleRig::new();
    let m = Motion {
        rotors: [(0.14, 220.), (0.51, 110.)],
        shaft: 0.43,
        scanner: 0.67,
        ..Default::default()
    };
    let covered = rig.views();
    assert_eq!(covered[0].1.end, rig.model.parts[COVER].indices.end);
    assert!(covered[1].1.is_empty());
    rig.step(0.05, Panel::default(), m, true, false);
    let open = rig.views();
    assert_eq!(open[0].1.end, rig.model.parts[COVER].indices.start);
    assert_eq!(open[1].1.start, rig.model.parts[COVER].indices.end);
    for (part, turn) in [
        (COVER + 1, 0.14),
        (COVER + 2, 0.51),
        (GENERATOR, 0.43),
        (SCAN + 1, 0.67),
    ] {
        let joint = &rig.model.parts[part];
        assert_eq!(joint.value, turn);
        assert!(joint
            .points
            .clone()
            .any(|k| rig.model.rest[k].xyz != rig.model.posed[k].xyz));
    }
}

#[test]
fn close_up_stays_on_the_hands_through_a_walking_bass() {
    let mut rig = ConsoleRig::new();
    for frame in 0..240 {
        let m = Motion {
            held: [
                1 << (66 - LOW),
                1 << (56 - LOW),
                u128::from(frame % 30 < 14) << (36 - LOW),
            ],
            ..Default::default()
        };
        rig.step(1. / 60., Panel::default(), m, false, false);
    }
    assert!(rig.tracking.close.value > 0.98);
    assert_eq!(rig.tracking.bass.value, 0.);
    for manual in 0..2 {
        let point = rig.key_front(manual, if manual == 0 { 66 } else { 56 });
        assert!((100. ..W - 100.).contains(&point.x));
        assert!((100. ..H - 100.).contains(&point.y));
    }
    // Even a short solo pedal phrase can bring the full clavier into view.
    for _ in 0..180 {
        rig.step(
            1. / 60.,
            Panel::default(),
            Motion {
                held: [0, 0, 1 << (36 - LOW)],
                ..Default::default()
            },
            false,
            false,
        );
    }
    assert!(rig.tracking.bass.value > 0.95);
}

#[test]
fn inspecting_the_case_keeps_the_pedalboard_and_cabinet_in_frame() {
    let mut rig = ConsoleRig::new();
    for (dx, dy) in [(-200., -15.), (130., 140.), (250., -145.), (-520., 18.)] {
        rig.orbit(dx, dy);
        for vertex in &rig.model.posed[rig.model.parts[0].points.clone()] {
            let p = rig.lens.project(vertex.xyz);
            assert!((0. ..W).contains(&p.x) && (0. ..H).contains(&p.y));
        }
    }
}

#[test]
fn without_a_gpu_the_same_mesh_and_camera_still_draw() {
    let mut rig = ConsoleRig::new();
    rig.gpu = None;
    let motion = Motion {
        last: (0, 60),
        ..Default::default()
    };
    rig.step(0.05, Panel::default(), motion, false, true);
    let before = rig.frame().to_vec();
    assert!(before.iter().filter(|&&v| v != 0xff000000).count() > before.len() / 6);
    assert_eq!(rig.frame(), before);
    rig.orbit(-100., 20.);
    assert!(rig.frame() != before);
    let mut m = motion;
    m.speed = 1.;
    m.held[0] = 1 << (60 - LOW);
    rig.step(0.05, Panel::lush(), m, true, true);
    let open = rig.frame().to_vec();
    let p = rig.key_front(0, 60);
    let sample = open[p.y as usize * software::W + p.x as usize];
    assert!((sample >> 16) & 255 > sample & 255);
    m.rotors[0].0 = 0.25;
    rig.step(0.05, Panel::lush(), m, true, true);
    assert!(rig.frame() != open);
}

#[test]
fn camera_and_cutaway_follow_the_extremes_of_both_manuals() {
    let mut rig = ConsoleRig::new();
    for manual in 0..=2 {
        for n in [LOW, 24, 35, 96, HIGH] {
            let mut motion = Motion {
                last: (manual, n),
                ..Default::default()
            };
            motion.held[manual] = 1 << (n - LOW);
            for _ in 0..100 {
                rig.step(0.033, Panel::lush(), motion, false, false);
            }
            let id = key_id(manual, n);
            assert_eq!(rig.model.parts[id].value, 1.);
            for xray in [false, true] {
                for (w, h) in [(784., 280.), (W, H), (1600., 730.)] {
                    let bounds = rect(0., 0., w, h);
                    rig.layout(bounds, xray, Panel::lush(), motion);
                    assert_eq!(rig.model.parts[id].lit.abs(), f32::from(xray));
                    let (o, z) = rig.fit(bounds);
                    let point = rig.key_front(manual, n);
                    let at = pt(o.x + point.x * z, o.y + point.y * z);
                    assert!(
                        (0. ..w).contains(&at.x) && (55. ..h).contains(&at.y),
                        "lost {manual}/{n} in {w}×{h}"
                    );
                    assert_eq!(rig.picked_id(rig.to_stage(at, bounds)), Some(id));
                }
            }
        }
    }
}

#[test]
fn picking_bounds_follow_the_moving_hardware() {
    let mut model = Model::read();
    for id in 1..GENERATOR {
        model.pose(id, 0.73, 0.);
        let part = &model.parts[id];
        let chunks = model.indices[part.indices.clone()].chunks(PICK_BATCH);
        assert_eq!(chunks.len(), part.batches.len());
        for (triangles, bounds) in chunks.zip(&part.batches) {
            for i in [0, triangles.len() / 2, triangles.len() - 1] {
                let target = model.posed[triangles[i] as usize].xyz;
                for eye in [[-1., -2., 1.], add(target, [0., -1., 0.], 1.)] {
                    let (origin, ray) = part.rest_ray(eye, add(target, eye, -1.));
                    assert!(bounds.intersects(origin, ray, 1.), "lost part {id}");
                }
            }
        }
    }
}

#[test]
fn illuminated_pickups_follow_the_wiring_before_pedal_display_foldback() {
    let mut rig = ConsoleRig::new();
    let mut p = Panel::dry();
    let mut m = Motion {
        speed: 1.,
        ..Default::default()
    };
    for manual in 0..3 {
        let start = match manual {
            0 => 9,  // Swell B
            1 => 20, // Great A sharp
            _ => 18,
        };
        let count = if manual == 2 { 2 } else { 9 };
        for bar in 0..count {
            for i in 0..count {
                p.set(start + i, if i == bar { 8 } else { 0 });
            }
            for n in LOW..=HIGH {
                m.held = [0; 3];
                m.held[manual] = 1 << (n - LOW);
                rig.step(0.05, p, m, true, true);
                let offset = if manual == 2 { 2 * bar } else { bar };
                let source = wheel(manual, n, offset);
                let id = pickup(source);
                assert!(id < WHEELS);
                let divisor = if source == id {
                    1.
                } else if manual == 2 && bar == 0 && n < 24 {
                    4.
                } else {
                    2.
                };
                assert_eq!(
                    rhodium::organ::frequency(id),
                    divisor * rhodium::organ::frequency(source)
                );
                for (i, joint) in rig.model.parts[PICKUPS..GENERATOR].iter().enumerate() {
                    assert_eq!(joint.lit.abs(), f32::from(i == id), "{manual}/{n}/{bar}");
                }
            }
        }
    }
}

#[test]
fn shared_pickups_survive_release_and_percussion_only_lights_its_harmonic() {
    let mut rig = ConsoleRig::new();
    let mut m = Motion {
        speed: 1.,
        held: [1 << (60 - LOW), 1 << (60 - LOW), 0],
        ..Default::default()
    };
    let mut p = Panel::dry();
    let lit = |rig: &ConsoleRig, bar| rig.model.parts[PICKUPS + pickup(wheel(0, 60, bar))].lit;
    rig.light_pickups(p, &m);
    assert_eq!(lit(&rig, 2), 1.);
    m.held[0] = 0;
    rig.light_pickups(p, &m);
    assert_eq!(lit(&rig, 2), -1.);
    m.held.swap(0, 1);
    p.set(PERC, 1);
    p.set(THIRD, 1);
    m.percussion = 0.66;
    rig.light_pickups(p, &m);
    assert_eq!(lit(&rig, 4), 0.66);
    p.set(THIRD, 0);
    rig.light_pickups(p, &m);
    assert_eq!(lit(&rig, 4), 0.);
    assert_eq!(lit(&rig, 3), 0.66);
    m.held = [0; 3];
    rig.light_pickups(p, &m);
    assert!(rig.model.parts[PICKUPS..GENERATOR]
        .iter()
        .all(|p| p.lit == 0.));
}

#[test]
fn the_magnified_rim_tracks_the_pitch_and_turns_past_the_pole() {
    let mut rig = ConsoleRig::new();
    let mut motion = Motion::default();
    for (octave, count) in [2, 4, 8, 16, 32, 64, 128, 192].into_iter().enumerate() {
        motion.last = (0, 24 + octave as u8 * 12);
        motion.shaft = 0.;
        rig.step(0.033, Panel::lush(), motion, true, true);
        let (teeth, crest, pole) = rig.air_gap();
        assert_eq!(teeth, count);
        assert_eq!(
            rig.views()[2].1,
            rig.model.parts[GENERATOR + octave].indices
        );
        motion.shaft = 0.5 / count as f32;
        rig.step(0.033, Panel::lush(), motion, true, true);
        let (_, valley, fixed) = rig.air_gap();
        assert!(valley.x < crest.x && crest.x < pole.x);
        assert_eq!(pole.x, fixed.x);
    }
}

#[test]
fn the_treble_and_bass_trails_follow_opposite_turns() {
    let mut rig = ConsoleRig::new();
    rig.step(0.05, Panel::lush(), Motion::default(), true, true);
    for i in 0..2 {
        let (front, facing) = rig.speaker(i, 0.);
        let (behind, away) = rig.speaker(i, 0.5);
        assert!(facing > 0.9 && away < -0.9);
        assert!(front.y > behind.y);
        assert_eq!(rig.speaker(i, 0.1).0.x < front.x, i == 0);
    }
}

#[test]
fn the_scanner_and_a_playing_key_do_not_resend_the_case() {
    let mut model = Model::read();
    let key = key_id(0, 60);
    model.pose(key, 1., 1.);
    model.pose(PICKUPS + 36, 0., 1.);
    model.pose(SCAN + 1, 0.5, 0.);
    let mut uploads = Vec::new();
    model.changes(|span| uploads.push(span));
    assert_eq!(
        uploads,
        [key, PICKUPS + 36, SCAN + 1].map(|id| model.parts[id].points.clone())
    );
    model.dirty.fill(false);
    model.pose(key, 1., 1.);
    model.changes(|_| panic!("unchanged pose uploaded"));
}

#[test]
fn the_manual_close_up_fills_short_windows_and_still_hits_the_outer_keys() {
    let mut rig = ConsoleRig::new();
    let panel = Panel::lush();
    let m = Motion {
        held: [1 << (62 - LOW), 1 << (53 - LOW), 0],
        last: (0, 62),
        ..Default::default()
    };
    for _ in 0..120 {
        rig.step(1. / 30., panel, m, false, false);
    }
    let small = rect(0., 0., 784., 280.);
    // Return directly from the narrow X-ray layout on the same display tick.
    rig.layout(small, true, panel, m);
    rig.layout(small, false, panel, m);
    let (o, z) = rig.fit(small);
    assert!(o.x.abs() < 0.01 && o.y <= 0.);
    for manual in 0..=1 {
        for n in [LOW, 62, HIGH] {
            let p = rig.key_front(manual, n);
            let at = pt(o.x + z * p.x, o.y + z * p.y);
            assert!((0. ..784.).contains(&at.x) && (55. ..280.).contains(&at.y));
            assert_eq!(
                rig.picked_id(rig.to_stage(at, small)),
                Some(key_id(manual, n))
            );
        }
    }
    rig.layout(rect(0., 0., W, H), false, panel, m);
    assert_eq!(rig.tracking.overscan, 0.);
}

#[test]
fn cropped_camera_keeps_the_visible_rows_and_redraws_when_more_are_exposed() {
    let mut rig = ConsoleRig::new();
    let p = Panel::lush();
    let m = Motion::default();
    rig.tracking.close.value = 1.;
    for xray in [true, false] {
        let short = rect(0., 0., 784., 280.);
        rig.layout(short, xray, p, m);
        let (o, z) = rig.fit(short);
        let top = o.y + H * z * rig.rows.start as f64 / HEIGHT as f64;
        let bottom = o.y + H * z * rig.rows.end as f64 / HEIGHT as f64;
        assert!(top <= 0. && bottom >= short.s.h);
        assert!(rig.rows.len() < HEIGHT * 2 / 3);
        rig.last_frame = Some((rig.lens.camera, rig.xray));
        rig.layout(short, xray, p, m);
        assert!(rig.last_frame.is_some());
        rig.layout(rect(0., 0., W, H), xray, p, m);
        assert_eq!(rig.rows, 0..HEIGHT);
        assert!(rig.last_frame.is_none());
    }
}
