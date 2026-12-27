//! Motion shared by the forks and pickup rail.
//!
//! Several short-lived peaks recur at nearly fixed frequencies across notes.
//! These are effective modes of the assembly, observed through the *sum* of
//! the pickup flux gradients. There is no acoustic output from the case.

use crate::fork::{Row, WIDTH};
use crate::MultiplyAdd;
use std::f64::consts::{PI, TAU};

// Two nearby modes with opposite pickup projections. Frequency pair
// (Hz), amplitude loss (dB/s), spatial order and phase (radians).
const LOW_PAIRS: [(f64, f64, f64, f64, f64); 6] = [
    (43.8, 58.9, 63., 1., 2.00),
    (68.3, 80.4, 48., 3., 2.85),
    (89.8, 99.5, 51., 2., -2.39),
    (108.6, 121., 67., 5., 2.28),
    (132.8, 153.5, 75., 4., 1.08),
    (164., 186., 89., 6., 1.72),
];
// Two more rapidly damped resonances occur below several treble notes.
// The pair acts through the same hammer and pickup projections as the
// slower modes. Its losses are different on the two sides of the pair.
const SLOW: usize = LOW_PAIRS.len() + 1;
// Additional, much shorter resonances heard in roughly the first 40 ms
// of treble notes. Effective frequencies and losses estimated after
// projecting out the moving harmonic series of the struck tine.
const FAST_PAIRS: [(f64, f64, f64); 6] = [
    (816., 1045., 825.),
    (1390., 1614., 775.),
    (1817., 2078., 764.),
    (2480., 2862., 1085.),
    (3198., 3822., 1152.),
    (4518., 5211., 1386.),
];
const N: usize = SLOW + FAST_PAIRS.len();
// Effective modal mass (kg) and linearized aggregate pickup sensitivity
// (Wb turns/m). Only the ratio is well constrained by an impulse recording.
const MASS: f64 = 0.14;
const GRADIENT: f64 = 0.14;
// The shorter waves are strongest towards the treble end. Their
// projections onto the two alternating pickup strings differ in sign.
// Fit one shared sensitivity to the 1–8 kHz energy at the attack.
const FAST_GRADIENT: f64 = 3.35 * GRADIENT;
const TREBLE: f64 = -0.5;

#[derive(Clone, Copy)]
pub(crate) struct Location([f64; N]);

impl Location {
    pub fn new(key: u8) -> Self {
        let r = crate::scale_position(key);
        // The low modes are already audible under the middle register.
        // Their coupling grows more gradually towards the shortest tines
        // than the separate 225/506 Hz pair below.
        let position = r.clamp(0., 1.);
        let participation = 0.025 + 0.157 * position.powi(2);
        // Smooth envelopes and spatial nodes along the treble rail.
        let k = key as f64;
        let wave = |centre: f64, span: f64| (PI * (k - centre) / span).cos();
        let rise = ((k - 65.) / 12.).clamp(0., 1.);
        let end = ((k - 93.) / 15.).clamp(0., 1.);
        let upper = ((k - 76.) / 17.).clamp(0., 1.);
        let fast = [
            0.214 * wave(79., 24.),
            -0.174 * (0.77 - 0.23 * wave(81., 6.)),
            0.213 * wave(81., 21.),
            -0.192 * (0.88 + 0.12 * wave(82., 8.)),
            0.161 * upper * wave(86., 11.5),
            -0.188 * upper * wave(96.5, 23.),
        ];
        Self(std::array::from_fn(|i| {
            if let Some(&(_, _, _, order, phase)) = LOW_PAIRS.get(i) {
                participation * (PI * order * r + phase).cos()
            } else if i >= SLOW {
                rise * (1. - 0.55 * end) * fast[i - SLOW]
            } else {
                // A smooth treble-weighted projection with a node near F6.
                0.92 * position.powi(3) * (3. * PI * r - PI / 24.).cos()
            }
        }))
    }

