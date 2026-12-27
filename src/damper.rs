//! Reduced leaf spring and felt contact. Only forces on the fork reach
//! the pickup. No separate release sound is mixed into the signal.

use std::f64::consts::TAU;

// Return time (ms), peak stiffness relative to the tine, loss (1/s)
// and the share of the pad recruited at shallow compression. These
// are effective values inferred from the pitch and level on release.
#[rustfmt::skip]
const PADS: &[(u8, [f64; 4])] = &[
    (29, [25.0, 0.471, 190., 0.00]),
    (49, [26.0, 0.435, 314., 0.00]),
    (60, [26.0, 0.422, 400., 0.00]),
    (69, [25.0, 0.440, 432., 0.45]),
    (74, [23.0, 0.436, 436., 0.14]),
    (77, [26.0, 0.329, 388., 0.04]),
    (83, [30.0, 0.274, 410., 0.31]),
];

#[derive(Clone)]
pub(crate) struct Damper {
    closure: f64,
    return_rate: f64,
    lift_rate: f64,
    release_bias: f64,
    pad_motion: f64,
    spring: f64,
    loss: f64,
    fourth: f64,
    sixth: f64,
}

impl Damper {
    pub fn new(key: u8, dt: f64, hz: f64, tip: f64) -> Self {
        let r = crate::scale_position(key);
        let [time, stiffness, loss, shallow] = crate::interpolate(PADS, key);
        // The shorter dampers on the long bass tines intercept a
        // smaller share of the tip excursion. Effective compliance
        // includes bending of the arm as well as compression of felt.
        let pad_motion = tip * (0.52 + 0.39 * r) / 0.006;
        Self {
            closure: 1.,
            return_rate: 1. - (-dt * 1000. / time).exp(),
            lift_rate: 1. - (-dt / 0.004).exp(),
            release_bias: 0.,
            pad_motion,
            spring: dt * TAU * hz * stiffness / pad_motion,
            loss: dt * loss,
            fourth: shallow * 0.25,
            sixth: (1. - shallow) / 6.,
        }
    }

    pub fn lift(&mut self) {
        self.closure = 0.;
        self.release_bias = 0.;
    }

    pub fn release(&mut self, speed: f64) {
        self.release_bias = 0.4 * speed;
    }

    pub fn reset(&mut self) {
        self.closure = 1.;
        self.release_bias = 0.;
    }

    // In silence only the pedal moves. Advance a whole output frame
    // without evaluating the forces on all 88 stationary forks.
    // Return true when no further travel is needed at this pedal depth.
    #[inline]
    pub fn follow(&mut self, pedal: f64, steps: usize) -> bool {
        let target = 1. - pedal;
        if target != self.closure {
            let rate = if target < self.closure {
                self.lift_rate
            } else {
                self.return_rate
            };
            for _ in 0..steps {
                self.closure += rate * (target - self.closure);
            }
            if (self.closure - target).abs() < 1e-12 {
                self.closure = target;
            }
        }
        self.closure == target
    }

    // Loss starts as u^3. Elastic stiffness builds more gradually,
    // with a mix of u^3 and u^5. Integrate it to get a continuous
    // force, capping stiffness once the pad is fully compressed.
    #[inline(always)]
    fn felt(&self, x: f64) -> (f64, f64) {
        let u = x.clamp(0., 1.);
        let load = u * u * u;
        let area = load * u * (self.fourth + self.sixth * u * u);
        (load, area + (x - 1.).max(0.))
    }

    #[inline(always)]
    pub fn apply(&mut self, pedal: f64, z: f64, v: &mut f64) -> f64 {
        if pedal == 1. && self.closure == 0. && z * self.pad_motion >= -0.011 / 0.006 {
            self.release_bias = 0.;
            return 1.;
        }
        let (rest, _) = self.travel(pedal);
        if rest <= 0. && rest <= z * self.pad_motion {
            return 1.;
        }
        self.contact(rest, z, v)
    }

    // Return the unloaded pad position and whether it will repeat at
    // this pedal depth. A decaying release bias can still change the rate.
    #[inline(always)]
    pub fn travel(&mut self, pedal: f64) -> (f64, bool) {
        let old = self.closure;
        let unbiased = self.release_bias == 0.;
        let target = 1. - pedal;
        // Only the initial return follows the key. The bridle loses
        // influence as the arm settles or the sustain rail takes over.
        // Even a very small amount of pedal must retain release velocity.
        let rate = if target < self.closure {
            self.release_bias = 0.;
            self.lift_rate
        } else {
            let rate = self.return_rate * (1. + self.release_bias * target);
            self.release_bias *= 1. - self.return_rate;
            if self.release_bias.abs() < 1e-9 {
                self.release_bias = 0.;
            }
            rate
        };
        // Roughly 11 mm clear at full lift. Free travel precedes
        // loading of the pad. Remove the static preload so that moving
        // the pedal alone never excites a stationary fork.
        let rest = self.closure - (0.011 / 0.006) * (1. - 5. * self.closure).max(0.);
        self.closure += rate * (target - self.closure);
        // Match follow() at full lift. Residual closure would otherwise
        // decay into subnormals and prevent the open-pad shortcut.
        if self.closure < 1e-12 && target == 0. {
            self.closure = 0.;
        }
        (rest, unbiased && self.closure == old)
    }

