//! Offline paired measurements of real notes and the live physical model.
//! Reads only raw, mono, 44.1 kHz floats from the research directory.
mod analysis;
use rhodium::{Instrument, Quality};
use std::{
    env,
    f64::consts::{PI, TAU},
    fs,
    path::Path,
};

const RATE: f64 = 44100.;
// Five attack / sustain measurements, then four more level readings for
// long held notes. Keep the pitch and timbre score independent of take length
// beyond the first 2.35 seconds.
const CENTRES: [f64; 9] = [0.1, 0.35, 0.8, 1.35, 2.35, 4.35, 8.35, 12.35, 16.35];
fn frames(t: f64) -> usize {
    (t * RATE).round() as usize
}
fn db(x: f64) -> f64 {
    20. * x.max(1e-14).log10()
}
fn norm(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn wrap(x: f64) -> f64 {
    (x + PI).rem_euclid(TAU) - PI
}
fn align(x: &[f64]) -> &[f64] {
    assert!(x.iter().all(|v| v.is_finite()));
    let threshold = 0.01 * x.iter().map(|v| v.abs()).fold(0., f64::max);
    &x[x.iter()
        .position(|v| v.abs() > threshold)
        .expect("silent take")..]
}

fn level(x: &[f64], centre: f64) -> f64 {
    let i = frames(centre - 0.06);
    let n = frames(0.12);
    if i + n > x.len() {
        return f64::NEG_INFINITY;
    }
    db(norm(&x[i..i + n]) / (n as f64).sqrt())
}

// A bright bass strike can have almost no fundamental. Track a consensus
// of partials near the expected series, starting with the weighted median.
// Tighten the inlier band on the next passes to reject unrelated resonances.
fn pitch(x: &[f64], nominal: f64) -> f64 {
    let size = (4 * x.len()).next_power_of_two();
    let power = analysis::spectrum(x.iter().copied(), size);
    let bin = RATE / size as f64;
    let mut f = nominal;
    let radius = ((0.30 * nominal / bin) as usize).clamp(1, 16);
    for width in [0., 12., 2.] {
        let mut peaks = Vec::new();
        for j in 1..=((18000. / nominal) as usize).min(80) {
            let order = j as f64;
            let centre = (f * order / bin).round() as usize;
            let i = (centre - radius..=centre + radius)
                .max_by(|&a, &b| power[a].total_cmp(&power[b]))
                .unwrap();
            let [a, b, c] = [i - 1, i, i + 1].map(|k| power[k].max(1e-35).ln());
            let offset = 0.5 * (a - c) / (a - 2. * b + c);
            let estimated = (i as f64 + offset) * bin / order;
            if offset.abs() <= 0.62 && (estimated / nominal - 1.).abs() < 0.027 {
                let mut weight = power[i].powf(0.7) * order.powf(1.5);
                if width > 0. {
                    weight /= 1. + (1200. * (estimated / f).log2() / width).powi(2);
                }
                peaks.push((estimated, weight));
            }
        }
        let weight = peaks.iter().map(|p| p.1).sum::<f64>();
        if weight <= 0. {
            break;
        }
        if width == 0. {
            peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut sum = 0.;
            for (freq, w) in peaks {
                sum += w;
                if sum >= weight * 0.5 {
                    f = freq;
                    break;
                }
            }
        } else {
            f = peaks.iter().map(|(hz, w)| hz * w).sum::<f64>() / weight;
        }
    }
    f
}

fn project(x: &[f64], hz: f64) -> (f64, f64) {
    let (s, c) = (-TAU * hz / RATE).sin_cos();
    let (mut u, mut v) = (1., 0.);
    let (mut a, mut b) = (0., 0.);
    for sample in x {
        a += u * sample;
        b += v * sample;
        (u, v) = (u * c - v * s, v * c + u * s);
    }
    (a.hypot(b), b.atan2(a))
}

struct Partials {
    hz: f64,
    amplitudes: Vec<f64>,
    phase: f64,
    tone_db: f64,
}

fn partials(x: &[f64], nominal: f64, centre: f64) -> Partials {
    let duration = (8. / nominal).clamp(0.065, 0.18);
    let n = frames(duration);
    let start = frames(centre - duration * 0.5);
    let mut sum = 0.;
    let data: Vec<_> = (0..n)
        .map(|i| {
            let u = TAU * i as f64 / (n - 1) as f64;
            let w =
                0.35875 - 0.48829 * u.cos() + 0.14128 * (2. * u).cos() - 0.01168 * (3. * u).cos();
            sum += w;
            w * x.get(start + i).copied().unwrap_or_default()
        })
        .collect();
    let hz = pitch(&data, nominal);
    let count = ((12500. / nominal) as usize).clamp(4, 42);
    let mut amplitudes = Vec::with_capacity(count);
    let mut phase = 0.;
    for j in 1..=count {
        let (m, p) = project(&data, hz * j as f64);
        amplitudes.push(m);
        if j == 1 {
            phase = -2. * p;
        }
        if j == 2 {
            phase += p;
        }
    }
    let total = norm(&amplitudes).max(1e-16);
    for m in &mut amplitudes {
        *m /= total;
    }
    Partials {
        hz,
        amplitudes,
        phase,
        tone_db: db(2f64.sqrt() * total / sum),
    }
}

// The short onset need not be periodic. Sum power on an auditory
// frequency scale, splitting bins between adjacent bands before taking
// the normalized magnitude distance.
fn attack(x: &[f64], centre: f64, duration: f64) -> ([f64; 37], [f64; 3]) {
    let n = frames(duration);
    let i = frames(centre - 0.5 * duration);
    let window = x[i..i + n]
        .iter()
        .enumerate()
        .map(|(j, v)| v * (1. - (TAU * j as f64 / (n - 1) as f64).cos()));
    let power = analysis::spectrum(window, 8192);
    let mut bands = [0.; 37];
    let mut treble = [0.; 3];
    for (j, p) in power.iter().enumerate() {
        let hz = j as f64 * RATE / 8192.;
        for (octave, start) in treble.iter_mut().zip([1000., 2000., 4000.]) {
            if (start..start * 2.).contains(&hz) {
                *octave += p;
            }
        }
        let erb = 21.4 * (1. + 0.00437 * hz).log10() / 1.25;
        let b = erb as usize;
        bands[b] += (1. - erb.fract()) * p;
        bands[b + 1] += erb.fract() * p;
    }
    let total = bands.iter().sum::<f64>().max(1e-25);
    (
        bands.map(|p| (p / total).sqrt()),
        treble.map(|p| db((p / total).sqrt()).max(-55.)),
    )
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}
fn first_peak(x: &[f64], key: u8, nominal: f64) -> f64 {
    let sign = if (key.saturating_sub(29) / 3).is_multiple_of(2) {
        1.
    } else {
        -1.
    };
    let i = x[..frames(0.30 / nominal)]
        .iter()
        .enumerate()
        .max_by(|a, b| (sign * a.1).total_cmp(&(sign * b.1)))
        .unwrap()
        .0;
    i as f64 * 1000. / RATE
}

const METRICS: [&str; 15] = [
    "attack_distance",
    "peak_ms",
    "pitch_cents",
    "harmonic_distance",
    "h2_phase_deg",
    "h2_db",
    "h3_db",
    "h4_up_db",
    "loss_1350_db",
    "loss_2350_db",
    "loss_4350_db",
    "loss_8350_db",
    "loss_12350_db",
    "loss_16350_db",
    "treble_attack_db",
];
type Scores = [f64; METRICS.len()];
fn compare(reference: &[f64], model: &[f64], key: u8, known_polarity: bool) -> Scores {
    let a = align(reference);
    let b = align(model);
    let nominal = 440. * 2f64.powf((key as f64 - 69.) / 12.);
    let mut scores = [f64::NAN; METRICS.len()];
    let mut spectral = 0.;
    let mut treble = 0.;
    for (centre, duration) in [(0.006, 0.012), (0.023, 0.036), (0.080, 0.120)] {
        let (ra, rt) = attack(a, centre, duration);
        let (ma, mt) = attack(b, centre, duration);
        spectral += distance(&ra, &ma);
        // The power-normalized distance can miss a quiet high partial.
        // Also compare the first two windows in log units, before the
        // upper bending modes have decayed. No reference EQ correction.
        if centre < 0.08 {
            treble += distance(&rt, &mt).powi(2);
        }
    }
    scores[0] = spectral / 3.;
    scores[14] = (treble / 6.).sqrt();
    if known_polarity {
        scores[1] = (first_peak(a, key, nominal) - first_peak(b, key, nominal)).abs();
    }
    let (a0, b0) = (level(a, CENTRES[0]), level(b, CENTRES[0]));
    let (mut pitch_error, mut shape_error, mut count) = (0., 0., 0.);
    for (i, t) in CENTRES.into_iter().enumerate() {
        let (av, bv) = (level(a, t), level(b, t));
        if a0 - av > 45. || !av.is_finite() || !bv.is_finite() {
            break;
        }
        let real = partials(a, nominal, t);
        // Avoid attributing the noise floor of a finished note to the tine.
        if real.tone_db < av - 12. {
            break;
        }
        if i >= 3 {
            scores[i + 5] = ((av - a0) - (bv - b0)).abs();
        }
        if i >= 5 {
            continue;
        }
        let sim = partials(b, nominal, t);
        pitch_error += (1200. * (sim.hz / real.hz).log2()).abs();
        shape_error += distance(&real.amplitudes, &sim.amplitudes);
        count += 1.;
        if i == 0 {
            if known_polarity {
                scores[4] = wrap(sim.phase - real.phase).to_degrees().abs();
            }
            let ratios = |h: &[f64]| {
                let fund = h[0].max(1e-12);
                [h[1] / fund, h[2] / fund, norm(&h[3..])].map(|r| db(r).max(-55.))
            };
            let ra = ratios(&real.amplitudes);
            let rb = ratios(&sim.amplitudes);
            for j in 0..3 {
                scores[j + 5] = (ra[j] - rb[j]).abs();
            }
        }
    }
    assert!(count > 0., "no usable reference window on key {key}");
    scores[2] = pitch_error / count;
    scores[3] = shape_error / count;
    scores
}

fn group(key: u8, layer: u8) -> &'static str {
    match (key, layer) {
        (35 | 55 | 76 | 91, _) => "regulated",
        (50 | 59, 3) | (45 | 65 | 81, 2) | (29 | 40 | 62 | 86 | 96, 4) | (71, 5) => "velocity",
        _ => "fit",
    }
}

