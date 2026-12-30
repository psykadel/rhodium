//! Rhodium physical instrument, no dependencies, mono at the Stage jack.
mod beam;
mod damper;
mod fork;
mod harp;
mod jack;
mod pickup;
use fork::{bank::Bank, Fork, WIDTH};
use harp::Harp;
use jack::Circuit;
use pickup::{GROUPS, MAIN};
use std::f64::consts::{PI, TAU};

pub const LOW: u8 = 21;
pub const HIGH: u8 = 108;
pub const KEYS: usize = (HIGH - LOW + 1) as usize;
const _: () = assert!(KEYS.is_multiple_of(WIDTH));
const _: () = assert!(KEYS / WIDTH < u32::BITS as usize);

// Permit SIMD in the solver even on the baseline Intel target. Mandatory
// fused rounding there would introduce a scalar libm call per product.
trait MultiplyAdd {
    fn madd(self, b: Self, c: Self) -> Self;
}
impl MultiplyAdd for f64 {
    #[inline(always)]
    fn madd(self, b: Self, c: Self) -> Self {
        if cfg!(any(target_arch = "aarch64", target_feature = "fma")) {
            self.mul_add(b, c)
        } else {
            self * b + c
        }
    }
}

// Interpolate regulation measurements once per key when loading the instrument.
fn interpolate<const N: usize>(rows: &[(u8, [f64; N])], key: u8) -> [f64; N] {
    let k = key.clamp(rows[0].0, rows[rows.len() - 1].0);
    let i = rows.partition_point(|s| s.0 < k).max(1);
    let (a, lo) = rows[i - 1];
    let (b, hi) = rows[i];
    let t = (k - a) as f64 / (b - a) as f64;
    std::array::from_fn(|j| lo[j] + t * (hi[j] - lo[j]))
}

