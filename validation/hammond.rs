//! Headless organ measurements. Only the speed report reads rotor telemetry.
//! Measure pitch, percussion and vibrato from the synthesized audio itself.
use rhodium::{organ::*, HIGH, LOW};
use std::{env, f64::consts::TAU, hint::black_box, time::Instant};
#[path = "hammond/listen.rs"]
mod listen;

fn isolated(bar: Option<usize>) -> Panel {
    let mut p = Panel::dry();
    for i in 0..9 {
        p.set(bank(0, true) + i, if Some(i) == bar { 8 } else { 0 });
    }
    p
}

fn render(rate: usize, p: Panel, n: u8, frames: usize) -> Vec<f64> {
    let mut o = Organ::new(rate as f64);
    o.configure(p);
    for _ in 0..rate / 10 {
        o.sample();
    }
    o.note(0, n, true);
    (0..frames).map(|_| f64::from(o.sample()[0])).collect()
}

fn db(amplitude: f64) -> f64 {
    20. * amplitude.max(1e-12).log10()
}

// A Hann-windowed complex detector. Compare the phases in two windows,
// subtracting the expected advance of the carrier between their starts.
fn component(x: &[f64], step: f64) -> (f64, f64) {
    let mut a = 0.;
    let mut b = 0.;
    let taper = TAU / x.len() as f64;
    for (i, &sample) in x.iter().enumerate() {
        let t = i as f64;
        let v = sample * (1. - (taper * t).cos());
        let (s, c) = (step * t).sin_cos();
        a += c * v;
        b -= s * v;
    }
    (2. * a.hypot(b) / x.len() as f64, b.atan2(a))
}
fn shift(x: &[f64], step: f64, gap: usize) -> f64 {
    let (_, a) = component(&x[..x.len() - gap], step);
    let (_, b) = component(&x[gap..], step);
    let reference = step * gap as f64;
    let delta = b - a - reference;
    delta.sin().atan2(delta.cos()) / reference
}

// Independent reference. MIDI 21–23 divide the A–B wheels, and the
// seven highest pickups are on the F–B shafts of the 60 Hz generator.
fn nominal(n: u8) -> f64 {
    let gears = [
        85. / 104.,
        71. / 82.,
        67. / 73.,
        35. / 36.,
        69. / 67.,
        12. / 11.,
        37. / 32.,
        49. / 40.,
        48. / 37.,
        11. / 8.,
        67. / 46.,
        54. / 35.,
    ];
    let (gear, teeth) = if n >= 108 {
        (n - 108 + 5, 192)
    } else {
        (n % 12, 1 << (n / 12 - 1))
    };
    20. * gears[usize::from(gear)] * f64::from(teeth)
}
fn tuning(rate: usize) {
    let mut worst = (0., 0);
    let mut outside = 0;
    for n in LOW..=114 {
        let (bar, key) = if n > HIGH { (3, n - 12) } else { (2, n) };
        let hz = nominal(n);
        let gap = (64. * rate as f64 / hz).round() as usize;
        let length = (rate * 16 / 100).max(2 * gap);
        let skip = rate / 8;
        let y = render(rate, isolated(Some(bar)), key, skip + length + gap);
        let x = &y[skip..];
        assert!(
            x.iter().all(|v| v.is_finite()) && x.iter().any(|s| s.abs() > 1e-6),
            "missing or invalid pitch {n}"
        );
        let error = shift(x, TAU * hz / rate as f64, gap);
        let cents = (1200. * (1. + error).log2()).abs();
        if cents > worst.0 {
            worst = (cents, n);
        }
        if n == 114 {
            let step = TAU * hz * (1. + error) / rate as f64;
            println!(
                "Highest wheel, 4′ at F♯7     {:+.3} dBFS",
                db(component(x, step).0)
            );
        }
        outside += usize::from(cents > 0.001);
    }
    println!(
        "94 pitches vs 60 Hz gearing   worst {:.6} cents at MIDI {}   {outside} over 0.001 cent",
        worst.0, worst.1
    );
}

// The 16′ drawbar on an extended pedal should sound one octave below
// the key. Verify the fundamental itself, even on deep notes where a
// higher partial can be the strongest component.
fn pedal_bass(rate: usize) {
    let mut p = Panel::dry();
    p.set(18, 8);
    p.set(19, 0);
    let mut o = Organ::new(rate as f64);
    o.configure(p);
    let mut found = 0;
    let mut worst = 0_f64;
    for key in LOW..36 {
        let hz = nominal(key) / 2.;
        let step = TAU * hz / rate as f64;
        let gap = (8. * rate as f64 / hz).round() as usize;
        o.clear();
        o.note(2, key, true);
        for _ in 0..rate * 3 / 20 {
            o.sample();
        }
        let y: Vec<_> = (0..3 * gap).map(|_| f64::from(o.sample()[0])).collect();
        if db(component(&y, step).0) > -70. {
            let cents = 1200. * (1. + shift(&y, step, gap)).log2();
            worst = worst.max(cents.abs());
            found += 1;
        }
    }
    let accuracy = if found > 0 {
        format!("worst {worst:.6} cents")
    } else {
        String::from("no pitch estimate")
    };
    println!("Pedals below C2, 16′ alone    {found}/15 fundamentals above −70 dBFS   {accuracy}");
}

