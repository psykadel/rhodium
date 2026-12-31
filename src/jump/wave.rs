//! Two filter positions for each key. Bake both the gain and the phase
//! of the harmonics into a pair of periodic waves at device open.
use super::{fft::Transform, previous_profile, CARDS, ROTATING};
use crate::{KEYS, LOW};
use std::f32::consts::{PI, SQRT_2, TAU};

pub(super) const PERIOD: usize = 2048;
const FRACTION: u32 = u32::BITS - PERIOD.ilog2();
const MASK: u32 = (1 << FRACTION) - 1;
pub(super) const CYCLE: f32 = (1u64 << u32::BITS) as f32;

pub(super) struct Ramp {
    pub steps: [[f32; 4]; CARDS],
    pub release: f32,
    pub bass: f32,
    pub start: [f32; 2],
    decay: [f32; 2],
    sustain: f32,
    // Open saw and the change when closing the filter, including a
    // duplicate of the first pair for interpolation across the wrap.
    wave: [[f32; 2]; PERIOD + 1],
}

impl Ramp {
    // A negative value opens the filter a little past its steady
    // position. Upper notes have a short bright edge before settling.
    #[inline]
    pub fn filter(&self, envelope: &mut [f32; 2]) -> f32 {
        let [fast, slow] = *envelope;
        if fast + slow.abs() < 1e-5 {
            return self.sustain;
        }
        *envelope = [fast * self.decay[0], slow * self.decay[1]];
        self.sustain + fast + slow
    }

    #[inline]
    pub fn saw(&self, phase: u32, shade: f32) -> f32 {
        let i = (phase >> FRACTION) as usize;
        let t = (phase & MASK) as f32 * (1. / (1 << FRACTION) as f32);
        let [a, b] = self.wave[i];
        let [c, d] = self.wave[i + 1];
        (a + (c - a) * t) + shade * (b + (d - b) * t)
    }
}

// For each rotating tuning, measure the low and high saw of the left
// layer, then those of the shared layer. Values are cents from A440.
// Low octaves in the recording track differently from the upper keys.
fn steps(rate: f32, hz: f32, note: f32) -> [[f32; 4]; CARDS] {
    let upper = [
        [2.00, 18.75, 0.62, 15.44],
        [3.06, 19.60, 2.60, 19.17],
        [2.50, 18.60, 3.15, 19.64],
        [3.67, 19.86, 2.40, 18.56],
        [2.49, 17.01, 3.68, 19.96],
        [-1.18, 19.28, 2.05, 16.73],
        [1.32, 15.97, -1.65, 18.97],
        [-1.43, 19.31, 1.58, 16.21],
    ];
    // In the bass we can time individual saw resets in both octaves.
    // Each row gives the two oscillators at MIDI 24, then at MIDI 36.
    // The same pattern follows one position later in the other layer.
    let bass = [
        [0., 14.54, 0.26, 16.00],
        [10.40, 21.70, 6.25, 19.78],
        [-3.84, 10.56, -1.82, 13.23],
        [-1.85, 16.15, -0.20, 17.06],
        [-1.38, 11.56, -0.58, 13.58],
        [-3.04, 14.25, -2.85, 16.13],
        [-0.17, 10.46, -0.19, 12.19],
    ];
    let low = ((36. - note) / 12.).clamp(0., 1.);
    let high = ((note - 36.) / 24.).clamp(0., 1.);
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let anchor = if i < ROTATING {
                let row = bass[if j < 2 { i } else { previous_profile(i) }];
                let k = j % 2;
                row[k + 2] + low * (row[k] - row[k + 2])
            } else {
                [0.45, 15.70, 2.42, 18.68][j]
            };
            let cents = anchor + high * (upper[i][j] - anchor);
            hz * CYCLE * 2.0f32.powf(cents / 1200.) / rate
        })
    })
}

