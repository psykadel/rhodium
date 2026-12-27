//! Offline release measurements in a 1975 Stage performance by Daan Herweg.
//! The timing origin is approximate. Compare against the local pre-release
//! pitch and measure time relative to the 3 dB crossing, not a MIDI event.
use rhodium::{Instrument, Quality};
use std::{
    env,
    f64::consts::{PI, TAU},
    fs,
};
const RATE: f64 = 44100.;
const FALLS: [(u8, f64); 11] = [
    (49, 64.644),
    (60, 46.144),
    (65, 25.424),
    (65, 65.124),
    (69, 21.234),
    (68, 0.663),
    (74, 10.456),
    (74, 14.164),
    (76, 6.585),
    (82, 1.871),
    (84, 2.025),
];
fn index(t: f64) -> usize {
    (t * RATE).round() as usize
}
fn median(x: &[f64]) -> f64 {
    let mut y = x.to_vec();
    y.sort_by(f64::total_cmp);
    (y[y.len() / 2] + y[(y.len() - 1) / 2]) * 0.5
}

fn smooth(input: &[f64], window: &[f64]) -> Vec<f64> {
    let mut out = vec![0.; input.len()];
    // End effects lie outside the measurement interval.
    for (i, segment) in input.windows(window.len()).enumerate() {
        out[i + window.len() / 2] = segment.iter().zip(window).map(|(x, w)| x * w).sum();
    }
    out
}

// Follow the complex envelope in a four-period Hann window. Smooth its
// log amplitude and instantaneous frequency over the same bandwidth.
fn motion(samples: &[f64], key: u8, t: f64) -> [(f64, f64); 3] {
    let hz = 440. * 2f64.powf((key as f64 - 69.) / 12.);
    let n = index(4. / hz);
    let window: Vec<_> = (0..n)
        .map(|i| (1. - (TAU * i as f64 / (n - 1) as f64).cos()) / (n - 1) as f64)
        .collect();
    let start = index(t - 0.105);
    let (im, re): (Vec<_>, Vec<_>) = samples[start..start + index(0.248)]
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let (s, c) = (-TAU * hz * i as f64 / RATE).sin_cos();
            (s * x, c * x)
        })
        .unzip();
    let a = smooth(&re, &window);
    let b = smooth(&im, &window);
    let amplitude: Vec<_> = a
        .iter()
        .zip(&b)
        .map(|(x, y)| 20. * x.hypot(*y).max(1e-12).log10())
        .collect();
    let level = smooth(&amplitude, &window);
    let mut phase_delta = vec![0.; a.len()];
    for i in 1..a.len() {
        let phase = b[i].atan2(a[i]) - b[i - 1].atan2(a[i - 1]);
        phase_delta[i] = ((phase + PI).rem_euclid(TAU) - PI) * RATE / TAU;
    }
    let mut frequency = phase_delta.clone();
    for (f, pair) in frequency.iter_mut().zip(phase_delta.windows(2)) {
        *f = (pair[0] + pair[1]) * 0.5;
    }
    let track = smooth(&frequency, &window);
    let before = index(0.032)..index(0.076);
    let fundamental = hz + median(&track[before.clone()]);
    let peak = level[before]
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    // Stop before a subsequent note or the recording noise floor.
    let start = index(0.045);
    let stop = index(0.187);
    let end = (start..stop)
        .find(|&i| level[i] < peak - 35.)
        .map_or(index(0.182), |i| (i + index(0.002)).min(stop));
    [3., 12., 21.].map(|loss| {
        let i = (start..end)
            .rev()
            .find(|&i| level[i] > peak - loss)
            .unwrap();
        let cents = 1200. * ((hz + track[i]) / fundamental).log2();
        (i as f64 * 1000. / RATE, cents)
    })
}

fn targets(input: &str) -> [[(f64, f64); 2]; FALLS.len()] {
    if input == "--archived" {
        // Each observed crossing is repeated for all four simulated velocities.
        // Read only the observations. The model columns are recomputed below.
        let mut rows = include_str!("release-88.csv")
            .lines()
            .skip(1)
            .map(|line| line.split(',').collect::<Vec<_>>())
            .filter(|row| row[2] == "36");
        let observed = FALLS.map(|(key, t)| {
            [12, 21].map(|loss| {
                let row = rows.next().expect("missing archived crossing");
                assert_eq!(row[0].parse::<u8>().unwrap(), key);
                assert_eq!(row[1].parse::<f64>().unwrap(), t);
                assert_eq!(row[3].parse::<u8>().unwrap(), loss);
                (row[4].parse().unwrap(), row[6].parse().unwrap())
            })
        });
        assert!(rows.next().is_none());
        return observed;
    }
    let data = fs::read(input).unwrap();
    let x = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| f32::from_le_bytes(b) as f64)
        .collect::<Vec<_>>();
    FALLS.map(|(key, t)| {
        let target = motion(&x, key, t);
        [1, 2].map(|i| (target[i].0 - target[0].0, target[i].1))
    })
}

fn main() {
    let input = env::args()
        .nth(1)
        .expect("--archived or a path to 44.1 kHz mono f32le");
    let observed = targets(&input);
    let mut piano = Instrument::new(RATE, Quality::Live);
    let mut errors = Vec::new();
    println!("midi,seconds,velocity,loss_db,observed_ms,model_ms,observed_cents,model_cents");
    for ((key, t), target) in FALLS.into_iter().zip(observed) {
        for velocity in [36, 72, 100, 124] {
            piano.panic();
            piano.strike(key, velocity as f64 / 127., 0.);
            let y: Vec<_> = (0..index(0.5))
                .map(|i| {
                    if i == index(0.25) {
                        piano.release(key);
                    }
                    piano.sample() as f64
                })
                .collect();
            let model = motion(&y, key, 0.25);
            for (i, loss) in [(1, 12), (2, 21)] {
                let (rt, rp) = target[i - 1];
                let (mt, mp) = (model[i].0 - model[0].0, model[i].1);
                println!("{key},{t},{velocity},{loss},{rt:.3},{mt:.3},{rp:.3},{mp:.3}");
                errors.push((loss, (mt - rt).abs(), (mp - rp).abs()));
            }
        }
    }
    for loss in [12, 21] {
        let rows = errors.iter().filter(|r| r.0 == loss);
        let dt = median(&rows.clone().map(|r| r.1).collect::<Vec<_>>());
        let dp = median(&rows.map(|r| r.2).collect::<Vec<_>>());
        eprintln!("At −{loss} dB, median error {dt:.2} ms and {dp:.2} cents");
    }
}
