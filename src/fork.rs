use crate::beam::{self, Mode};
use crate::damper::Damper;
use crate::harp::{Harp, Location};
use crate::pickup::Pickup;
use crate::{interpolate, MultiplyAdd};
pub(crate) mod bank;
pub(crate) const WIDTH: usize = 4;
pub(crate) type Row = [f64; WIDTH];
use std::f64::consts::{PI, TAU};

// Regulation along the harp. The field dimensions are effective distances
// from the magnetic sources. They include the radius of the tine tip.
// Key, cents, loss in dB/s (constant, per m/s, per (m/s)² of peak
// speed at the tip), pickup height and gap (mm),
// hammer leverage correction and touch exponent. No stored audio.
// Beyond the E1–E7 scale, setup and losses are extrapolations.
#[rustfmt::skip]
const SCALE: &[(u8, [f64; 8])] = &[
    ( 21, [-1.10,  1.02, 0.43, 0.041, 3.23, 1.56, 1.180, 1.89]),
    ( 25, [ 0.55,  0.92, 0.34, 0.050, 3.25, 1.54, 1.231, 1.97]),
    ( 28, [ 1.84,  0.85, 0.28, 0.056, 3.25, 1.53, 1.239, 2.07]),
    ( 29, [ 1.95,  0.83, 0.26, 0.060, 3.26, 1.53, 1.242, 2.08]),
    ( 35, [ 3.58,  1.04, 0.11, 0.053, 5.08, 1.63, 1.497, 2.10]),
    ( 40, [ 5.05,  0.94, 0.33, 0.071, 2.17, 2.35, 1.453, 1.94]),
    ( 44, [ 1.85,  0.88, 0.74, 0.018, 1.80, 2.55, 1.195, 2.22]),
    ( 45, [ 1.32,  0.90, 0.80, 0.008, 1.68, 2.14, 1.200, 2.32]),
    ( 50, [ 5.06,  1.90, 1.03, 0.001, 1.31, 2.62, 1.454, 1.72]),
    ( 55, [ 4.04,  1.53, 0.31, 0.105, 3.34, 2.12, 1.267, 2.17]),
    ( 59, [ 1.89,  2.20, 1.23, 0.082, 1.91, 2.45, 1.574, 2.35]),
    ( 62, [ 4.40,  2.20, 0.86, 0.101, 1.36, 2.26, 1.302, 2.25]),
    ( 65, [-0.41,  2.55, 1.13, 0.000, 1.77, 2.35, 1.156, 1.80]),
    // Regulate the pickup either side of the hard-tip transition.
    ( 70, [ 2.41,  3.33, 1.34, 0.016, 1.17, 2.21, 1.092, 1.95]),
    ( 71, [ 2.97,  3.49, 1.38, 0.019, 1.07, 2.27, 1.079, 1.98]),
    ( 76, [ 4.24,  9.16, 0.05, 0.000, 1.43, 2.13, 0.965, 2.02]),
    ( 81, [ 4.07,  5.13, 2.06, 0.005, 0.90, 2.13, 0.789, 1.92]),
    ( 86, [ 3.78,  5.86, 1.67, 0.000, 1.72, 2.38, 0.960, 1.97]),
    ( 91, [ 5.12, 14.01, 2.41, 0.000, 2.11, 2.38, 0.926, 1.88]),
    // Pickup groups change at C7, D#7 and A7.
    ( 95, [ 3.29, 28.16, 1.24, 0.000, 1.82, 2.59, 1.104, 1.85]),
    ( 96, [ 3.84, 34.49, 1.14, 0.000, 1.54, 1.94, 1.335, 1.79]),
    ( 98, [ 4.77, 32.32, 1.13, 0.000, 1.61, 2.13, 1.300, 1.82]),
    ( 99, [ 4.27, 33.54, 1.14, 0.000, 1.65, 2.55, 1.202, 1.83]),
    (104, [ 5.81, 39.10, 1.00, 0.000, 1.24, 2.99, 0.983, 1.84]),
    (105, [ 6.13, 40.20, 0.98, 0.000, 0.83, 3.15, 0.674, 1.83]),
    (108, [ 6.63, 44.20, 0.91, 0.000, 0.78, 3.35, 0.597, 1.82]),
];

