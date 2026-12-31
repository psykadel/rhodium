//! Repeatable, headless checks of the JUMP output. Only use isolated
//! test notes and chords here. The reference performance stays private.
use rhodium::{
    jump::{spectrum::Feed, Synth},
    midi::Event,
    HIGH, LOW,
};
use std::{env, hint::black_box, time::Instant};

fn note(synth: &mut Synth, key: u8) {
    synth.event(0, Event::Note(key, 0.7, 0.));
}

fn listen() {
    const RATE: usize = 48000;
    let mut s = Synth::new(RATE as f64);
    std::fs::create_dir_all("target/jump").unwrap();
    for (name, keys, hold) in [
        ("octave", &[38, 50][..], RATE * 2),
        ("attack", &[62, 65, 69], RATE / 6),
        ("release", &[38, 50, 62, 65, 69], RATE),
    ] {
        s.clear();
        for &key in keys {
            note(&mut s, key);
        }
        let samples: Vec<_> = (0..hold + RATE * 3)
            .flat_map(|i| {
                if i == hold {
                    s.event(0, Event::Control(123, 0));
                }
                s.sample()
            })
            .collect();
        super::wave(&format!("target/jump/{name}.wav"), RATE as u32, 2, &samples);
    }
}

fn stereo(rate: usize) {
    let mut s = Synth::new(rate as f64);
    let mut held = [0.; 4];
    let mut tail = [[0.; 2]; 10];
    for _ in 0..8 {
        s.clear();
        for key in [38, 50, 62, 65, 69] {
            note(&mut s, key);
        }
        for _ in 0..rate {
            let [l, r] = s.sample().map(f64::from);
            for (sum, v) in held.iter_mut().zip([l, r, l + r, l - r]) {
                *sum += v * v;
            }
        }
        s.event(0, Event::Control(123, 0));
        for power in &mut tail {
            for _ in 0..rate / 10 {
                for (sum, v) in power.iter_mut().zip(s.sample()) {
                    *sum += f64::from(v).powi(2);
                }
            }
        }
    }
    let db = |x: f64| 10. * x.log10();
    println!(
        "Held chord    L/R {:+.2} dB    side/mid {:+.2} dB    correlation {:.3}",
        db(held[0] / held[1]),
        db(held[3] / held[2]),
        (held[2] - held[3]) / (4. * (held[0] * held[1]).sqrt())
    );
    for i in [1, 5, 9] {
        let level = |ch: usize| db(tail[i][ch] * rate as f64 / (rate / 10) as f64 / held[ch]);
        println!(
            "{:3}–{:4} ms after key up    L {:+.1} dB    R {:+.1} dB",
            i * 100,
            (i + 1) * 100,
            level(0),
            level(1)
        );
    }
}

fn budget(rate: usize, frames: usize) {
    let mut s = Synth::new(rate as f64);
    let feed = Feed::default();
    feed.reset(rate as u32);
    let mut block = vec![0.; frames * 2];
    let budget = frames as f64 * 1e6 / rate as f64;
    let mut times = vec![0.; 5 * rate / frames];
    for n in 0..8 {
        note(&mut s, 46 + 4 * n);
    }
    let mut key = LOW;
    for (i, elapsed) in times.iter_mut().enumerate() {
        let start = Instant::now();
        if i % 10 == 0 {
            note(&mut s, key);
            key = if key == HIGH { LOW } else { key + 1 };
            s.event(0, Event::Bend((i * 59 % 16384) as i16 - 8192));
            s.event(0, Event::Control(1, (i % 128) as u8));
        }
        for lr in block.as_chunks_mut::<2>().0 {
            *lr = s.sample();
        }
        feed.publish(black_box(&block));
        *elapsed = start.elapsed().as_secs_f64() * 1e6;
    }
    times.sort_unstable_by(f64::total_cmp);
    let n = times.len();
    println!("Eight voices and spectrum feed    {rate} Hz    {frames} frames");
    println!(
        "p50 {:.1} µs    p99 {:.1} µs    budget {budget:.1} µs    {}/{n} over",
        times[n / 2],
        times[99 * n / 100],
        times.iter().filter(|&&t| t > budget).count()
    );
}

pub fn report() {
    if env::args().nth(2).as_deref() == Some("listen") {
        return listen();
    }
    let arg = |i, default| {
        env::args()
            .nth(i)
            .map_or(default, |s| s.parse::<usize>().unwrap())
    };
    let rate = arg(2, 48000);
    let frames = arg(3, 64);
    assert!((32000..=192000).contains(&rate) && (1..=4096).contains(&frames));
    stereo(rate);
    budget(rate, frames);
}
