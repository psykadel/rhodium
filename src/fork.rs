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
    ( 21, [-1.10,  1.020, 0.430, 0.041, 3.230, 1.560, 1.180, 1.890]),
    ( 25, [ 0.60,  0.963, 0.289, 0.053, 3.248, 1.545, 1.260, 2.004]),
    ( 28, [ 1.92,  0.925, 0.190, 0.061, 3.247, 1.539, 1.289, 2.129]),
    ( 29, [ 2.04,  0.916, 0.157, 0.065, 3.256, 1.540, 1.299, 2.147]),
    ( 35, [ 3.38,  1.055, 0.118, 0.046, 5.159, 1.650, 1.600, 2.205]),
    ( 40, [ 5.08,  0.981, 0.299, 0.068, 2.270, 2.378, 1.577, 2.139]),
    ( 44, [ 1.73,  0.894, 0.758, 0.011, 1.851, 2.570, 1.268, 2.314]),
    ( 45, [ 1.16,  0.907, 0.830, 0.000, 1.719, 2.159, 1.260, 2.388]),
    ( 50, [ 4.81,  1.927, 1.030, 0.002, 1.271, 2.624, 1.510, 1.744]),
    ( 55, [ 4.02,  1.555, 0.338, 0.078, 3.381, 2.167, 1.352, 2.280]),
    ( 59, [ 1.99,  2.261, 1.292, 0.035, 1.984, 2.501, 1.685, 2.544]),
    ( 62, [ 4.37,  2.283, 0.804, 0.087, 1.400, 2.315, 1.405, 2.454]),
    ( 65, [-0.39,  2.699, 1.050, 0.000, 1.863, 2.408, 1.138, 1.698]),
    // Regulate the pickup either side of the hard-tip transition.
    ( 70, [ 2.39,  3.426, 1.233, 0.036, 1.198, 2.229, 1.075, 1.919]),
    ( 71, [ 2.94,  3.576, 1.267, 0.043, 1.084, 2.282, 1.062, 1.963]),
    ( 76, [ 4.28,  9.287, 0.000, 0.000, 1.485, 2.161, 0.989, 2.008]),
    ( 81, [ 4.00,  5.172, 2.013, 0.005, 0.878, 2.181, 0.815, 1.860]),
    ( 86, [ 3.72,  5.844, 1.728, 0.000, 1.667, 2.387, 0.940, 1.980]),
    ( 91, [ 5.06, 13.923, 2.620, 0.000, 2.114, 2.429, 0.933, 1.872]),
    // Pickup groups change at C7, D#7 and A7.
    ( 95, [ 3.25, 27.300, 1.017, 0.000, 1.847, 2.606, 1.079, 1.839]),
    ( 96, [ 3.81, 33.436, 0.808, 0.000, 1.573, 1.948, 1.302, 1.778]),
    ( 98, [ 4.74, 31.442, 0.854, 0.000, 1.638, 2.137, 1.273, 1.810]),
    ( 99, [ 4.25, 32.750, 0.891, 0.000, 1.675, 2.556, 1.178, 1.821]),
    (104, [ 5.80, 38.749, 0.889, 0.000, 1.251, 2.993, 0.972, 1.836]),
    (105, [ 6.12, 39.937, 0.897, 0.000, 0.838, 3.152, 0.666, 1.827]),
    (108, [ 6.63, 44.200, 0.910, 0.000, 0.780, 3.350, 0.597, 1.820]),
];