    /// Change of velocity at the strike point per unit impulse. Both
    /// modes of a pair contribute to the mechanical reaction.
    pub fn inverse_mass(self) -> f64 {
        self.0.iter().map(|p| 2. * p * p).sum::<f64>() / MASS
    }
}

#[cfg_attr(test, derive(Clone))]
struct Mode {
    z: f64,
    v: f64,
    c: f64,
    s: f64,
    inv_omega: f64,
}

impl Mode {
    fn new(frequency: f64, loss: f64, dt: f64) -> Self {
        let omega = TAU * frequency;
        let (s, c) = (omega * dt).sin_cos();
        let decay = (-loss * dt / 8.685889638).exp();
        Self {
            z: 0.,
            v: 0.,
            c: c * decay,
            s: s * decay,
            inv_omega: 1. / omega,
        }
    }

    #[inline(always)]
    fn advance(&mut self, dv: f64) -> f64 {
        let v = self.v + dv;
        (self.z, self.v) = (self.z * self.c + v * self.s, v * self.c - self.z * self.s);
        self.z * self.inv_omega
    }
}

#[cfg_attr(test, derive(Clone))]
pub(crate) struct Harp {
    modes: [(Mode, Mode); N],
    impulse: [f64; N],
    x: [f64; N],
    v: [f64; N],
    dt: f64,
    excited: bool,
}

#[derive(Clone)]
pub(crate) struct Points {
    projection: [Row; N],
    fast: bool,
}
impl Points {
    pub fn new(locations: [Location; WIDTH]) -> Self {
        let full = locations
            .iter()
            .any(|l| l.0[SLOW..].iter().any(|v| *v != 0.));
        Self {
            projection: std::array::from_fn(|j| std::array::from_fn(|i| locations[i].0[j])),
            fast: full,
        }
    }
}

impl Harp {
    pub fn new(dt: f64) -> Self {
        Self {
            modes: std::array::from_fn(|i| {
                if let Some(&(a, b, loss, _, _)) = LOW_PAIRS.get(i) {
                    (Mode::new(a, loss, dt), Mode::new(b, loss, dt))
                } else if i >= SLOW {
                    let (a, b, loss) = FAST_PAIRS[i - SLOW];
                    (Mode::new(a, loss, dt), Mode::new(b, loss, dt))
                } else {
                    (Mode::new(225., 286., dt), Mode::new(506., 398., dt))
                }
            }),
            impulse: [0.; N],
            x: [0.; N],
            v: [0.; N],
            dt,
            excited: false,
        }
    }

    // Work-conjugate projections: use the same coefficients to
    // measure motion at the hammer as to distribute its impulse.
    #[inline(always)]
    pub fn motion(&self, location: Location) -> (f64, f64) {
        let (mut x, mut v) = (0., 0.);
        for i in 0..N {
            x = location.0[i].madd(self.x[i], x);
            v = location.0[i].madd(self.v[i], v);
        }
        (x, v)
    }

    #[inline(always)]
    pub fn motion_at_keys(&self, points: &Points) -> (Row, Row) {
        let mut x = [0.; WIDTH];
        let mut v = [0.; WIDTH];
        for j in 0..N {
            if j == SLOW && !points.fast {
                break;
            }
            for i in 0..WIDTH {
                let p = points.projection[j][i];
                x[i] = p.madd(self.x[j], x[i]);
                v[i] = p.madd(self.v[j], v[i]);
            }
        }
        (x, v)
    }
    #[inline(always)]
    pub fn drive_bank(&mut self, points: &Points, impulses: Row) {
        // Preserve the order of scalar additions along the keyboard.
        // Banks with no treble coupling skip the zero projections.
        for (j, sum) in self.impulse.iter_mut().enumerate() {
            if j == SLOW && !points.fast {
                break;
            }
            for i in 0..WIDTH {
                *sum += points.projection[j][i] * impulses[i];
            }
        }
        self.excited = true;
    }
    #[cfg(test)]
    #[inline(always)]
    pub fn drive(&mut self, location: Location, impulse: f64) {
        for (sum, p) in self.impulse.iter_mut().zip(location.0) {
            *sum += p * impulse;
        }
        self.excited = true;
    }

