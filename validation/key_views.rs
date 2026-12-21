//! Close inspection of played keys in the same renderer as the stage.
use super::*;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires macOS OpenGL and FFmpeg"]
fn inspect_key_travel() {
    const W: usize = 216;
    const H: usize = 250;
    let path = "target/key-views";
    fs::create_dir_all(path).unwrap();
    for grand in [false, true] {
        let name = if grand { "grand" } else { "stage" };
        let mut s = Stage::load(1, grand);
        s.renderer = Some(orbit::Orbit::new(&s).expect("OpenGL unavailable"));
        let rest = s.travel;
        let z = if grand { 0.743 } else { 0.729 };
        let poses = [
            [0., 0., 0.],
            [0., 0.5, 0.],
            [0., 1., 0.],
            [1., 1., 0.],
            [0., 1., 1.],
            [1., 0., 1.],
            [1., 1., 1.],
        ];
        for midi in [39, 63, 87] {
            let k = (midi - LOW) as usize;
            let centre = [s.parts[k].centre, -0.183, z];
            let cols = 5;
            let width = cols * W;
            let height = poses.len() * H;
            let mut sheet = vec![0u8; width * height * 4];
            for (row, pose) in poses.into_iter().enumerate() {
                s.travel = rest;
                s.travel[k - 1..=k + 1].copy_from_slice(&pose);
                s.compose();
                for (col, angle) in [-0.32, -0.0235, 0., 0.0235, 0.32].into_iter().enumerate() {
                    let mut view = s.cam.turn(angle);
                    for i in [0, 4] {
                        view.0[i + 3] = -(0..3).map(|j| view.0[i + j] * centre[j]).sum::<f32>();
                    }
                    view.0[12] *= 1.72;
                    s.view = view;
                    let frame = s.frame();
                    for y in 0..H {
                        let i = (Y / 2 - H / 2 + y) * X + X / 2 - W / 2;
                        let dest = 4 * ((row * H + y) * width + col * W);
                        for (p, val) in sheet[dest..dest + W * 4]
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(&frame[i..i + W])
                        {
                            p.copy_from_slice(&val.to_le_bytes());
                        }
                    }
                    assert!(s.renderer.is_some() && s.view == view);
                }
            }
            let mut child = Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "bgra",
                    "-s",
                    &format!("{width}x{height}"),
                    "-i",
                    "-",
                    "-frames:v",
                    "1",
                    &format!("{path}/{name}-{midi}.png"),
                ])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(&sheet).unwrap();
            assert!(child.wait().unwrap().success());
        }
    }
}

// Locate visible black surfaces from the moving triangles, independent of
// the material. Include only interiors so that a fractional white edge
// covered by the GPU's antialiasing doesn't count as a white patch.
fn visible_sharps(s: &Stage) -> Vec<(usize, usize)> {
    let mut ids = vec![STATIC; X * Y];
    let mut depth = vec![0.; X * Y];
    let mut candidates = Vec::new();
    for (i, p) in s.parts[..KEYS].iter().enumerate() {
        let sharp = black(LOW + i as u8);
        let vertices: Vec<_> = p
            .xyz
            .iter()
            .enumerate()
            .map(|(k, &pos)| {
                s.view.screen(if s.travel[i] == 0. {
                    pos
                } else {
                    s.cam.world(p.posed[k])
                })
            })
            .collect();
        raster(&vertices, &p.faces, |j, z, tri, weights| {
            if z <= depth[j] {
                return;
            }
            depth[j] = z;
            ids[j] = i as u8;
            // Stay in front of the fallboard on both instruments.
            if sharp
                && tri
                    .into_iter()
                    .zip(weights)
                    .map(|(k, w)| p.xyz[k][1] * w)
                    .sum::<f32>()
                    < -0.13 * z
            {
                candidates.push((j, i));
            }
        });
    }
    candidates.retain(|&(j, i)| {
        j > X
            && j + X + 1 < ids.len()
            && [
                j,
                j - 1,
                j + 1,
                j - X,
                j + X,
                j - X - 1,
                j - X + 1,
                j + X - 1,
                j + X + 1,
            ]
            .into_iter()
            .all(|k| ids[k] == i as u8)
    });
    candidates
}

fn check_sharps(gpu: bool) {
    let mut failed = 0;
    for grand in [false, true] {
        for camera in 0..=1 {
            let mut s = Stage::load(camera, grand);
            if gpu {
                s.renderer = Some(orbit::Orbit::new(&s).expect("OpenGL unavailable"));
            }
            let yaw = if camera == 1 {
                0.02356
            } else if grand {
                0.0576
            } else {
                0.08378
            };
            let mut tested = [0; KEYS];
            let mut count = 0;
            for (sharp, white) in [
                ([0.; 2], [0., 0.]),
                ([0.5; 2], [0., 0.]),
                ([1.; 2], [0., 0.]),
                ([1.; 2], [0., 1.]),
                ([1.; 2], [1., 0.]),
                ([1.; 2], [1., 1.]),
                ([0.25; 2], [0.7, 0.35]),
                ([0.75; 2], [0.35, 0.7]),
                ([0.; 2], [1., 1.]),
                ([0., 1.], [0., 1.]),
                ([1., 0.], [1., 0.]),
            ] {
                let mut ordinal = [0; 2];
                for (i, v) in s.travel[..KEYS].iter_mut().enumerate() {
                    let group = usize::from(black(LOW + i as u8));
                    *v = [white, sharp][group][ordinal[group] % 2];
                    ordinal[group] += 1;
                }
                s.compose();
                let angles = [-yaw, 0., yaw];
                for angle in if gpu { &angles[..] } else { &angles[1..2] } {
                    let view = s.cam.turn(*angle);
                    s.view = view;
                    let samples = visible_sharps(&s);
                    let frame = s.frame();
                    for (j, i) in samples {
                        tested[i] += 1;
                        if (frame[j] >> 8) & 255 > 180 {
                            count += 1;
                        }
                    }
                    assert!(view == s.view);
                }
            }
            println!(
                "grand {grand}, lens {camera}, {count} light pixels among {} samples",
                tested.iter().sum::<usize>()
            );
            for (i, &n) in tested.iter().enumerate() {
                assert_eq!(
                    n > 0,
                    black(LOW + i as u8),
                    "coverage at MIDI {}",
                    LOW + i as u8
                );
            }
            failed += count;
        }
    }
    assert_eq!(failed, 0, "white material on moving black keys");
}

#[test]
fn black_keys_keep_their_finish_in_software() {
    check_sharps(false);
}

#[test]
#[ignore = "requires macOS OpenGL"]
fn black_keys_keep_their_finish_in_orbit() {
    check_sharps(true);
}

#[test]
fn lowering_e_flat_uncovers_d_before_the_farther_black_key() {
    let mut stage = Stage::load(1, true);
    let d = (38 - LOW) as usize;
    stage.travel[d + 1] = 1.;
    stage.travel[d + 2] = 1.;
    stage.compose();
    let p = &stage.parts[d];
    let top = p.xyz.iter().map(|v| v[2]).fold(f32::NEG_INFINITY, f32::max);
    let mut covered = 0;
    // In the bass the lens looks across three keys. D must block C sharp
    // wherever lowering E flat reveals the top of D.
    raster(&p.uv, &p.faces, |j, z, tri, _| {
        if usize::from(stage.front[j]) == d + 1 && tri.iter().all(|&i| top - p.xyz[i][2] < 0.00001)
        {
            assert!(stage.depth[j] >= z);
            covered += 1;
        }
    });
    assert!(covered > 50);
}
