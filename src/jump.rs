//! An eight-card brass patch. All pitches share the same panel settings,
//! but each card has its own tuning, filter, envelope timing and pan.
use crate::{
    midi::Event,
    studio::{Ambience, Chorus, Room},
    HIGH, KEYS, LOW,
};
use std::f32::consts::{PI, TAU};
pub mod display;
pub mod spectrum;

const CARDS: usize = 8;
const PERIOD: usize = 2048;
const OCTAVE: usize = 12;
type Wave = [f32; PERIOD + 1];

// Accumulate one Fourier series from treble to bass, taking a snapshot
// for each pitch. Reserve headroom for the bend wheel, beating and drift.
// No trigonometry or table construction on the audio thread.
fn ramps(rate: f32) -> Vec<Wave> {
    let sine: [f32; PERIOD] = std::array::from_fn(|i| (TAU * i as f32 / PERIOD as f32).sin());
    let mut tables = vec![[0.; PERIOD + 1]; KEYS + OCTAVE];
    let mut wave = [0.; PERIOD + 1];
    let mut h = 1;
    for (i, row) in tables.iter_mut().enumerate().rev() {
        let hz = pitch(i);
        while hz * h as f32 <= (0.43 * rate).min(18000.) {
            let gain = -2. / (PI * h as f32);
            for (j, x) in wave.iter_mut().enumerate() {
                *x += gain * sine[(j * h) & (PERIOD - 1)];
            }
            h += 1;
        }
        *row = wave;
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

#[derive(Default)]
struct Envelope {
    level: f32,
    attacking: bool,
}
impl Envelope {
    fn tick(&mut self, gate: bool, rates: [f32; 3], sustain: f32) -> f32 {
        if !gate {
            self.level *= rates[2];
        } else if self.attacking {
            self.level += rates[0] * (1.25 - self.level);
            if self.level >= 1. {
                self.level = 1.;
                self.attacking = false;
            }
        } else {
            self.level += rates[1] * (sustain - self.level);
        }
        self.level
    }
}

// Four trapezoidal integrators with a shared resonance path. Account
// for all four direct terms before updating any capacitor state.
#[derive(Default)]
struct LowPass([f32; 4]);
impl LowPass {
    fn sample(&mut self, input: f32, g: f32) -> f32 {
        const K: f32 = 0.86;
        let [a, b, c, d] = self.0;
        let memory = (1. - g) * (d + g * (c + g * (b + g * a)));
        let mut x = ((1. + K) * input - K * memory) / (1. + K * g * g * g * g);
        for z in &mut self.0 {
            let v = g * (x - *z);
            x = *z + v;
            *z = x + v;
        }
        x
    }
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
    drift: Lfo,
    trim: f32,
    cutoff: f32,
    amp: Envelope,
    sweep: Envelope,
    amp_rates: [f32; 3],
    sweep_rates: [f32; 3],
    filter: LowPass,
    residual: f32,
    last: f32,
}
impl Card {
    fn new(i: usize, rate: f32) -> Self {
        let pan: f32 = [-0.18, 0.24, -0.06, 0.12, -0.29, 0.05, -0.13, 0.25][i];
        let cents = [-1.1, 0.6, 1.35, -0.45, 0.85, -0.8, 0.1, -0.25][i];
        let width = [4.8, 4.3, 5.6, 5.2, 5., 5.4, 4.5, 4.9][i];
        let tolerance = [1.03, 0.96, 1.07, 1., 0.97, 1.02, 0.94, 1.01][i];
        let rates = |a: f32, d: f32, r: f32| {
            let follow = |time: f32| (-1. / (rate * time * tolerance)).exp();
            [1. - follow(a / 5.0f32.ln()), 1. - follow(d), follow(r)]
        };
        let tune = [cents - width, cents + width].map(|v| 2.0f32.powf(v / 1200.) / rate);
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
            step: [220. * tune[0], 440. * tune[1]],
            drift: Lfo::new(rate, 0.12 + i as f64 * 0.023, 1.7 * i as f64),
            trim: PI * tolerance / rate,
            cutoff: 0.,
            amp: Envelope::default(),
            sweep: Envelope::default(),
            amp_rates: rates(0.0036, 0.083, 0.026),
            sweep_rates: rates(0.010, 0.139, 0.039),
            filter: LowPass::default(),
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
        self.step = [hz * self.tune[0], 2. * hz * self.tune[1]];
        // Half keyboard tracking, with enough opening for the top octave.
        self.cutoff = self.trim * (hz / 261.626).sqrt();
        self.amp = Envelope {
            attacking: true,
            level: 0.,
        };
        self.sweep = Envelope {
            attacking: true,
            level: 0.,
        };
        self.filter = LowPass::default();
        // Keep the outgoing voltage continuous on a stolen voice.
        self.residual = self.last;
    }
    fn sample(&mut self, waves: &[Wave], pitch_scale: f32, fade: f32) -> f32 {
        // Keep both oscillators turning even with the VCA shut.
        let drift = self.drift.tick() * 0.00048;
        for (osc, p) in self.phase.iter_mut().enumerate() {
            *p += self.step[osc] * (pitch_scale + if osc == 0 { drift } else { -drift });
            if *p >= 1. {
                *p -= 1.;
            }
        }
        if !self.gated && self.amp.level < 1e-6 && self.residual.abs() < 1e-6 {
            self.last = 0.;
            return 0.;
        }
        let a = saw(&waves[self.key], self.phase[0]);
        let b = saw(&waves[self.key + OCTAVE], self.phase[1]);
        let mixer = 0.58 * a + 0.46 * b;
        let sweep = self.sweep.tick(self.gated, self.sweep_rates, 0.455);
        let amp = self.amp.tick(self.gated, self.amp_rates, 0.81);
        let angle = (self.cutoff * (1740. + 6000. * sweep * sweep)).min(1.13);
        // Padé approximation to tan(angle) for bilinear pre-warping.
        let s = angle * angle;
        let t = angle * (105. - 10. * s);
        let g = t / (t + 105. - s * (45. - s));
        let filtered = self.filter.sample(mixer / (1. + 0.18 * mixer * mixer), g);
        self.last = filtered * amp + self.residual;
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
    waves: Vec<Wave>,
    vibrato: Lfo,
    wheel: f32,
    bend: f32,
    pitch_scale: f32,
    slew: f32,
    fade: f32,
    dc: [f32; 2],
    coupling: f32,
    chorus: Chorus,
    room: Ambience,
}
impl Synth {
    pub fn new(rate: f64) -> Self {
        let mut room = Ambience::new(rate);
        room.set(Room::Studio, 330);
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
            coupling: 1. - (-TAU * 12. / rate).exp(),
            chorus: Chorus::new(rate as f64),
            room,
        }
    }
    pub fn clear(&mut self) {
        for c in &mut self.cards {
            c.held = false;
            c.gated = false;
            c.amp.level = 0.;
            c.last = 0.;
            c.residual = 0.;
        }
        self.sustain = false;
        self.wheel = 0.;
        self.bend = 1.;
        self.pitch_scale = 1.;
        self.dc = [0.; 2];
        self.chorus.clear();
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
                        } else if c.amp.level > 0.0001 {
                            2
                        } else {
                            1
                        };
                        let quiet = if group == 2 { c.amp.level.to_bits() } else { 0 };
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
        // AC coupling attenuates the subsonic difference tone between
        // the upper VCO and the lower VCO's second harmonic.
        for (x, dc) in mix.iter_mut().zip(&mut self.dc) {
            *dc += self.coupling * (*x - *dc);
            if dc.abs() < 1e-15 {
                *dc = 0.;
            }
            *x -= *dc;
        }
        let dry = mix.map(|x| x * 0.071);
        self.room
            .process(self.chorus.process(dry))
            .map(|x| x / (1. + x * x).sqrt())
    }
}

#[cfg(test)]
mod tests;
