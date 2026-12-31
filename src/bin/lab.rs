use rhodium::*;
use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    time::Instant,
};
#[path = "../../validation/jump.rs"]
mod brass;
#[path = "../../validation/hammond.rs"]
mod hammond;
#[path = "../../validation/score.rs"]
mod score;
#[path = "lab/touch.rs"]
mod touch;

const SR: usize = 44100;
fn record(path: &str, data: &[f32]) {
    let mut w = BufWriter::new(File::create(path).unwrap());
    for f in data {
        w.write_all(&f.to_le_bytes()).unwrap();
    }
}
fn takes(q: Quality) {
    let path = format!("target/{q:?}");
    fs::create_dir_all(&path).unwrap();
    let mut p = Instrument::new(SR as f64, q);
    for (key, name) in [
        (29, "F1"),
        (35, "B1"),
        (40, "E2"),
        (45, "A2"),
        (50, "D3"),
        (55, "G3"),
        (59, "B3"),
        (62, "D4"),
        (65, "F4"),
        (71, "B4"),
        (76, "E5"),
        (81, "A5"),
        (86, "D6"),
        (91, "G6"),
        (96, "C7"),
    ] {
        for (i, vel) in [120., 100., 80., 59., 36.].iter().enumerate() {
            if (key >= 71 && i == 2) || (key >= 81 && i == 0) {
                continue;
            }
            p.panic();
            p.strike(key, vel / 127., 0.);
            let data: Vec<_> = (0..SR * 3).map(|_| p.sample()).collect();
            record(&format!("{path}/A_{key:03}__{name}_{}.raw", i + 1), &data);
        }
    }
}
fn bench() {
    for os in [4, 8, 10, 12, 16] {
        println!("{os}x");
        timing(os);
    }
}
fn timing(os: usize) {
    let mut p = Instrument::solver(SR as f64, os, true);
    for n in [1, 10, KEYS as u8] {
        p.panic();
        let mut times = Vec::new();
        let mut peak = 0f32;
        let mut clips = 0;
        for block in 0..1600 {
            let t = Instant::now();
            if block == 0 || block == 600 {
                for i in 0..n {
                    p.strike(LOW + i, 0.85, 0.);
                }
            }
            if block == 150 && n == KEYS as u8 {
                p.sustain(1.);
            }
            if block == 1200 {
                p.all_off();
                p.sustain(0.);
            }
            for _ in 0..64 {
                let x = p.sample();
                peak = peak.max(x.abs());
                if x.abs() == 1. {
                    clips += 1;
                }
            }
            times.push(t.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        println!("{n} notes median {:.1} p99 {:.1} max {:.1} us over budget {} peak {peak} clips {clips}",times[800],times[1584],times[1599],times.iter().filter(|&&t|t>64e6/SR as f64).count());
    }
}
fn main() {
    match env::args().nth(1).as_deref() {
        Some("demo") => demo(),
        Some("touch") => {
            if let Err(error) = touch::report(env::args_os().nth(2)) {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        Some("live") => live(),
        Some("hammond") => hammond::report(),
        Some("jump") => brass::report(),
        Some("compare") => compare(env::args().nth(2)),
        Some("sweep") => sweep(),
        Some("takes") => takes(Quality::Live),
        _ => bench(),
    }
}

/// Unpaced callback costs, including the MIDI decoder and stereo effects.
/// The device and OS scheduling are outside the measurement.
fn live() {
    use midi::{touch, Decoder, Event, Queue};
    use studio::{Studio, LUSH};
    let arg = |i, default| {
        env::args()
            .nth(i)
            .map_or(default, |s| s.parse::<usize>().unwrap())
    };
    let rate = arg(2, 48000);
    let frames = arg(3, 64);
    assert!((32000..=192000).contains(&rate) && (1..=4096).contains(&frames));
    let at_rate = |t: u64| (t as f64 * rate as f64 / score::RATE).round() as usize;
    let passage = env::args().nth(4).is_some_and(|v| v == "score");
    let count = if passage {
        at_rate(score::frame(38.)).div_ceil(frames)
    } else {
        let seconds = arg(4, 5);
        assert!((1..=600).contains(&seconds));
        rate * seconds / frames
    };
    let budget = 1e6 * frames as f64 / rate as f64;
    let mut buffer = vec![[0f32; 2]; frames];
    let chord = [36, 51, 54, 60, 65, 70, 74];
    let all: Vec<_> = (LOW..=HIGH).collect();
    println!("case,hz,frames,blocks,budget_us,p50_us,p99_us,worst_us,p99_percent,over_budget,peak");
    let cases = [
        ("idle", &chord[..0], 0),
        ("solo", &chord[3..4], 0),
        ("chord", &chord[..], 0),
        ("half", &chord[..], 48),
        ("sustain", &chord[..], 127),
        ("all", &all[..], 127),
        ("repeat", &all[..], 127),
    ];
    let performance = [("score", &chord[..0], 0)];
    let runs = if passage {
        &performance[..]
    } else {
        &cases[..]
    };
    for &(name, notes, pedal) in runs {
        let start = Instant::now();
        let mut piano = Instrument::new(rate as f64, Quality::Live);
        if passage {
            eprintln!(
                "Rhodes setup took {:.3} ms",
                start.elapsed().as_secs_f64() * 1e3
            );
        }
        let mut studio = Studio::new(rate as f64, LUSH);
        let queue = Queue::new();
        let mut decoder = Decoder::default();
        let mut times = Vec::with_capacity(count);
        let mut peak = 0f32;
        let mut strikes = 0u32;
        if passage {
            // Use the preview's exact MIDI timing, including events within
            // a buffer. Keep score construction outside the timed blocks.
            for (time, bytes) in score::performance().0 {
                strikes += u32::from(bytes[0] == 144);
                queue.push(at_rate(time) as u64, &bytes);
            }
            assert!(!queue.overflow.load(std::sync::atomic::Ordering::Relaxed));
        } else {
            queue.push(0, &[176, 64, pedal]);
        }
        for block in 0..count {
            let frame = block * frames;
            // Four synchronized attacks per second in the stress case.
            if block == 0 || (name == "repeat" && frame % (rate / 4) < frames) {
                for &key in notes {
                    if block != 0 {
                        queue.push(frame as u64, &[128, key, 64]);
                    }
                    queue.push(frame as u64, &[144, key, 92]);
                }
            }
            let start = Instant::now();
            for (i, lr) in buffer.iter_mut().enumerate() {
                queue.events((frame + i) as u64, &mut decoder, |event| {
                    match event {
                        Event::Note(k, v, a) if v > 0. => Event::Note(k, touch(v, 3), a),
                        _ => event,
                    }
                    .apply(&mut piano);
                });
                *lr = studio.process(piano.sample());
            }
            times.push(start.elapsed().as_secs_f64() * 1e6);
            for &x in std::hint::black_box(&buffer).as_flattened() {
                assert!(x.is_finite() && x.abs() <= 1.);
                peak = peak.max(x.abs());
            }
        }
        if passage {
            assert!(peak > 0.01 && decoder.pedal == 0);
            let played = (0..KEYS).map(|i| {
                let (held, stamp) = piano.key_motion(i);
                assert!(!held);
                stamp >> 7
            });
            assert_eq!(played.sum::<u32>(), strikes);
        }
        times.sort_by(f64::total_cmp);
        let p99 = times[count * 99 / 100];
        let late = times.iter().filter(|&&t| t > budget).count();
        println!(
            "{name},{rate},{frames},{count},{budget:.1},{:.1},{p99:.1},{:.1},{:.2},{late},{peak:.4}",
            times[count / 2], times[count - 1], 100. * p99 / budget
        );
    }
}

fn sweep() {
    let mut p = Instrument::new(SR as f64, Quality::Live);
    for key in LOW..=HIGH {
        let mut last = -200.;
        let mut changes = 0;
        print!("{key}");
        for vel in [1, 20, 36, 50, 59, 70, 80, 90, 100, 110, 120, 127] {
            p.panic();
            p.strike(key, vel as f64 / 127., 0.);
            let mut power = 0.;
            for i in 0..8820 {
                let x = p.sample() as f64;
                if i > 500 {
                    power += x * x;
                }
            }
            let level = 10. * (power / 8319.).log10();
            if level < last - 0.8 {
                changes += 1;
            }
            last = level;
            print!(" {level:4.0}");
        }
        if changes > 0 {
            print!(" *");
        }
        println!();
    }
}

fn exercise(key: u8, strength: f64, quality: Quality) -> Vec<f32> {
    let mut p = Instrument::new(SR as f64, quality);
    let mut out = Vec::with_capacity(SR * 7 / 10);
    for t in 0..(SR * 7 / 10) {
        match t {
            0 => p.strike(key, strength, 0.),
            7000 => {
                p.sustain(1.);
                p.release(key);
            }
            9277 => p.strike(key, 0.74, 0.),
            15435 => p.release(key),
            19000 => p.sustain(0.),
            _ => {}
        }
        out.push(p.sample());
    }
    out
}
// With a MIDI velocity, exercise every key. Keep the original seven
// notes at their exact historical strength for comparisons across builds.
fn compare(velocity: Option<String>) {
    let (keys, strength): (Vec<u8>, f64) = match velocity {
        Some(value) => {
            let v: u8 = value.parse().expect("expected velocity 1 to 127");
            assert!((1..=127).contains(&v));
            ((LOW..=HIGH).collect(), v as f64 / 127.)
        }
        None => (vec![29, 45, 53, 62, 71, 81, 96], 0.95),
    };
    println!("midi,interval,live_reference_residual_db,reference_fine_residual_db");
    for k in keys {
        let live = exercise(k, strength, Quality::Live);
        let reference = exercise(k, strength, Quality::Reference);
        let fine = exercise(k, strength, Quality::Fine);
        for (which, range) in [
            ("attack", 0..3000),
            ("repeat", 9277..15435),
            ("damped", 19000..26000),
        ] {
            let residual = |a: &[f32], b: &[f32]| {
                let mut e = 0.;
                let mut v = 0.;
                for i in range.clone() {
                    e += ((a[i] - b[i]) as f64).powi(2);
                    v += (b[i] as f64).powi(2);
                }
                10. * (e / v.max(1e-24)).log10()
            };
            println!(
                "{k},{which},{:.2},{:.2}",
                residual(&live, &reference),
                residual(&reference, &fine)
            );
        }
    }
}

fn demo() {
    let mut p = Instrument::new(SR as f64, Quality::Live);
    let mut data = Vec::new();
    let progression = [
        [38, 53, 60, 65, 69, 76],
        [43, 53, 59, 64, 69, 74],
        [36, 52, 59, 62, 67, 71],
        [41, 52, 57, 60, 64, 67],
        [35, 50, 57, 62, 65, 72],
        [40, 50, 56, 60, 65, 71],
        [33, 48, 55, 59, 64, 69],
        [33, 52, 55, 60, 67, 71],
    ];
    for (bar, chord) in progression.iter().enumerate() {
        for t in 0..SR * 3 / 2 {
            if t == 0 {
                p.sustain(0.);
                p.strike(chord[0], 0.66, 0.);
            }
            if t == 2900 {
                p.sustain(1.);
            }
            for (i, &key) in chord.iter().enumerate().skip(1) {
                let time = 5200 + i * 310 + (if i == 5 { 12800 } else { 0 });
                if t == time {
                    p.strike(
                        key,
                        if i == 5 {
                            0.65 + bar as f64 * 0.024
                        } else {
                            0.48 + i as f64 * 0.033
                        },
                        0.,
                    );
                }
                if t == time + 21400 {
                    p.release(key);
                }
            }
            if t == 40000 {
                p.release(chord[0]);
            }
            if t == 43400 && bar % 2 == 0 {
                p.strike(chord[4], 0.72, 0.);
            }
            if t == 50400 {
                p.release(chord[4]);
            }
            if t == SR * 3 / 2 - 1300 && bar != 7 {
                p.sustain(0.);
            }
            data.push(p.sample());
        }
    }
    for i in 0..2 * SR {
        if i == SR {
            p.sustain(0.);
        }
        data.push(p.sample());
    }
    wave("dist/Rhodium.wav", SR as u32, 1, &data);
}

// Interleaved signed 16-bit PCM. Preserve the level of the engine.
fn wave(path: &str, rate: u32, channels: u16, data: &[f32]) {
    let mut w = BufWriter::new(File::create(path).unwrap());
    let len = 2 * data.len() as u32;
    let stride = 2 * channels;
    w.write_all(b"RIFF").unwrap();
    w.write_all(&(36 + len).to_le_bytes()).unwrap();
    w.write_all(b"WAVEfmt ").unwrap();
    w.write_all(&16_u32.to_le_bytes()).unwrap();
    w.write_all(&1_u16.to_le_bytes()).unwrap();
    w.write_all(&channels.to_le_bytes()).unwrap();
    w.write_all(&rate.to_le_bytes()).unwrap();
    w.write_all(&(rate * u32::from(stride)).to_le_bytes())
        .unwrap();
    w.write_all(&stride.to_le_bytes()).unwrap();
    w.write_all(&16_u16.to_le_bytes()).unwrap();
    w.write_all(b"data").unwrap();
    w.write_all(&len.to_le_bytes()).unwrap();
    for x in data {
        w.write_all(&((x * 32767.).round() as i16).to_le_bytes())
            .unwrap();
    }
    w.flush().unwrap();
}
