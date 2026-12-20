use crate::beam::{self, Mode};
use std::f64::consts::TAU;

// Pitch in cents, small-signal decay in dB/s and effective pickup height
// in radii, followed by the effective strike speed factor. First two columns after key estimated from calibration takes.
// No strike data, waveforms or envelopes read by the engine.
const SCALE: &[(u8, f64, f64, f64, f64)] = &[
    (29, 5.0, 1.9, 0.730, 1.08),
    (35, 3.2, 1.95, 0.455, 0.72),
    (40, 5.5, 1.9, 0.580, 1.08),
    (45, 3.6, 2.0, 0.530, 0.96),
    (50, 6.5, 2.6, 0.280, 1.08),
    (55, 3.5, 2.65, 0.830, 0.90),
    (59, 2.4, 3.6, 0.505, 1.08),
    (62, 5.2, 3.4, 0.455, 0.96),
    (65, -0.1, 4.2, 0.505, 0.96),
    (71, 3.6, 5.0, 0.355, 1.02),
    (76, 4.4, 10.1, 0.530, 0.96),
    (81, 4.3, 6.6, 0.330, 0.72),
    (86, 3.8, 7.4, 0.830, 0.96),
    (91, 5., 15., 0.705, 0.84),
    (96, 3.8, 40., 0.405, 1.02),
    (100, 5., 34., 0.48, 1.),
];
fn scale(key: u8) -> (f64, f64, f64, f64) {
    let k = key.max(29);
    let i = SCALE.partition_point(|s| s.0 < k).max(1);
    let (a, x, y, z, l) = SCALE[i - 1];
    let (b, u, v, w, m) = SCALE[i];
    let t = (k - a) as f64 / (b - a) as f64;
    (
        x + t * (u - x),
        y + t * (v - y),
        z + t * (w - z),
        l + t * (m - l),
    )
}

#[derive(Clone, Copy, Default)]
struct Resonator {
    // Energy = mass/2 * (v² + z²), z = displacement times angular frequency.
    z: f64,
    v: f64,
    c: f64,
    s: f64,
    at_hit: f64,
    at_tip: f64,
    drive: f64,
    phi: f64,
    tip_drive: f64,
}
impl Resonator {
    fn new(m: Mode, loss: f64, dt: f64) -> Self {
        let w = TAU * m.hz;
        let (s, c) = (dt * w).sin_cos();
        let r = (-dt * loss / 8.685889638).exp();
        Self {
            z: 0.,
            v: 0.,
            c: c * r,
            s: s * r,
            at_hit: m.strike / w,
            at_tip: m.tip / w,
            drive: m.strike / m.mass,
            phi: m.strike,
            tip_drive: m.tip / m.mass,
        }
    }
    #[inline(always)]
    fn advance(&mut self, damping: f64, impulse: f64, tip_impulse: f64) {
        let v = self.v + impulse * self.drive + tip_impulse * self.tip_drive;
        (self.z, self.v) = (
            self.z * self.c + v * self.s,
            (v * self.c - self.z * self.s) * damping,
        );
    }
}

#[derive(Clone, Copy, Default)]
struct Hammer {
    x: f64,
    v: f64,
    age: f64,
    touch: bool,
}