fn expression(rate: usize) {
    let mut p = isolated(Some(2));
    for (n, note) in [(45, "A2"), (93, "A6")] {
        let mut levels = [0.; 3];
        for (i, level) in levels.iter_mut().enumerate() {
            p.set(EXPRESSION, if i == 0 { 0 } else { 127 });
            p.set(QUIET, u8::from(i == 2));
            let y = render(rate, p, n, rate / 2);
            *level = db(component(&y[rate / 4..], TAU * nominal(n) / rate as f64).0);
        }
        println!(
            "Swell at {note}   heel vs toe {:+.2} dB   Soft at toe {:+.2} dB",
            levels[0] - levels[1],
            levels[2] - levels[1]
        );
    }
}

fn percussion(rate: usize) {
    let mut p = isolated(None); // All nine stops at zero, borrowed harmonic only.
    p.set(PERC, 1);
    p.set(THIRD, 1);
    let mut levels = [0.; 3];
    for (i, level) in levels.iter_mut().enumerate() {
        p.set(FAST_DECAY, u8::from(i > 0));
        p.set(SOFT, u8::from(i == 2));
        let nominal_decay = if i == 0 { 4 * rate } else { rate };
        let len = rate / 20;
        let a = nominal_decay / 10;
        let b = nominal_decay * 7 / 10;
        let x = render(rate, p, 48, b + len);
        let at = |k| db(component(&x[k..k + len], TAU * nominal(67) / rate as f64).0);
        let slope = (at(a) - at(b)) * rate as f64 / (b - a) as f64;
        *level = at(a) + slope * (a + len / 2) as f64 / rate as f64;
        println!(
            "Percussion {:<11}  extrapolated −60 dB in {:.3} s",
            ["slow", "fast", "fast soft"][i],
            60. / slope
        );
    }
    println!(
        "Fast vs slow {:+.2} dB   soft vs normal {:+.2} dB",
        levels[1] - levels[0],
        levels[2] - levels[1]
    );

    // Keep the second strike at exactly the same motor position. Vary
    // the release of the first note, including an overlapping finger.
    let accent = |gap_ms: usize| {
        let mut o = Organ::new(rate as f64);
        o.configure(p);
        for _ in 0..rate / 10 {
            o.sample();
        }
        o.note(0, 60, true);
        let hold = rate * 9 / 10;
        for frame in 0..hold {
            if frame == hold - gap_ms * rate / 1000 {
                o.note(0, 60, false);
            }
            o.sample();
        }
        o.note(0, 69, true);
        let y: Vec<_> = (0..rate / 10).map(|_| f64::from(o.sample()[0])).collect();
        db(component(&y[rate / 50..], TAU * nominal(88) / rate as f64).0)
    };
    let full = accent(350);
    println!(
        "Second accent vs 350 ms rest   overlap {:+.2} dB   20 ms {:+.2} dB   100 ms {:+.2} dB",
        accent(0) - full,
        accent(20) - full,
        accent(100) - full
    );
}

fn coast(rate: usize) {
    let mut p = isolated(Some(2));
    let mut o = Organ::new(rate as f64);
    o.configure(p);
    o.note(0, 69, true);
    for _ in 0..rate / 2 {
        o.sample();
    }
    p.set(RUN, 0);
    o.configure(p);
    let t = rate / 4;
    let half = rate / 80;
    let y: Vec<_> = (0..t + half).map(|_| f64::from(o.sample()[0])).collect();
    let x = &y[t - half..];
    if x.iter().any(|v| db(v.abs()) > -80.) {
        let shift = shift(x, TAU * 440. / rate as f64, rate / 250);
        println!(
            "A4 after 250 ms with Run off   {:.1} Hz",
            440. * (1. + shift)
        );
    } else {
        println!("A4 after 250 ms with Run off   below −80 dBFS");
    }
}

fn modulation(x: &[f64], rate: usize, hz: f64) -> Vec<f64> {
    let step = TAU * hz / rate as f64;
    let window = (5.5 * rate as f64 / hz).round() as usize;
    let gap = window / 5;
    let mut changes: Vec<_> = x
        .windows(window + gap)
        .step_by(rate / 1000)
        .map(|v| 100. * shift(v, step, gap))
        .collect();
    changes.sort_by(f64::total_cmp);
    changes
}