// Small-motion frequency ratio, mixing angle in radians, support loss,
// losses of the first two bending modes (dB/s), maximum fractional
// stiffness reduction and reference excursion at the tip (mm).
#[rustfmt::skip]
const SUPPORT: &[(u8, [f64; 7])] = &[
    ( 21, [0.786, 0.000,   35.,   53.,   21., 0.00, 1.30]),
    ( 28, [0.786, 0.188,   35.,   26.,   26., 0.00, 1.00]),
    ( 29, [0.786, 0.188,   35.,   26.,   26., 0.00, 1.00]),
    ( 35, [0.702, 0.200,   69.,  127.,   29., 0.00, 0.92]),
    ( 40, [0.681, 0.179,   97.,  299.,   32., 0.00, 0.85]),
    ( 45, [0.665, 0.226,  121.,  272.,   77., 0.00, 0.62]),
    ( 50, [0.613, 0.189,   63.,  110.,   43., 0.00, 0.60]),
    ( 53, [0.583, 0.266,  138.,  411.,   43., 0.17, 0.57]),
    ( 55, [0.446, 0.222,  164.,  394.,   79., 0.38, 0.52]),
    ( 59, [0.521, 0.242,  217.,  240.,  155., 0.79, 0.41]),
    ( 62, [0.527, 0.294,  253.,  162.,  230., 0.84, 0.37]),
    ( 65, [0.501, 0.310,  350.,  235.,  419., 0.86, 0.50]),
    ( 71, [0.447, 0.302,  338.,   65.,  674., 0.86, 0.24]),
    ( 76, [0.480, 0.203,  286.,  261.,  812., 0.43, 0.21]),
    ( 81, [0.530, 0.187,  234.,  651.,  841., 0.00, 0.18]),
    ( 86, [0.528, 0.183,  301.,  365.,  815., 0.00, 0.16]),
    ( 91, [0.513, 0.171,  359.,  515.,  863., 0.00, 0.14]),
    ( 96, [0.499, 0.163,  417., 1493.,  911., 0.00, 0.13]),
    (100, [0.490, 0.155,  481., 1157.,  950., 0.00, 0.12]),
    (108, [0.470, 0.138,  565., 1257., 1100., 0.00, 0.09]),
];

// Neoprene to hard, wrapped tips. Each new grade starts at a fresh
// contact time. Duration in cycles at 2 m/s, first bending mode
// transmission at 1.65 m/s, velocity loss (s/m) and damping per cycle.
#[allow(clippy::approx_constant, reason = "0.318 is the fitted B4 contact time in cycles")]
#[rustfmt::skip]
const TIPS: &[(u8, [f64; 4])] = &[
    ( 21, [0.097, 0.791, 0.453,  4.09]),
    ( 28, [0.117, 0.798, 0.100,  1.06]),
    ( 29, [0.120, 0.798, 0.100,  1.06]),
    ( 35, [0.173, 0.627, 0.380,  4.04]),
    ( 40, [0.281, 0.599, 0.186, 11.49]),
    ( 45, [0.361, 0.681, 0.044,  5.27]),
    ( 50, [0.353, 0.691, 0.078,  6.66]),
    ( 51, [0.325, 0.679, 0.076,  5.90]),
    ( 55, [0.350, 0.560, 0.075,  1.78]),
    ( 59, [0.405, 0.412, 0.077,  5.79]),
    ( 60, [0.409, 0.411, 0.102,  6.66]),
    ( 61, [0.398, 0.437, 0.150,  7.37]),
    ( 62, [0.406, 0.438, 0.201,  8.10]),
    ( 65, [0.404, 0.360, 0.279,  4.68]),
    ( 70, [0.451, 0.458, 0.101,  8.38]),
    ( 71, [0.318, 0.870, 0.039, 11.75]),
    ( 76, [0.375, 0.584, 0.112,  5.11]),
    ( 81, [0.449, 0.513, 0.156,  2.44]),
    ( 84, [0.492, 0.529, 0.272,  2.52]),
    ( 85, [0.431, 0.570, 0.334,  2.64]),
    ( 86, [0.448, 0.570, 0.372,  2.64]),
    ( 91, [0.385, 0.513, 0.093,  9.76]),
    ( 96, [0.473, 0.466, 0.069,  4.97]),
    (100, [0.488, 0.471, 0.129,  7.53]),
    (108, [0.552, 0.468, 0.194, 10.32]),
];

