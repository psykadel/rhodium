//! An eight-card brass patch. All pitches share the same panel settings,
//! but each card has its own tuning, envelope timing and pan.
use crate::{midi::Event, studio::BrassRoom, HIGH, KEYS, LOW};
use std::f32::consts::{PI, TAU};
mod fft;
use fft::Transform;
pub mod display;
pub mod spectrum;

const CARDS: usize = 8;
const PERIOD: usize = 2048;

type Wave = [f32; PERIOD + 1];
struct Ramp {
    full: Wave,
    bent: Wave,
}

// Measured response relative to the harmonics of a saw. Two broad
// bands shape the midrange. Two low-pass sections roll off the top.
// Evaluate the complex response at device open, once per partial.
fn response(f: f32) -> [f32; 2] {
    let mut h = [1., 0.];
    let mut section = |[nr, ni]: [f32; 2], [dr, di]: [f32; 2]| {
        let scale = 1. / (dr * dr + di * di);
        let a = (nr * dr + ni * di) * scale;
        let b = (ni * dr - nr * di) * scale;
        h = [h[0] * a - h[1] * b, h[0] * b + h[1] * a];
    };
    for (center, q, db) in [(975., 1.35, -4.0), (2870., 0.68, 4.6)] {
        let g = 10f32.powf(db / 40.);
        let r = f / center;
        let re = 1. - r * r;
        section([re, r * g / q], [re, r / (g * q)]);
    }
    let r = f / 8950.;
    for _ in 0..2 {
        section([1., 0.], [1. - r * r, std::f32::consts::SQRT_2 * r]);
    }
    h
}

// Each key has its own Fourier series. Fold the voicing into the
// wavetable so none of the filter design runs on the audio thread.
fn ramps(rate: f32) -> Vec<Ramp> {
    let transform = Transform::new(PERIOD, true);
    let mut spectrum = vec![[0.; 2]; PERIOD];
    let build = |spectrum: &mut [[f32; 2]]| {
        transform.run(spectrum);
        std::array::from_fn(|i| spectrum[i % PERIOD][0])
    };
    let mut full = spectrum.clone();
    let mut tables = Vec::with_capacity(KEYS);
    for i in 0..KEYS {
        let hz = pitch(i);
        // Reduce the weight of low held octaves under right-hand chords.
        let trim = 0.77 + 0.23 * ((hz - 65.) / 130.).clamp(0., 1.);
        spectrum.fill([0.; 2]);
        let count = |limit: f32| ((limit * rate).min(21000.) / hz) as usize;
        let top = count(0.45);
        for h in 1..=top {
            let [re, im] = response(hz * h as f32);
            let gain = -2. * trim / (PI * h as f32);
            // The real part of the inverse transform gives the sum
            // of cosines and sines. A saw starts with sine terms only.
            spectrum[transform.index(h)] = [gain * im, -gain * re];
        }
        full.copy_from_slice(&spectrum);
        for h in count(0.40) + 1..=top {
            spectrum[transform.index(h)] = [0.; 2];
        }
        tables.push(Ramp {
            full: build(&mut full),
            bent: build(&mut spectrum),
        });
    }
    tables
}

fn pitch(i: usize) -> f32 {
    440. * 2.0f32.powf((i as f32 + LOW as f32 - 69.) / 12.)
}

fn saw(w: &Wave, phase: f32) -> f32 {
    let at = phase * PERIOD as f32;
    let i = at as usize;
    w[i] + (w[i + 1] - w[i]) * (at - i as f32)
}

// Slow quadrature oscillator. Use a double precision phase pair so
// pitch stays stable even across a long session.
struct Lfo {
    x: f64,
    y: f64,
    step: f64,
}
impl Lfo {
    fn new(rate: f32, hz: f64, phase: f64) -> Self {
        let (x, y) = phase.sin_cos();
        Self {
            x,
            y,
            step: 2. * (std::f64::consts::PI * hz / f64::from(rate)).sin(),
        }
    }
    fn tick(&mut self) -> f32 {
        self.x += self.y * self.step;
        self.y -= self.x * self.step;
        self.x as f32
    }
}

