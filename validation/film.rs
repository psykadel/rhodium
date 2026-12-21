//! Headless previews. Run each ignored test on its own.
//! The host takes its MIDI from the score. No audio device is opened.
use super::*;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[path = "score.rs"]
mod score;

fn stage_player(rate: f64) -> Player {
    let player = Player::new(rate);
    player.controls.touch.curve[0].store(3, Relaxed);
    player
}

#[test]
#[ignore = "measure host processing time without other tests competing for audio globals"]
fn studio_timing() {
    let take = score::performance();
    let strikes = take.0.iter().filter(|(_, data)| data[0] == 144).count();
    println!(
        "\nhz,frames,blocks,budget_us,p50_us,p99_us,p999_us,worst_us,over_budget,strikes,peak"
    );
    for hz in [44100, 48000, 96000, 192000, 32000] {
        let mut player = stage_player(hz as f64);
        let frames = hardware::preferred_frames(hz as f64) as usize;
        let mut audio = vec![0.; 2 * frames];
        let to_frame = |t: u64| (t as f64 * hz as f64 / score::RATE).round() as usize;
        let count = to_frame(score::frame(38.)).div_ceil(frames);
        let mut times = Vec::with_capacity(count);
        let mut notes = take.0.iter().copied().peekable();
        let mut peak = 0f32;
        for block in 0..count {
            // Simulate packets available at the start of the next callback.
            while let Some((_, bytes)) = notes.next_if(|&(t, _)| to_frame(t) <= block * frames) {
                MIDI.push(0, &bytes);
            }
            let start = Instant::now();
            player.render(&mut audio);
            times.push(start.elapsed().as_secs_f64() * 1e6);
            for &v in &audio {
                assert!(v.is_finite() && v.abs() <= 1.);
                peak = peak.max(v.abs());
            }
        }
        assert!(notes.next().is_none() && peak > 0.01);
        assert_eq!(player.controls.touch.count() as usize, strikes);
        assert!(player.controls.touch.snapshot(strikes as u32).is_some());
        assert!(HELD.iter().all(|key| !key.load(Relaxed)));
        assert_eq!(PEDAL.load(Relaxed), 0);
        times.sort_unstable_by(f64::total_cmp);
        let budget = 1e6 * frames as f64 / hz as f64;
        let late = times.iter().filter(|&&x| x > budget).count();
        println!(
            "{hz},{frames},{count},{budget:.1},{:.1},{:.1},{:.1},{:.1},{late},{strikes},{peak:.4}",
            times[count / 2],
            times[count * 99 / 100],
            times[count * 999 / 1000],
            times[count - 1]
        );
    }
}

#[test]
#[ignore = "requires the default stereo preview, a macOS OpenGL context and FFmpeg"]
fn studio_film() {
    let source = fs::read("target/studio-preview/lush-st.f32").unwrap();
    let samples = score::frame(38.) as usize;
    assert_eq!(source.len(), samples * 8);
    let mut notes = score::performance().0.into_iter().peekable();
    let mut player = stage_player(score::RATE);
    let mut rig = Rig::new(false);
    assert!(rig.wide.renderer.is_some() && rig.close.renderer.is_some());
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            &format!("{X}x{Y}"),
            "-r",
            "60",
            "-i",
            "-",
            "-i",
            "target/studio-preview/Rhodium-Lush.wav",
            "-vf",
            "scale=1920:1200:flags=lanczos:out_color_matrix=bt709",
            "-pix_fmt",
            "yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-c:v",
            "libx264",
            "-crf",
            "15",
            "-preset",
            "veryfast",
            "-threads",
            "4",
            "-c:a",
            "aac",
            "-b:a",
            "256k",
            "-movflags",
            "+faststart",
            "target/studio-preview/Rhodium-Lush.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut frames = encoder.stdin.take().unwrap();
    let mut at = 0;
    let mut block = [0f32; 128];
    let mut pixels = vec![0u8; X * Y * 4];
    let per_frame = score::RATE as usize / 60;
    for frame in 0..samples.div_ceil(per_frame) {
        let end = ((frame + 1) * per_frame).min(samples);
        while at < end {
            // Split callbacks exactly at the written sample, independent of wall time.
            while let Some((_, data)) = notes.next_if(|&(t, _)| t == at as u64) {
                MIDI.push(0, &data);
            }
            let next = notes.peek().map_or(samples, |&(t, _)| t as usize);
            let stop = next.min(end).min(at + 64);
            let audio = &mut block[..2 * (stop - at)];
            player.render(audio);
            let expected = source[8 * at..8 * stop].as_chunks::<4>().0;
            for (i, (s, bytes)) in audio.iter().zip(expected).enumerate() {
                assert_eq!(
                    s.to_le_bytes(),
                    *bytes,
                    "app output differs at frame {}",
                    at + i / 2
                );
            }
            at = stop;
        }
        rig.step(1. / 60.);
        for (p, x) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(rig.pixels()) {
            *p = x.to_le_bytes();
        }
        frames.write_all(&pixels).unwrap();
    }
    drop(frames);
    assert!(encoder.wait().unwrap().success());
    assert!(notes.next().is_none());
    assert!(HELD.iter().all(|key| !key.load(Relaxed)));
    assert_eq!(PEDAL.load(Relaxed), 0);
}