// Per-key modal projections. The bank transposes the rotation and
// observation coefficients for four neighbouring keys at device open.
#[derive(Clone, Default)]
#[repr(align(16))]
struct Motion {
    c: [f64; 12],
    s: [f64; 12],
    at_tip: [f64; 12],
    tip_drive: [f64; 12],
    at_hit: [f64; 12],
    drive: [f64; 12],
    phi: [f64; 12],
}
impl Motion {
    fn tune(&mut self, i: usize, m: Mode, loss: f64, dt: f64) {
        let w = TAU * m.hz;
        let (s, c) = (dt * w).sin_cos();
        let r = (-dt * loss / 8.685889638).exp();
        self.s[i] = s * r;
        self.c[i] = c * r;
        self.at_hit[i] = m.strike / w;
        self.at_tip[i] = m.tip / w;
        self.drive[i] = m.strike / m.mass;
        self.phi[i] = m.strike;
        self.tip_drive[i] = m.tip / m.mass;
    }
}
// At contact, part of the tip follows the compression through a
// damped spring. Its reaction acts on the hammer and fork alone.
#[derive(Clone, Copy, Default)]
struct Facing {
    step: f64,
    gain: f64,
    impulse_scale: f64,
}
impl Facing {
    fn new(dt: f64, hz: f64, damping: f64, mass: f64) -> Self {
        let omega = TAU * hz;
        let step = (0.5 * dt * omega).tan();
        Self {
            step,
            gain: (1. + step * (2. * damping + step)).recip(),
            impulse_scale: dt * mass * omega * omega,
        }
    }
    #[inline(always)]
    fn impulse(&self, state: &mut [f64; 2], compression: f64) -> f64 {
        // Implicit midpoint. State holds extension and velocity / omega
        // half a step behind the externally imposed compression.
        let strain = compression - state[0];
        let v = (state[1] + self.step * strain) * self.gain;
        state[0] += 2. * self.step * v;
        state[1] = 2. * v - state[1];
        self.impulse_scale * (strain - self.step * v)
    }
}

// Instantaneous launch conditions. The bank integrates the moving hammers.
struct Strike {
    x: f64,
    v: f64,
    loss: f64,
    // Precompute the three strike projections once per blow.
    at_hit: [f64; 12],
    phi: [f64; 12],
    drive: [f64; 12],
    contact_inverse_mass: f64,
}

