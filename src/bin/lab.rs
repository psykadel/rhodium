use rhodium::*;
use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    time::Instant,
};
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
    for n in [1, 10, 73] {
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
            if block == 150 && n == 73 {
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
        Some("compare") => compare(),
        Some("sweep") => sweep(),
        Some("takes") => takes(Quality::Live),
        _ => bench(),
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

fn exercise(key: u8, quality: Quality) -> Vec<f32> {
    let mut p = Instrument::new(SR as f64, quality);
    let mut out = Vec::new();
    for t in 0..(SR * 7 / 10) {
        match t {
            0 => p.strike(key, 0.95, 0.),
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
fn compare() {
    println!("midi,interval,live_reference_residual_db,reference_fine_residual_db");
    for k in [29, 45, 53, 62, 71, 81, 96] {
        let live = exercise(k, Quality::Live);
        let reference = exercise(k, Quality::Reference);
        let fine = exercise(k, Quality::Fine);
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
    let mut w = BufWriter::new(File::create("dist/Rhodium.wav").unwrap());
    let len = 2 * data.len() as u32;
    w.write_all(b"RIFF").unwrap();
    w.write_all(&(36 + len).to_le_bytes()).unwrap();
    w.write_all(b"WAVEfmt ").unwrap();
    for v in [16u32, 65537, SR as u32, 2 * SR as u32, 16 * 65536 + 2] {
        w.write_all(&v.to_le_bytes()).unwrap();
    }
    w.write_all(b"data").unwrap();
    w.write_all(&len.to_le_bytes()).unwrap();
    for x in data {
        w.write_all(&((x * 32767.).round() as i16).to_le_bytes())
            .unwrap();
    }
}
