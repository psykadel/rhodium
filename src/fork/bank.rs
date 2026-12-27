//! Four independent fork solves per bank. The innermost loops use the
//! same equation for the same mode of adjacent keys, so LLVM can issue
//! packed double-precision operations with no platform-specific code.
//! Each hammer still drives the shared harp in ascending key order.
use super::*;
use crate::harp::Points;
use crate::pickup::Pickups;

type Modes = [Row; 12];
#[derive(Clone)]
pub(super) struct Hammers {
    x: Row,
    previous: Row,
    older: Row,
    pub(super) v: Row,
    relaxed: Row,
    facing: [[f64; 2]; WIDTH],
    loss: Row,
    contact_inverse_mass: Row,
    inverse_mass_twelfth: Row,
    pub(super) age: Row,
    pub(super) in_flight: [bool; WIDTH],
    pub(super) contacted: [bool; WIDTH],
    contact_damping: Row,
    inverse_mass: Row,
    stiffness: Row,
    linear: Row,
    fast: Row,
    relaxation: Row,
    escape: Row,
    surface: Option<[Facing; WIDTH]>,
    dt: f64,
}

impl Hammers {
    fn new(keys: &[Fork; WIDTH]) -> Self {
        // Grade boundaries can split a bank. An inactive surface has
        // zero mass so it cannot add impulse to the adjacent grade.
        let surface = keys
            .iter()
            .any(|k| k.facing.is_some())
            .then(|| std::array::from_fn(|i| keys[i].facing.unwrap_or_default()));
        let get = |f: fn(&Fork) -> f64| std::array::from_fn(|i| f(&keys[i]));
        Self {
            x: [0.; WIDTH],
            previous: [0.; WIDTH],
            older: [0.; WIDTH],
            v: [0.; WIDTH],
            relaxed: [0.; WIDTH],
            facing: [[0.; 2]; WIDTH],
            loss: [0.; WIDTH],
            contact_inverse_mass: [0.; WIDTH],
            inverse_mass_twelfth: [0.; WIDTH],
            age: [0.; WIDTH],
            in_flight: [false; WIDTH],
            contacted: [false; WIDTH],
            contact_damping: get(|k| k.contact_damping),
            inverse_mass: get(|k| k.inverse_mass),
            stiffness: get(|k| k.stiffness),
            linear: get(|k| k.linear_stiffness),
            fast: get(|k| k.dt * k.fast_stiffness),
            relaxation: get(|k| k.relaxation_rate),
            escape: get(|k| k.escape),
            surface,
            dt: keys[0].dt,
        }
    }
    fn start(&mut self, i: usize, h: &Strike) {
        self.x[i] = h.x;
        self.previous[i] = 0.;
        self.older[i] = 0.;
        self.v[i] = h.v;
        self.relaxed[i] = 0.;
        self.facing[i] = [0.; 2];
        if let Some(surface) = &mut self.surface {
            surface[i].impulse_scale = h.facing_scale;
        }
        self.loss[i] = h.loss;
        self.contact_inverse_mass[i] = h.contact_inverse_mass;
        self.inverse_mass_twelfth[i] = h.contact_inverse_mass / 12.;
        self.age[i] = 0.;
        self.in_flight[i] = true;
        self.contacted[i] = false;
    }
    #[inline(always)]
    fn impact(&mut self, x: Row, v: Row) -> (Row, Row) {
        let gravity = 9.81 * self.dt;
        let mut speed = [0.; WIDTH];
        let mut dx = [0.; WIDTH];
        let mut dynamic = [0.; WIDTH];
        let mut force = [0.; WIDTH];
        let mut correction = [0.; WIDTH];
        for i in 0..WIDTH {
            // The kick followed by free rotation samples the contact
            // displacement with a leading error of h² F / (12 m). At
            // the midpoint velocity the error is -h² F' / (12 m).
            // Estimate both from the two previous relative impulses.
            let inv = self.inverse_mass_twelfth[i];
            speed[i] = self.v[i] - 0.5 * gravity - v[i] + inv * (self.previous[i] - self.older[i]);
            dx[i] = (self.x[i] - x[i] - self.dt * inv * self.previous[i]).max(0.);
        }
        // Keep this one-off correction out of the vector force calculation.
        if self.contacted.contains(&false) {
            for i in 0..WIDTH {
                if !self.contacted[i] && dx[i] > 0. && speed[i] > 0. {
                    // The first contact can fall between samples on a repeat.
                    // Correct the area of the linear ramp before updating both
                    // the dashpot and the facing. Include the leading h² k v/12
                    // quadrature term for the fast springs in the impulse.
                    let travel = self.dt * speed[i];
                    let fraction = (dx[i] / travel).min(1.);
                    dx[i] -= 0.5 * travel * fraction * (1. - fraction);
                    let surface = self.surface.as_ref().map_or(0., |f| f[i].impulse_scale);
                    dynamic[i] = travel * (self.fast[i] + surface) / 12.;
                }
            }
        }
        for i in 0..WIDTH {
            // The dashpot stores compression, reducing the contact force
            // as the hammer rebounds.
            let strain = dx[i] - self.relaxed[i];
            dynamic[i] += self.fast[i] * strain;
            self.relaxed[i] += self.relaxation[i] * strain;
            // Solve the velocity-dependent force at the midpoint of
            // contact. The effective mass includes the tine and the harp.
            let elastic = self.dt * dx[i] * (self.linear[i] + self.stiffness[i] * dx[i].sqrt());
            correction[i] = 1. + 0.5 * self.loss[i] * elastic * self.contact_inverse_mass[i];
            force[i] = elastic * (1. + self.loss[i] * speed[i]).min(3.);
        }
        if let Some(facing) = &self.surface {
            for i in 0..WIDTH {
                let more = facing[i].impulse(&mut self.facing[i], dx[i]);
                dynamic[i] = if dx[i] == 0. { 0. } else { dynamic[i] + more };
            }
        }
        // A separated hammer exerts no tension. All four lanes evaluate
        // the force, but only hammers still in flight can transfer momentum.
        let mut impulses = [0.; WIDTH];
        let mut loss = [1.; WIDTH];
        let applied: Row =
            std::array::from_fn(|i| ((force[i] + dynamic[i]) / correction[i]).max(0.));
        for (i, j) in applied.into_iter().enumerate() {
            let hit = self.in_flight[i] & (j > 0.);
            impulses[i] = if hit { j } else { 0. };
            let mut factor = self.contact_damping[i];
            // Project the last two forces to the separation point.
            // Loss in a bending mode acts only while the tip touches.
            let drop = self.previous[i] - j;
            if drop > j && hit {
                factor += (0.5 - j / drop) * (1. - factor);
            }
            loss[i] = if hit { factor } else { 1. };
            self.older[i] = self.previous[i];
            self.previous[i] = j;
            self.contacted[i] |= hit;
            // A ringing tine can outrun a soft repeat. Follow the hammer
            // until it rebounds and separates or falls past escapement.
            let returning = (self.contacted[i] & (self.x[i] < x[i]) & (speed[i] < 0.))
                | (self.x[i] < -self.escape[i]);
            let done = ((self.v[i] < 0.) & returning) | (self.age[i] > 0.040);
            let dt = if self.in_flight[i] { self.dt } else { 0. };
            self.v[i] -= impulses[i] * self.inverse_mass[i] + 9.81 * dt;
            self.x[i] += dt * self.v[i];
            self.age[i] += dt;
            self.in_flight[i] &= !done;
        }
        (impulses, loss)
    }
}
#[derive(Clone)]
#[repr(align(64))]
pub(crate) struct Bank {
    pub keys: [Fork; WIDTH],
    // Keep parallel coil indices together in the inner loop.
    pub groups: [usize; WIDTH],
    locations: Points,
    // Only a partial pedal depth can be cached. Zero means invalid.
    settled_pedal: f64,
    pad_rest: Row,
    pub(super) hammers: Hammers,
    at_hit: Modes,
    phi: Modes,
    drive: Modes,
    n: usize,
    // Modal energy is m (z² + v²)/2. z = angular frequency × displacement.
    pub(super) z: Modes,
    pub(super) v: Modes,
    c: Modes,
    s: Modes,
    at_tip: Modes,
    tip_drive: Modes,
    dt: f64,
    drag: Row,
    strain_loss: Row,
    softening: Row,
    phase_step: Row,
    support_step: Row,
    support_scale: Row,
    lateral_y: Row,
    lateral_x: Row,
    drive_y: Row,
    drive_x: Row,
    pub(super) pickups: Pickups,
}
impl Bank {
    pub fn new(keys: [Fork; WIDTH]) -> Self {
        let v = |f: fn(&Fork) -> f64| std::array::from_fn(|i| f(&keys[i]));
        let m = |f: fn(&Motion) -> &[f64; 12]| {
            std::array::from_fn(|i| std::array::from_fn(|k| f(&keys[k].modes)[i]))
        };
        Self {
            hammers: Hammers::new(&keys),
            settled_pedal: 0.,
            pad_rest: [0.; WIDTH],
            locations: Points::new(std::array::from_fn(|i| keys[i].location)),
            at_hit: [[0.; WIDTH]; 12],
            phi: [[0.; WIDTH]; 12],
            drive: [[0.; WIDTH]; 12],
            n: keys.iter().map(|k| k.n).max().unwrap(),
            z: [[0.; WIDTH]; 12],
            v: [[0.; WIDTH]; 12],
            c: m(|m| &m.c),
            s: m(|m| &m.s),
            at_tip: m(|m| &m.at_tip),
            tip_drive: m(|m| &m.tip_drive),
            dt: keys[0].dt,
            drag: v(|k| k.drag),
            strain_loss: v(|k| k.strain_loss),
            softening: v(|k| k.softening),
            phase_step: v(|k| k.phase_step),
            support_step: v(|k| k.support_step),
            support_scale: v(|k| k.support_scale),
            lateral_y: v(|k| k.lateral_tip[0]),
            lateral_x: v(|k| k.lateral_tip[1]),
            drive_y: v(|k| k.lateral_drive[0]),
            drive_x: v(|k| k.lateral_drive[1]),
            pickups: Pickups::new(std::array::from_fn(|i| &keys[i].pickup)),
            groups: std::array::from_fn(|i| keys[i].group),
            keys,
        }
    }
    pub fn strike(&mut self, i: usize, velocity: f64, acceleration: f64, harp: &Harp) {
        let k = &mut self.keys[i];
        let launch = k.strike(velocity, acceleration, harp, self.z.map(|z| z[i]));
        self.settled_pedal = 0.;
        self.hammers.start(i, &launch);
        for j in 0..self.n {
            self.at_hit[j][i] = launch.at_hit[j];
            self.phi[j][i] = launch.phi[j];
            self.drive[j][i] = launch.drive[j];
        }
    }
    // Only run the bending modes present in the longest tine here.
    // A separate specialization for each length lets the optimizer
    // unroll both the contact and free-motion projections.
    #[inline(never)]
    fn hit(&mut self, harp: &mut Harp) {
        match self.n {
            ..=3 => self.contact::<3>(harp),
            4 => self.contact::<4>(harp),
            5 => self.contact::<5>(harp),
            6 => self.contact::<6>(harp),
            7 => self.contact::<7>(harp),
            8 => self.contact::<8>(harp),
            9 => self.contact::<9>(harp),
            10 => self.contact::<10>(harp),
            11 => self.contact::<11>(harp),
            _ => self.contact::<12>(harp),
        }
    }
    #[inline(always)]
    fn contact<const N: usize>(&mut self, harp: &mut Harp) {
        let mut xs = [[0.; WIDTH]; 2];
        let mut vs = [[0.; WIDTH]; 2];
        for j in 0..N {
            for i in 0..WIDTH {
                xs[j % 2][i] = self.at_hit[j][i].madd(self.z[j][i], xs[j % 2][i]);
                let loss = if j < 3 {
                    1.
                } else {
                    self.hammers.contact_damping[i]
                };
                vs[j % 2][i] = self.phi[j][i].madd(self.v[j][i] * loss, vs[j % 2][i]);
            }
        }
        let (hx, hv) = harp.motion_at_keys(&self.locations);
        let x = std::array::from_fn(|i| hx[i] + xs[0][i] + xs[1][i]);
        let v = std::array::from_fn(|i| hv[i] + vs[0][i] + vs[1][i]);
        let (impulses, loss) = self.hammers.impact(x, v);
        if impulses.iter().any(|&x| x > 0.) {
            harp.drive_bank(&self.locations, impulses);
            for j in 0..N {
                for i in 0..WIDTH {
                    let a = if j < 3 { 1. } else { loss[i] };
                    self.v[j][i] = a * a.madd(self.v[j][i], impulses[i] * self.drive[j][i]);
                }
            }
        }
    }
    pub fn clear(&mut self, i: usize) {
        self.settled_pedal = 0.;
        self.keys[i].reset();
        self.hammers.in_flight[i] = false;
        for j in 0..self.n {
            self.z[j][i] = 0.;
            self.v[j][i] = 0.;
        }
        self.pickups.clear(i);
    }
    pub fn quiet(&self, i: usize) -> bool {
        !self.hammers.in_flight[i]
            && (0..self.keys[i].n).all(|j| self.z[j][i].abs() + self.v[j][i].abs() < 1e-6)
    }
    pub fn visible(&self, i: usize) -> bool {
        self.z[0][i] * self.z[0][i] + self.v[0][i] * self.v[0][i] > 1e-6
    }
    #[inline(always)]
    fn advance<const N: usize>(&mut self, damp: &Row, kick: Row) -> Row {
        let mut sum = [[0.; WIDTH]; 2];
        for m in 0..N {
            for i in 0..WIDTH {
                let v = self.v[m][i].madd(damp[i], self.tip_drive[m][i] * kick[i]);
                let z = self.z[m][i];
                self.z[m][i] = z.madd(self.c[m][i], v * self.s[m][i]);
                self.v[m][i] = v.madd(self.c[m][i], -z * self.s[m][i]);
                sum[m % 2][i] = self.at_tip[m][i].madd(self.z[m][i], sum[m % 2][i]);
            }
        }
        std::array::from_fn(|i| sum[0][i] + sum[1][i])
    }
    #[inline(always)]
    pub fn step(&mut self, pedal: f64, rail: f64, drive: Row, h: &mut Harp) -> (Row, Row, Row) {
        if self.hammers.in_flight.contains(&true) {
            self.hit(h);
        }
        // With all keys held the dampers are already lifted.
        static LIFTED: Row = [1.; WIDTH];
        let mut damp = [0.; WIDTH];
        let (damping, active) = if self.keys.iter().all(|k| k.held) {
            (&LIFTED, [true; WIDTH])
        } else if pedal > 0. && pedal < 1. && self.keys.iter().all(|k| !k.held) {
            // At a fixed half pedal the four arms eventually stop moving.
            // Only their unloaded positions settle. The felt still reacts
            // to every change of tine displacement and velocity.
            if pedal != self.settled_pedal {
                let mut settled = true;
                for (k, rest) in self.keys.iter_mut().zip(&mut self.pad_rest) {
                    k.active = true;
                    let (position, stationary) = k.damper.travel(pedal);
                    *rest = position;
                    settled &= stationary;
                }
                self.settled_pedal = if settled { pedal } else { 0. };
            }
            for (i, rest) in self.pad_rest.into_iter().enumerate() {
                damp[i] = self.keys[i]
                    .damper
                    .contact(rest, self.z[0][i], &mut self.v[0][i]);
            }
            (&damp, [true; WIDTH])
        } else {
            self.settled_pedal = 0.;
            let mut active = [false; WIDTH];
            for (i, k) in self.keys.iter_mut().enumerate() {
                // Open dampers expose every tine to the vibrating rail.
                k.active |= pedal > 0.;
                active[i] = k.active;
                damp[i] = if !k.held && active[i] {
                    k.damper.apply(pedal, self.z[0][i], &mut self.v[0][i])
                } else {
                    1.
                };
            }
            (&damp, active)
        };
        let (f, g) = self.pickups.force(drive);
        let mut kick = [0.; WIDTH];
        for i in 0..WIDTH {
            let (z0, z1, z2) = (self.z[0][i], self.z[1][i], self.z[2][i]);
            let (v0, v2) = (self.v[0][i], self.v[2][i]);
            // Limit the cubic approximation, even for extreme repeats.
            let deflection = z0.madd(z0, z2 * z2);
            let shift = self.phase_step[i] * (self.softening[i] * deflection).min(0.09);
            let speed = (v0.madd(v0, v2 * v2)).sqrt();
            let drag = self.strain_loss[i].madd(deflection, self.drag[i] * speed);
            self.v[0][i] += (self.dt * 0.038).madd(rail - v0, shift.madd(z0, -drag * v0));
            self.v[2][i] += shift.madd(z2, -drag * v2);
            // Mounted support softening η x²/(a² + x²), with η < 8/9.
            let q = self.support_scale[i] * z1 * z1;
            self.v[1][i] += self.support_step[i] * z1 * q / (1. + q);
            self.v[0][i] += self.dt * g[i] * self.drive_y[i];
            self.v[2][i] += self.dt * g[i] * self.drive_x[i];
            kick[i] = self.dt * f[i];
        }
        // Mask the common rail and the coil drive for stationary neighbours.
        for i in 0..WIDTH {
            if !active[i] {
                self.v[0][i] = 0.;
                kick[i] = 0.;
            }
        }
        let y = match self.n {
            ..=3 => self.advance::<3>(damping, kick),
            4 => self.advance::<4>(damping, kick),
            5 => self.advance::<5>(damping, kick),
            6 => self.advance::<6>(damping, kick),
            7 => self.advance::<7>(damping, kick),
            8 => self.advance::<8>(damping, kick),
            9 => self.advance::<9>(damping, kick),
            10 => self.advance::<10>(damping, kick),
            11 => self.advance::<11>(damping, kick),
            _ => self.advance::<12>(damping, kick),
        };
        let x = std::array::from_fn(|i| {
            self.lateral_y[i].madd(self.z[0][i], self.lateral_x[i] * self.z[2][i])
        });
        let flux = self.pickups.sense(y, x);
        (flux, self.pickups.branch, self.v[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_pads_match_continuous_travel_after_key_and_pedal_changes() {
        let dt = 1. / 96000.;
        let keys = std::array::from_fn(|i| Fork::new(60 + i as u8, dt, true));
        let mut bank = Bank::new(keys.clone());
        let mut reference = Bank::new(keys);
        let mut harp = Harp::new(dt);
        let mut other = Harp::new(dt);
        for (phase, pedal) in [0.5, 0.7, 0.25].into_iter().enumerate() {
            for _ in 0..100_000 {
                reference.settled_pedal = 0.;
                let step = |b: &mut Bank, h: &mut Harp| b.step(pedal, 0.02, [0.; WIDTH], h);
                assert_eq!(step(&mut bank, &mut harp), step(&mut reference, &mut other));
                assert_eq!(harp.step([0.; 2]), other.step([0.; 2]));
            }
            assert_eq!(bank.settled_pedal, pedal);
            match phase {
                0 => continue, // Change only the pedal.
                1 => {
                    // The strike and release can occur between solver steps.
                    bank.strike(1, 0.8, 0., &harp);
                    reference.strike(1, 0.8, 0., &other);
                    bank.keys[1].release(-0.4);
                    reference.keys[1].release(-0.4);
                }
                _ => {
                    bank.clear(0);
                    reference.clear(0);
                }
            }
            assert_eq!(bank.settled_pedal, 0.);
            for depth in [pedal, 1., pedal, 0.] {
                reference.settled_pedal = 0.;
                assert_eq!(
                    bank.step(depth, 0., [0.; WIDTH], &mut harp),
                    reference.step(depth, 0., [0.; WIDTH], &mut other)
                );
                assert_eq!(harp.step([0.; 2]), other.step([0.; 2]));
            }
        }
    }

    #[test]
    fn contact_impulses_are_independent_across_tip_grade_boundaries() {
        let dt = 1. / 352800.;
        let harp = Harp::new(dt);
        for first in [37, 49, 59, 69, 83] {
            let mut forks = std::array::from_fn(|i| Fork::new(first + i as u8, dt, true));
            let mut mixed = Hammers::new(&forks);
            // Reuse the mixed bank. Each comparison bank starts fresh,
            // so a hard blow cannot change the next light one unnoticed.
            for velocities in [[0.2, 0.9, 0.4, 1.], [1., 0.4, 0.9, 0.2]] {
                let mut singles: [Hammers; WIDTH] = std::array::from_fn(|i| {
                    let mut same = Hammers::new(&std::array::from_fn(|_| forks[i].clone()));
                    let strike = forks[i].strike(velocities[i], 0., &harp, [0.; 12]);
                    mixed.start(i, &strike);
                    same.start(0, &strike);
                    same
                });
                // Hold the target still, so no impulses come through the rail.
                for _ in 0..1200 {
                    let (j, _) = mixed.impact([0.; WIDTH], [0.; WIDTH]);
                    for (i, same) in singles.iter_mut().enumerate() {
                        let (single, _) = same.impact([0.; WIDTH], [0.; WIDTH]);
                        assert_eq!(j[i], single[0]);
                    }
                }
                assert!(mixed.contacted.into_iter().all(|hit| hit));
            }
        }
    }
}
