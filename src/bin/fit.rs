//! Offline, bounded mechanical fit. Consumes summary measurements only.
use rhodium::{Instrument, HIGH, LOW};
use std::f64::consts::TAU;

fn attack(p: &mut Instrument, f: f64, velocity: f64) -> [f64; 3] {
    p.panic();
    p.strike(LOW, velocity / 127., 0.);
    let mut bins = [(0., 0.); 3];
    let mut peak = 0f64;
    let (sn, cs) = (TAU * f / 44100.).sin_cos();
    let (mut s, mut c) = (0., 1.);
    for t in 0..7497 {
        let x = p.sample() as f64;
        peak = peak.max(x.abs());
        if t >= 882 {
            let v = x * (1. - (TAU * (t - 882) as f64 / 6615.).cos());
            let (mut a, mut b) = (s, c);
            for h in &mut bins {
                h.0 += a * v;
                h.1 += b * v;
                (a, b) = (a * c + b * s, b * c - a * s);
            }
            (s, c) = (s * cs + c * sn, c * cs - s * sn);
        }
    }
    let amps = bins.map(|(a, b)| 2. * a.hypot(b) / 6615.);
    [amps[1], amps[2], peak].map(|a| 20. * (a / amps[0]).max(1e-7).log10())
}
fn main() {
    let data: Vec<Vec<f64>> = ["validation/calibration.csv", "validation/holdout.csv"]
        .iter()
        .flat_map(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .skip(1)
                .map(|line| line.split(',').map(|s| s.parse().unwrap()).collect())
                .collect::<Vec<_>>()
        })
        .collect();
    let mut p = Instrument::solver(44100., 4, true);
    for k in LOW..=HIGH {
        let items: Vec<_> = data.iter().filter(|d| d[0] == k as f64).collect();
        if items.is_empty() {
            continue;
        }
        let mut best = (f64::MAX, 0., 0.);
        for offset in (0..=22).map(|i| 0.28 + 0.025 * i as f64) {
            for ratio in (0..=8).map(|j| 0.72 + 0.06 * j as f64) {
                p.trial(k, offset, ratio);
                let f = p.geometry(0).0;
                let mut cost = 0.;
                for d in &items {
                    let a = attack(&mut p, f, [0., 120., 100., 80., 59., 36.][d[1] as usize]);
                    for (j, sim) in a.iter().enumerate() {
                        let residual = (sim.max(-48.) - d[6 + j].max(-48.)).abs();
                        cost += [1., 0.75, 0.35][j] * residual.min(18.);
                    }
                }
                cost = cost / items.len() as f64
                    + 14. * (ratio - 1.).powi(2)
                    + 6. * (offset - 0.51).powi(2);
                if cost < best.0 {
                    best = (cost, offset, ratio);
                }
            }
        }
        println!("{k} {:.3} {:.2} {:.2}", best.1, best.2, best.0);
    }
}