#[derive(Clone)]
pub struct Fork {
    modes: Motion,
    n: usize,
    stiffness: f64,
    linear_stiffness: f64,
    facing: Option<Facing>,
    fast_stiffness: f64,
    relaxation_rate: f64,
    transmission: f64,
    restitution_loss: f64,
    contact_damping: f64,
    lever: f64,
    inverse_mass: f64,
    relaxation: [f64; 12],
    hard_tip: bool,
    escape: f64,
    dt: f64,
    damper: Damper,
    pickup: Pickup,
    lateral_tip: [f64; 2],
    lateral_drive: [f64; 2],
    location: Location,
    drag: f64,
    strain_loss: f64,
    softening: f64,
    support_step: f64,
    support_scale: f64,
    phase_step: f64,
    base_speed: f64,
    touch_exponent: f64,
    launch_curve: f64,
    pub group: usize,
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
        let r = crate::scale_position(key);
        let [cents, loss, drag, strain_loss, height, gap, speed, touch_exponent] =
            interpolate(SCALE, key);
        let (height, speed) = trial.map_or((height, speed), |(h, s)| (h * gap, s));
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
        let mut modes = Motion::default();
        // Orthogonal normal modes of the tine / tone bar system. In mass
        // coordinates K = R diag(w_fork², w_support²) R^T. Both impact
        // and observation project through R. A slight cross-axis tilt
        // also excites a near-degenerate transverse polarization.
        let [ratio, angle, bar_loss, bend_loss, third_loss, yield_fraction, excursion] =
            interpolate(SUPPORT, key);
        let [duration, coherence, restitution_loss, absorption] = interpolate(TIPS, key);
        let bar_hz = hz * ratio;
        // The first seven tines of the 88 have no resonating tonebars.
        // Keep the slot empty so the two bending planes stay aligned.
        let (b, a) = if key < 28 { (0., 1.) } else { angle.sin_cos() };
        let (h, v) = (0.026 + 0.0095 * tol(1.6)).sin_cos();
        let part = |p: f64, f: f64| Mode {
            strike: beam[0].strike * p,
            tip: beam[0].tip * p,
            hz: f,
            ..beam[0]
        };
        modes.tune(0, part(a * v, hz), loss, dt);
        modes.tune(1, part(b, bar_hz), bar_loss, dt);
        let lateral_hz = hz * (1.002 + 0.001 * tol(3.));
        modes.tune(2, part(a * h, lateral_hz), loss, dt);
        // Orthogonal to the vertical observation (a v, b, a h).
        // Use the transpose for work done by the lateral field.
        let side = [-h * beam[0].tip, v * beam[0].tip];
        let mut n = 3;
        let mut relaxation = [0.; 12];
        for (j, mut m) in beam.into_iter().enumerate().skip(1) {
            if m.hz <= 0. || m.hz > if detailed { 37000. } else { 17500. } {
                break;
            }
            // (omega * relaxation time)^2 at the reference speed.
            relaxation[n] = (m.hz / beam[1].hz).powi(2) * (coherence.recip().powi(2) - 1.);
            let loss = match j {
                1 => bend_loss,
                2 => third_loss,
                _ => 52. + 5. * (j as f64).powi(2) + 0.015 * m.hz,
            };
            if key >= 85 {
                // Approximate the spread of stress arrival times across
                // the layers by a 25 us Gaussian, relative to the first
                // mode. The projection is reciprocal at the contact.
                let spread = (TAU * 25e-6).powi(2);
                m.strike *= (-0.5 * spread * (m.hz * m.hz - hz * hz)).exp();
            }
            modes.tune(n, m, loss, dt);
            n += 1;
        }
        // A finite tip compresses in bulk as well as at the contact
        // patch. Mix linear and Hertz elastic forces, scaling each to
        // the same reference contact duration at 2 m/s. The actual
        // duration follows from compression and separation.
        let mass = 0.009 - 0.003 * r;
        let location = Location::new(key);
        let reduced_mass = 1. / (1. / mass + modes.phi[0] * modes.drive[0]);
        let middle = ((key as f64 - 34.) / 26.).clamp(0., 1.);
        let high = ((key as f64 - 56.) / 20.).clamp(0., 1.);
        let bulk = 0.10 + 0.18 * ((key as f64 - 45.) / 5.).clamp(0., 1.) + 0.075 * (1. - middle);
        let stiffness =
            (1. - bulk) * reduced_mass * (3.218 * hz / duration).powf(2.5) / 2f64.sqrt();
        let reference_stiffness = reduced_mass * (PI * hz / duration).powi(2);
        let linear_stiffness = bulk * reference_stiffness;
        // Fast stress relaxation in the tip. A spring and dashpot in
        // series oppose a sudden compression more than a slow load.
        // The tangent stiffness and relaxation time scale with tip grade.
        // The middle neoprene grades and the wrapped maple tips excite
        // a short internal mode. Infer frequency, damping and moving
        // mass from the upper bends. Reduce direct transmission where
        // the facing now supplies some of the high-frequency impulse.
        let pad = |hz, damping, mass| Some(Facing::new(dt, hz, damping, mass));
        let (facing, speed_scale, stress, time, reduction) = match key {
            51..=60 => (pad(4050., 0.109, 0.000115), 1.020, 0.10, 0.016, 0.064),
            61..=70 => (pad(5075., 0.082, 0.000140), 1.038, 0.28, 0.018, 0.087),
            85.. => (pad(7850., 0.134, 0.000313), 1.056, 0., 0.015, 0.),
            _ => (None, 1., 0., 0.015, 0.),
        };
        let fast = (0.65 + 0.60 * middle + 0.88 * high + stress) * reference_stiffness;
        let tau = (time * duration / hz).max(4e-6);
        let g = 0.5 * dt / tau;
        let gap = 0.001 * (gap + if measured { 0. } else { 0.045 * tol(2.62) });
        let height = 0.001 * (height + if measured { 0. } else { 0.034 * tol(0.89) });
        // For sinusoidal motion the cycle mean of |cos|^3 is 4/(3 pi).
        // Convert measured level loss per peak tip speed to quadratic drag
        // on the corresponding modal velocity.
        let tip = (modes.at_tip[0] * TAU * hz).abs();
        let drag = dt * drag * tip * (3. * PI / 4.) / 8.685889638;
        // Additional loss proportional to squared deflection times
        // velocity. The cycle mean of sin² cos² is 1/8. z = omega*x,
        // so tip*z has units of speed even at a turning point.
        let strain_loss = dt * strain_loss * 8. * tip.powi(2) / 8.685889638;
        // Residual softening of the loaded cantilever in tip coordinates.
        // A short tine has more curvature for the same excursion.
        let flex = 0.10
            + 0.44 * ((key as f64 - 29.) / 11.).clamp(0., 1.)
            + 0.26 * ((key as f64 - 65.) / 6.).clamp(0., 1.);
        let leverage = speed * speed_scale;
        Self {
            n,
            stiffness,
            linear_stiffness,
            facing,
            fast_stiffness: fast / (1. + g),
            relaxation_rate: 2. * g / (1. + g),
            transmission: 0.042 + 0.203 * middle + 0.15 * high - reduction,
            restitution_loss,
            contact_damping: (-0.5 * absorption * hz * dt).exp(),
            lever: leverage * (0.43 + 0.57 * (r * 2.95).clamp(0., 1.) + 0.02 * tol(0.723)),
            inverse_mass: 1. / mass,
            relaxation,
            hard_tip: key >= 71,
            escape: 0.0078 * (0.2f64).powf(r),
            dt,
            damper: Damper::new(key, dt, hz, modes.at_tip[0]),
            pickup: Pickup::new(key, height, gap, len, dt),
            lateral_tip: [side[0] / (TAU * hz), side[1] / (TAU * lateral_hz)],
            lateral_drive: side.map(|p| p / beam[0].mass),
            location,
            drag,
            strain_loss,
            // Minimum launch speed in m/s across the hammer grades.
            // Vary the threshold without changing full-force travel.
            base_speed: interpolate(
                &[
                    (29, [0.135]),
                    (40, [0.165]),
                    (45, [0.166]),
                    (55, [0.160]),
                    (60, [0.160]),
                    (71, [0.143]),
                    (96, [0.151]),
                ],
                key,
            )[0],
            touch_exponent,
            launch_curve: ((76. - f64::from(key)) / 11.).clamp(0., 1.),
            softening: flex * (modes.at_tip[0] / len).powi(2),
            support_step: dt * TAU * bar_hz * yield_fraction,
            support_scale: (modes.at_tip[1] / (excursion * 0.001)).powi(2),
            phase_step: dt * TAU * hz,
            modes,
            group: crate::pickup::group(key),
            held: false,
            active: false,
            hz,
            len,
            bar_hz: if key < 28 { 0. } else { bar_hz },
        }
    }
    pub fn reset(&mut self) {
        self.active = false;
        self.held = false;
        self.damper.reset();
    }
    pub fn release(&mut self, speed: f64) {
        if self.held {
            self.held = false;
            self.damper.release(speed.clamp(-1., 1.));
        }
    }
    #[inline]
    pub fn rest_pedal(&mut self, pedal: f64, steps: usize) {
        self.damper.follow(pedal, steps);
    }
    fn launch_speed(&self, velocity: f64) -> f64 {
        // MIDI reports key speed. A single power law overdrives the
        // middle of the bass action and underestimates its hardest blows.
        // Mix two powers spaced two orders apart. Keep the softest throw
        // unchanged and fade the correction out across the harder tips.
        let u = velocity.clamp(0., 1.);
        let x = self.launch_curve;
        let onset = (u * 3.5).min(1.);
        let mix = onset * onset * (3. - 2. * onset) * x;
        let base = self.base_speed + 0.028 * mix;
        let travel = u.powf(self.touch_exponent) * (1. + 0.208 * x * (u * u - 1.));
        (base + (3.615 - base) * travel) * (1. + 0.09 * mix) * self.lever
    }
    fn strike(
        &mut self,
        velocity: f64,
        acceleration: f64,
        harp: &Harp,
        position: [f64; 12],
    ) -> Strike {
        self.held = true;
        self.active = true;
        self.damper.lift();
        // MIDI note time represents contact. Infer pre-escapement speed
        // from touch and account for the energy lost crossing the free gap.
        let speed = self.launch_speed(velocity) * (1. + 0.04 * acceleration);
        let free = speed * (1. - 2. * 9.81 * self.escape / (speed * speed + 0.43)).sqrt();
        // At the very bottom of the bass range a weak throw can fall
        // back before the tine returns. Set the minimum flight time
        // 2v/g to half a cycle. Join the normal curve with equal slope.
        let minimum = 9.81 / (4. * self.hz);
        let v = if free < 2. * minimum {
            minimum + 0.25 * free * free / minimum
        } else {
            free
        };
        // The compressed tip transmits short wavelengths better on
        // hard blows. Fit the speed dependence of its relaxation time
        // squared, with less variation for the two hardest tip grades.
        let ratio = 2.25 / (0.6 + v);
        let scale = if self.hard_tip {
            ratio.powf(0.6)
        } else {
            ratio
        };
        let mut at_hit = [0.; 12];
        let mut phi = [0.; 12];
        let mut drive = [0.; 12];
        let mut contact_inverse_mass = self.inverse_mass + self.location.inverse_mass();
        // Sum in the same order as bank contact so that roundoff at zero
        // compression cannot masquerade as a first contact.
        let mut xs = [0.; 2];
        for i in 0..self.n {
            // A viscoelastic contact has finite stiffness even on the
            // shortest time scales. Use the same transmission in both
            // directions so force and motion still conserve work.
            let r = self.relaxation[i] * scale;
            let w = ((1. + self.transmission * r) / (1. + r)).sqrt();
            at_hit[i] = w * self.modes.at_hit[i];
            phi[i] = w * self.modes.phi[i];
            drive[i] = w * self.modes.drive[i];
            xs[i % 2] = at_hit[i].madd(position[i], xs[i % 2]);
            contact_inverse_mass += phi[i] * drive[i];
        }
        let x = (harp.motion(self.location).0 + xs[0] + xs[1]).min(0.);
        // A tine below its resting plane shortens the hammer's flight.
        // Return the gravitational work saved over that distance.
        let contact_speed = (v * v - 2. * 9.81 * x.max(-self.escape)).sqrt();
        Strike {
            x,
            at_hit,
            phi,
            drive,
            contact_inverse_mass,
            // The hammer velocity is staggered by half a gravity step.
            v: contact_speed + 0.5 * 9.81 * self.dt,
            // Partial speed normalization bounds the change in
            // restitution from very soft to very hard strikes.
            loss: self.restitution_loss * 4. / (2. + contact_speed),
        }
    }
}
#[cfg(test)]
mod evidence {
    use super::bank::Bank;
    use super::*;

