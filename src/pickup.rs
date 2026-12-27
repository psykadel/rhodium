//! Motion at the tine tip changes the flux linked by a passive pickup.
//! All distances are in metres. Positive y is away from the pole axis,
//! x runs laterally across the face of the pole.

use crate::MultiplyAdd;
use crate::{
    fork::{Row, WIDTH},
    LOW,
};

pub(crate) const COIL_R: f64 = 180.;
// 2.1 kΩ and 854 mH at the 1973 Stage 88 main lead (D. Morrin).
// The first 29 groups add to 35/3 single-coil impedances.
const COIL_L: f64 = 0.854 * 3. / 35.;
const CORE_L: f64 = 0.60 * COIL_L;
const CORE_RATE: f64 = std::f64::consts::TAU * 510.;
pub(crate) const SERIES_L: f64 = COIL_L - CORE_L;

// A lossy core contributes sL / (1 + sL/R) in series with the winding.
// The split and turnover are estimates. Use the same passive network for
// the local circulating currents and the two strings feeding the jack.
#[derive(Clone, Copy)]
pub(crate) struct Core {
    pub resistance: f64,
    pub blend: f64,
}

impl Core {
    pub fn new(dt: f64) -> Self {
        let g = 0.5 * dt * CORE_RATE;
        Self {
            resistance: CORE_L * CORE_RATE / (1. + g),
            blend: g / (1. + g),
        }
    }
}

// 88-key pickup wiring, Vintage Vibe Rev C drawing. A0..B6 and
// C7..C8 each run from their own hot lead to a common ground.
// Entries count coils sharing a pair of terminals, not jumper wires.
pub(crate) const MAIN: usize = 29;
pub(crate) const PARALLEL: [u8; 37] = [
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2,
    2, 1, 1, 1, 1,
];
pub(crate) const GROUPS: usize = PARALLEL.len();

pub(crate) fn group(key: u8) -> usize {
    let mut i = key - LOW;
    for (g, &n) in PARALLEL.iter().enumerate() {
        if i < n {
            return g;
        }
        i -= n;
    }
    unreachable!("note outside the harp")
}

// Three effective source regions across the single, bevelled pole. These
// are quadrature positions for the field, not the edges of the hardware.
const SIDE: f64 = 1.142e-3;
const RECESS: f64 = 1.843e-3;
const CENTRE: f64 = 0.1078;
const FLANK: f64 = (1. - CENTRE) * 0.5;
// A broad, nearly uniform field along the ridge. This is an effective
// inverse width squared, relative to the much narrower vertical field.
const LATERAL: f64 = 0.08;
// Conversion from the full coil's linkage gradient to the attraction
// of the permanent pole. Inferred from the pitch trajectories in the bass.
const MAGNET_BIAS: f64 = 0.02722;
const LINKAGE: f64 = 11e-9; // Wb turns m², estimated per coil

#[derive(Clone)]
pub(crate) struct Pickup {
    height: f64,
    gap: f64,
    arc: f64,
    gain: f64,
    fringe: f64,
    bias: f64,
    count: f64,
    dt: f64,
}

impl Pickup {
    pub fn new(key: u8, height: f64, gap: f64, length: f64, dt: f64) -> Self {
        let group = group(key);
        let count = f64::from(PARALLEL[group]);
        let winding = if group & 1 == 0 { 1. } else { -1. };
        let gain = LINKAGE * winding / count;
        let arc = 0.645 / length;
        Self {
            height,
            gap,
            arc,
            gain,
            // First-order sensitivity of the rest of the steel shaft
            // in the wider field. Fit a single coefficient across the
            // harp. Reversing the offset reverses this contribution.
            fringe: 1.029e9 * height * length,
            bias: MAGNET_BIAS * winding * count,
            count,
            dt,
        }
    }
}

// Transpose at device open. Adjacent tips are independent within a step,
// so their three field samples and reaction gradients can run in parallel.
#[derive(Clone)]
pub(crate) struct Pickups {
    height: Row,
    gap: Row,
    arc: Row,
    gain: Row,
    fringe: Row,
    bias: Row,
    count: Row,
    scale: Row,
    pole: f64,
    feedback: f64,
    blend: f64,
    magnetizing: Row,
    rest: Row,
    static_gradient: Row,
    gradient: Row,
    lateral_gradient: Row,
    history: Row,
    pub branch: Row,
}