#[derive(Clone)]
pub struct Fork {
    modes: [Resonator; 12],
    n: usize,
    hammer: Hammer,
    stiffness: f64,
    lever: f64,
    mass: f64,
    escape: f64,
    dt: f64,
    damper: f64,
    brake: f64,
    rate: f64,
    height: f64,
    radius: f64,
    flux_gain: f64,
    rest: f64,
    gradient: f64,
    static_gradient: f64,
    flux_curvature: f64,
    displacement: f64,
    pole_bias: f64,
    duffing: f64,
    tilt: f64,
    pub held: bool,
    pub active: bool,
    pub hz: f64,
    pub len: f64,
    pub bar_hz: f64,
}
impl Fork {
    pub fn new(key: u8, dt: f64, detailed: bool) -> Self {
        Self::configured(key, dt, detailed, None)
    }
    pub(crate) fn configured(key: u8, dt: f64, detailed: bool, trial: Option<(f64, f64)>) -> Self {
        let r = (key - 28) as f64 / 72.;
        let (cents, loss, offset, speed) = scale(key);
        let (offset, speed) = trial.unwrap_or((offset, speed));
        // Small fixed tolerances for unmeasured keys. No per-strike randomization.
        let tol = |x: f64| (x * key as f64).sin();
        let measured = SCALE.iter().any(|v| v.0 == key);
        let cents = if measured {
            cents
        } else {
            cents + 1.2 * tol(18.23)
        };
        let hz = 440. * 2f64.powf((key as f64 - 69. + cents / 100.) / 12.);
        let (len, beam) = beam::modes(hz, r, detailed);
        let mut modes = [Resonator::default(); 12];
        // Orthogonal normal modes of the tine / tone bar system. In mass
        // coordinates K = R diag(w_fork², w_support²) R^T. Both impact
        // and observation project through R. A slight cross-axis tilt
        // also excites a near-degenerate transverse polarization.
        let bar_hz = hz * (0.583 + 0.013 * tol(4.0));
        let (b, a) = (0.16 + 0.04 * tol(2.3)).sin_cos();
        let (h, v) = (0.069 + 0.025 * tol(1.6)).sin_cos();
        let part = |p: f64, f: f64| Mode {
            strike: beam[0].strike * p,
            tip: beam[0].tip * p,
            hz: f,
            ..beam[0]
        };
        modes[0] = Resonator::new(part(a * v, hz), loss, dt);
        modes[1] = Resonator::new(part(b, bar_hz), 110. + 60. * r, dt);
        modes[2] = Resonator::new(part(a * h, hz * (1.002 + 0.001 * tol(3.))), loss * 0.91, dt);
        let mut n = 3;
        for (j, m) in beam.into_iter().enumerate().skip(1) {
            if m.hz <= 0. || m.hz > if detailed { 37000. } else { 17500. } {
                break;
            }
            // Approximate contact-patch relaxation by averaging modal forcing
            // over the compression interval. The characteristic time shortens
            // as the neoprene gets harder, then drops again at the maple tips.
            let width = match key - 28 {
                0..=22 => 0.469 / beam[1].hz,
                23..=32 => 0.484 / beam[1].hz,
                33..=42 => 0.495 / beam[1].hz,
                43..=56 => 0.000101,
                _ => 0.000022,
            };
            let mut m = m;
            m.strike *= (-0.5 * (TAU * m.hz * width).powi(2)).exp();
            let loss =
                12. + 20. * (j as f64).powi(2) + 0.007 * m.hz + 0.053 * (m.hz - 3100.).max(0.);

            modes[n] = Resonator::new(m, loss, dt);
            n += 1;
        }
        let hardness = match key - 28 {
            0..=22 => 4.0,
            23..=32 => 9.,
            33..=42 => 22.,
            43..=56 => 60.,
            _ => 235.,
        };
        let gap = 0.0031 - 0.00142 * r + 0.000065 * tol(2.62);
        let radius = gap + 0.0011;
        let height = offset + 0.018 * tol(0.89);
        let group = if key < 32 { 4. } else { 3. };
        let flux_gain = (1.55 - 0.90 * r + 2.0 * (-9. * r).exp()) / speed.sqrt()
            * 0.00048
            * (0.0036 / radius).powi(2)
            / group;
        let rest = 1. / (1. + height * height);
        let gradient = -2. * flux_gain * height * rest * rest / radius;
        let curvature = flux_gain
            * rest
            * rest
            * ((8. * height * height * rest - 2.) / radius.powi(2) - 2.6 / (len * radius));
        Self {
            modes,
            n,
            hammer: Hammer::default(),
            stiffness: hardness * 1e6 * (1. + 0.035 * tol(3.89)),
            lever: speed * (0.43 + 0.57 * (r * 2.95).min(1.) + 0.02 * tol(0.723)),
            mass: 0.009 - 0.003 * r,
            escape: 0.0078 * (0.2f64).powf(r),
            dt,
            damper: 1.,
            brake: (155. + 145. * r) * dt,
            rate: 1. - (-dt / 0.006).exp(),
            height,
            radius,
            flux_gain,
            rest,
            gradient,
            static_gradient: gradient,
            flux_curvature: curvature,
            displacement: 0.,
            pole_bias: 0.00075 / gradient.abs(),
            duffing: dt * TAU * hz * (-0.055) / (TAU * hz * len).powi(2),
            tilt: 0.65 / len,
            held: false,
            active: false,
            hz,
            len,
            bar_hz,
        }
    }
    pub fn reset(&mut self) {
        for m in &mut self.modes {
            m.z = 0.;
            m.v = 0.;
        }
        self.gradient = self.static_gradient;
        self.displacement = 0.;
        self.hammer = Hammer::default();
        self.active = false;
        self.held = false;
        self.damper = 1.;
    }
    pub fn strike(&mut self, velocity: f64, acceleration: f64) {
        self.held = true;
        self.active = true;
        self.damper = 0.;
        // MIDI note time represents contact. Infer pre-escapement speed
        // from touch and account for the energy lost crossing the free gap.
        let speed = (0.135 + 3.48 * velocity.clamp(0., 1.).powf(1.81))
            * self.lever
            * (1. + 0.04 * acceleration);
        let v = speed * (1. - 2. * 9.81 * self.escape / (speed * speed + 0.43)).sqrt();
        let x = self.modes[..self.n]
            .iter()
            .map(|m| m.z * m.at_hit)
            .sum::<f64>()
            .min(0.);
        self.hammer = Hammer {
            x,
            v,
            age: 0.,
            touch: true,
        };
    }
    #[inline]
    fn collision(&mut self) -> f64 {
        let h = &mut self.hammer;
        let mut x = 0.;
        let mut v = 0.;
        for m in &self.modes[..self.n] {
            x += m.at_hit * m.z;
            v += m.phi * m.v;
        }
        let dx = (h.x - x).max(0.);
        // Unilateral viscoelastic contact. No tensile force on separation.
        let f = self.stiffness * dx * dx.sqrt() * (1. + 0.19 * (h.v - v)).clamp(0., 3.);
        let impulse = f * self.dt;
        h.v -= impulse / self.mass + 9.81 * self.dt;
        h.x += self.dt * h.v;
        h.age += self.dt;
        if (h.x < x && h.v < v && h.age > 0.00005) || h.age > 0.010 {
            h.touch = false;
        }
        impulse
    }
    pub fn visible(&self) -> bool {
        let m = &self.modes[0];
        m.z * m.z + m.v * m.v > 1e-6
    }
    pub fn quiet(&self) -> bool {
        !self.hammer.touch
            && self.modes[..self.n]
                .iter()
                .all(|m| m.z.abs() + m.v.abs() < 0.000001)
    }
    #[inline(always)]
    pub fn velocity(&self) -> f64 {
        self.modes[0].v
    }
    #[inline]
    pub fn step(&mut self, pedal: f64, rail: f64, current: f64) -> f64 {
        let target = if self.held { 0. } else { 1. - pedal };
        self.damper += self.rate * (target - self.damper);
        let contact = self.damper * self.damper;
        let damping = 1. - self.brake * contact;
        let impulse = if self.hammer.touch {
            self.collision()
        } else {
            0.
        };
        // Net nonlinear frequency shift plus lossy velocity coupling to a common rail.
        let m = &mut self.modes[0];
        m.v += self.dt * 0.038 * (rail - m.v) - self.duffing * m.z * m.z * m.z;
        // Reciprocal pickup reaction F = i dΦ/dy. The constant pole
        // attraction and its local slope are already in the equilibrium
        // position and tuned eigenfrequency. Retain the nonlinear residual.
        let pull = self.pole_bias
            * (self.gradient - self.static_gradient - self.flux_curvature * self.displacement);
        let tip_impulse = self.dt * (current * self.gradient + pull);
        let mut y = 0.;
        for m in &mut self.modes[..self.n] {
            m.advance(damping, impulse, tip_impulse);
            y += m.at_tip * m.z;
        }
        // Soft pole field. Arc shortening increases the gap at large excursions.
        let z = self.height + y / self.radius;
        let gap = 1. + self.tilt * y * y / self.radius;
        let field = 1. / (gap * gap + z * z);
        self.displacement = y;
        self.gradient =
            -2. * self.flux_gain * field * field * (z + 2. * gap * self.tilt * y) / self.radius;
        self.flux_gain * (field - self.rest)
    }
}

#[cfg(test)]
mod evidence {
    use super::*;
    // Compare the projection of tine motion onto the two fork modes
    // separately from the nonlinear pickup and the electrical network.
    #[test]
    fn f3_motion() {
        let mut fork = Fork::new(53, 1. / 441000., true);
        fork.strike(0.63, 0.);
        let amplitude = |m: Resonator| m.z.hypot(m.v) * m.at_tip.abs();
        for _ in 0..8820 {
            fork.step(0., 0., 0.);
        }
        let start = [amplitude(fork.modes[0]), amplitude(fork.modes[1])];
        for _ in 0..88200 {
            fork.step(0., 0., 0.);
        }
        for (i, (observed, hz)) in start.into_iter().zip([fork.hz, fork.bar_hz]).enumerate() {
            let loss = 100. * (observed / amplitude(fork.modes[i])).log10();
            println!("mode {i} at {hz:.2} Hz, {loss:.2} dB/s");
            assert!(loss.is_finite() && loss > 0.);
        }
    }
}
