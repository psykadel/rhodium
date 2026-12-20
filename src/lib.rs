//! Rhodium physical instrument, no dependencies, mono at the Stage jack.
mod beam;
mod fork;
use fork::Fork;
use std::f64::consts::{PI, TAU};

pub const LOW: u8 = 28;
pub const HIGH: u8 = 100;
pub const KEYS: usize = 73;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quality {
    Live,
    Reference,
    Fine,
}

struct Circuit {
    l: f64,
    c: f64,
    rl: f64,
    li: f64,
    cv: f64,
    prev: f64,
    current: f64,
    smoother: f64,
    volume: f64,
    bass: f64,
}
impl Circuit {
    fn new(rate: f64) -> Self {
        let series = 0.25 + 23. / 3.;
        Self {
            l: 2. * 0.058 * series * rate,
            c: 2. * 47e-9 * rate,
            rl: 180. * series + 10000.,
            li: 0.,
            cv: 0.,
            prev: 0.,
            current: 0.,
            smoother: 1. - (-1. / (rate * 0.006)).exp(),
            volume: 0.8,
            bass: 1.,
        }
    }
    // Trapezoidal companion circuits. Wound pickups in series-parallel,
    // 47 nF bridged by Bass Boost, then a 10k volume pot into high Z.
    fn step(&mut self, flux: f64, rate: f64, target: (f64, f64)) -> f64 {
        self.volume += self.smoother * (target.0 - self.volume);
        self.bass += self.smoother * (target.1 - self.bass);
        let emf = (self.prev - flux) * rate;
        self.prev = flux;
        let rb = 250000. * (1. - self.bass).powi(3);
        let z = rb / (1. + self.c * rb);
        let i = (emf - self.li + z * self.cv) / (self.rl + self.l + z);
        self.current = i;
        let vc = z * (i - self.cv);
        self.cv = -2. * self.c * vc - self.cv;
        self.li = -2. * self.l * i - self.li;
        10000. * i * self.volume * self.volume
    }
}

// Windowed sinc post-pickup anti-alias filter, ~6 output samples of delay.
struct Decimator {
    history: [f64; 1024],
    coeff: Vec<f64>,
    pos: usize,
}
impl Decimator {
    fn new(os: usize) -> Self {
        let fc = 0.432 / os as f64;
        let n = 12 * os;
        let mut coeff = Vec::new();
        for j in 0..=n {
            let t = j as f64 - n as f64 / 2.;
            let window = 0.42 - 0.5 * (TAU * j as f64 / n as f64).cos()
                + 0.08 * (2. * TAU * j as f64 / n as f64).cos();
            let h = if t == 0. {
                2. * fc
            } else {
                (TAU * fc * t).sin() / (PI * t)
            };
            coeff.push(h * window);
        }
        let sum = coeff.iter().sum::<f64>();
        for x in &mut coeff {
            *x /= sum;
        }
        Self {
            history: [0.; 1024],
            coeff,
            pos: 0,
        }
    }
    fn push(&mut self, x: f64) {
        self.pos = (self.pos + 1) & 1023;
        self.history[self.pos] = x;
    }
    fn read(&self) -> f64 {
        self.coeff
            .iter()
            .enumerate()
            .map(|(i, h)| self.history[(self.pos.wrapping_sub(i)) & 1023] * h)
            .sum()
    }
}

pub struct Instrument {
    keys: Vec<Fork>,
    attacks: [u32; KEYS],
    pedal: f64,
    rail: f64,
    rate: f64,
    os: usize,
    circuit: Circuit,
    decimator: Decimator,
    target: (f64, f64),
    frames: usize,
}
impl Instrument {
    pub fn new(rate: f64, quality: Quality) -> Self {
        assert!((32000.0..=192000.0).contains(&rate));
        let os = match quality {
            Quality::Live => (441000. / rate).ceil() as usize,
            Quality::Reference => 20,
            Quality::Fine => 40,
        };
        Self::solver(rate, os, true)
    }
    #[doc(hidden)]
    pub fn solver(rate: f64, os: usize, detailed: bool) -> Self {
        assert!((1..=48).contains(&os));
        let rate = rate * os as f64;
        Self {
            attacks: [0; KEYS],
            keys: (LOW..=HIGH)
                .map(|key| Fork::new(key, 1. / rate, detailed))
                .collect(),
            pedal: 0.,
            rail: 0.,
            rate,
            os,
            circuit: Circuit::new(rate),
            decimator: Decimator::new(os),
            target: (0.8, 1.),
            frames: 0,
        }
    }
    pub fn controls(&mut self, volume: f64, bass: f64) {
        self.target = (volume.clamp(0., 1.), bass.clamp(0., 1.));
    }
    pub fn strike(&mut self, key: u8, velocity: f64, acceleration: f64) {
        if let Some(k) = self.keys.get_mut(key.wrapping_sub(LOW) as usize) {
            if velocity > 0. {
                k.strike(velocity, acceleration.clamp(-1., 1.));
                // A strike can begin and end between consecutive display frames.
                let event = &mut self.attacks[(key - LOW) as usize];
                *event = (*event & !127).wrapping_add(128)
                    | (velocity * 127.).round().clamp(1., 127.) as u32;
            } else {
                k.held = false;
            }
        }
    }
    pub fn release(&mut self, key: u8) {
        self.strike(key, 0., 0.);
    }
    pub fn sustain(&mut self, travel: f64) {
        self.pedal = travel.clamp(0., 1.);
    }
    pub fn all_off(&mut self) {
        for k in &mut self.keys {
            k.held = false;
        }
    }
    pub fn panic(&mut self) {
        self.pedal = 0.;
        self.rail = 0.;
        for k in &mut self.keys {
            k.reset();
        }
        self.circuit = Circuit::new(self.rate);
        self.circuit.volume = self.target.0;
        self.circuit.bass = self.target.1;
        self.decimator.history.fill(0.);
    }
    /// Physical key state and a serial with the last strike velocity in its low bits.
    pub fn key_motion(&self, i: usize) -> (bool, u32) {
        (self.keys[i].held, self.attacks[i])
    }
    pub fn sounding(&self, i: usize) -> bool {
        self.keys[i].held || (self.keys[i].active && self.keys[i].visible())
    }
    pub fn geometry(&self, i: usize) -> (f64, f64, f64) {
        let k = &self.keys[i];
        (k.hz, k.len, k.bar_hz)
    }
    #[inline]
    pub fn sample(&mut self) -> f32 {
        for _ in 0..self.os {
            let mut flux = 0.;
            let mut sum = 0.;
            for k in &mut self.keys {
                if k.active || self.pedal > 0. {
                    if !k.active && self.rail.abs() > 0.0001 {
                        k.active = true;
                    }
                    flux += k.step(self.pedal, self.rail, self.circuit.current);
                    sum += k.velocity();
                }
            }
            self.rail = sum / KEYS as f64;
            let jack = self.circuit.step(flux, self.rate, self.target);
            self.decimator.push(jack);
        }
        self.frames += 1;
        if self.frames & 1023 == 0 && self.pedal == 0. {
            for k in &mut self.keys {
                if k.active && !k.held && k.quiet() {
                    k.reset();
                }
            }
        }
        let out = self.decimator.read() * 0.48;
        if !out.is_finite() {
            self.panic();
            return 0.;
        }
        if out.abs() <= 0.86 {
            out as f32
        } else {
            (out.signum() * (0.86 + 0.14 * ((out.abs() - 0.86) / 0.14).tanh())) as f32
        }
    }
}
pub mod midi;

