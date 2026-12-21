//! An optical phase shifter. Both channels see the current jack sample.
//! The left and right lamps run at different phases of the same cycle.
use std::f64::consts::{PI, TAU};

pub(super) const SPEED: f64 = 0.895;
const INTERVAL: usize = 32;
const PARAMS: usize = 10;

pub(super) struct Vibe {
    sample_rate: f64,
    integrators: [[f64; 4]; 2],
    controls: [f64; PARAMS],
    slope: [f64; PARAMS],
    remaining: usize,
    cold: bool,
}

impl Vibe {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            integrators: [[0.; 4]; 2],
            controls: [0.; PARAMS],
            slope: [0.; PARAMS],
            remaining: 0,
            cold: true,
        }
    }

    pub fn reset(&mut self) {
        self.integrators.fill([0.; 4]);
        self.remaining = 0;
        self.cold = true;
    }

    fn parameters(&self, frame: u64, amount: f64) -> [f64; PARAMS] {
        let phase = TAU * (frame as f64 * SPEED / self.sample_rate).fract();
        let offset = PI * SPEED * 0.055;
        // Model the lamp's fast dark interval and slower return. A logarithmic
        // conductance law makes the sweep non-sinusoidal in pitch as well.
        let depth = ((amount + 0.21) / 0.89).sqrt();
        let resistance = [phase + offset, phase - offset].map(|a| {
            let (s, c) = a.sin_cos();
            let cycle = a - 0.24 * s + 0.051 * (1. - c) + 0.036 * s * c - 0.02 * s * s;
            let wave = (0.5 * cycle).sin();
            let light = (8. * wave * wave).ln_1p() / 9f64.ln();
            3.53 * (0.5 - light) * depth
        });
        let average = 0.5 * (resistance[0] + resistance[1]);
        let mut values = [0.; PARAMS];
        for (ch, r) in resistance.into_iter().enumerate() {
            // Unequal phase capacitors. The lowest cell tracks less of
            // the lamp swing to keep the bass steady under a moving chord.
            let conductance = (-r).exp();
            let frequencies = [
                1475. * conductance,
                350. * (-0.24 * r).exp(),
                7100. * (-1.13 * r).exp(),
                2210. * conductance,
            ];
            for (k, f) in frequencies.into_iter().enumerate() {
                let g = PI * f / self.sample_rate;
                values[5 * ch + k] = g / (1. + g);
            }
            values[5 * ch + 4] = (0.42 * (r - average) - 0.02 * r + 0.033 * r * r).exp();
        }
        values
    }

    #[inline]
    pub fn process(&mut self, input: f64, amount: f64, frame: u64) -> [f64; 2] {
        if self.remaining == 0 {
            if self.cold {
                self.controls = self.parameters(frame, amount);
                self.cold = false;
            }
            let next = self.parameters(frame + INTERVAL as u64, amount);
            for (i, to) in next.into_iter().enumerate() {
                self.slope[i] = (to - self.controls[i]) / INTERVAL as f64;
            }
            self.remaining = INTERVAL;
        }
        // At low settings a little direct feed creates moving notches.
        // Track the audio-rate dial here, so disabling modulation cannot
        // cut off a residual wet sample between filter updates.
        let (wet, direct) = if amount < 0.62 {
            let f = amount / 0.62;
            (f * f * (3. - 2. * f) * PI * 0.5).sin_cos()
        } else {
            (1., 0.)
        };
        // Bilinear one-poles in integrator form are stable while sweeping.
        // Unequal emitter/collector gains also produce a little pulsation.
        let result = std::array::from_fn(|ch| {
            let mut x = input;
            for (stage, gain) in [1.099, 1.112, 1.134, 1.147].into_iter().enumerate() {
                let state = &mut self.integrators[ch][stage];
                let delta = self.controls[ch * 5 + stage] * (x - *state);
                let low = *state + delta;
                *state = low + delta;
                x = low - gain * (x - low);
            }
            let shifted = 0.85 * self.controls[ch * 5 + 4] * x;
            direct * input + wet * shifted
        });
        self.remaining -= 1;
        for (v, d) in self.controls.iter_mut().zip(self.slope) {
            *v += d;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lush_keeps_its_pitch_motion_without_detuning_the_bass() {
        // A sine and its quadrature give the phase of the moving filter
        // directly. Measure the mono signal over 60 ms, through a full cycle.
        let rate = 44_100.;
        let amount = f64::from(super::super::LUSH[1]) / 1000.;
        let interval = (rate * 0.060_f64).round() as usize;
        for (hz, lower, upper) in [(27.5, 0., 30.), (440., 11., 18.), (880., 6., 11.)] {
            let mut filters = [Vibe::new(rate), Vibe::new(rate)];
            let mut history = vec![0.; interval];
            let mut peak = 0_f64;
            for i in 0..(rate * 1.25) as usize {
                let angle = TAU * hz * i as f64 / rate;
                let (s, c) = angle.sin_cos();
                let frame = i as u64;
                let mut mono = |ch: usize, x| {
                    let [l, r] = filters[ch].process(x, amount, frame);
                    (l + r) / 2.
                };
                let phase = mono(0, s).atan2(mono(1, c)) - angle;
                let previous = std::mem::replace(&mut history[i % interval], phase);
                if i >= interval * 2 {
                    let delta = ((phase - previous + PI).rem_euclid(TAU) - PI) / (TAU * 0.060);
                    peak = peak.max(1200. * (1. + delta / hz).log2().abs());
                }
            }
            assert!((lower..upper).contains(&peak), "{hz} Hz: {peak} cents");
        }
    }
}
