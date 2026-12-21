//! A transformer-coupled, asymmetric gain stage. No cabinet, hiss or hum.
use std::f64::consts::PI;

pub(super) struct Preamp {
    poles: [f64; 4],
    state: [f64; 4],
    mids: [f64; 3],
    band: f64,
    low: f64,
    previous: f64,
    root: f64,
    magnetizing: f64,
    flux: f64,
}

impl Preamp {
    pub fn new(rate: f64) -> Self {
        let poles = [10., 138., 1580., 8380.].map(|f| {
            let g = (PI * f / rate).tan();
            g / (1. + g)
        });
        // Trapezoidal state-variable section for the broad midrange lift.
        let g = (PI * 792. / rate).tan();
        let a = 1. / (1. + g * (g + 1. / Self::Q));
        Self {
            poles,
            state: [0.; 4],
            mids: [a, g * a, g * g * a],
            band: 0.,
            low: 0.,
            previous: Self::BIAS,
            root: (1. + Self::BIAS * Self::BIAS).sqrt(),
            magnetizing: (PI * 8.5 / rate).tan(),
            flux: 0.,
        }
    }

    const Q: f64 = 1.02;
    const BIAS: f64 = 0.031;

    pub fn reset(&mut self) {
        self.state.fill(0.);
        self.band = 0.;
        self.low = 0.;
        self.previous = Self::BIAS;
        self.root = (1. + Self::BIAS * Self::BIAS).sqrt();
        self.flux = 0.;
    }

    #[inline]
    fn lowpass(&mut self, i: usize, x: f64) -> f64 {
        let delta = self.poles[i] * (x - self.state[i]);
        let y = self.state[i] + delta;
        self.state[i] = y + delta;
        y
    }

    #[inline]
    fn equalize(&mut self, input: f64) -> f64 {
        let ac = input - self.lowpass(0, input);
        let x = ac - 0.25 * self.lowpass(1, ac);
        let v = x - self.low;
        let [a, b, c] = self.mids;
        let band = a * self.band + b * v;
        let low = self.low + b * self.band + c * v;
        self.band = 2. * band - self.band;
        self.low = 2. * low - self.low;
        x + (0.636 / Self::Q) * band
    }

    #[inline]
    fn transformer(&mut self, x: f64, drive: f64) -> f64 {
        // Voltage integrates to core flux. With source resistance, a
        // normalized magnetizing current H(B) = B + B³ gives an implicit
        // high-pass whose saturation depends on both level and frequency.
        // Solve B + g H(B) = history + g Vin. The slope is always positive.
        let g = self.magnetizing;
        let target = self.flux + g * drive * x;
        let mut b = target / (1. + g);
        for _ in 0..2 {
            let t = g * b * b;
            b = (target + 2. * t * b) / (1. + g + 3. * t);
        }
        self.flux = 2. * b - self.flux;
        x - (1. + b * b) * b / drive
    }

    #[inline]
    pub fn process(&mut self, input: f64, amount: f64) -> f64 {
        let drive = 1.22 + 5.8 * amount * amount * amount;
        let z = self.equalize(input) * drive + Self::BIAS;
        // Exact interval average of x / sqrt(1+x²). Rationalizing the
        // divided difference removes the singularity at repeated samples.
        let root = (1. + z * z).sqrt();
        let saturated = (z + self.previous) / (root + self.root);
        self.previous = z;
        self.root = root;
        let zero = Self::BIAS / (1. + Self::BIAS * Self::BIAS).sqrt();
        let signal = (saturated - zero) / drive;
        // A shallow shelf after the gain stage rounds the upper partials
        // without removing the fundamentals of the last octave.
        let colored = signal + 0.482 * (self.lowpass(2, signal) - signal);
        let roll = self.lowpass(3, colored);
        let out = self.transformer(roll, 13. + 21. * amount * amount);
        input + amount * ((1.70 + 1.12 * amount) * out - input)
    }
}
