//! Only velocity distributions cross from the audio callback to disk.
//! There is no event list, note number, channel, device name or audio.
use rhodium::{
    midi::{touch, Event},
    HIGH, LOW,
};
use std::{
    fmt::Write,
    sync::atomic::{AtomicI8, AtomicU32, Ordering::*},
};

type Bins = [AtomicU32; 128];

struct Histogram {
    input: Bins,
    output: Bins,
}

impl Histogram {
    fn new() -> Self {
        let bins = || std::array::from_fn(|_| AtomicU32::new(0));
        Self {
            input: bins(),
            output: bins(),
        }
    }
}

const STEPS: usize = 9;
const REGISTERS: [&str; 3] = ["low", "middle", "high"];

pub struct Touch {
    pub feel: super::feel::Feel,
    pub curve: [AtomicI8; 2],
    last: [AtomicU32; 2],
    count: AtomicU32,
    bins: Vec<Histogram>,
}

impl Touch {
    pub fn new(curves: [i8; 2], feel: super::feel::Feel) -> Self {
        Self {
            feel,
            curve: curves.map(AtomicI8::new),
            last: [const { AtomicU32::new(0) }; 2],
            count: AtomicU32::new(0),
            bins: (0..2 * STEPS * REGISTERS.len())
                .map(|_| Histogram::new())
                .collect(),
        }
    }

    /// Runs on real MIDI only. Note-off speed, CC19 and fractional strikes survive.
    pub fn map(&self, event: Event, grand: bool) -> Event {
        let Event::Note(n @ LOW..=HIGH, v, a) = event else {
            return event;
        };
        if v <= 0. {
            return event;
        }
        let instrument = usize::from(grand);
        let curve = self.curve[instrument].load(Relaxed);
        let bin = |x: f64| (x * 127.).round().clamp(1., 127.) as usize;
        let raw = bin(v);
        let incoming = if grand { v } else { self.feel.strike(v, raw) };
        let played = touch(incoming, curve);
        let out = bin(played);
        self.last[instrument].store(((raw << 8) | out) as u32, Relaxed);
        let register = usize::from(n >= 48) + usize::from(n >= 72);
        let h = &self.bins[(instrument * STEPS + (curve + 4) as usize) * 3 + register];
        h.input[raw].fetch_add(1, Relaxed);
        h.output[out].fetch_add(1, Relaxed);
        self.count.fetch_add(1, Release);
        Event::Note(n, played, a)
    }

    pub fn last(&self, grand: bool) -> Option<(u8, u8)> {
        let m = self.last[usize::from(grand)].load(Relaxed);
        (m != 0).then_some(((m >> 8) as u8, m as u8))
    }
    pub fn count(&self) -> u32 {
        self.count.load(Acquire)
    }

    /// Skip an intermediate snapshot if a strike arrived partway through it.
    /// The main thread retries at the next checkpoint, or once audio has stopped.
    pub fn snapshot(&self, expected: u32) -> Option<String> {
        let mut text = String::from(HEADER);
        let mut total = 0;
        for (set, group) in self.bins.as_chunks::<3>().0.iter().enumerate() {
            let name = ["Rhodes", "Grand"][set / STEPS];
            let curve = (set % STEPS) as i8 - 4;
            for direction in ["input", "played"] {
                let mut all = [0u64; 128];
                for (label, h) in REGISTERS.iter().zip(group) {
                    let src = if direction == "input" {
                        &h.input
                    } else {
                        &h.output
                    };
                    let bins = std::array::from_fn(|i| u64::from(src[i].load(Relaxed)));
                    for (sum, n) in all.iter_mut().zip(bins) {
                        *sum += n;
                    }
                    row(&mut text, name, curve, label, direction, &bins);
                }
                total += row(&mut text, name, curve, "all", direction, &all);
            }
        }
        (total == 2 * u64::from(expected) && self.count() == expected).then_some(text)
    }
}

pub const HEADER: &str =
    "instrument,touch,register,velocity,strikes,p50,p90,p95,max,at_least_110,at_127,histogram\n";

fn row(
    text: &mut String,
    name: &str,
    curve: i8,
    register: &str,
    direction: &str,
    bins: &[u64; 128],
) -> u64 {
    let count: u64 = bins.iter().sum();
    if count == 0 {
        return 0;
    }
    let percentile = |q: u64| {
        let mut sum = 0;
        bins.iter()
            .position(|n| {
                sum += n;
                sum * 100 >= count * q
            })
            .unwrap()
    };
    let hard: u64 = bins[110..].iter().sum();
    write!(
        text,
        "{name},{curve},{register},{direction},{count},{},{},{},{},{hard},{},",
        percentile(50),
        percentile(90),
        percentile(95),
        percentile(100),
        bins[127]
    )
    .unwrap();
    let mut space = "";
    for (v, n) in bins.iter().enumerate().filter(|(_, n)| **n != 0) {
        write!(text, "{space}{v}:{n}").unwrap();
        space = " ";
    }
    text.push('\n');
    count
}