    #[test]
    fn launch_speed_increases_through_every_high_resolution_velocity() {
        for key in crate::LOW..=crate::HIGH {
            let f = Fork::new(key, 1. / 352800., true);
            let mut last = f.launch_speed(0.);
            for step in 1..=16383 {
                let next = f.launch_speed(f64::from(step) / 16383.);
                assert!(next > last, "key {key} at step {step}");
                last = next;
            }
        }
    }

    #[test]
    fn bending_ratios_follow_measured_forks() {
        // Laser measurements on another Stage, Cantarini, Table 8.6.
        // Ratios remove the difference between the instruments' tunings.
        for (key, fundamental, bends) in [
            (29, 42.7, &[306.2, 881.8][..]),
            (53, 175.8, &[1307., 3636., 6814.][..]),
        ] {
            let dt = 1. / 352800.;
            let f = Fork::new(key, dt, true);
            for (i, measured) in bends.iter().enumerate() {
                let j = i + 3;
                let hz = f.modes.s[j].atan2(f.modes.c[j]) / (TAU * dt);
                let ratio = (hz / f.hz) / (measured / fundamental);
                println!(
                    "key {key} bend {i} {hz:.2} Hz, relative error {:.2}%",
                    100. * (ratio - 1.)
                );
                assert!((ratio - 1.).abs() < 0.025);
            }
        }
    }

