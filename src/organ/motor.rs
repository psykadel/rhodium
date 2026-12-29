//! RUN powers both the synchronous motor and the preamplifier. The
//! rotating mass stores kinetic energy, the filter capacitors store
//! charge. A short interruption can bend a held chord down and back.
use super::{Panel, RUN, START};

/// Below this fraction of synchronous speed the starter must assist.
pub const CAPTURE_SPEED: f32 = 0.83;

pub(super) struct Motor {
    speed: f64,
    shaft: f64,
    step: f64,
    spin_up: f64,
    pull_in: f64,
    friction: f64,
    rail: f64,
    discharge: f64,
    recharge: f64,
}

impl Motor {
    pub fn new(rate: f32, running: bool) -> Self {
        let initial = if running { 1. } else { 0. };
        let dt = 1. / f64::from(rate);
        let follow = |seconds: f64| 1. - (-dt / seconds).exp();
        Self {
            speed: initial,
            shaft: 0.,
            // Slow-motion drive shaft and enlarged rim in X-ray.
            step: 0.21 * dt,
            spin_up: follow(2.24),
            pull_in: follow(0.047),
            friction: (1. - (-0.09 * dt).exp()) / 0.09,
            rail: initial,
            discharge: (-dt / 0.74).exp(),
            recharge: follow(0.044),
        }
    }
    pub fn speed(&self) -> f32 {
        self.speed as f32
    }
    pub fn shaft(&self) -> f32 {
        self.shaft as f32
    }
    pub fn advance(&mut self, panel: &Panel) -> f32 {
        let run = panel[RUN] != 0;
        if run && self.speed >= f64::from(CAPTURE_SPEED) {
            self.speed += self.pull_in * (1. - self.speed);
            if self.speed > 0.999999 {
                self.speed = 1.;
            }
        } else if panel[START] != 0 {
            // The induction starter slips as it approaches running speed.
            self.speed += self.spin_up * (0.98 - self.speed);
        } else {
            // Approximate bearing and gear losses with constant friction
            // plus viscous drag. Integrate exactly between samples.
            self.speed = (self.speed - self.friction * (0.179 + 0.09 * self.speed)).max(0.);
        }
        self.shaft += self.speed * self.step;
        if self.shaft >= 1. {
            self.shaft -= 1.;
        }

        if run {
            self.rail += self.recharge * (1. - self.rail);
            if self.rail > 0.999999 {
                self.rail = 1.;
            }
        } else {
            self.rail *= self.discharge;
            if self.rail < 1e-6 {
                self.rail = 0.;
            }
        }
        self.speed()
    }
    pub fn supply(&self) -> f32 {
        if self.rail >= 0.94 {
            return 1.;
        }
        // The hot preamp plays on briefly while the reservoir drains.
        // Both time constants and the bias limits are estimates.
        let x = ((self.rail - 0.13) / 0.81).clamp(0., 1.);
        (x * x * (3. - 2. * x)) as f32
    }
}
