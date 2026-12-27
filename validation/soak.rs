//! Repeated headless playback on one engine, with no resets between passes.
//! Build as a standalone executable so the allocator never runs in the app.
use rhodium::{
    midi::{touch, Decoder, Event, Queue},
    studio::{Studio, DRY, LUSH},
    Instrument, Quality, KEYS,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

mod score;

const RATE: usize = 48000;
const FRAMES: usize = 64;
const SECONDS: usize = 34;
const BLOCKS: usize = RATE * SECONDS / FRAMES;

struct Meter;
#[global_allocator]
static METER: Meter = Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Count calls without allocating, then forward each operation with
// its original pointer and layout to the same system allocator.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        FREES.fetch_add(1, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let passes: usize = std::env::args()
        .nth(1)
        .map_or(1, |s| s.parse().expect("pass count"));
    assert!((1..=10000).contains(&passes));
    let mut piano = Instrument::new(RATE as f64, Quality::Live);
    let mut studio = Studio::new(RATE as f64, LUSH);
    let queue = Queue::new();
    let mut decoder = Decoder::default();
    let events = score::performance().0;
    let strikes = events.iter().filter(|(_, b)| b[0] == 144).count();
    assert_eq!(strikes, 105);
    let mut times = vec![0u64; BLOCKS];
    let effects = [
        LUSH,
        DRY,
        [250, 800, 610, 260],
        LUSH,
        [720, 400, 0, 520],
        [970, 930, 760, 910],
        LUSH,
    ];
    let started = Instant::now();
    println!("pass,seconds,strikes,volume,bass,touch,peak,rms,allocs,frees,p50_us,p99_us,over_budget,elapsed_s");
    for pass in 0..passes {
        let curve = [3, 0, -1, 1, -2, 2, 4, -4, -3][pass % 9];
        let volume = [0.8, 0.68, 0.9, 1., 0.62][pass % 5];
        let bass = [1., 0.78, 0.49, 0.24, 0., 0.9, 1.][pass % 7];
        let offset = pass * RATE * SECONDS;
        let mut peak = 0f32;
        let mut sum = 0.;
        let a = ALLOCS.load(Relaxed);
        let f = FREES.load(Relaxed);
        for (time, bytes) in &events {
            let frame = (*time as f64 * RATE as f64 / score::RATE).round() as u64;
            queue.push(offset as u64 + frame, bytes);
        }
        piano.controls(volume, bass);
        for (block, duration) in times.iter_mut().enumerate() {
            let start = Instant::now();
            let interval = 5 * RATE / FRAMES;
            if block % interval == 0 {
                studio.set(effects[(pass + block / interval) % effects.len()]);
            }
            for i in 0..FRAMES {
                let frame = offset + block * FRAMES + i;
                queue.events(frame as u64, &mut decoder, |e| {
                    match e {
                        Event::Note(k, v, a) if v > 0. => Event::Note(k, touch(v, curve), a),
                        _ => e,
                    }
                    .apply(&mut piano)
                });
                let dry = piano.sample();
                assert!(dry.abs() <= 1.);
                for y in studio.process(dry) {
                    assert!(y.abs() <= 1.);
                    peak = peak.max(y.abs());
                    sum += f64::from(y).powi(2);
                }
            }
            *duration = start.elapsed().as_nanos() as u64;
        }
        let allocs = ALLOCS.load(Relaxed) - a;
        let frees = FREES.load(Relaxed) - f;
        assert_eq!((allocs, frees), (0, 0), "heap traffic during playback");
        assert!(!queue.overflow.load(Relaxed));
        assert_eq!(decoder.pedal, 0);
        let seen: usize = (0..KEYS)
            .map(|i| {
                let (held, stamp) = piano.key_motion(i);
                assert!(!held);
                (stamp >> 7) as usize
            })
            .sum();
        assert_eq!(seen, (pass + 1) * strikes);
        assert!(peak > 0.02);
        let rms = (sum / (2 * RATE * SECONDS) as f64).sqrt();
        times.sort_unstable();
        let budget = (1_000_000_000_u64 * FRAMES as u64) / RATE as u64;
        let late = times.iter().filter(|&&t| t > budget).count();
        println!("{},{},{seen},{volume},{bass},{curve},{peak:.5},{rms:.6},{allocs},{frees},{:.3},{:.3},{late},{:.1}",
            pass + 1, (pass + 1) * SECONDS, times[BLOCKS / 2] as f64 / 1000.,
            times[BLOCKS * 99 / 100] as f64 / 1000., started.elapsed().as_secs_f64());
    }
    // Let the last damper and the longest return decay without a panic.
    for _ in 0..RATE * 16 {
        let x = piano.sample();
        assert!(x.is_finite() && studio.process(x).iter().all(|s| s.is_finite()));
    }
    assert!((0..KEYS).all(|i| !piano.sounding(i)));
    assert_eq!(piano.sample(), 0.);
    assert_eq!(studio.process(0.), [0.; 2]);
}