impl Pickups {
    pub fn new(p: [&Pickup; WIDTH]) -> Self {
        let row = |f: fn(&Pickup) -> f64| p.map(f);
        let dt = p[0].dt;
        let core = Core::new(dt);
        let half_step = 0.5 * dt * (COIL_R + core.resistance);
        let denominator = SERIES_L + half_step;
        let mut state = Self {
            height: row(|p| p.height),
            gap: row(|p| p.gap),
            arc: row(|p| p.arc),
            gain: row(|p| p.gain),
            fringe: row(|p| p.fringe),
            bias: row(|p| p.bias),
            count: row(|p| p.count),
            scale: p.map(|p| p.count / denominator),
            pole: (SERIES_L - half_step) / denominator,
            feedback: dt * core.resistance / denominator,
            blend: core.blend,
            magnetizing: [0.; WIDTH],
            rest: [0.; WIDTH],
            static_gradient: [0.; WIDTH],
            gradient: [0.; WIDTH],
            lateral_gradient: [0.; WIDTH],
            history: [0.; WIDTH],
            branch: [0.; WIDTH],
        };
        for i in 0..WIDTH {
            (state.rest[i], state.static_gradient[i], _) = state.field(i, 0., 0.);
        }
        state.gradient = state.static_gradient;
        state
    }

    // Reciprocal squared-distance field at the ridge and the two
    // recessed shoulders. Both bending planes shorten the reach of
    // the tip. Use the same reciprocals for flux and both derivatives.
    #[inline(always)]
    fn field(&self, i: usize, y: f64, x: f64) -> (f64, f64, f64) {
        let z = self.height[i] + y;
        let g = self.arc[i].madd(y.madd(y, x * x), self.gap[i]);
        let lateral = LATERAL * x * x;
        let flank = g + RECESS;
        let a = z - SIDE;
        let b = z + SIDE;
        let centre = 1. / (g.madd(g, z * z) + lateral);
        let left = 1. / (a.madd(a, flank * flank) + lateral);
        let right = 1. / (b.madd(b, flank * flank) + lateral);
        let flux = FLANK.madd(left + right, CENTRE * centre);
        let c = CENTRE * centre * centre;
        let l = FLANK * left * left;
        let r = FLANK * right * right;
        let axial = 2. * self.arc[i] * (c.madd(g, (l + r) * flank));
        let dy = y.madd(axial, c.madd(z, l.madd(a, r * b)));
        let dx = x * (LATERAL.madd(c + l + r, axial));

        (
            self.gain[i] * self.fringe[i].madd(-y, flux),
            -self.gain[i] * (2. * dy + self.fringe[i]),
            -self.gain[i] * 2. * dx,
        )
    }
    #[inline(always)]
    pub fn sense(&mut self, y: Row, x: Row) -> Row {
        let mut delta = [0.; WIDTH];
        for i in 0..WIDTH {
            let (flux, dy, dx) = self.field(i, y[i], x[i]);
            self.gradient[i] = dy;
            self.lateral_gradient[i] = dx;
            delta[i] = flux - self.rest[i];
        }
        for i in 0..WIDTH {
            // Trapezoidal solve of the coil and its magnetic loss branch.
            // Linkage in the series circuit is 1/n of the full coil's.
            let u = self.scale[i] * delta[i];
            let last = self.branch[i];
            self.branch[i] = self.history[i] - u;
            self.magnetizing[i] += self.blend * (last + self.branch[i] - 2. * self.magnetizing[i]);
            self.history[i] = self
                .pole
                .madd(self.branch[i], self.feedback.madd(self.magnetizing[i], u));
        }
        delta
    }
    // Equal parallel coils carry i = I/n + j - mean(j). The common
    // drive is I - sum(j), and gradient already contains 1/n.
    // F = i dΦ/dy. Cancel the constant force at equilibrium but
    // keep the stiffness due to the magnet. The changing slope near
    // the pole shifts the pitch as the tine's orbit shrinks.
    #[inline(always)]
    pub fn force(&self, drive: Row) -> (Row, Row) {
        let mut f = [0.; WIDTH];
        let mut g = [0.; WIDTH];
        for i in 0..WIDTH {
            let current = self.count[i].madd(self.branch[i], drive[i]);
            f[i] = current.madd(
                self.gradient[i],
                self.bias[i] * (self.gradient[i] - self.static_gradient[i]),
            );
            g[i] = (current + self.bias[i]) * self.lateral_gradient[i];
        }
        (f, g)
    }

