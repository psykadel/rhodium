//! Eight playable voices. Each fans out to two pairs of free-running
//! saws, with the stereo placement and filtering of the reference take.
use crate::{midi::Event, studio::BrassRoom, HIGH, LOW};
use std::f32::consts::TAU;
mod fft;
mod wave;
use fft::Transform;
use wave::{ramps, Ramp, CYCLE};
pub mod display;
pub mod spectrum;

const CARDS: usize = 8;
// Two held bass keys leave five tunings cycling through the upper
// notes in the recording. The eighth card can still play when needed.
const ROTATING: usize = CARDS - 1;
fn previous_profile(i: usize) -> usize {
    (i + ROTATING - 1) % ROTATING
}

// The first oscillator moves about 2.25 cents in busy passages and
// up to 5.5 cents at the end of a sustained chord. Use frequency ratios.
const SWING: f32 = 0.00319;
const DELAY: f32 = 0.105;
const RISE: f32 = 0.230;
const RELEASE_LIFT: f32 = 0.00014;

// In the recording the upper notes move less when the bass is
// rearticulated underneath them. Let a pause between attacks bring
// out more motion. New key presses ease it back over 15 ms without
// resetting the phase, including when another hand is still playing.
struct PitchMotion {
    phase: f64,
    step: f64,
    progress: f32,
    rise: f32,
    fall: f32,
    amount: f32,
}
impl PitchMotion {
    fn new(rate: f32) -> Self {
        Self {
            phase: 0.1,
            step: 5.35 / f64::from(rate),
            progress: 0.,
            rise: 1. / (rate * 0.46),
            fall: 1. / (rate * 0.015),
            amount: 0.,
        }
    }
    fn triangle(phase: f32) -> f32 {
        1. - 4. * (phase - 0.5).abs()
    }
    fn strike(&mut self) -> f32 {
        self.progress = -0.267 / 0.46;
        // Sample the running clock for the start of a chord. Keys
        // struck together tend to have the same leading layer.
        Self::triangle(self.phase as f32)
    }
    #[inline]
    fn tick(&mut self) -> [f32; 2] {
        self.phase += self.step;
        if self.phase >= 1. {
            self.phase -= 1.;
        }
        self.progress = (self.progress + self.rise).min(1.);
        self.amount = (self.amount - self.fall).max(self.progress).max(0.);
        const SHALLOW: f32 = 0.00130;
        let scale = SHALLOW + (SWING - SHALLOW) * self.amount;
        let phase = self.phase as f32;
        let second = if phase < 0.038 {
            phase + 0.962
        } else {
            phase - 0.038
        };
        [phase, second].map(|x| scale * Self::triangle(x))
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

// The lowest octaves build over 20 ms and recede more slowly than
// their upper harmonics. Track just the bottom of each voice here.
struct BassContour {
    low: [f32; 2],
    pole: f32,
    cut: f32,
    fall: f32,
}
impl BassContour {
    fn new(rate: f32) -> Self {
        Self {
            low: [0.; 2],
            pole: 1. - (-TAU * 212. / rate).exp(),
            cut: 0.,
            fall: 0.,
        }
    }
    fn start(&mut self, bass: f32, rate: f32) {
        self.low = [0.; 2];
        self.cut = 0.78 * bass;
        self.fall = self.cut / (rate * 0.020);
    }
    #[inline]
    fn process(&mut self, mut sample: [f32; 2], gated: bool, level: f32) -> [f32; 2] {
        if self.fall == 0. {
            return sample;
        }
        // Ease the boost out as the VCA cuts off, so the filter's
        // stored voltage cannot make a click at the end of a note.
        let cut = self.cut.max(-16. * level);
        for (x, low) in sample.iter_mut().zip(&mut self.low) {
            *low += self.pole * (*x - *low);
            *x -= cut * *low;
        }
        if self.cut > 0. {
            self.cut = (self.cut - self.fall).max(0.);
        } else if !gated {
            self.cut -= 0.25 * self.fall;
        }
        sample
    }
}

struct Card {
    key: usize,
    owner: u8,
    held: bool,
    gated: bool,
    serial: u64,
    // Two independently tuned pairs. A full cycle wraps the u32, so
    // slow bass oscillators retain their tuning at high device rates.
    phase: [u32; 4],
    profile: usize,
    step: [f32; 4],
    filter: [f32; 2],
    bass: BassContour,
    amp: [f32; 2],
    gain: [f32; 2],
    stagger: i32,
    depth: f32,
    rise: f32,
    motion: [f32; 2],
    attack: f32,
    speed: f32,
    residual: [f32; 2],
    last: [f32; 2],
}

impl Card {
    fn new(i: usize, rate: f32, idle: &Ramp) -> Self {
        let tolerance = [1.03, 0.96, 1.07, 1., 0.97, 1.02, 0.94, 1.01][i];
        Self {
            key: 0,
            owner: 0,
            held: false,
            gated: false,
            serial: 0,
            phase: [
                0.12 + i as f32 * 0.373,
                0.61 + i as f32 * 0.217,
                0.79 + i as f32 * 0.407,
                0.26 + i as f32 * 0.593,
            ]
            .map(|v| (v.fract() * CYCLE) as u32),
            profile: i,
            step: idle.steps[i],
            filter: [0.; 2],
            bass: BassContour::new(rate),
            amp: [0.; 2],
            gain: [0.5; 2],
            stagger: 0,
            depth: 0.,
            rise: 1. / (rate * RISE),
            motion: [0.; 2],
            attack: 1. - (-11f32.ln() / (rate * tolerance * 0.00185)).exp(),
            speed: 1. / tolerance,
            residual: [0.; 2],
            last: [0.; 2],
        }
    }

    fn strike(&mut self, key: usize, owner: u8, serial: u64, wave: &Ramp, rate: f32, lead: f32) {
        self.key = key;
        self.owner = owner;
        self.held = true;
        self.gated = true;
        self.serial = serial;
        self.step = wave.steps[self.profile];
        self.gain = Self::pair_gains(self.profile, wave.bass);
        self.filter = wave.start;
        self.bass.start(wave.bass, rate);
        self.amp = [0.; 2];
        // The short stabs have stable pitches. Fade in motion on a
        // held key without restarting the common oscillator.
        self.depth = -DELAY / RISE;
        let range = 1. - 0.32 * wave.bass;
        let reversed = matches!(self.profile, 0 | 5 | 6);
        self.motion = [range, if reversed { -range } else { range }];
        // The two stereo layers land a few milliseconds apart. Give
        // each card a smaller independent offset and tighten the bass.
        let offset = self.phase[0] as f32 * (2. / CYCLE) - 1.;
        let gap = (0.00675 * lead + 0.0023 * offset) * (1. - 0.56 * wave.bass);
        self.stagger = (rate * gap).round() as i32;
        // Keep both outgoing voltages continuous when stealing a voice.
        self.residual = self.last;
    }

    // The louder and quieter tunings recur one position later in
    // the second layer. Keep the differences smaller in the bass.
    fn pair_gains(profile: usize, bass: f32) -> [f32; 2] {
        const TRIM: [f32; ROTATING] = [-0.022, -0.091, 0.016, 0.022, -0.046, 0.064, 0.048];
        if profile == TRIM.len() {
            return [0.5; 2];
        }
        [profile, previous_profile(profile)].map(|i| 0.5 * (1. + TRIM[i] * (1. - 0.6 * bass)))
    }

    fn level(&self) -> f32 {
        self.amp[0].max(self.amp[1])
    }

    // Part of each pair follows the faster envelope so both channels
    // speak on even the shortest tap. Ease out the initial gain lift
    // as the second envelope catches up.
    #[inline]
    fn levels(&self, bass: f32) -> [f32; 2] {
        let [a, b] = self.amp;
        if a == b {
            return self.amp;
        }
        let d = a - b;
        let lift = 1. + (0.345 - 0.178 * bass) * d.abs();
        [lift * (a - 0.38 * d.min(0.)), lift * (b + 0.38 * d.max(0.))]
    }

    #[inline]
    fn envelope(&mut self, wave: &Ramp) -> f32 {
        let shade = wave.filter(&mut self.filter);
        if self.gated {
            let charge = |v: f32| (v + self.attack * (1.1 - v)).min(1.);
            if self.stagger <= 0 {
                self.amp[0] = charge(self.amp[0]);
            }
            if self.stagger >= 0 {
                self.amp[1] = charge(self.amp[1]);
            }
            self.stagger -= self.stagger.signum();
            shade
        } else {
            // Discharge toward a point just below cutoff. The upper
            // notes keep their bite almost all the way down.
            for v in &mut self.amp {
                *v = (*v - self.speed * wave.release * (*v + 0.063)).max(0.);
            }
            shade + 0.55 * wave.bass * (1. - self.level()) * (1. - shade)
        }
    }

    #[inline]
    fn sample(&mut self, waves: &[Ramp], mut pitch: f32, swing: [f32; 2], fade: f32) -> [f32; 2] {
        if self.gated {
            self.depth = (self.depth + self.rise).min(1.);
        } else if self.amp != [0.; 2] {
            // The upper partials lead by about 7 µs after 50 ms of
            // release. A quarter-cent lift lets them advance together.
            pitch += RELEASE_LIFT * (1. - waves[self.key].bass);
        }
        let depth = self.depth.max(0.);
        let ratios = [
            pitch + self.motion[0] * depth * swing[0],
            pitch,
            pitch + self.motion[1] * depth * swing[1],
            pitch,
        ];
        for ((p, step), ratio) in self.phase.iter_mut().zip(self.step).zip(ratios) {
            *p = p.wrapping_add((step * ratio) as u32);
        }
        if !self.gated && self.amp == [0.; 2] && self.residual == [0.; 2] {
            self.last = [0.; 2];
            return self.last;
        }
        let wave = &waves[self.key];
        let shade = self.envelope(wave);
        let [a, b, c, d] = self.phase.map(|p| wave.saw(p, shade));
        let [left, shared] = self.levels(wave.bass);
        let first = left * self.gain[0] * (a + 0.95 * b);
        let second = shared * self.gain[1] * (c + 0.94 * d);
        // The first pair sits on the left. Both outputs carry the
        // second pair. Their phases stay independent on a mono fold.
        let mixer = [first + 0.59 * second, 0.015 * first + 0.90 * second];
        self.last = self.bass.process(mixer, self.gated, self.level());
        if self.residual != [0.; 2] {
            for (v, tail) in self.last.iter_mut().zip(&mut self.residual) {
                *v += *tail;
                *tail *= fade;
                if tail.abs() < 1e-7 {
                    *tail = 0.;
                }
            }
        }
        self.last
    }
}

// Integrate a biased soft knee over each sample interval. The divided
// difference of sqrt(1 + x²) is stable even for identical inputs.
struct Output {
    voltage: f32,
    norm: f32,
    dc: f32,
}
impl Output {
    const DRIVE: f32 = 3.1;
    const BIAS: f32 = 0.285;
    fn zero() -> f32 {
        (1. + Self::BIAS * Self::BIAS).sqrt()
    }
    fn new() -> Self {
        Self {
            voltage: -Self::BIAS,
            norm: Self::zero(),
            dc: 0.,
        }
    }
    #[inline]
    fn process(&mut self, x: f32, coupling: f32) -> f32 {
        let v = x * Self::DRIVE - Self::BIAS;
        let n = (1. + v * v).sqrt();
        let zero = Self::zero();
        // Subtract the operating point and restore unity small-signal gain.
        let sum = v + self.voltage;
        let y = (sum / (n + self.norm) + Self::BIAS / zero) * (zero * zero * zero / Self::DRIVE);
        self.voltage = v;
        self.norm = n;
        // Filter the distortion alone. Attenuate low difference tones
        // between close, high pitches without thinning out the bass keys.
        let linear = (0.5 * sum + Self::BIAS) / Self::DRIVE;
        self.dc += coupling * (y - linear - self.dc);
        if self.dc.abs() < 1e-15 {
            self.dc = 0.;
        }
        y - self.dc
    }
}

pub struct Synth {
    cards: [Card; CARDS],
    cursor: usize,
    rate: f32,
    serial: u64,
    sustain: bool,
    waves: Vec<Ramp>,
    motion: PitchMotion,
    vibrato: Lfo,
    wheel: f32,
    bend: f32,
    pitch_scale: f32,
    slew: f32,
    fade: f32,
    output: [Output; 2],
    coupling: f32,
    room: BrassRoom,
}
impl Synth {
    pub fn new(rate: f64) -> Self {
        let room = BrassRoom::new(rate);
        let rate = rate as f32;
        let waves = ramps(rate);
        let idle = &waves[(57 - LOW) as usize];
        Self {
            cards: std::array::from_fn(|i| Card::new(i, rate, idle)),
            cursor: 0,
            rate,
            serial: 0,
            sustain: false,
            waves,
            motion: PitchMotion::new(rate),
            vibrato: Lfo::new(rate, 5.55, 0.),
            wheel: 0.,
            bend: 1.,
            pitch_scale: 1.,
            slew: 1. - (-1. / (0.001 * rate)).exp(),
            fade: (-1. / (0.00065 * rate)).exp(),
            output: [Output::new(), Output::new()],
            coupling: 1. - (-TAU * 70. / rate).exp(),
            room,
        }
    }
    pub fn clear(&mut self) {
        for c in &mut self.cards {
            c.held = false;
            c.gated = false;
            c.amp = [0.; 2];
            c.last = [0.; 2];
            c.residual = [0.; 2];
        }
        self.cursor = 0;
        self.sustain = false;
        self.wheel = 0.;
        self.bend = 1.;
        self.pitch_scale = 1.;
        self.output = [Output::new(), Output::new()];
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
    // A tuning stays on its own free-running oscillators. On a return
    // to a bass note the beat picks up where it has drifted in the gap.
    fn next_card(&mut self, owner: u8, key: usize) -> usize {
        if let Some(i) = self
            .cards
            .iter()
            .position(|c| c.held && c.owner == owner && c.key == key)
        {
            return i;
        }
        let quiet = (0..ROTATING)
            .map(|offset| (self.cursor + offset) % ROTATING)
            .find(|&i| !self.cards[i].gated && self.cards[i].level() <= 0.05);
        // Include the spare card before interrupting a loud release.
        // Steal pedal-held keys before physically held keys.
        let i = quiet.unwrap_or_else(|| {
            (0..CARDS)
                .min_by_key(|&i| {
                    let c = &self.cards[i];
                    let tail = if c.gated { 0 } else { c.level().to_bits() };
                    (c.gated, c.held, tail, c.serial)
                })
                .unwrap()
        });
        if i < ROTATING && !self.cards[i].gated {
            self.cursor = (i + 1) % ROTATING;
        }
        i
    }
    /// Owners 0–15 are MIDI channels. Typing and pointer notes have
    /// separate owners, so their releases cannot cut a MIDI note short.
    pub fn event(&mut self, owner: u8, e: Event) {
        match e {
            Event::Note(n @ LOW..=HIGH, v, _) if v > 0. => {
                let key = (n - LOW) as usize;
                let i = self.next_card(owner, key);
                self.serial += 1;
                let lead = self.motion.strike();
                self.cards[i].strike(key, owner, self.serial, &self.waves[key], self.rate, lead);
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
        // The two layers move slightly out of step. The player's wheel
        // remains an independent vibrato affecting both saws of each pair.
        let swing = self.motion.tick();
        let mut mix = [0.; 2];
        for c in &mut self.cards {
            let [l, r] = c.sample(&self.waves, self.pitch_scale, swing, self.fade);
            mix[0] += l;
            mix[1] += r;
        }
        let dry = mix.map(|x| x * 0.069);
        let stereo = self.room.process(dry);
        std::array::from_fn(|i| self.output[i].process(stereo[i], self.coupling))
    }
}

#[cfg(test)]
mod tests;