struct Card {
    key: usize,
    owner: u8,
    held: bool,
    gated: bool,
    serial: u64,
    pan: [f32; 2],
    phase: [f32; 2],
    tune: [f32; 2],
    step: [f32; 2],
    amp: f32,
    attack: f32,
    release: f32,
    residual: f32,
    last: f32,
}
impl Card {
    fn new(i: usize, rate: f32) -> Self {
        // Both oscillators sound in the same register. Stable pitch
        // differences between cards give each note its own beat rate.
        let pan: f32 = [-0.26, 0.22, -0.15, 0.21, -0.23, 0.16, -0.18, 0.23][i];
        let cents = [
            [-1.4, 19.3],
            [1.7, 16.3],
            [3.3, 19.7],
            [2.8, 18.7],
            [2.9, 19.1],
            [3.4, 19.8],
            [2.1, 16.5],
            [2.5, 19.5],
        ][i];
        let tolerance = [1.03, 0.96, 1.07, 1., 0.97, 1.02, 0.94, 1.01][i];
        let tune = cents.map(|v| 2.0f32.powf(v / 1200.) / rate);
        Self {
            key: 0,
            owner: 0,
            held: false,
            gated: false,
            serial: 0,
            pan: [(1. - pan).sqrt(), (1. + pan).sqrt()],
            phase: [
                (0.12 + i as f32 * 0.373).fract(),
                (0.61 + i as f32 * 0.217).fract(),
            ],
            tune,
            step: tune.map(|v| 220. * v),
            amp: 0.,
            attack: 1. - (-11f32.ln() / (rate * tolerance * 0.006)).exp(),
            release: (-1. / (rate * tolerance * 0.007)).exp(),
            residual: 0.,
            last: 0.,
        }
    }
    fn strike(&mut self, key: usize, owner: u8, serial: u64) {
        self.key = key;
        self.owner = owner;
        self.held = true;
        self.gated = true;
        self.serial = serial;
        let hz = pitch(key);
        self.step = self.tune.map(|v| hz * v);
        self.amp = 0.;
        // Keep the outgoing voltage continuous on a stolen voice.
        self.residual = self.last;
    }
    fn sample(&mut self, waves: &[Ramp], pitch_scale: f32, fade: f32) -> f32 {
        for (p, step) in self.phase.iter_mut().zip(self.step) {
            *p += step * pitch_scale;
            if *p >= 1. {
                *p -= 1.;
            }
        }
        if !self.gated && self.amp < 1e-6 && self.residual.abs() < 1e-6 {
            self.last = 0.;
            return 0.;
        }
        let wave = &waves[self.key];
        // Fade only the highest partials as a rising bend approaches
        // Nyquist. The two tables share every lower partial and phase.
        let osc = |phase| {
            let full = saw(&wave.full, phase);
            if pitch_scale <= 1.06 {
                return full;
            }
            let bent = saw(&wave.bent, phase);
            full + (bent - full) * ((pitch_scale - 1.06) / 0.03).min(1.)
        };
        let mixer = 0.5 * (osc(self.phase[0]) + osc(self.phase[1]));
        if self.gated {
            self.amp = (self.amp + self.attack * (1.1 - self.amp)).min(1.);
        } else {
            self.amp *= self.release;
        }
        self.last = mixer * self.amp + self.residual;
        self.residual *= fade;
        if self.residual.abs() < 1e-7 {
            self.residual = 0.;
        }
        self.last
    }
}

