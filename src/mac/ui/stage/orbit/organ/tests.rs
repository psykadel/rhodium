use super::*;

#[test]
fn keys_stops_and_tabs_are_reachable_through_both_lenses() {
    let mut rig = ConsoleRig::new();
    for xray in [false, true] {
        rig.step(0.05, Panel::default(), Motion::default(), xray, true);
        for id in 1..STOPS {
            let (manual, n) = key(id);
            assert_eq!(key_id(manual, n), id);
            let p = rig.key_front(manual, n);
            assert!((0. ..W).contains(&p.x) && (0. ..H).contains(&p.y));
            assert!(
                matches!(rig.pick(p),Some(Hit::Key(i,k)) if (i,k)==(manual,n)),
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
            assert_eq!(rig.picked_id(p), Some(id), "missed part {id}, X-ray {xray}");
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
        held: [1 << (n - 36), 0, 0],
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
        (223, 0.14),
        (224, 0.51),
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
            held: [1 << 30, 1 << 20, u64::from(frame % 30 < 14)],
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
                held: [0, 0, 1],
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
    assert!(before.iter().filter(|&&v| v != 0xff000000).count() > WIDTH * HEIGHT / 6);
    assert_eq!(rig.frame(), before);
    rig.orbit(-100., 20.);
    assert!(rig.frame() != before);
}