    #[test]
    fn tip_transmits_more_bending_motion_at_speed() {
        for key in [29, 45, 62, 71, 96] {
            let mut f = Fork::new(key, 1. / 352800., true);
            let harp = Harp::new(f.dt);
            let soft = f.strike(0.21, 0., &harp, [0.; 12]);
            let hard = f.strike(0.94, 0., &harp, [0.; 12]);
            assert_eq!(hard.phi[0], soft.phi[0]);
            assert!(hard.phi[3].abs() > soft.phi[3].abs());
            assert!(hard.contact_inverse_mass > soft.contact_inverse_mass);
            // Observation of contact velocity and application of the
            // impulse must use the same transmission factor.
            for i in 0..f.n {
                assert!(
                    (hard.phi[i] * f.modes.drive[i] - hard.drive[i] * f.modes.phi[i]).abs() < 1e-10
                );
            }
        }
    }

    fn test_bank(key: u8, dt: f64) -> Bank {
        let first = Fork::new(key, dt, true);
        Bank::new(std::array::from_fn(|_| first.clone()))
    }

    fn advance(bank: &mut Bank, h: &mut Harp) {
        bank.step(
            0.,
            bank.v[0][0] / crate::KEYS as f64,
            [-bank.pickups.branch[0]; WIDTH],
            h,
        );
        h.step([0.; 2]);
    }