// The measured 73-key scale still determines the positions of its
// original notes. New tines continue at the same pitch spacing.
fn scale_position(key: u8) -> f64 {
    (f64::from(key) - 28.) / 72.
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quality {
    Live,
    Reference,
    Fine,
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
    banks: Vec<Bank>,
    // A strike or lifted rail wakes a bank. Only the periodic quiet
    // check can put a ringing bank back to sleep after note-off.
    active_banks: u32,
    attacks: [u32; KEYS],
    pedal: f64,
    rail: f64,
    harp: Harp,
    rate: f64,
    os: usize,
    circuit: Circuit,
    returns: [f64; GROUPS],
    decimator: Decimator,
    target: (f64, f64),
    frames: usize,
    resting: bool,
    pedal_settled: bool,
}
impl Instrument {
    pub fn new(rate: f64, quality: Quality) -> Self {
        assert!((32000.0..=192000.0).contains(&rate));
        let os = match quality {
            // Keep the shortest treble impacts resolved and preserve
            // headroom for simultaneous strikes (8x at 44.1 kHz, 7x
            // at 48 kHz). The control and feedback loops run here too.
            Quality::Live => (320000. / rate).ceil() as usize,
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
            active_banks: 0,
            attacks: [0; KEYS],
            banks: (0..KEYS / WIDTH)
                .map(|bank| {
                    Bank::new(std::array::from_fn(|i| {
                        Fork::new(LOW + (bank * WIDTH + i) as u8, 1. / rate, detailed)
                    }))
                })
                .collect(),
            pedal: 0.,
            rail: 0.,
            harp: Harp::new(1. / rate),
            rate,
            os,
            circuit: Circuit::new(rate),
            returns: [0.; GROUPS],
            decimator: Decimator::new(os),
            target: (0.8, 1.),
            frames: 0,
            resting: true,
            pedal_settled: true,
        }
    }
    pub fn controls(&mut self, volume: f64, bass: f64) {
        self.target = (volume.clamp(0., 1.), bass.clamp(0., 1.));
    }
    pub fn strike(&mut self, key: u8, velocity: f64, acceleration: f64) {
        let index = key.wrapping_sub(LOW) as usize;
        if let Some(bank) = self.banks.get_mut(index / WIDTH) {
            if velocity > 0. {
                self.resting = false;
                self.active_banks |= 1 << (index / WIDTH);
                bank.strike(
                    index % WIDTH,
                    velocity,
                    acceleration.clamp(-1., 1.),
                    &self.harp,
                );
                // A strike can begin and end between consecutive display frames.
                let event = &mut self.attacks[index];
                *event = (*event & !127).wrapping_add(128)
                    | (velocity * 127.).round().clamp(1., 127.) as u32;
            } else {
                bank.keys[index % WIDTH].release(acceleration);
            }
        }
    }
    pub fn release(&mut self, key: u8) {
        self.strike(key, 0., 0.);
    }
    pub fn sustain(&mut self, travel: f64) {
        let pedal = travel.clamp(0., 1.);
        self.pedal_settled &= self.pedal == pedal;
        self.pedal = pedal;
    }
    pub fn all_off(&mut self) {
        for k in self.banks.iter_mut().flat_map(|b| &mut b.keys) {
            k.release(0.);
        }
    }
    pub fn panic(&mut self) {
        self.resting = true;
        self.active_banks = 0;
        self.pedal_settled = true;
        self.pedal = 0.;
        self.rail = 0.;
        self.harp.reset();
        for bank in &mut self.banks {
            for i in 0..WIDTH {
                bank.clear(i);
            }
        }
        self.circuit = Circuit::new(self.rate);
        self.returns.fill(0.);
        self.circuit.volume = self.target.0;
        self.circuit.bass = self.target.1;
        self.decimator.history.fill(0.);
    }
    /// Physical key state and a serial with the last strike velocity in its low bits.
    pub fn key_motion(&self, i: usize) -> (bool, u32) {
        (self.banks[i / WIDTH].keys[i % WIDTH].held, self.attacks[i])
    }
    pub fn sounding(&self, i: usize) -> bool {
        let bank = &self.banks[i / WIDTH];
        let key = &bank.keys[i % WIDTH];
        key.held || (key.active && bank.visible(i % WIDTH))
    }
    pub fn geometry(&self, i: usize) -> (f64, f64, f64) {
        let k = &self.banks[i / WIDTH].keys[i % WIDTH];
        (k.hz, k.len, k.bar_hz)
    }
    #[inline]
    pub fn sample(&mut self) -> f32 {
        // Moving the pedal before the first strike changes damper
        // clearance, but a stationary harp produces no flux change.
        if self.resting {
            if !self.pedal_settled {
                self.pedal_settled = true;
                for key in self.banks.iter_mut().flat_map(|b| &mut b.keys) {
                    // Every damper must advance, even if the first is still moving.
                    self.pedal_settled &= key.rest_pedal(self.pedal, self.os);
                }
            }
            self.circuit.volume = self.target.0;
            self.circuit.bass = self.target.1;
            return 0.;
        }
        // Even partial pedal travel exposes every tine to the rail.
        // The offline calibration instrument can have just one bank.
        if self.pedal > 0. {
            self.active_banks = (1 << self.banks.len()) - 1;
        }
        for _ in 0..self.os {
            let mut flux = [0.; 2];
            let mut sum = 0.;
            let mut returns = [0.; GROUPS];
            // Visit the set bits in key order to preserve summation order.
            let mut remaining = self.active_banks;
            while remaining != 0 {
                let section = &mut self.banks[remaining.trailing_zeros() as usize];
                remaining &= remaining - 1;
                let drive = std::array::from_fn(|i| {
                    let group = section.groups[i];
                    self.circuit.current[usize::from(group >= MAIN)] - self.returns[group]
                });
                let (values, branch, velocities) =
                    section.step(self.pedal, self.rail, drive, &mut self.harp);
                // Keep the two electrical strings and the parallel branches
                // independent of how the mechanical solve is grouped.
                for i in 0..WIDTH {
                    let group = section.groups[i];
                    flux[usize::from(group >= MAIN)] += values[i];
                    returns[group] += branch[i];
                    sum += velocities[i];
                }
            }
            self.returns = returns;
            self.rail = sum / KEYS as f64;
            let [main, treble] = self.harp.step(self.circuit.current);
            flux[0] += main;
            flux[1] += treble;
            let jack = self.circuit.step(flux, self.target);
            self.decimator.push(jack);
        }
        self.frames += 1;
        if self.frames & 1023 == 0 && self.pedal == 0. {
            let harp_at_rest = self.harp.rest_if_quiet();
            self.active_banks = 0;
            for (bank, section) in self.banks.iter_mut().enumerate() {
                for i in 0..WIDTH {
                    let k = &section.keys[i];
                    if k.active && !k.held && section.quiet(i) {
                        section.clear(i);
                    }
                    if section.keys[i].active {
                        self.active_banks |= 1 << bank;
                    }
                }
            }
            // Wait for the last change of linkage and the jack's
            // electrical transient, including the decimator tail.
            if harp_at_rest && self.active_banks == 0 && self.circuit.quiet() {
                self.panic();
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
pub mod jump;
pub mod midi;
pub mod organ;
pub mod studio;

#[cfg(feature = "calibration")]
impl Instrument {
    /// Reduce a measurement run to one fork. Called only by the offline fitter.
    pub fn trial(&mut self, key: u8, offset: f64, ratio: f64) {
        self.banks.truncate(1);
        self.active_banks = 0;
        let setup = Fork::configured(key, 1. / self.rate, true, Some((offset, ratio)));
        self.banks[0] = Bank::new(std::array::from_fn(|_| setup.clone()));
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
        for key in [0, LOW - 1, HIGH + 1, 127] {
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
    fn high_resolution_strikes_stay_smooth_when_cc88_wraps() {
        use midi::{Decoder, Queue};
        let mut piano = Instrument::new(48000., Quality::Live);
        let mut decoder = Decoder::default();
        let queue = Queue::new();
        // Cross the boundary between two note-on velocities one low bit
        // at a time. Include the shallowest and steepest bass transitions
        // in the 48 kHz sweep, a light E2 and a hard C5.
        for (key, upper, acceleration) in [(22, 3, 0), (30, 19, 64), (40, 36, 64), (72, 120, 127)] {
            let mut last = 0.;
            for (high, low) in [(upper - 1, 126), (upper - 1, 127), (upper, 0), (upper, 1)] {
                piano.panic();
                queue.push(0, &[0xb0, 19, acceleration, 88, low, 0x90, key, high]);
                queue.dispatch(0, &mut decoder, &mut piano);
                rms(&mut piano, 480);
                let level = rms(&mut piano, 9120);
                if last > 0. {
                    let step = 20. * (level / last).log10();
                    assert!(
                        step > 0. && step < 0.01,
                        "key {key}, velocity {high}, CC88 {low}, step {step} dB"
                    );
                }
                assert!(level > 0.);
                last = level;
            }
        }
    }
    #[test]
    #[ignore = "renders 11,176 strikes at each live rate"]
    fn all_midi_velocities_increase_the_sounded_level() {
        for rate in [44100, 48000] {
            let mut p = Instrument::new(rate as f64, Quality::Live);
            let mut largest_step = 0_f64;
            let mut smallest_span = f64::INFINITY;
            for key in LOW..=HIGH {
                let mut previous = 0.;
                let mut quietest = 0.;
                for velocity in 1..=127 {
                    p.panic();
                    p.strike(key, velocity as f64 / 127., 0.);
                    // Compare energy from 10 to 200 ms, without
                    // normalizing the individual notes.
                    rms(&mut p, rate / 100);
                    let level = rms(&mut p, 19 * rate / 100);
                    assert!(
                        level > previous,
                        "{rate} Hz, key {key}, velocity {velocity}"
                    );
                    if velocity == 1 {
                        quietest = level;
                    } else {
                        let step = 20. * (level / previous).log10();
                        assert!(
                            step < 0.5,
                            "{rate} Hz, key {key}, velocity {velocity} jumps by {step} dB"
                        );
                        largest_step = largest_step.max(step);
                    }
                    previous = level;
                }
                // A monotone curve can still lose the soft end of the
                // action. The original 88-key regulation spanned at least
                // 23.7 dB on every key, with no step above 0.44 dB.
                let span = 20. * (previous / quietest).log10();
                assert!(span > 22., "{rate} Hz, key {key} spans only {span} dB");
                smallest_span = smallest_span.min(span);
            }
            println!(
                "{rate} Hz, largest step {largest_step:.3} dB, smallest span {smallest_span:.2} dB"
            );
        }
    }

    #[test]
    fn pedal_can_catch_a_partially_damped_note() {
        let mut p = Instrument::new(44100., Quality::Live);
        let mut catch = |delay, travel| {
            p.panic();
            p.strike(62, 0.78, 0.);
            rms(&mut p, 6615);
            p.release(62);
            for _ in 0..delay {
                p.sample();
            }
            p.sustain(travel);
            rms(&mut p, 4410 - delay);
            rms(&mut p, 2205)
        };
        let held = catch(0, 1.);
        let early = catch(882, 1.);
        let late = catch(2646, 1.);
        let partial = catch(0, 0.5);
        assert!(held > early && early > 5. * late);
        assert!(held > partial && partial > late);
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
    fn skipping_idle_banks_matches_advancing_the_whole_harp() {
        let mut sparse = Instrument::new(48000., Quality::Live);
        let mut full = Instrument::new(48000., Quality::Live);
        for frame in 0..8192 {
            for p in [&mut sparse, &mut full] {
                match frame {
                    0 => p.strike(HIGH, 0.81, 0.),
                    97 => p.strike(LOW, 0.60, 0.),
                    322 => p.release(HIGH),
                    1200 => p.sustain(0.25),
                    1355 => p.all_off(),
                    1700 => p.sustain(1.),
                    1890 => p.strike(58, 0.7, 0.),
                    2222 => p.sustain(0.),
                    2565 => p.release(58),
                    4100 => p.panic(),
                    4357 => p.strike(62, 0.52, 0.),
                    4500 => p.strike(63, 0.57, 0.),
                    4600 => p.release(62),
                    _ => {}
                }
            }
            full.active_banks = (1 << full.banks.len()) - 1;
            assert_eq!(sparse.sample(), full.sample(), "frame {frame}");
            if frame % 64 == 0 {
                for (i, bank) in sparse.banks.iter().enumerate() {
                    assert_eq!(
                        sparse.active_banks & (1 << i) != 0,
                        bank.keys.iter().any(|k| k.active),
                        "bank {i}, frame {frame}"
                    );
                }
            }
        }
    }
    #[test]
    fn idle_dampers_park_and_resume_on_pedal_changes() {
        let mut p = Instrument::new(48000., Quality::Live);
        assert!(p.pedal_settled);
        for travel in [1., 0.5, 0.] {
            p.sustain(travel);
            assert!(!p.pedal_settled);
            assert_eq!(p.sample(), 0.);
            p.sustain(travel);
            assert!(!p.pedal_settled);
            assert_eq!(rms(&mut p, 48000), 0.);
            assert!(p.pedal_settled);
            p.sustain(travel);
            assert!(p.pedal_settled);
        }
        p.sustain(1.);
        p.panic();
        assert!(p.pedal_settled);
        assert_eq!(p.pedal, 0.);
    }
    #[test]
    fn silent_pedal_travel_matches_the_full_solver() {
        let mut idle = Instrument::new(44100., Quality::Live);
        let mut running = Instrument::new(44100., Quality::Live);
        running.resting = false;
        for travel in [0.47, 1., 0.62] {
            for p in [&mut idle, &mut running] {
                p.sustain(travel);
                assert_eq!(rms(p, 300), 0.);
            }
        }
        assert!(idle.resting);
        for p in [&mut idle, &mut running] {
            p.strike(45, 0.85, 0.);
        }
        for _ in 0..2400 {
            assert_eq!(idle.sample(), running.sample());
        }
        idle.sustain(0.);
        idle.release(45);
        rms(&mut idle, 4 * 44100);
        assert!(idle.resting);
        assert_eq!(rms(&mut idle, 128), 0.);
        idle.strike(62, 0.8, 0.);
        assert!(rms(&mut idle, 512) > 0.001);
    }
    #[test]
    fn live_attack_tracks_finer_time_steps() {
        for rate in [44100., 48000.] {
            let mut live = Instrument::new(rate, Quality::Live);
            let mut fine = Instrument::new(rate, Quality::Reference);
            for key in [21, 29, 62, 71, 100, 108] {
                for p in [&mut live, &mut fine] {
                    p.panic();
                    p.strike(key, 0.95, 0.);
                }
                let (mut difference, mut energy) = (0., 0.);
                for _ in 0..3000 {
                    let y = fine.sample() as f64;
                    difference += (live.sample() as f64 - y).powi(2);
                    energy += y * y;
                }
                // At least 60 dB below the higher-rate attack.
                assert!(difference < 1e-6 * energy, "rate {rate}, key {key}");
            }
        }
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
            for key in [21, 28, 51, 64, 85, 96, 100, 108] {
                p.panic();
                p.strike(key, 1., 1.);
                assert!(rms(&mut p, (0.075 * rate) as usize) > 1e-4);
            }
        }
    }
}