// Small-motion frequency ratio, mixing angle in radians, support loss,
// losses of the first two bending modes (dB/s), maximum fractional
// stiffness reduction and reference excursion at the tip (mm).
#[rustfmt::skip]
const SUPPORT: &[(u8, [f64; 7])] = &[
    ( 21, [0.7860, 0.0000,  35.0,   53.0,   21.0, 0.000, 1.300]),
    ( 28, [0.7840, 0.1654,  36.4,   33.3,   26.0, 0.000, 1.000]),
    ( 29, [0.7837, 0.1622,  36.6,   34.4,   26.0, 0.000, 1.000]),
    ( 35, [0.7394, 0.1657,  71.3,   94.3,   29.6, 0.000, 0.920]),
    ( 40, [0.6815, 0.1863,  91.9,  297.1,   32.1, 0.000, 0.850]),
    ( 45, [0.6685, 0.2764, 115.3,  291.3,   82.4, 0.000, 0.620]),
    ( 50, [0.5957, 0.2034,  63.6,  112.0,   42.1, 0.000, 0.600]),
    ( 53, [0.5830, 0.2660, 138.0,  411.0,   43.0, 0.170, 0.570]),
    ( 55, [0.4358, 0.2444, 189.2,  409.9,   69.8, 0.441, 0.518]),
    ( 59, [0.5034, 0.2353, 238.7,  283.0,  141.6, 0.758, 0.340]),
    ( 62, [0.5339, 0.2856, 263.2,  194.3,  254.8, 0.843, 0.412]),
    ( 65, [0.5012, 0.2972, 329.3,  249.0,  422.2, 0.802, 0.527]),
    ( 71, [0.4575, 0.2969, 392.3,   76.9,  676.6, 0.820, 0.182]),
    ( 76, [0.4832, 0.2407, 288.8,  225.9,  806.7, 0.388, 0.210]),
    ( 81, [0.5379, 0.1949, 233.2,  561.3,  841.0, 0.000, 0.180]),
    ( 86, [0.5205, 0.1840, 300.3,  331.0,  815.0, 0.000, 0.160]),
    ( 91, [0.4641, 0.1804, 352.4,  512.4,  863.0, 0.000, 0.140]),
    ( 96, [0.4886, 0.1687, 412.5, 1492.7,  911.0, 0.000, 0.130]),
    (100, [0.4831, 0.1588, 478.0, 1156.8,  950.0, 0.000, 0.120]),
    (108, [0.4700, 0.1380, 565.0, 1257.0, 1100.0, 0.000, 0.090]),
];