    fn check_repeat(source: &Bank, harp: &Harp, velocity: u8, acceleration: f64) {
        let mut f = source.clone();
        let mut h = harp.clone();
        f.strike(0, velocity as f64 / 127., acceleration, &h);
        let start = f.hammers.v[0];
        while f.hammers.in_flight[0] {
            advance(&mut f, &mut h);
            assert!(f.hammers.age[0] < 0.04);
        }
        let transfer = start - f.hammers.v[0] - 9.81 * f.hammers.age[0];
        assert!(
            f.hammers.contacted[0] && transfer > 1e-6,
            "missing contact at {} Hz, repeat velocity {velocity}",
            f.keys[0].hz
        );
    }

    #[test]
    fn soft_restrike_catches_a_receding_tine() {
        for (key, first, steps, second, acceleration) in [
            (45, 115, 26107, 48, 0.),
            (28, 36, 18056, 1, -1.),
            (29, 72, 23919, 8, 0.),
        ] {
            let mut f = test_bank(key, 1. / 352800.);
            let mut harp = Harp::new(f.keys[0].dt);
            f.strike(0, first as f64 / 127., 0., &harp);
            for _ in 0..steps {
                advance(&mut f, &mut harp);
            }
            check_repeat(&f, &harp, second, acceleration);
        }
    }

    #[test]
    #[ignore = "67,584 repeats per live rate, run with --release"]
    fn repeat_sweep() {
        for output_rate in [44100., 48000.] {
            let rate = crate::Instrument::new(output_rate, crate::Quality::Live).rate;
            repeats_at_rate(rate);
        }
    }

    fn repeats_at_rate(rate: f64) {
        for key in crate::LOW..=crate::HIGH {
            let mut f = test_bank(key, 1. / rate);
            let mut harp = Harp::new(f.keys[0].dt);
            for first in [36, 72, 115, 127] {
                f.clear(0);
                harp.reset();
                f.strike(0, first as f64 / 127., 0., &harp);
                let mut frame = 0;
                for i in 0..24 {
                    let jitter = 0.00017 * ((31 * i + key as usize) % 13) as f64;
                    let time = 0.056 + 0.003 * i as f64 + jitter;
                    while frame < (time * rate) as usize {
                        advance(&mut f, &mut harp);
                        frame += 1;
                    }
                    for second in [1, 8, 16, 25, 48, 80, 115, 127] {
                        check_repeat(&f, &harp, second, 0.);
                    }
                }
            }
        }
    }

    // Compare the projection of tine motion onto the two fork modes
    // separately from the nonlinear pickup and the electrical network.
    #[test]
    fn f3_motion() {
        let mut fork = test_bank(53, 1. / 441000.);
        let mut harp = Harp::new(1. / 441000.);
        fork.strike(0, 0.63, 0., &harp);
        let amplitude = |fork: &Bank, i: usize| {
            fork.z[i][0].hypot(fork.v[i][0]) * fork.keys[0].modes.at_tip[i].abs()
        };
        for _ in 0..8820 {
            fork.step(0., 0., [-fork.pickups.branch[0]; WIDTH], &mut harp);
            harp.step([0.; 2]);
        }
        let start = [amplitude(&fork, 0), amplitude(&fork, 1)];
        for _ in 0..88200 {
            fork.step(0., 0., [-fork.pickups.branch[0]; WIDTH], &mut harp);
            harp.step([0.; 2]);
        }
        for (i, (observed, hz)) in start
            .into_iter()
            .zip([fork.keys[0].hz, fork.keys[0].bar_hz])
            .enumerate()
        {
            let loss = 100. * (observed / amplitude(&fork, i)).log10();
            println!("mode {i} at {hz:.2} Hz, {loss:.2} dB/s");
            assert!(loss.is_finite() && loss > 0.);
        }
    }
}