    #[inline]
    pub fn step(&mut self, current: [f64; 2]) -> [f64; 2] {
        if !self.excited {
            return [0.; 2];
        }
        // Use the transpose of the flux projection for magnetic reaction.
        let slow = GRADIENT * current[0] * self.dt;
        let fast = FAST_GRADIENT * (current[0] + TREBLE * current[1]) * self.dt;
        let mut displacement = [0.; 2];
        for (i, ((a, b), impulse)) in self.modes.iter_mut().zip(&mut self.impulse).enumerate() {
            let feedback = if i < SLOW { slow } else { fast };
            let first = a.advance((*impulse - feedback) * (1. / MASS));
            let second = b.advance((*impulse + feedback) * (1. / MASS));
            displacement[usize::from(i >= SLOW)] += second - first;
            self.x[i] = first + second;
            self.v[i] = a.v + b.v;
            *impulse = 0.;
        }
        let linkage = FAST_GRADIENT * displacement[1];
        [GRADIENT * displacement[0] + linkage, TREBLE * linkage]
    }

    pub fn reset(&mut self) {
        for (a, b) in &mut self.modes {
            a.z = 0.;
            a.v = 0.;
            b.z = 0.;
            b.v = 0.;
        }
        self.impulse.fill(0.);
        self.x.fill(0.);
        self.v.fill(0.);
        self.excited = false;
    }

    pub fn rest_if_quiet(&mut self) -> bool {
        if self.excited
            && self
                .modes
                .iter()
                .all(|(a, b)| a.z.abs() + a.v.abs() + b.z.abs() + b.v.abs() < 1e-8)
        {
            self.reset();
        }
        !self.excited
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_hammers_give_the_same_motion_as_individual_strikes() {
        let mut individual = Harp::new(1. / 352800.);
        let mut grouped = Harp::new(1. / 352800.);
        for first in (crate::LOW..=crate::HIGH).step_by(WIDTH) {
            let keys = std::array::from_fn(|i| Location::new(first + i as u8));
            let points = Points::new(keys);
            for step in 0..24 {
                let impulses = std::array::from_fn(|i| {
                    if (step + i) % 3 == 0 {
                        0.
                    } else {
                        0.0001 * (i + 1) as f64
                    }
                });
                grouped.drive_bank(&points, impulses);
                for (key, impulse) in keys.into_iter().zip(impulses) {
                    individual.drive(key, impulse);
                }
                let current = [0.0001, -0.0002];
                assert_eq!(grouped.step(current), individual.step(current));
                let (x, v) = grouped.motion_at_keys(&points);
                for (i, key) in keys.into_iter().enumerate() {
                    assert_eq!((x[i], v[i]), individual.motion(key));
                }
            }
        }
    }

    #[test]
    fn shared_modes_are_reciprocal_and_decay() {
        let a = Location::new(68);
        let b = Location::new(92);
        let mut l = Harp::new(1. / 44100.);
        let mut r = Harp::new(1. / 44100.);
        assert_eq!(l.step([0.; 2]), [0.; 2]);
        l.drive(a, 0.01);
        r.drive(b, 0.01);
        let mut peak = 0f64;
        let mut tail = 0f64;
        for n in 0..44100 {
            let [y, _] = l.step([0.; 2]);
            r.step([0.; 2]);
            assert!((l.motion(b).0 - r.motion(a).0).abs() < 1e-15);
            peak = peak.max(y.abs());
            if n > 41895 {
                tail = tail.max(y.abs());
            }
        }
        assert!(peak > 1e-8 && tail < 0.01 * peak);
        l.reset();
        assert_eq!(l.motion(b), (0., 0.));
        assert_eq!(l.step([0.; 2]), [0.; 2]);
    }
}