// Complex response relative to an ideal saw. The phase rotations fit
// the timing of the partials independently of the spectral balance.
fn response(f: f32, bass: f32) -> [f32; 2] {
    let mut h = [1., 0.];
    let mut section = |[nr, ni]: [f32; 2], [dr, di]: [f32; 2]| {
        let scale = 1. / (dr * dr + di * di);
        let a = (nr * dr + ni * di) * scale;
        let b = (ni * dr - nr * di) * scale;
        h = [h[0] * a - h[1] * b, h[0] * b + h[1] * a];
    };
    for (center, q, db) in [
        (149., 0.79, -3.9),
        (1095., 0.97, -4.15),
        (2900., 0.94, 2.75),
        (785., 0.56, -2.1 * bass),
    ] {
        let g = 10f32.powf(db / 40.);
        let r = f / center;
        let re = 1. - r * r;
        section([re, r * g / q], [re, r / (g * q)]);
    }
    for (center, q) in [(163., 1.276), (365., 0.915), (9735., 2.12)] {
        let r = f / center;
        let re = 1. - r * r;
        section([re, -r / q], [re, r / q]);
    }
    for fc in [7500., 10250.] {
        let r = f / fc;
        section([1., 0.], [1. - r * r, SQRT_2 * r]);
    }
    // Keep the low cutoff of the linear path in the wave. The output
    // stage can then remove difference tones independently.
    for _ in 0..2 {
        section([0., f], [22., f]);
    }
    h
}

// Movement from the open to the closed spectrum. In the upper register
// the first few milliseconds have a resonant edge around 2 kHz and
// a small phase lag. Store both in the wave, so opening the filter
// moves individual partials without delaying the start of the note.
fn movement([x, y]: [f32; 2], f: f32, bass: f32) -> [f32; 2] {
    let upper = 1. - bass;
    let r = f / (2830. + 3270. * upper);
    let offset = 0.98 * (f / 1960. - 1960. / f);
    let peak = 1. + 0.41 * upper / (1. + offset * offset);
    let gain = peak / (1. + r * r * r);
    let (s, c) = (-TAU * f * 0.000016 * upper).sin_cos();
    [gain * (c * x - s * y) - x, gain * (s * x + c * y) - y]
}

pub(super) fn ramps(rate: f32) -> Vec<Ramp> {
    let transform = Transform::new(PERIOD, true);
    let mut spectrum = vec![[0.; 2]; PERIOD];
    let mut tables = Vec::with_capacity(KEYS);
    // Even at full upward bend, wheel depth and oscillator detune
    // the highest partial must stay below Nyquist.
    let limit = (0.41 * rate).min(21000.);
    for key in 0..KEYS {
        let note = key as f32 + LOW as f32;
        let hz = 440. * 2.0f32.powf((note - 69.) / 12.);
        let bass = ((60. - note) / 24.).clamp(0., 1.);
        let trim = 1. + 0.021 * bass;
        spectrum.fill([0.; 2]);
        for h in 1..=(limit / hz) as usize {
            let f = hz * h as f32;
            let [re, im] = response(f, bass);
            let z = (f / 6650.).powi(3);
            let peak = 1. + 0.625 * bass * z / (1. + z);
            // Compensate the two-sample average in the output stage.
            let gain = -2. * trim * peak / ((PI * f / rate).cos() * PI * h as f32);
            // One inverse FFT gives the open wave in the real part and
            // its change in the imaginary part. Combine each harmonic
            // with its negative frequency conjugate before transforming.
            let [a, b] = [gain * im, -gain * re];
            let [c, d] = movement([a, b], f, bass);
            spectrum[transform.index(h)] = [0.5 * (a - d), 0.5 * (b + c)];
            spectrum[transform.index(PERIOD - h)] = [0.5 * (a + d), 0.5 * (c - b)];
        }
        transform.run(&mut spectrum);
        let fast = 1.14 - 0.28 * bass;
        let sustain = 0.80 * bass;
        tables.push(Ramp {
            steps: steps(rate, hz, note),
            release: 1. - (-1. / (rate * (0.038 + 0.002 * bass))).exp(),
            bass,
            start: [fast, 1. - sustain - fast],
            decay: [0.00135 + 0.0067 * bass, 0.018 + 0.228 * bass]
                .map(|t| (-1. / (rate * t)).exp()),
            sustain,
            wave: std::array::from_fn(|i| spectrum[i % PERIOD]),
        });
    }
    tables
}