fn scanner(rate: usize) {
    let mut p = isolated(Some(2));
    p.set(SWELL_VIB, 1);
    for mode in 0..3 {
        p.set(SCANNER, mode);
        let x = render(rate, p, 69, rate + rate / 10);
        let depths = modulation(&x[rate / 10..], rate, 440.);
        println!(
            "V{} at 440 Hz, 25th and 75th percentiles   {:+.3}%   {:+.3}%",
            mode + 1,
            depths[depths.len() / 4],
            depths[3 * depths.len() / 4]
        );
    }
    p.set(SCANNER, 3);
    let energy = |p| {
        render(rate, p, 83, rate)[rate / 10..]
            .iter()
            .map(|s| s * s)
            .sum::<f64>()
    };
    println!(
        "C1 at B5 vs bypass   {:+.2} dB",
        db((energy(p) / energy(isolated(Some(2)))).sqrt())
    );
}

fn cabinet(rate: usize) {
    let mut p = isolated(Some(2));
    p.set(DIRECT, 0);
    let mut o = Organ::new(rate as f64);
    o.configure(p);
    o.note(0, 93, true);
    let mut fast_tone = Vec::with_capacity(rate);
    for t in 0..=10 {
        if matches!(t, 0 | 1 | 4 | 5 | 10) {
            let [(_, h), (_, d)] = o.motion().rotors;
            println!("Leslie at {t:>2} s   horn {h:5.1} rpm   drum {d:5.1} rpm");
        }
        if t == 10 {
            break;
        }
        if matches!(t, 0 | 4) {
            p.set(FAST, u8::from(t == 0));
            o.configure(p);
        }
        for _ in 0..rate {
            let y = o.sample();
            if t == 3 {
                fast_tone.push(f64::from(y[0]));
            }
        }
    }
    let shifts = modulation(&fast_tone, rate, nominal(93));
    println!(
        "Tremolo at A6, left mic, 5th and 95th percentiles   {:+.2}%   {:+.2}%",
        shifts[shifts.len() / 20],
        shifts[19 * shifts.len() / 20]
    );
}

fn budget(rate: usize, frames: usize) {
    let blocks = 5 * rate / frames;
    let limit = 1e6 * frames as f64 / rate as f64;
    println!("Unpaced engine, {frames} frames at {rate} Hz   budget {limit:.1} µs");
    for (case, p, all) in [
        ("Dry", Panel::dry(), false),
        ("Lush", Panel::lush(), false),
        ("All 264", Panel::lush(), true),
    ] {
        let mut o = Organ::new(rate as f64);
        o.configure(p);
        if all {
            for m in 0..3 {
                for n in LOW..=HIGH {
                    o.note(m, n, true);
                }
            }
        } else {
            let parts: &[&[u8]] = &[&[60, 64, 67, 71], &[48, 52, 55], &[36]];
            for (m, notes) in parts.iter().enumerate() {
                for &n in *notes {
                    o.note(m, n, true);
                }
            }
        }
        let mut times = Vec::with_capacity(blocks);
        for _ in 0..blocks {
            let start = Instant::now();
            for _ in 0..frames {
                black_box(o.sample());
            }
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        let late = times.iter().filter(|&&t| t > limit).count();
        println!(
            "{case:<7}  p50 {:6.1} µs   p99 {:6.1} µs   {late}/{blocks} over",
            times[blocks / 2],
            times[blocks * 99 / 100]
        );
    }
}
pub fn report() {
    if env::args().nth(2).as_deref() == Some("listen") {
        return listen::render();
    }
    let arg = |n, default| {
        env::args()
            .nth(n)
            .map_or(default, |s| s.parse::<usize>().unwrap())
    };
    let rate = arg(2, 48000);
    let frames = arg(3, 64);
    assert!((32000..=192000).contains(&rate) && (1..=4096).contains(&frames));
    for (case, p) in [("Dry", Panel::dry()), ("Lush", Panel::lush())] {
        let y = render(rate, p, 60, rate / 20);
        let start = y
            .iter()
            .position(|x| db(x.abs()) > -70.)
            .expect("no onset within 50 ms");
        println!(
            "{case:<4} C4, first sample above −70 dBFS   {:.2} ms",
            1000. * start as f64 / rate as f64
        );
    }
    tuning(rate);
    pedal_bass(rate);
    expression(rate);
    percussion(rate);
    coast(rate);
    scanner(rate);
    cabinet(rate);
    budget(rate, frames);
}