// Neoprene to hard, wrapped tips. Each new grade starts at a fresh
// contact time. Duration in cycles at 2 m/s, first bending mode
// transmission at 1.65 m/s, velocity loss (s/m) and damping per cycle.
#[allow(clippy::approx_constant, reason = "6.28 is the fitted tip damping for MIDI 51")]
#[rustfmt::skip]
const TIPS: &[(u8, [f64; 4])] = &[
    ( 21, [0.0900, 0.791, 0.453,  4.09]),
    ( 28, [0.0927, 0.813, 0.028,  0.61]),
    ( 29, [0.0937, 0.815, 0.018,  0.55]),
    ( 35, [0.1790, 0.634, 0.380,  2.82]),
    ( 40, [0.2882, 0.642, 0.155, 11.12]),
    ( 45, [0.3647, 0.734, 0.018,  7.84]),
    ( 50, [0.3435, 0.678, 0.109,  5.93]),
    ( 51, [0.3240, 0.653, 0.019,  6.28]),
    ( 55, [0.3490, 0.534, 0.018,  2.16]),
    ( 59, [0.4031, 0.366, 0.055,  6.42]),
    ( 60, [0.4071, 0.365, 0.080,  7.29]),
    ( 61, [0.3966, 0.404, 0.105,  6.83]),
    ( 62, [0.4046, 0.405, 0.156,  7.56]),
    ( 65, [0.4066, 0.378, 0.250,  4.25]),
    ( 70, [0.4536, 0.476, 0.072,  7.95]),
    ( 71, [0.2993, 0.926, 0.018, 12.03]),
    ( 76, [0.3755, 0.612, 0.085,  5.41]),
    ( 81, [0.4535, 0.531, 0.163,  0.55]),
    ( 84, [0.4965, 0.547, 0.279,  0.63]),
    ( 85, [0.4062, 0.568, 0.329,  2.98]),
    ( 86, [0.4232, 0.568, 0.367,  2.98]),
    ( 91, [0.3485, 0.516, 0.129,  9.38]),
    ( 96, [0.4699, 0.466, 0.090,  4.97]),
    (100, [0.4859, 0.471, 0.143,  7.53]),
    (108, [0.5520, 0.468, 0.194, 10.32]),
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
    facing_scale: f64,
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
    mass_sensitivity: f64,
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
    speed_lift: f64,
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
        // A damped internal mode models the brief ring of the neoprene
        // and wrapped tips. In the bass interpolate the frequency (Hz),
        // damping ratio and moving mass (kg) at 2 m/s. Below the lowest
        // recording taper the extra mass to half its F1 value at A0.
        let pad = |hz, damping, mass| Some(Facing::new(dt, hz, damping, mass));
        let (facing, speed_scale, stress, time, reduction) = match key {
            ..=50 => {
                let [ring, damping, moving] = interpolate(
                    &[
                        (21, [3829., 0.050, 0.000023]),
                        (29, [3829., 0.050, 0.000046]),
                        (35, [2500., 0.077, 0.000046]),
                        (40, [1551., 0.060, 0.000104]),
                    ],
                    key,
                );
                (pad(ring, damping, moving), 1., 0., 0.015, 0.)
            }
            51..=60 => (pad(4154., 0.105, 0.000110), 1.020, 0.10, 0.016, 0.064),
            61..=70 => (pad(5057., 0.055, 0.000144), 1.038, 0.28, 0.018, 0.087),
            85.. => (pad(7878., 0.124, 0.000347), 1.056, 0., 0.015, 0.),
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
        let flex = interpolate(
            &[(29, [0.081]), (40, [0.400]), (65, [0.418]), (71, [0.833])],
            key,
        )[0];
        // Minimum hammer speed and its rise into the lowest recorded
        // velocity layer (about MIDI 36), both in m/s. Keeping the two
        // separate preserves a quiet bass without reducing full travel.
        let [base_speed, speed_lift] = interpolate(
            &[
                (29, [0.1099, 0.0609]),
                (35, [0.1421, 0.0670]),
                (40, [0.1532, 0.0878]),
                (45, [0.1635, 0.0581]),
                (55, [0.1476, 0.0614]),
                (60, [0.1444, 0.0690]),
                (65, [0.1548, 0.0418]),
                (71, [0.1347, 0.0418]),
                (96, [0.1554, 0.0418]),
            ],
            key,
        );
        let leverage = speed * speed_scale;
        Self {
            n,
            stiffness,
            linear_stiffness,
            facing,
            mass_sensitivity: interpolate(&[(35, [1.]), (40, [0.28])], key)[0],
            fast_stiffness: fast / (1. + g),
            relaxation_rate: 2. * g / (1. + g),
            transmission: 0.0449 + 0.203 * middle + 0.15 * high - reduction,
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
            base_speed,
            speed_lift,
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
    pub fn rest_pedal(&mut self, pedal: f64, steps: usize) -> bool {
        self.damper.follow(pedal, steps)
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
        let base = self.base_speed + self.speed_lift * mix;
        let travel = u.powf(self.touch_exponent) * (1. + 0.264 * x * (u * u - 1.));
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
        let speed_sq = v * v - 2. * 9.81 * x.max(-self.escape);
        let contact_speed = speed_sq.sqrt();
        // Deeper compression engages more of the tip. Normalize kinetic
        // energy to a 2 m/s blow. The signed load is bounded by ±1, so the
        // effective mass stays positive even for a very light restrike.
        let facing_scale = self.facing.map_or(0., |pad| {
            let load = (speed_sq - 4.) / (speed_sq + 4.);
            pad.impulse_scale * (1. + self.mass_sensitivity * load)
        });
        Strike {
            x,
            facing_scale,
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
        for key in [21, 29, 35, 37, 40, 45, 62, 71, 96] {
            let mut f = Fork::new(key, 1. / 352800., true);
            let harp = Harp::new(f.dt);
            let soft = f.strike(0.21, 0., &harp, [0.; 12]);
            let hard = f.strike(0.94, 0., &harp, [0.; 12]);
            assert_eq!(hard.phi[0], soft.phi[0]);
            assert!(hard.phi[3].abs() > soft.phi[3].abs());
            assert!(hard.contact_inverse_mass > soft.contact_inverse_mass);
            if let Some(tip) = f.facing {
                assert!(0. < soft.facing_scale && soft.facing_scale < tip.impulse_scale);
                assert!(soft.facing_scale < hard.facing_scale);
                assert!(hard.facing_scale < 2. * tip.impulse_scale);
                // The shorter lever in the low bass can keep even a
                // hard blow below the 2 m/s reference speed.
                let speed = hard.v - 0.5 * 9.81 * f.dt;
                assert_eq!(hard.facing_scale > tip.impulse_scale, speed > 2.);
            } else {
                assert_eq!((soft.facing_scale, hard.facing_scale), (0., 0.));
            }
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