    #[inline(always)]
    pub fn contact(&self, rest: f64, z: f64, v: &mut f64) -> f64 {
        let (pressure, force) = self.felt(rest - z * self.pad_motion);
        let loss = self.loss * pressure;
        // Velocity is multiplied by exp(-loss) before free rotation.
        // Centre the spring force within that loss. Second-order forms
        // avoid an exponential per mode at audio rate.
        *v += self.spring * (force - self.felt(rest).1) * (1. + 0.5 * loss);
        1. - loss * (1. - 0.5 * loss)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedal_travel_limits_the_return_without_erasing_key_speed() {
        for speed in [-1., 0., 1.] {
            let mut previous = 1.;
            for cc in 0..=96 {
                let mut d = Damper::new(21, 1. / 96000., 27.5, 0.009);
                d.lift();
                d.release(speed);
                let mut v = 0.;
                for _ in 0..2400 {
                    d.apply(f64::from(cc) / 96., 0., &mut v);
                }
                assert!(d.closure < previous);
                if cc > 0 {
                    assert!(previous - d.closure < 0.015);
                }
                previous = d.closure;
            }
            assert_eq!(previous, 0.);
        }
    }

    #[test]
    fn felt_force_is_continuous_with_unit_slope_at_full_compression() {
        let eps = 1e-6;
        for key in crate::LOW..=crate::HIGH {
            let d = Damper::new(key, 1. / 96000., 440., 0.001);
            assert_eq!(d.felt(-eps), (0., 0.));
            let limit = d.felt(1.).1;
            for x in [-eps, eps] {
                let slope = (d.felt(1. + x).1 - limit) / x;
                assert!((slope - 1.).abs() < 3e-6);
            }
        }
    }

    #[test]
    fn preload_and_pedal_travel_do_not_excite_a_still_tine() {
        let mut d = Damper::new(74, 1. / 441000., 587., 0.0004);
        let mut v = 0.;
        for pedal in [0., 1., 0.4, 0.] {
            for _ in 0..22050 {
                let damping = d.apply(pedal, 0., &mut v);
                assert!((0.99..=1.).contains(&damping));
                assert_eq!(v, 0.);
            }
        }
    }

    #[test]
    fn grouped_half_pedal_loads_match_single_returning_dampers() {
        for (key, hz, tip) in [(21, 27.5, 0.009), (69, 440., 0.0006), (108, 4186., 0.0001)] {
            let mut single = Damper::new(key, 1. / 352800., hz, tip);
            single.lift();
            single.release(0.72);
            let mut grouped = single.clone();
            for cc in [48, 95, 1, 75, 24, 94] {
                let pedal = cc as f64 / 96.;
                for i in 0..8400 {
                    let (s, c) = (TAU * hz * i as f64 / 352800.).sin_cos();
                    let (mut v, mut w) = (c, c);
                    let loss = single.apply(pedal, s, &mut v);
                    let (rest, _) = grouped.travel(pedal);
                    let bulk = grouped.contact(rest, s, &mut w);
                    assert_eq!((v, loss), (w, bulk));
                }
            }
        }
    }

    #[test]
    fn contact_stiffens_the_fork_and_release_speed_changes_the_decay() {
        let hz = 587.;
        let dt = 1. / 441000.;
        let (s, c) = (dt * TAU * hz).sin_cos();
        let decay = |speed| {
            let mut d = Damper::new(74, dt, hz, 0.0004);
            d.lift();
            d.release(speed);
            let (mut z, mut v) = (0., 1.);
            let mut turns = 0;
            for _ in 0..17640 {
                let damping = d.apply(0., z, &mut v);
                v *= damping;
                let next = z * c + v * s;
                v = v * c - z * s;
                if next >= 0. && z < 0. {
                    turns += 1;
                }
                z = next;
            }
            (z.hypot(v), turns)
        };
        let (level, cycles) = decay(0.);
        assert!((0.04..0.25).contains(&level));
        assert!(cycles as f64 > (0.040 * hz).floor());
        assert!(decay(0.9).0 < level && level < decay(-0.9).0);
    }
}
