//! Reproducible C5 support inspection using the live OpenGL renderer.
//! Sweep the normal camera range at an accelerated rate, then magnify the
//! same geometry by changing the lens. No audio, screen capture or MIDI.
use super::*;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn shot(stage: &Stage, seconds: f32) -> Camera {
    let mut director = Director::new();
    let close = stage.camera == 1;
    director.time = if close {
        (seconds - 16.) * 5. + 30.
    } else {
        seconds * 3.
    };
    let mut v = director.frame(stage);
    let push = ease((seconds - 2.) / 3.);
    let detail = ease((seconds - 10.) / 2.);
    let (target, amount, zoom) = if close {
        ([0.628, 0.383, 1.064], 1., 3.0)
    } else {
        (
            [0.5032 + 0.052 * detail, 0.3785, 1.3381 - 0.112 * detail],
            push,
            0.50 + 1.43 * push + 1.78 * detail,
        )
    };
    // Off-axis zoom keeps the camera centre and all occlusion relationships
    // identical to the live arc, even when the detail fills the frame.
    let [x, y, _] = v.screen(target);
    for j in 0..4 {
        let s = amount * v.0[8 + j] / (X as f32 * v.0[12]);
        v.0[j] += (x - X as f32 * 0.5) * s;
        v.0[4 + j] -= (y - Y as f32 * 0.5) * s;
    }
    v.0[12] *= zoom;
    v
}

#[test]
#[ignore = "requires macOS OpenGL and FFmpeg"]
fn film_c5_lid() {
    let directory = "target/lid";
    std::fs::create_dir_all(directory).unwrap();
    let file = format!("{directory}/orbit.mp4");
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            "1600x1600",
            "-framerate",
            "30",
            "-i",
            "-",
            "-an",
            "-vf",
            "scale=940:940:flags=lanczos",
            "-c:v",
            "libx264",
            "-threads",
            "3",
            "-preset",
            "veryfast",
            "-crf",
            "11",
            "-pix_fmt",
            "yuv444p",
            &file,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin =
        std::io::BufWriter::with_capacity(1600 * 1600 * 4, encoder.stdin.take().unwrap());
    for (lens, frames) in [(0, 0..480), (1, 480..600)] {
        let mut stage = Stage::load(lens, true);
        stage.renderer = Some(orbit::Orbit::new(&stage).expect("OpenGL unavailable"));
        for frame in frames {
            let view = shot(&stage, frame as f32 / 30.);
            stage.view = view;
            let pixels = stage.frame();
            for y in (Y / 2 - 800)..(Y / 2 + 800) {
                let at = y * X + X / 2 - 800;
                let row = &pixels[at..at + 1600];
                let bytes =
                    unsafe { std::slice::from_raw_parts(row.as_ptr().cast::<u8>(), 1600 * 4) };
                stdin.write_all(bytes).unwrap();
            }
            assert!(stage.view == view);
        }
    }
    drop(stdin);
    assert!(encoder.wait().unwrap().success());
}

#[test]
fn c5_lid_projections_match_the_static_meshes() {
    for camera in 0..2 {
        let stage = Stage::load(camera, true);
        let maps = lid::prepare(&stage);
        // One mesh per baked origin, independent of Blender's export order.
        let mut reader = Reader(&C5[4 + 2 * 13 * 4..]);
        let mut count = [0; 2];
        for i in 0..reader.int() {
            let part = Part::read(&mut reader, &stage.cam);
            for (k, prop) in maps.props.iter().enumerate() {
                if part.origin == prop.origin {
                    assert!(i >= GRAND_PARTS);
                    count[k] += 1;
                }
            }
        }
        assert_eq!(count, [1, 1]);
        let [x, y] = maps.background.at;
        let [w, h] = maps.background.size;
        for row in y..y + h {
            assert!(stage.front[row * X + x..row * X + x + w]
                .iter()
                .all(|&part| part == STATIC));
        }
        for map in stage.parts.iter().filter_map(|p| p.ebony.as_ref()) {
            assert!(map.dest[0] >= lid::COLUMNS);
        }
    }
}

#[test]
#[ignore = "requires macOS OpenGL"]
fn no_second_c5_prop_across_the_idle_arc() {
    let mut stage = Stage::load(0, true);
    let centre = lid::prepare(&stage).props[0].origin;
    let foot = [0.682, 0.385, 0.921];
    stage.renderer = Some(orbit::Orbit::new(&stage).expect("OpenGL unavailable"));
    let mut d = Director::new();
    for second in 0..144 {
        d.time = second as f32;
        let view = d.frame(&stage);
        stage.view = view;
        // Exercise partial texture uploads as well as a full refresh.
        stage.travel[39] = if second % 2 == 0 { 1. } else { 0. };
        stage.compose();
        if second % 12 == 0 {
            stage
                .renderer
                .as_mut()
                .unwrap()
                .changed(&[(0, 0.), (X * Y - 1, 0.)]);
        }
        let frame = stage.frame();
        // The upper shaft has a bright studio highlight. A second highlight
        // on the much darker lid, displaced from the shaft, is a ghost.
        for pos in 20..60 {
            let point =
                std::array::from_fn(|i| centre[i] + (centre[i] - foot[i]) * pos as f32 * 0.01);
            let [x, y, _] = view.screen(point);
            let at = y as usize * X + x as usize;
            let bright = |pixel: &u32| (*pixel >> 8) & 255 > 124;
            assert!(
                frame[at - 12..=at + 12].iter().any(bright),
                "missing support at {second}, {pos}"
            );
            assert!(
                !frame[at - 108..at - 15]
                    .iter()
                    .chain(&frame[at + 16..=at + 108])
                    .any(bright),
                "duplicate at {second}, {pos}"
            );
        }
        assert!(stage.view == view);
    }
}