#[cfg(feature = "calibration")]
impl Instrument {
    /// Reduce a measurement run to one fork. Called only by the offline fitter.
    pub fn trial(&mut self, key: u8, offset: f64, ratio: f64) {
        self.keys.truncate(1);
        self.keys[0] = Fork::configured(key, 1. / self.rate, true, Some((offset, ratio)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rms(p: &mut Instrument, n: usize) -> f64 {
        let mut energy = 0.;
        for _ in 0..n {
            let x = p.sample();
            assert!(x.is_finite() && x.abs() <= 1.);
            energy += f64::from(x).powi(2);
        }
        (energy / n as f64).sqrt()
    }
    #[test]
    fn range_pitch_and_dynamics() {
        let mut p = Instrument::new(44100., Quality::Live);
        for key in [0, 27, 101, 127] {
            p.strike(key, 1., 0.);
        }
        assert_eq!(rms(&mut p, 100), 0.);
        for k in LOW..=HIGH {
            let (f, len, bar) = p.geometry((k - LOW) as usize);
            let cents = 1200. * (f / 440.).log2() - 100. * (k as f64 - 69.);
            assert!(cents.abs() < 10. && (0.01..0.20).contains(&len) && bar < f);
            let mut last = 0.;
            for v in [0.05, 0.3, 0.65, 1.] {
                p.panic();
                p.strike(k, v, 0.);
                let r = rms(&mut p, 3500);
                assert!(
                    r > last && r > 1e-5,
                    "key {k} vel {v} rms {r} previous {last}"
                );
                last = r;
            }
        }
    }
    #[test]
    fn damping_and_restrike() {
        let mut p = Instrument::new(48000., Quality::Live);
        p.strike(60, 0.75, 0.);
        rms(&mut p, 4000);
        p.sustain(1.);
        p.release(60);
        let held = rms(&mut p, 7500);
        assert!(held > 0.001);
        p.strike(60, 0.32, 0.);
        let repeat = rms(&mut p, 6000);
        p.sustain(0.);
        assert!(rms(&mut p, 4000) > 0.001);
        p.release(60);
        rms(&mut p, 12000);
        assert!(rms(&mut p, 2000) < 0.00001);
        p.panic();
        p.strike(60, 0.32, 0.);
        let fresh = rms(&mut p, 6000);
        assert!((repeat - fresh).abs() > 0.0001);
    }
    #[test]
    fn all_keys_release_and_stop() {
        let mut p = Instrument::new(44100., Quality::Live);
        for k in LOW..=HIGH {
            p.strike(k, 1., 1.);
        }
        assert!(rms(&mut p, 3500) > 0.01);
        assert!((0..KEYS).all(|i| p.sounding(i)));
        p.all_off();
        rms(&mut p, 18000);
        assert!((0..KEYS).all(|i| !p.sounding(i)));
        p.panic();
        assert_eq!(rms(&mut p, 500), 0.);
    }
    #[test]
    fn passive_controls() {
        let mut p = Instrument::new(44100., Quality::Live);
        let mut volume = |v, b| {
            p.controls(v, b);
            p.panic();
            p.strike(36, 0.25, 0.);
            rms(&mut p, 10000)
        };
        let base = volume(1., 1.);
        assert!(base > 0.001);
        assert!(volume(1., 0.) < base * 0.6);
        assert!(volume(0.5, 1.) < base * 0.3);
        assert_eq!(volume(0., 1.), 0.);
    }
    #[test]
    fn stability_at_supported_rates() {
        for rate in [32000., 44100., 48000., 88200., 96000., 192000.] {
            let mut p = Instrument::new(rate, Quality::Live);
            for key in [28, 51, 64, 85, 100] {
                p.panic();
                p.strike(key, 1., 1.);
                assert!(rms(&mut p, (0.075 * rate) as usize) > 1e-4);
            }
        }
    }
}