pub struct Synth {
    cards: [Card; CARDS],
    serial: u64,
    sustain: bool,
    waves: Vec<Ramp>,
    vibrato: Lfo,
    wheel: f32,
    bend: f32,
    pitch_scale: f32,
    slew: f32,
    fade: f32,
    dc: [f32; 2],
    coupling: f32,
    room: BrassRoom,
}
impl Synth {
    pub fn new(rate: f64) -> Self {
        let room = BrassRoom::new(rate);
        let rate = rate as f32;
        Self {
            cards: std::array::from_fn(|i| Card::new(i, rate)),
            serial: 0,
            sustain: false,
            waves: ramps(rate),
            vibrato: Lfo::new(rate, 5.55, 0.),
            wheel: 0.,
            bend: 1.,
            pitch_scale: 1.,
            slew: 1. - (-1. / (0.001 * rate)).exp(),
            fade: (-1. / (0.00065 * rate)).exp(),
            dc: [0.; 2],
            coupling: 1. - (-TAU * 22. / rate).exp(),
            room,
        }
    }
    pub fn clear(&mut self) {
        for c in &mut self.cards {
            c.held = false;
            c.gated = false;
            c.amp = 0.;
            c.last = 0.;
            c.residual = 0.;
        }
        self.sustain = false;
        self.wheel = 0.;
        self.bend = 1.;
        self.pitch_scale = 1.;
        self.dc = [0.; 2];
        self.room.reset();
    }
    fn pedal(&mut self, down: bool) {
        self.sustain = down;
        if !down {
            for c in &mut self.cards {
                c.gated = c.held;
            }
        }
    }
    /// Owners 0–15 are MIDI channels. Typing and pointer notes have
    /// separate owners, so their releases cannot cut a MIDI note short.
    pub fn event(&mut self, owner: u8, e: Event) {
        match e {
            Event::Note(n @ LOW..=HIGH, v, _) if v > 0. => {
                let key = (n - LOW) as usize;
                // Rotate through free cards, then quiet tails, sustained
                // keys and finally the oldest physically held key.
                let c = self
                    .cards
                    .iter_mut()
                    .min_by_key(|c| {
                        let repeat = c.owner == owner && c.key == key && c.held;
                        let group = if repeat {
                            0
                        } else if c.held {
                            4
                        } else if c.gated {
                            3
                        } else if c.amp > 0.0001 {
                            2
                        } else {
                            1
                        };
                        let quiet = if group == 2 { c.amp.to_bits() } else { 0 };
                        (group, quiet, c.serial)
                    })
                    .unwrap();
                self.serial += 1;
                c.strike(key, owner, self.serial);
            }
            Event::Note(n @ LOW..=HIGH, _, _) => {
                for c in &mut self.cards {
                    if c.owner == owner && c.key == (n - LOW) as usize && c.held {
                        c.held = false;
                        c.gated = self.sustain;
                    }
                }
            }
            Event::Bend(position) => self.bend = 2.0f32.powf(f32::from(position) / 49152.),
            Event::Control(1, v) => self.wheel = 0.015 * f32::from(v) / 127.,
            Event::Control(64, v) => self.pedal(v >= 64),
            Event::Control(121, _) => {
                self.pedal(false);
                self.wheel = 0.;
                self.bend = 1.;
            }
            Event::Control(123..=127, _) => {
                for c in &mut self.cards {
                    if c.owner == owner && c.held {
                        c.held = false;
                        c.gated = self.sustain;
                    }
                }
            }
            Event::Control(120, _) | Event::Reset => self.clear(),
            _ => {}
        }
    }
    pub fn sample(&mut self) -> [f32; 2] {
        self.pitch_scale +=
            self.slew * (self.bend + self.wheel * self.vibrato.tick() - self.pitch_scale);
        let mut mix = [0.; 2];
        for c in &mut self.cards {
            let v = c.sample(&self.waves, self.pitch_scale, self.fade);
            for (x, p) in mix.iter_mut().zip(c.pan) {
                *x += v * p;
            }
        }
        // Remove subsonic energy from voice changes.
        for (x, dc) in mix.iter_mut().zip(&mut self.dc) {
            *dc += self.coupling * (*x - *dc);
            if dc.abs() < 1e-15 {
                *dc = 0.;
            }
            *x -= *dc;
        }
        let dry = mix.map(|x| x * 0.052);
        self.room.process(dry).map(|x| x / (1. + x * x).sqrt())
    }
}

#[cfg(test)]
mod tests;
