//! Descriptive check only. Two different performances cannot provide a
//! sample-aligned fidelity score. Input format is 44.1 kHz mono float32 LE.
use std::f64::consts::TAU;
const N: usize = 4096;
fn magnitudes(samples: &[f32]) -> Vec<f64> {
    let mut z = [(0., 0.); N];
    for (i, v) in samples.iter().enumerate() {
        let index = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        z[index].0 = *v as f64 * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos());
    }
    let mut step = 2;
    while step <= N {
        let (s, c) = (-TAU / step as f64).sin_cos();
        for pair in z.chunks_exact_mut(step) {
            let (mut sin, mut cos) = (0., 1.);
            for j in 0..step / 2 {
                let (r, i) = pair[j + step / 2];
                let v = (r * cos - i * sin, r * sin + i * cos);
                let (a, b) = pair[j];
                pair[j] = (a + v.0, b + v.1);
                pair[j + step / 2] = (a - v.0, b - v.1);
                (sin, cos) = (sin * c + cos * s, cos * c - sin * s);
            }
        }
        step *= 2;
    }
    z[1..=N / 2].iter().map(|&(r, i)| r * r + i * i).collect()
}
fn main() {
    println!("file,frames,median_power_centroid_hz,median_fraction_above_2khz,median_crest_db");
    for file in std::env::args().skip(1) {
        let x = std::fs::read(&file)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(f32::from_le_bytes)
            .collect::<Vec<_>>();
        let peak = x.iter().copied().map(f32::abs).fold(0., f32::max);
        let mut frames = vec![];
        for block in x.windows(N).step_by(N / 2) {
            let rms = (block.iter().map(|f| f * f).sum::<f32>() / N as f32).sqrt();
            if rms < peak * 0.01 {
                continue;
            }
            let z = magnitudes(block);
            let power = z.iter().sum::<f64>();
            let mut mean = 0.;
            let mut hi = 0.;
            for (i, &v) in z.iter().enumerate() {
                let hz = (i + 1) as f64 * 44100. / N as f64;
                mean += hz * v;
                if hz > 2000. {
                    hi += v;
                }
            }
            let crest =
                20. * (block.iter().copied().map(f32::abs).fold(0., f32::max) / rms).log10();
            frames.push([mean / power, hi / power, crest as f64]);
        }
        print!("{file},{}", frames.len());
        for i in 0..3 {
            frames.sort_by(|a, b| a[i].total_cmp(&b[i]));
            let n = frames.len();
            print!(",{:.6}", 0.5 * (frames[n / 2][i] + frames[(n - 1) / 2][i]));
        }
        println!();
    }
}
#[test]
fn single_partial() {
    let x: Vec<_> = (0..N)
        .map(|i| (TAU * 81. * i as f64 / N as f64).sin() as f32)
        .collect();
    let p = magnitudes(&x);
    assert_eq!(
        p.iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0,
        80
    );
}
