//! Passive filters and anti-aliasing for the organ signal path.
use std::f32::consts::PI;

pub(super) struct Pole {
    a: f32,
    z: f32,
}
impl Pole {
    pub fn new(rate: f32, hz: f32) -> Self {
        let g = (PI * hz / rate).tan();
        Self {
            a: g / (1. + g),
            z: 0.,
        }
    }
    pub fn clear(&mut self) {
        self.z = 0.;
    }
    pub fn low(&mut self, x: f32) -> f32 {
        let v = self.a * (x - self.z);
        let y = self.z + v;
        self.z = y + v;
        if self.z.abs() < 1e-14 {
            self.z = 0.;
        }
        y
    }
    pub fn high(&mut self, x: f32) -> f32 {
        x - self.low(x)
    }
}

// Match the exponential decay of the contact and percussion networks.
// A sampled pole alone gives the treble an unwanted boost. Blending
// in 9% of the previous state nearly cancels the leading gain error (the
// ideal small-step weight satisfies b(1-b) = 1/12).
#[derive(Clone, Copy)]
pub(super) struct Shunt {
    step: f32,
    state: f32,
}
impl Shunt {
    pub fn new(rate: f32, hz: f32) -> Self {
        Self {
            step: 1. - (-std::f32::consts::TAU * hz / rate).exp(),
            state: 0.,
        }
    }
    pub fn clear(&mut self) {
        self.state = 0.;
    }
    pub fn low(&mut self, x: f32) -> f32 {
        let old = self.state;
        self.state += self.step * (x - self.state);
        if self.state.abs() < 1e-14 {
            self.state = 0.;
        }
        self.state + 0.09 * (old - self.state)
    }
}

// Polyphase allpass sections. The two branches approximate a half-sample
// separation. Coefficients fitted to the phase error from DC to 0.82 of
// Nyquist. Reversing the pair on decimation keeps a linear path flat.
#[derive(Default)]
struct HalfBand([f32; 4]);
impl HalfBand {
    fn pair(&mut self, mut v: [f32; 2]) -> [f32; 2] {
        const A: [f32; 4] = [0.084129766, 0.29611072, 0.56062555, 0.8424851];
        for i in 0..4 {
            let x = v[i % 2];
            let y = self.0[i] + A[i] * x;
            let z = x - A[i] * y;
            self.0[i] = if z.abs() < 1e-14 { 0. } else { z };
            v[i % 2] = y;
        }
        v
    }
}

#[derive(Default)]
pub(super) struct DoubleRate {
    up: HalfBand,
    down: [HalfBand; 2],
}
impl DoubleRate {
    pub fn process(&mut self, x: f32, mut stage: impl FnMut(f32) -> [f32; 2]) -> [f32; 2] {
        let [a, b] = self.up.pair([x, x]);
        let even = stage(a);
        let odd = stage(b);
        std::array::from_fn(|i| {
            let [p, q] = self.down[i].pair([odd[i], even[i]]);
            0.5 * (p + q)
        })
    }
}

// Trapezoidal state-variable section. The complementary outputs share
// exactly the same denominator, even at the crossover frequency.
pub(super) struct Resonator {
    g: f32,
    damping: f32,
    scale: f32,
    current: f32,
    charge: f32,
}
impl Resonator {
    pub fn new(rate: f32, hz: f32, damping: f32) -> Self {
        Self::section((PI * hz / rate).tan(), damping)
    }
    // Preserve the analog decay and ringing frequency of an underdamped
    // driver near the top of the tonewheel range. Map its two poles to
    // z = exp(p/rate), then recover the state-variable coefficients using
    // (z - 1)/(z + 1). Return the high-pass mix for the numerator.
    pub fn matched_lowpass(rate: f32, hz: f32, q: f32) -> (Self, f32) {
        debug_assert!(q > 0.5);
        let w = std::f32::consts::TAU * hz / rate;
        let decay = w / (2. * q);
        let radius = (-decay).exp();
        let re = radius * (w * w - decay * decay).sqrt().cos();
        let lo = 1. + radius * radius - 2. * re;
        let hi = 1. + radius * radius + 2. * re;
        let g = (lo / hi).sqrt();
        let damping = 2. * (1. - radius * radius) / (lo * hi).sqrt();
        // Cancel the leading magnitude error of the sampled pole pair.
        (Self::section(g, damping), -w * w / 6.)
    }
    fn section(g: f32, damping: f32) -> Self {
        Self {
            g,
            damping,
            scale: 1. / (1. + g * (g + damping)),
            current: 0.,
            charge: 0.,
        }
    }
    pub fn clear(&mut self) {
        self.current = 0.;
        self.charge = 0.;
    }
    pub fn split(&mut self, x: f32) -> [f32; 3] {
        let band = (self.current + self.g * (x - self.charge)) * self.scale;
        let low = self.charge + self.g * band;
        let high = x - low - self.damping * band;
        self.current = 2. * band - self.current;
        self.charge = 2. * low - self.charge;
        if self.charge.abs() < 1e-14 && self.current.abs() < 1e-14 {
            self.clear();
        }
        [low, band, high]
    }
}
