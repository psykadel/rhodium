//! Purpose-built stereo player for the Accurate-Salamander live preset.
//! All FLAC decoding, map construction and resampling kernel design happen off-line.
use super::*;
use rhodium::studio::Ambience;
use std::sync::OnceLock;
pub mod bank;
pub mod install;
pub static BANK: OnceLock<Bank> = OnceLock::new();
pub static SELECTED: AtomicBool = AtomicBool::new(false);
const TAPS: usize = 16;
const PHASES: usize = 256;
const LEVELS: usize = 16;
const LIMIT: usize = 384;
type Stereo = [f32; 2];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Main,
    Resonance,
    Release,
    Hammer,
    Down,
    Up,
}
#[derive(Clone, Copy)]
struct Region {
    kind: Kind,
    clip: usize,
    lo: u8,
    hi: u8,
    offset: usize,
    step: f64,
    gain: f32,
    attack: f32,
    release: f32,
    decay: f32,
}
impl Region {
    fn matches(self, v: u8) -> bool {
        (self.lo..=self.hi).contains(&v)
    }
}
pub struct Bank {
    clips: Vec<Vec<Stereo>>,
    notes: Vec<Vec<Region>>,
    pedals: Vec<Region>,
}
fn db(x: f32) -> f32 {
    10f32.powf(x / 20.)
}
fn curve(v: u8, knots: &[(u8, f32)]) -> f32 {
    for s in knots.windows(2) {
        let ((a, p), (b, q)) = (s[0], s[1]);
        if v <= b {
            return p + (q - p) * (v - a) as f32 / (b - a) as f32;
        }
    }
    1.
}
fn damper(v: u8, resonance: bool) -> f32 {
    if resonance {
        curve(v, &[(0, 0.), (22, 0.), (32, 0.3), (62, 0.8), (64, 1.)])
    } else {
        curve(
            v,
            &[(0, 0.), (32, 0.), (42, 0.1), (54, 0.3), (62, 0.4), (64, 1.)],
        )
    }
}
fn kernels() -> Vec<[f32; TAPS]> {
    use std::f64::consts::PI;
    let mut taps = Vec::with_capacity(LEVELS * PHASES);
    for level in 0..LEVELS {
        let cutoff = 1. - 0.6 * level as f64 / (LEVELS - 1) as f64;
        for p in 0..PHASES {
            let mut k: [f32; TAPS] = std::array::from_fn(|i| {
                let x = PI * ((i as f64 - (TAPS / 2 - 1) as f64) - p as f64 / PHASES as f64);
                let w = 2. * x / TAPS as f64;
                let sinc = if x.abs() < 1e-9 {
                    cutoff
                } else {
                    (x * cutoff).sin() / x
                };
                (sinc * (0.42 + 0.5 * w.cos() + 0.08 * (2. * w).cos())) as f32
            });
            let scale = k.iter().sum::<f32>().recip();
            for x in &mut k {
                *x *= scale;
            }
            taps.push(k);
        }
    }
    taps
}
struct Voice {
    r: Region,
    key: u8,
    position: f64,
    step: f64,
    filter: usize,
    amp: f32,
    rise: f32,
    attack: f32,
    decay: f32,
    releasing: bool,
    choked: bool,
}
impl Voice {
    fn fade(&mut self, seconds: f32, rate: f32) {
        self.decay = (-9.21 / (seconds * rate)).exp();
        self.releasing = true;
    }
    fn damp(&mut self, cc: &[u8; 128], rate: f32) {
        if !self.choked && matches!(self.r.kind, Kind::Main | Kind::Resonance) {
            let mut release =
                self.r.release + 100. * damper(cc[64], self.r.kind == Kind::Resonance);
            if self.r.release < 1. {
                release += cc[72] as f32 * 2. / 127.;
            }
            self.fade(release, rate);
        }
    }
    fn choke(&mut self, rate: f32) {
        if !self.choked {
            self.choked = true;
            self.fade(if self.key == 0 { 0.1 } else { 0.5 }, rate);
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Key {
    down: bool,
    caught: bool,
    pending: bool,
    vel: u8,
    start: u64,
}
pub struct Grand {
    pub(super) ambience: Ambience,
    bank: Option<&'static Bank>,
    voices: Vec<Voice>,
    keys: [Key; 88],
    cc: [u8; 128],
    time: u64,
    rate: f32,
    taps: Vec<[f32; TAPS]>,
    random: u32,
    balance: Stereo,
}
fn controls() -> [u8; 128] {
    let mut cc = [0; 128];
    cc[7] = 100;
    cc[10] = 64;
    cc[20] = 96;
    cc[21] = 38;
    cc[22] = 34;
    cc[23] = 127;
    cc
}
impl Grand {
    pub fn new(rate: f64) -> Self {
        Self {
            ambience: Ambience::new(rate),
            bank: None,
            voices: Vec::with_capacity(LIMIT),
            keys: [Key::default(); 88],
            cc: controls(),
            time: 0,
            rate: rate as f32,
            taps: kernels(),
            random: 117,
            balance: [1.; 2],
        }
    }
    pub fn activate(&mut self, pedal: u8) {
        self.clear();
        self.bank = BANK.get();
        self.cc[64] = pedal;
    }
    pub fn clear(&mut self) {
        self.ambience.reset();
        self.voices.clear();
        self.keys.fill(Key::default());
    }
    fn start(&mut self, r: Region, key: u8, velocity: u8, age: f32) {
        let c = &self.cc;
        let control = match r.kind {
            Kind::Main => 24,
            Kind::Release => 20,
            Kind::Hammer => 21,
            Kind::Down | Kind::Up => 22,
            Kind::Resonance => 23,
        };
        let value = c[control];
        if (control == 24 && value == 127) || (control != 24 && value == 0) {
            return;
        }
        let trim = if control == 24 {
            -48. * value as f32 / 127.
        } else {
            -12. * (1. - value as f32 / 127.)
        };
        let tracking = 0.985 - 0.5 * c[99] as f32 / 127.;
        let vel = (velocity as f32 / 127.).powf(2. * tracking);
        let gain = r.gain * db(trim - age * r.decay) * vel;
        let step = r.step * 48000. / self.rate as f64;
        let filter = (((1. - step.recip().min(1.)) * ((LEVELS - 1) as f64 / 0.6)).round() as usize)
            .min(LEVELS - 1)
            * PHASES;
        if self.voices.len() == LIMIT {
            let ix = self
                .voices
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let cost = |v: &Voice| {
                        if v.choked {
                            v.amp * 0.02
                        } else if v.releasing {
                            v.amp
                        } else {
                            v.amp + 1.
                        }
                    };
                    cost(a).total_cmp(&cost(b))
                })
                .unwrap()
                .0;
            self.voices.swap_remove(ix);
        }
        self.voices.push(Voice {
            r,
            key,
            step,
            position: r.offset as f64,
            filter,
            amp: gain,
            rise: 1. / (self.rate * r.attack).max(1.),
            attack: 0.,
            decay: 1.,
            releasing: false,
            choked: false,
        });
    }
    fn trigger(&mut self, key: u8, kind: Kind) {
        let Some(bank) = self.bank else {
            return;
        };
        let note = &bank.notes[(key - 21) as usize];
        let state = self.keys[(key - 21) as usize];
        let age = (self.time - state.start) as f32 / self.rate;
        for &r in note {
            if r.kind == kind && r.matches(state.vel) {
                self.start(r, key, state.vel, age);
            }
        }
    }
    pub fn note(&mut self, n: u8, v: u8) {
        if !(21..=108).contains(&n) {
            return;
        }
        let i = (n - 21) as usize;
        if v == 0 {
            if !self.keys[i].down {
                return;
            }
            self.keys[i].down = false;
            if self.keys[i].vel >= 2 {
                self.trigger(n, Kind::Hammer);
            }
            self.release(n);
            return;
        }
        for voice in &mut self.voices {
            if voice.key == n {
                voice.choke(self.rate);
            }
        }
        let vel = if v > 1 && self.cc[67] >= 64 {
            (v as f32 * 0.82).round().max(2.) as u8
        } else {
            v
        };
        self.keys[i] = Key {
            down: true,
            caught: false,
            pending: vel >= 2,
            vel,
            start: self.time,
        };
        if vel >= 2 {
            self.trigger(n, Kind::Main);
            if self.cc[64] >= 22 {
                self.trigger(n, Kind::Resonance);
            }
        }
    }
    fn release(&mut self, n: u8) {
        let k = &mut self.keys[(n - 21) as usize];
        if k.caught || k.down {
            return;
        }
        for voice in &mut self.voices {
            if voice.key == n {
                voice.damp(&self.cc, self.rate);
            }
        }
        if k.pending && self.cc[64] <= 32 {
            k.pending = false;
            self.trigger(n, Kind::Release);
        }
    }
    pub fn controller(&mut self, n: u8, v: u8) {
        let old = self.cc[n as usize];
        self.cc[n as usize] = v;
        match n {
            7 | 10 => {
                let pan = (self.cc[10] as f32 - 64.) / 64.;
                let g = (self.cc[7] as f32 / 100.).powi(2);
                self.balance = [g * (1. - pan).min(1.), g * (1. + pan).min(1.)];
            }
            64 if old != v => {
                if v == 0 || v == 127 {
                    let kind = if v == 0 { Kind::Up } else { Kind::Down };
                    for x in &mut self.voices {
                        if x.key == 0 {
                            x.choke(self.rate);
                        }
                    }
                    if let Some(bank) = self.bank {
                        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
                        if let Some(&r) =
                            bank.pedals
                                .iter()
                                .filter(|r| r.kind == kind)
                                .nth(if v == 0 {
                                    0
                                } else {
                                    (self.random >> 31) as usize
                                })
                        {
                            self.start(r, 0, 127, 0.);
                        }
                    }
                }
                for x in &mut self.voices {
                    if x.releasing {
                        x.damp(&self.cc, self.rate);
                    }
                }
                if v <= 32 && old > 32 {
                    for i in 0..88 {
                        if self.keys[i].pending {
                            self.release(i as u8 + 21);
                        }
                    }
                }
            }
            66 if old < 64 && v >= 64 => {
                for k in &mut self.keys {
                    k.caught = k.down;
                }
            }
            66 if old >= 64 && v < 64 => {
                for i in 0..88 {
                    if self.keys[i].caught {
                        self.keys[i].caught = false;
                        self.release(i as u8 + 21);
                    }
                }
            }
            120 => self.clear(),
            121 => {
                self.controller(66, 0);
                self.controller(64, 0);
                self.cc = controls();
                self.balance = [1.; 2];
            }
            123..=127 => {
                for key in 21..=108 {
                    self.note(key, 0);
                }
            }
            _ => (),
        }
    }
    pub fn sample(&mut self) -> Stereo {
        let mut sum = [0.; 2];
        let Some(bank) = self.bank else {
            return sum;
        };
        self.time += 1;
        let mut i = 0;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            let start = v.position as usize;
            let clip = &bank.clips[v.r.clip];
            if start + TAPS >= clip.len() || v.amp < 1e-8 {
                self.voices.swap_remove(i);
                continue;
            }
            let h = &self.taps[v.filter + ((v.position - start as f64) * PHASES as f64) as usize];
            let slice = &clip[start..start + TAPS];
            let (mut l, mut r) = (0., 0.);
            for j in 0..TAPS {
                l += slice[j][0] * h[j];
                r += slice[j][1] * h[j];
            }
            v.attack = (v.attack + v.rise).min(1.);
            let amp = v.amp * v.attack;
            sum[0] += l * amp;
            sum[1] += r * amp;
            v.position += v.step;
            v.amp *= v.decay;
            i += 1;
        }
        for (s, b) in sum.iter_mut().zip(self.balance) {
            *s *= 0.48 * b;
        }
        sum = self.ambience.process(sum);
        for s in &mut sum {
            if s.abs() > 0.90 {
                *s = s.signum() * (0.90 + 0.099 * ((s.abs() - 0.90) / 0.099).tanh());
            }
        }
        sum
    }
}
