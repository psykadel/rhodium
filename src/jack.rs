//! Two pickup strings feeding the passive Stage controls. Each string is
//! a series of parallel groups. The last octave has its own coupling cap.
//! The common return voltage must be solved before advancing either string.
use crate::pickup::{Core, COIL_R, MAIN, PARALLEL, SERIES_L};

const COUPLING: f64 = 4.7e-9;
const BOOST: f64 = 47e-9;
const POT: f64 = 10_000.;

pub(super) struct Circuit {
    rate: f64,
    inductive: [f64; 2],
    resistance: [f64; 2],
    blend: f64,
    magnetizing: [f64; 2],
    admittance: [f64; 2],
    treble_z: f64,
    treble_v: f64,
    boost_c: f64,
    boost_v: f64,
    prev: [f64; 2],
    older: [[f64; 2]; 2],
    pub current: [f64; 2],
    smoother: f64,
    pub volume: f64,
    pub bass: f64,
}

impl Circuit {
    pub fn new(rate: f64) -> Self {
        let rate = 2. * rate;
        // Trapezoidal companions at the midpoint of each oversampled step.
        let series = |sizes: &[u8]| sizes.iter().map(|&n| 1. / n as f64).sum::<f64>();
        let scale = [series(&PARALLEL[..MAIN]), series(&PARALLEL[MAIN..])];
        let core = Core::new(1. / rate);
        let inductive = scale.map(|n| 2. * SERIES_L * rate * n);
        let resistance = scale.map(|n| core.resistance * n);
        let treble_z = 1. / (2. * COUPLING * rate);
        Self {
            rate,
            inductive,
            resistance,
            blend: 2. * core.blend,
            magnetizing: [0.; 2],
            admittance: [
                (COIL_R * scale[0] + resistance[0] + inductive[0]).recip(),
                (COIL_R * scale[1] + resistance[1] + inductive[1] + treble_z).recip(),
            ],
            treble_z,
            treble_v: 0.,
            boost_c: 2. * BOOST * rate,
            boost_v: 0.,
            prev: [0.; 2],
            older: [[0.; 2]; 2],
            current: [0.; 2],
            smoother: 1. - (-1. / (rate * 0.006)).exp(),
            volume: 0.8,
            bass: 1.,
        }
    }

    #[inline(always)]
    pub fn step(&mut self, flux: [f64; 2], target: (f64, f64)) -> f64 {
        // The treble string's coupling capacitor makes the phase at C8
        // sensitive to integration error. Take two half steps with a
        // causal cubic midpoint of the four most recent linkage values.
        let mid = std::array::from_fn(|k| {
            (5. * (flux[k] - self.older[0][k]) + 15. * self.prev[k] + self.older[1][k]) / 16.
        });
        self.older = [self.prev, self.older[0]];
        self.advance(mid, target);
        self.advance(flux, target)
    }

    #[inline(always)]
    fn advance(&mut self, flux: [f64; 2], target: (f64, f64)) -> f64 {
        self.volume += self.smoother * (target.0 - self.volume);
        self.bass += self.smoother * (target.1 - self.bass);
        let [ym, yt] = self.admittance;
        let [m, t] = self.current;
        let drive = |k: usize| {
            (self.prev[k] - flux[k]) * self.rate
                + self.inductive[k] * self.current[k]
                + self.resistance[k] * self.magnetizing[k]
        };
        let main = drive(0);
        let top = drive(1) - self.treble_v;
        self.prev = flux;

        // The 50k reverse-taper pot bridges the 47 nF capacitor. Both
        // pickup strings see this load plus the 10k volume control.
        let rb = 50000. * (1. - self.bass).powi(3);
        let z = rb / (1. + self.boost_c * rb);
        let history = z * self.boost_c * self.boost_v;
        let load = POT + z;
        let voltage = (history + load * (ym * main + yt * top)) / (1. + load * (ym + yt));
        let i = ym * (main - voltage);
        let j = yt * (top - voltage);
        self.current = [2. * i - m, 2. * j - t];
        self.magnetizing[0] += self.blend * (i - self.magnetizing[0]);
        self.magnetizing[1] += self.blend * (j - self.magnetizing[1]);
        self.treble_v += 2. * self.treble_z * j;
        self.boost_v = if rb < 1e-7 {
            0.
        } else {
            2. * (history + z * (i + j)) - self.boost_v
        };
        POT * (self.current[0] + self.current[1]) * self.volume * self.volume
    }

    pub fn quiet(&self) -> bool {
        self.prev == [0.; 2]
            && self.older == [[0.; 2]; 2]
            && self.current.iter().all(|i| i.abs() < 1e-16)
            && self.magnetizing.iter().all(|i| i.abs() < 1e-16)
            && self.treble_v.abs() < 1e-12
            && self.boost_v.abs() < 1e-12
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn both_strings_match_complex_impedance_with_the_other_connected() {
        // Independent AC calculation using the drawing's group counts.
        // I = (Em Zt + Et Zm) / (Zm Zt + Zload (Zm + Zt)).
        const RATE: f64 = 441000.;
        const N: usize = 44100;
        for input in [0, 1] {
            for bass in [0., 0.5, 1.] {
                for f in [40., 120., 320., 2100., 2400., 4300., 12500.] {
                    // Drive the electrical solver directly at RATE.
                    let mut circuit = Circuit::new(RATE * 0.5);
                    circuit.volume = 1.;
                    circuit.bass = bass;
                    let step = TAU * f / RATE;
                    let (mut re, mut im) = (0., 0.);
                    for k in 0..2 * N {
                        let (s, c) = (k as f64 * step).sin_cos();
                        let mut phi = [0.; 2];
                        phi[input] = s;
                        let y = circuit.advance(phi, (1., bass));
                        if k >= N {
                            re += y * c;
                            im += y * s;
                        }
                    }
                    let w = 2. * RATE * (step * 0.5).tan();
                    let rb = 50000. * (1. - bass).powi(3);
                    let u = w * rb * 47e-9;
                    let z = rb / (1. + u * u);
                    let (rl, xl) = (10000. + z, -z * u);
                    let u = w / (TAU * 510.);
                    let core = 0.60 * 0.854 * w / (1. + u * u);
                    let (rm, xm) = (2100. + core * u, w * 0.40 * 0.854 + core);
                    let (rt, xt) = (0.5 * rm, 0.5 * xm - 1. / (w * 4.7e-9));
                    let (nr, nx) = if input == 0 { (rt, xt) } else { (rm, xm) };
                    let dr = rm * rt - xm * xt + rl * (rm + rt) - xl * (xm + xt);
                    let dx = rm * xt + xm * rt + rl * (xm + xt) + xl * (rm + rt);
                    let scale = -10000. * w * N as f64 * 0.5 / (dr * dr + dx * dx);
                    let (a, b) = (scale * (nr * dr + nx * dx), scale * (nr * dx - nx * dr));
                    assert!(
                        (re - a).hypot(im - b) < 1e-9 * a.hypot(b),
                        "input {input} f {f} bass {bass}: got {re}, {im}, expected {a}, {b}"
                    );
                }
            }
        }
    }
}
