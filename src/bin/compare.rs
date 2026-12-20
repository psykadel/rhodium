//! Standalone measurement utility. There is no path from this code or the
//! reference files into the instrument.
use std::{env, f64::consts::TAU, fs};
const RATE: f64 = 44100.;
fn project(x: &[f32], time: f64, duration: f64, hz: f64) -> (f64, f64) {
    let n = (duration * RATE) as usize;
    let start = (time * RATE) as usize;
    let (step_s, step_c) = (TAU * hz / RATE).sin_cos();
    let (mut s, mut c) = (0., 1.);
    let (mut a, mut b) = (0., 0.);
    for (i, &sample) in x[start..start + n].iter().enumerate() {
        let y = sample as f64 * (1. - (TAU * i as f64 / n as f64).cos());
        a += c * y;
        b -= s * y;
        (s, c) = (s * step_c + c * step_s, c * step_c - s * step_s);
    }
    (a.hypot(b) * 2. / n as f64, b.atan2(a))
}
fn db(x: f64) -> f64 {
    20. * x.max(1e-10).log10()
}
fn measure(x: &[f32], k: i32, layer: i32) -> [f64; 7] {
    let pitch = 440. * 2f64.powf((k - 69) as f64 / 12.);
    let mut f = pitch;
    for delta in [0.016, 0.08, 0.25] {
        let p = project(x, 0.12, 0.27, f).1;
        let q = project(x, 0.12 + delta, 0.27, f).1;
        f += ((q - p - TAU * f * delta + TAU / 2.).rem_euclid(TAU) - TAU / 2.) / (TAU * delta);
    }
    let cents = 1200. * (f / pitch).log2();
    let h = |t, d, m| db(project(x, t, d, f * m).0);
    let a = h(0.02, 0.15, 1.);
    let b = h(0.2, 0.3, 1.);
    let c = h(1.2, 0.3, 1.);
    let d = h(2.2, 0.3, 1.);
    let ratios = [h(0.02, 0.15, 2.) - a, h(0.02, 0.15, 3.) - a];
    let peak = db(x.iter().take(15000).fold(0f32, |p, v| p.max(v.abs())) as f64);
    println!(
        "{k},{layer},{cents:.2},{a:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
        b - c,
        c - d,
        ratios[0],
        ratios[1],
        peak - a
    );
    [cents, a, b - c, c - d, ratios[0], ratios[1], peak - a]
}
fn main() {
    let args = env::args().collect::<Vec<_>>();
    let hold = args.iter().any(|s| s == "--holdout");
    let path = &args[1];
    let mut paths: Vec<_> = fs::read_dir(path)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|s| s == "raw"))
        .collect();
    paths.sort();
    println!("midi,layer,cents,level,loss1,loss2,h2,h3,crest");
    for p in paths {
        let name = p.file_stem().unwrap().to_str().unwrap();
        let k = name[2..5].parse().unwrap();
        let layer = name[10..11].parse().unwrap();
        if matches!(k, 35 | 55 | 76 | 91) != hold {
            continue;
        }
        let mut x: Vec<_> = fs::read(&p)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(f32::from_le_bytes)
            .collect();
        x.resize(44100 * 3, 0.);
        measure(&x, k, layer);
    }
}

#[test]
fn known_pitch_decay_and_harmonic() {
    let x = (0..3 * 44100)
        .map(|i| {
            let t = i as f64 / RATE;
            let phase = TAU * 441. * t;
            (10f64.powf(-3. * t / 20.) * (phase.sin() + 0.25 * (phase * 2.).sin())) as f32
        })
        .collect::<Vec<_>>();
    let a = measure(&x, 69, 1);
    assert!((a[0] - 1200. * (441f64 / 440.).log2()).abs() < 0.01);
    assert!((a[2] - 3.).abs() < 0.01 && (a[3] - 3.).abs() < 0.01);
    assert!((a[4] - db(0.25)).abs() < 0.01);
}