// The Stage 73 and 88 reverse different pickup groups. Refer the
// single-note measurement to the 73 drawing before comparing signed
// peaks or relative harmonic phase. The audio engine keeps real polarity.
fn polarity(key: u8) -> f64 {
    let old = key.saturating_sub(29) / 3;
    let current = match key {
        21..=44 => (key - 21) / 2,
        45..=98 => 12 + (key - 45) / 3,
        99..=104 => 30 + (key - 99) / 2,
        105..=108 => 33 + key - 105,
        _ => unreachable!(),
    };
    if rhodium::LOW == 21 && old % 2 != current % 2 {
        -1.
    } else {
        1.
    }
}

fn median(mut data: Vec<f64>) -> f64 {
    data.retain(|x| x.is_finite());
    data.sort_by(f64::total_cmp);
    let n = data.len();
    if n == 0 {
        f64::NAN
    } else {
        (data[n / 2] + data[(n - 1) / 2]) * 0.5
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let sweep = args.first().is_some_and(|s| s == "--velocity-check");
    assert!(
        args.len() == 2 || (args.len() == 1 && !sweep),
        "voicing <research dir> [external dir] or voicing --velocity-check <external dir>"
    );
    let mut rows = Vec::new();
    println!("take,group,midi,velocity,{}", METRICS.join(","));
    let mut analyze = |file: &str, group: &str, key: u8, v: u8| {
        let external = group == "external";
        let path = Path::new(&args[usize::from(external)]).join(format!("{file}.raw"));
        let data = fs::read(&path).unwrap_or_else(|err| panic!("{} {err}", path.display()));
        assert_eq!(data.len() % 4, 0);
        let reference = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&b| f32::from_le_bytes(b) as f64)
            .collect::<Vec<_>>();
        // Make even the periodic quiet-state check independent of the
        // order and duration of previous takes.
        let mut instrument = Instrument::new(RATE, Quality::Live);
        instrument.strike(key, v as f64 / 127., 0.);
        let length = (reference.len() + frames(0.1)).min(frames(16.5));
        let sign = polarity(key);
        let model = (0..length)
            .map(|_| sign * instrument.sample() as f64)
            .collect::<Vec<_>>();
        let scores = compare(&reference, &model, key, !external);
        print!("{file},{group},{key},{v}");
        for s in scores {
            print!(",");
            if s.is_finite() {
                print!("{s:.6}");
            }
        }
        println!();
        rows.push((group.to_owned(), scores));
    };
    if !sweep {
        for (key, note) in [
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
            for (layer, v) in (1..=5).zip([120, 100, 80, 59, 36]) {
                if (key >= 71 && layer == 3) || (key >= 81 && layer == 1) {
                    continue;
                }
                analyze(
                    &format!("A_{key:03}__{note}_{layer}"),
                    group(key, layer),
                    key,
                    v,
                );
            }
        }
    }
    if args.len() == 2 {
        // Only playing strengths are documented. Vary each assumed
        // velocity equally on either side without fitting the response.
        let offsets: &[i8] = if sweep { &[-16, -8, 0, 8, 16] } else { &[0] };
        for (note, k) in [("E1", 40), ("A#3", 70), ("E5", 88)] {
            for (dynamic, v) in [("p", 36u8), ("f", 110u8)] {
                for &offset in offsets {
                    analyze(
                        &format!("{note}-{dynamic}"),
                        "external",
                        k,
                        v.checked_add_signed(offset).unwrap(),
                    );
                }
            }
        }
    }
    eprintln!("group,n,{}", METRICS.join(","));
    for label in ["fit", "regulated", "velocity", "jRhodes3d", "external"] {
        let subset: Vec<_> = rows
            .iter()
            .filter(|(g, _)| g == label || (label == "jRhodes3d" && g != "external"))
            .collect();
        if subset.is_empty() {
            continue;
        }
        eprint!("{label},{}", subset.len());
        for i in 0..METRICS.len() {
            let m = median(subset.iter().map(|r| r.1[i]).collect());
            eprint!(",");
            if m.is_finite() {
                eprint!("{m:.5}");
            }
        }
        eprintln!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_a_weak_fundamental_and_relative_phase() {
        for nominal in [43.65, 196., 2093.] {
            let f = nominal * 2f64.powf(-11.3 / 1200.);
            let data: Vec<_> = (0..frames(0.35))
                .map(|i| {
                    let t = TAU * f * i as f64 / RATE + 0.57;
                    0.07 * t.cos() + (2. * t + 1.12).cos() + 0.33 * (3. * t).cos()
                })
                .collect();
            let h = partials(&data, nominal, 0.17);
            assert!((1200. * (h.hz / f).log2()).abs() < 0.03);
            assert!((wrap(h.phase) - 1.12).abs() < 0.002);
            assert!((h.amplitudes[0] / h.amplitudes[1] - 0.07).abs() < 0.0001);
        }
    }
    #[test]
    fn comparisons_ignore_preroll_and_constant_gain() {
        let x: Vec<_> = (0..frames(16.5))
            .map(|i| {
                let t = TAU * 440. * i as f64 / RATE;
                (t.sin() + 0.1 * (2. * t).cos()) * (-t / 12000.).exp()
            })
            .collect();
        let mut y = vec![0.; 2011];
        y.extend(x.iter().map(|s| s * 0.125));
        assert!(compare(&x, &y, 69, true).iter().all(|d| *d < 1e-6));
        let mut short = compare(&x[..frames(1.)], &y, 69, false);
        for i in [1, 4].into_iter().chain(8..14) {
            assert!(short[i].is_nan());
            short[i] = 0.;
        }
        assert!(short.iter().all(|d| *d < 1e-6));
    }
}
