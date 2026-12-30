//! Handoff from the audio callback to the display link. Only drawing
//! code does spectral analysis. A slow display can skip to current audio.
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};

const CAPACITY: usize = 16384;
pub const BANDS: usize = 192;
pub const ROWS: usize = 46;
pub type Row = [f32; BANDS];

pub struct Feed {
    ring: Box<[AtomicU32]>,
    head: AtomicU64,
    rate: AtomicU32,
}
impl Default for Feed {
    fn default() -> Self {
        Self {
            ring: (0..CAPACITY).map(|_| AtomicU32::new(0)).collect(),
            head: AtomicU64::new(0),
            rate: AtomicU32::new(48000),
        }
    }
}
impl Feed {
    /// Called on a change of audio device or instrument.
    pub fn reset(&self, rate: u32) {
        self.rate.store(rate.clamp(32000, 192000), Relaxed);
        self.head.store(0, Release);
    }
    pub fn publish(&self, stereo: &[f32]) {
        let mut head = self.head.load(Relaxed);
        for [l, r] in stereo.as_chunks::<2>().0 {
            self.ring[head as usize % CAPACITY].store(((l + r) * 0.5).to_bits(), Relaxed);
            head += 1;
        }
        self.head.store(head, Release);
    }
    fn at(&self, i: u64) -> f32 {
        f32::from_bits(self.ring[i as usize % CAPACITY].load(Relaxed))
    }
}

// Keep roughly 43 ms of audio at any device rate. A periodic Hann
// window eliminates the jump between the ends of the captured sound.
struct Analyzer {
    rate: u32,
    fft: Vec<[f32; 2]>,
    twiddle: Vec<[f32; 2]>,
    window: Vec<f32>,
    bands: Vec<(usize, f32)>,
}
impl Analyzer {
    fn new(rate: u32) -> Self {
        let n = match rate {
            0..=64000 => 2048,
            64001..=128000 => 4096,
            _ => 8192,
        };
        let step = TAU / n as f32;
        let twiddle = (0..n / 2)
            .map(|i| {
                let (s, c) = (i as f32 * step).sin_cos();
                [c, -s]
            })
            .collect();
        let window = (0..n)
            .map(|i| 2. * (1. - (i as f32 * step).cos()) / n as f32)
            .collect();
        // Log frequency, with a little extra space for the midrange.
        let bands = (1..n / 2)
            .map(|i| i as f32 * rate as f32 / n as f32)
            .take_while(|&f| f < 16000.)
            .map(|f| {
                let x = (f / 24.).log2().max(0.) / (16000f32 / 24.).log2();
                (
                    (x * (BANDS - 1) as f32).round() as usize,
                    (f / 400.).powf(0.46),
                )
            })
            .collect();
        Self {
            rate,
            fft: vec![[0.; 2]; n],
            twiddle,
            window,
            bands,
        }
    }
    fn analyze(&mut self, feed: &Feed, end: u64) -> Row {
        let n = self.fft.len();
        let shift = usize::BITS - n.ilog2();
        for (i, w) in self.window.iter().enumerate() {
            let x = end.checked_sub((n - i) as u64).map_or(0., |t| feed.at(t));
            self.fft[i.reverse_bits() >> shift] = [x * w, 0.];
        }
        let mut size = 2;
        while size <= n {
            for block in self.fft.chunks_exact_mut(size) {
                let (lo, hi) = block.split_at_mut(size / 2);
                for (j, (a, b)) in lo.iter_mut().zip(hi).enumerate() {
                    let [c, s] = self.twiddle[j * (n / size)];
                    let [r, i] = [b[0] * c - b[1] * s, b[0] * s + b[1] * c];
                    *b = [a[0] - r, a[1] - i];
                    *a = [a[0] + r, a[1] + i];
                }
            }
            size *= 2;
        }
        let mut peaks = [0.0f32; BANDS];
        for (&[r, i], &(band, tilt)) in self.fft[1..].iter().zip(&self.bands) {
            peaks[band] = peaks[band].max((r * r + i * i) * tilt);
        }
        // Spread the amplitude of each partial over neighbouring display
        // bins. Low frequency FFT bins span multiple bands on the log axis.
        let mut row = [0.0f32; BANDS];
        for (i, p) in peaks.into_iter().enumerate() {
            if p < 1e-8 {
                continue;
            }
            let level = ((10. * p.log10() + 78.) / 57.).clamp(0., 1.12);
            let width = if i < 53 { 6 } else { 4 };
            let left = i.saturating_sub(width);
            for (offset, bin) in row[left..=(i + width).min(BANDS - 1)]
                .iter_mut()
                .enumerate()
            {
                let j = left + offset;
                let distance = i.abs_diff(j) as f32 / (width + 1) as f32;
                *bin = bin.max(level * level * (1. - distance * distance).powi(2));
            }
        }
        // Gentle smoothing along frequency, independent of note timing.
        let mut out = row;
        for (a, b) in out[2..].iter_mut().zip(row.windows(5)) {
            *a = (b[0] + 4. * b[1] + 6. * b[2] + 4. * b[3] + b[4]) * 0.0625;
        }
        out
    }
}

pub struct Spectrum {
    analyzer: Analyzer,
    rows: Box<[Row]>,
    cursor: u64,
    last: u64,
    pub(super) energy: f32,
    elapsed: f32,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self {
            analyzer: Analyzer::new(48000),
            rows: vec![[0.; BANDS]; ROWS].into_boxed_slice(),
            cursor: 0,
            last: 0,
            energy: 0.,
            elapsed: 0.,
        }
    }
}
impl Spectrum {
    pub fn row(&self, age: usize) -> &Row {
        &self.rows[age]
    }
    pub(super) fn falloff(&self, seconds: f32) -> f32 {
        (-self.elapsed / seconds).exp()
    }
    pub(super) fn has_history(&self) -> bool {
        self.rows.iter().flatten().any(|&v| v > 0.)
    }
    /// Advance history on the audio clock, not once per display redraw.
    pub fn update(&mut self, feed: &Feed) -> bool {
        let head = feed.head.load(Acquire);
        let rate = feed.rate.load(Relaxed);
        if head == self.last && rate == self.analyzer.rate {
            return false;
        }
        let hop = u64::from(rate) / 40;
        let elapsed = head.saturating_sub(self.last) as f32 / rate as f32;
        if rate != self.analyzer.rate || head < self.last || elapsed > 1. {
            if rate != self.analyzer.rate {
                self.analyzer = Analyzer::new(rate);
            }
            self.rows.fill([0.; BANDS]);
            self.cursor = head.saturating_sub(hop);
            // Clear any lingering peak meter as well as the history.
            self.elapsed = f32::INFINITY;
        } else {
            self.elapsed = elapsed;
        }
        self.last = head;
        let count = ((head - self.cursor) / hop).min(ROWS as u64 - 1) as usize;
        if count > 0 {
            self.rows.copy_within(0..ROWS - count, count);
            for age in 1..count {
                self.rows[age] = self.rows[count];
            }
            self.cursor = head - head % hop;
        }
        let peaks = self.analyzer.analyze(feed, head);
        let mut energy = 0.0f32;
        let decay = self.falloff(0.094);
        for (x, p) in self.rows[0].iter_mut().zip(peaks) {
            *x = p.max(*x * decay);
            if *x < 0.0001 {
                *x = 0.;
            }
            energy = energy.max(*x);
        }
        self.energy = energy;
        true
    }
}