    pub fn clear(&mut self, i: usize) {
        self.gradient[i] = self.static_gradient[i];
        self.lateral_gradient[i] = 0.;
        self.branch[i] = 0.;
        self.magnetizing[i] = 0.;
        self.history[i] = 0.;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::HIGH;
    fn coils(key: u8, h: f64, g: f64, length: f64, dt: f64) -> Pickups {
        let pole = Pickup::new(key, h, g, length, dt);
        Pickups::new([&pole; WIDTH])
    }

    #[test]
    fn parallel_currents_cancel_for_common_motion() {
        for key in LOW..=HIGH {
            let mut p = coils(key, 0.0018, 0.0024, 0.08, 1. / 441000.);
            for y in [0.0001, -0.0001, 0.00002, 0.] {
                p.sense([y; WIDTH], [0.; WIDTH]);
                let n = p.count[0];
                let drive = -n * p.branch[0];
                let force = p.force([drive; WIDTH]).0[0];
                let rest = p.bias[0] * (p.gradient[0] - p.static_gradient[0]);
                // For three identical coils the sum can round before
                // force() subtracts it with a fused multiply-add. Bound
                // the rounding of the drive and of the final force.
                if n == 3. {
                    let bound = f64::EPSILON * ((drive * p.gradient[0]).abs() + rest.abs());
                    assert!((force - rest).abs() <= bound, "key {key}, y = {y}");
                } else {
                    // Multiplying by one or two is exact here.
                    assert_eq!(force, rest);
                }
            }
        }
    }

    #[test]
    fn parallel_currents_oppose_a_single_tine() {
        let dt = 1. / 441000.;
        for key in [LOW, 23, 45, 96, 99] {
            let mut p = coils(key, 0.0018, 0.0024, 0.08, dt);
            let n = p.count[0];
            let flux = p.sense([0.0001; WIDTH], [0.; WIDTH])[0];
            let rest = p.bias[0] * (p.gradient[0] - p.static_gradient[0]);
            // One tine moves. The other branches provide a return path.
            let reaction = p.force([-p.branch[0]; WIDTH]).0[0] - rest;
            assert!(reaction < 0.);
            let r = CORE_L * CORE_RATE;
            let first = COIL_R + r / (1. + dt * CORE_RATE * 0.5);
            let expected = -n * flux / (SERIES_L + dt * first * 0.5);
            assert!((reaction - (n - 1.) * expected * p.gradient[0]).abs() < 1e-15);
            // Solve the two free-decay exponents independently. The initial
            // slope fixes the share of each pole after the flux step.
            let sum = (COIL_R + r) / SERIES_L + CORE_RATE;
            let product = CORE_RATE * COIL_R / SERIES_L;
            let gap = (sum * sum - 4. * product).sqrt();
            let (slow, fast) = (0.5 * (sum - gap), 0.5 * (sum + gap));
            let weight = (first / SERIES_L - slow) / gap;
            for _ in 0..440 {
                p.sense([0.0001; WIDTH], [0.; WIDTH]);
            }
            let decay = |k: f64| ((2. - dt * k) / (2. + dt * k)).powi(440);
            let predicted = (1. - weight) * decay(slow) + weight * decay(fast);
            assert!((p.branch[0] / expected - predicted).abs() < 1e-12);
            p.clear(0);
            assert_eq!(p.force([0.; WIDTH]).0[0], 0.);
            assert_eq!(p.sense([0.; WIDTH], [0.; WIDTH])[0], 0.);
            assert_eq!(p.branch[0], 0.);
        }
    }

    #[test]
    fn alternating_groups_reverse_voltage_and_reaction_only() {
        let mut base = coils(LOW, 0.0018, 0.0024, 0.08, 1. / 441000.);
        let v = base.sense([0.001; WIDTH], [0.; WIDTH])[0];
        for key in LOW..=HIGH {
            let mut p = coils(key, 0.0018, 0.0024, 0.08, 1. / 441000.);
            let i = key - LOW;
            let (g, n) = match i {
                0..=23 => (i / 2, 2.),
                24..=77 => (12 + (i - 24) / 3, 3.),
                78..=83 => (30 + (i - 78) / 2, 2.),
                _ => (33 + (i - 84), 1.),
            };
            let scale = if g % 2 == 0 { 2. / n } else { -2. / n };
            assert_eq!(p.sense([0.; WIDTH], [0.; WIDTH])[0], 0.);
            assert_eq!(p.force([0.; WIDTH]).0[0], 0.);
            assert!((p.sense([0.001; WIDTH], [0.; WIDTH])[0] - scale * v).abs() < 1e-16);
            assert!((p.force([0.; WIDTH]).0[0] - base.force([0.; WIDTH]).0[0]).abs() < 1e-15);
            assert!(
                (p.force([0.002 / scale; WIDTH]).0[0] - base.force([0.002; WIDTH]).0[0]).abs()
                    < 1e-15
            );
        }
    }

    #[test]
    fn analytic_reaction_follows_flux_along_bent_path() {
        for (h, g, len) in [(0.0031, 0.0015, 0.15), (0.0011, 0.0025, 0.024)] {
            let p = coils(53, h, g, len, 1. / 441000.);
            let delta = 1e-8;
            for i in -20..=20 {
                let y = i as f64 * 0.0005;
                for x in [-0.0006, 0., 0.0004] {
                    let dy =
                        (p.field(0, y + delta, x).0 - p.field(0, y - delta, x).0) / (2. * delta);
                    let dx =
                        (p.field(0, y, x + delta).0 - p.field(0, y, x - delta).0) / (2. * delta);
                    let (flux, vertical, lateral) = p.field(0, y, x);
                    assert!((vertical - dy).abs() < 1e-9);
                    assert!((lateral - dx).abs() < 1e-9);
                    assert_eq!(p.field(0, y, -x), (flux, vertical, -lateral));
                }
            }
        }
    }
}
