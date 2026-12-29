//! A shared synchronous tonewheel generator, two manuals, pedal clavier,
//! scanner, percussion bus and a two-speed rotating speaker. No samples,
//! locks or allocation on the note or render paths.
mod console;
mod leslie;
use crate::studio::{Ambience, Room};
pub use console::*;
use leslie::Leslie;
use std::f32::consts::TAU;

const WHEELS: usize = 91;
const TABLE: usize = 4096;
const OFFSETS: [i32; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
// Approximate synchronous drive ratios. 20 shaft rotations per second,
// starting with two-tooth wheels. A4 is exactly 440 Hz.
const GEARS: [(u8, u8); 12] = [
    (85, 104),
    (71, 82),
    (67, 73),
    (105, 108),
    (103, 100),
    (84, 77),
    (74, 64),
    (98, 80),
    (96, 74),
    (88, 64),
    (67, 46),
    (108, 70),
];
pub fn frequency(i: usize) -> f32 {
    let (a, b) = GEARS[i % 12];
    40. * (a as f32 / b as f32) * (1 << (i / 12)) as f32
}
/// MIDI C2..C7 on manuals, C2..C4 on pedals. The lowest octave
/// of tonewheels is reserved for the pedalboard.
pub fn wheel(manual: usize, note: u8, bar: usize) -> usize {
    let mut index = note as i32 - 24 + OFFSETS[bar];
    while index < if manual == 2 { 0 } else { 12 } {
        index += 12
    }
    while index >= WHEELS as i32 {
        index -= 12
    }
    index as usize
}
fn sine(table: &[f32], turn: f32) -> f32 {
    let p = turn * TABLE as f32;
    let i = p as usize & (TABLE - 1);
    table[i] + (table[i + 1] - table[i]) * p.fract()
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub held: [u64; 3],
    pub last: (usize, u8),
    pub rotors: [(f32, f32); 2],
    pub shaft: f32,
    pub scanner: f32,
    pub speed: f32,
    pub percussion: f32,
    /// Recent 8-foot pickup and mixed bus voltages for the two scope traces.
    pub traces: [[f32; 32]; 2],
}
pub struct Organ {
    rate: f32,
    panel: Panel,
    held: [u64; 3],
    last: (usize, u8),
    table: Box<[f32]>,
    phases: [u32; WHEELS],
    step: [f32; WHEELS],
    target: [[f32; 3]; WHEELS],
    mix: [[f32; 3]; WHEELS],
    contact: [f32; WHEELS],
    perc_env: f32,
    decay: [f32; 2],
    gate: f32,
    speed: f32,
    expression: f32,
    shaft: f32,
    scanner: f32,
    delay: [f32; 2048],
    head: usize,
    cabinet: Leslie,
    room: Ambience,
    rewire_samples: usize,
    perc_release: f32,
    traces: [[f32; 32]; 2],
    scope_index: usize,
    scope_clock: f32,
    bass: f32,
    bass_pole: f32,
}
fn room_level(panel: Panel) -> u16 {
    ((panel[ROOM] as u32 * 1000 + 63) / 127) as u16
}
impl Organ {
    pub fn new(rate: f64) -> Self {
        let rate = rate as f32;
        let panel = Panel::default();
        let mut room = Ambience::new(rate as f64);
        room.set(Room::Recital, room_level(panel));
        Self {
            room,
            rewire_samples: 0,
            perc_release: 0.,
            rate,
            panel,
            held: [0; 3],
            last: (0, 60),
            table: (0..=TABLE)
                .map(|i| (i as f32 * TAU / TABLE as f32).sin())
                .collect(),
            phases: std::array::from_fn(|i| (i as u32).wrapping_mul(2654435761)),
            step: std::array::from_fn(|i| frequency(i) / rate * 4294967296.),
            target: [[0.; 3]; WHEELS],
            mix: [[0.; 3]; WHEELS],
            contact: std::array::from_fn(|i| {
                1. - (-1. / (rate * (0.00007 + 0.000042 * (i % 9) as f32))).exp()
            }),
            perc_env: 0.,
            decay: [(-1. / (rate * 0.72)).exp(), (-1. / (rate * 0.185)).exp()],
            gate: 1. / (rate * 0.005),
            speed: 1.,
            expression: 0.,
            shaft: 0.,
            scanner: 0.,
            delay: [0.; 2048],
            head: 0,
            cabinet: Leslie::new(rate),
            traces: [[0.; 32]; 2],
            scope_index: 0,
            scope_clock: 0.,
            bass: 0.,
            bass_pole: 1. - (-TAU * 380. / rate).exp(),
        }
    }
    pub fn motion(&self) -> Motion {
        Motion {
            held: self.held,
            last: self.last,
            rotors: self.cabinet.position(),
            shaft: self.shaft,
            scanner: self.scanner,
            speed: self.speed,
            percussion: self.perc_env,
            traces: std::array::from_fn(|j| {
                std::array::from_fn(|i| self.traces[j][(self.scope_index + i) & 31])
            }),
        }
    }
    pub fn configure(&mut self, p: Panel) {
        if p == self.panel {
            return;
        }
        // Expression, speed and level changes do not alter key contacts.
        let rewire = self.panel.values()[..=LOWER] != p.values()[..=LOWER]
            || [SWELL_VIB, GREAT_VIB, PERC, SOFT, THIRD]
                .iter()
                .any(|&i| self.panel[i] != p[i]);
        self.room.set(Room::Recital, room_level(p));
        if self.panel.percussion() && !p.percussion() {
            // Let the old percussion bus fade with its contacts.
            self.perc_release = self.percussion_level();
            self.perc_env = 0.;
        }
        self.panel = p;
        if rewire {
            self.wire();
            if self.held != [0; 3] {
                self.rewire_samples = (self.rate * 0.012) as usize;
            }
        }
    }
    pub fn clear(&mut self) {
        self.held = [0; 3];
        self.target.fill([0.; 3]);
        self.mix.fill([0.; 3]);
        self.perc_env = 0.;
        self.delay.fill(0.);
        self.cabinet.clear();
        self.room.reset();
        self.rewire_samples = 0;
        self.perc_release = 0.;
        self.bass = 0.;
        self.traces = [[0.; 32]; 2];
    }
    pub fn note(&mut self, m: usize, n: u8, down: bool) {
        if m >= 3 || !(36..=if m == 2 { 60 } else { 96 }).contains(&n) {
            return;
        }
        let bit = 1u64 << (n - 36);
        if (self.held[m] & bit != 0) == down {
            return;
        }
        if down {
            if m == 0 && self.held[0] == 0 && self.panel.percussion() {
                self.perc_env = 1.
            }
            self.held[m] |= bit;
            self.last = (m, n);
        } else {
            self.held[m] &= !bit;
            if !self.held.iter().all(|&h| h == 0) && self.last == (m, n) {
                let k = self.held.iter().position(|&h| h != 0).unwrap();
                self.last = (k, 99 - self.held[k].leading_zeros() as u8);
            }
        }
        // Never slow a new key attack to finish a panel change.
        self.rewire_samples = 0;
        self.wire()
    }
    // Keys sharing a wheel cannot beat against one another. Accumulate
    // contact conductances at wiring changes instead of running a voice
    // for every pressed key and drawbar at audio rate.
    fn wire(&mut self) {
        self.target.fill([0.; 3]);
        const TAP: [f32; 9] = [0., 0.089, 0.126, 0.178, 0.251, 0.355, 0.501, 0.708, 1.];
        for (m, mut bits) in self.held.into_iter().enumerate() {
            let bars = self.panel.bars(m);
            let bus = self.panel[if m == 0 { SWELL_VIB } else { GREAT_VIB }] as usize;
            let level = if m == 2 {
                1.36
            } else if m == 0 && self.panel.percussion() && self.panel[SOFT] == 0 {
                0.7
            } else {
                1.
            };
            while bits != 0 {
                let key = 36 + bits.trailing_zeros() as u8;
                bits &= bits - 1;
                for (i, &v) in bars.iter().enumerate() {
                    if v != 0 {
                        let index = wheel(m, key, i);
                        self.target[index][bus] += level * TAP[v as usize];
                    }
                }
                if m == 0 && self.panel.percussion() {
                    self.target[wheel(m, key, 3 + self.panel[THIRD] as usize)][2] += 1.;
                }
            }
        }
    }
    fn vibrato(&mut self, signal: f32) -> f32 {
        self.delay[self.head] = signal;
        // The scanner sweeps the tapped line at about 6.9 Hz.
        self.scanner = (self.scanner + self.speed * 6.9 / self.rate).fract();
        let mode = self.panel[SCANNER] as usize;
        let depth = [0.00013, 0.00022, 0.00033][mode % 3];
        let pos = self.rate * (0.00048 + depth * sine(&self.table, self.scanner));
        let a = self.head.wrapping_sub(pos as usize);
        let wet = self.delay[a & 2047] * (1. - pos.fract())
            + self.delay[a.wrapping_sub(1) & 2047] * pos.fract();
        self.head = (self.head + 1) & 2047;
        if mode >= 3 {
            0.63 * (signal + wet)
        } else {
            wet
        }
    }
    fn percussion_level(&self) -> f32 {
        self.perc_env * if self.panel[SOFT] != 0 { 0.72 } else { 1.4 }
    }
    pub fn sample(&mut self) -> [f32; 2] {
        // The starter brings the shaft into capture range. The synchronous
        // motor alone cannot restart a stationary generator.
        let run = self.panel[RUN] != 0;
        if run && self.speed > 0.83 {
            self.speed = (self.speed + 2. / self.rate).min(1.)
        } else if self.panel[START] != 0 {
            self.speed = (self.speed + 0.19 / self.rate).min(0.98)
        } else {
            self.speed = (self.speed - 0.22 / self.rate).max(0.)
        }
        self.shaft = (self.shaft + self.speed * 0.21 / self.rate).fract();
        // Changing a whole registration under a held chord moves many
        // contacts together. Blend for 12 ms, then resume normal keying.
        let ramp = if self.rewire_samples > 0 {
            let step = 1. / self.rewire_samples as f32;
            self.rewire_samples -= 1;
            Some(step)
        } else {
            None
        };
        let mut buses = [0.; 3];
        for i in 0..WHEELS {
            let phase = self.phases[i].wrapping_add((self.step[i] * self.speed) as u32);
            self.phases[i] = phase;
            let k = (phase >> 20) as usize;
            let frac = (phase & 0xfffff) as f32 / 1048576.;
            let mut y = self.table[k] + (self.table[k + 1] - self.table[k]) * frac;
            // The bottom octave uses complex pedal wheels. Model a small
            // third and fifth partial, phase-locked to the same teeth.
            if i < 12 {
                y += 0.18 * self.table[(3 * k) & 4095] + 0.07 * self.table[(5 * k) & 4095];
            }
            let step = ramp.unwrap_or(self.contact[i]);
            for (j, b) in buses.iter_mut().enumerate() {
                let gain = &mut self.mix[i][j];
                *gain += step * (self.target[i][j] - *gain);
                if *gain < 1e-12 {
                    *gain = 0.
                }
                *b += y * *gain;
            }
        }
        let perc = if ramp.is_some() && !self.panel.percussion() {
            self.perc_release
        } else {
            self.percussion_level()
        };
        self.perc_env *= self.decay[self.panel[FAST_DECAY] as usize];
        if self.perc_env < 1e-7 {
            self.perc_env = 0.
        }
        let signal = buses[0] + self.vibrato(buses[1]) + perc * buses[2];
        self.scope_clock += 8000.;
        if self.scope_clock >= self.rate {
            self.scope_clock -= self.rate;
            let pick = wheel(self.last.0, self.last.1, 2);
            self.traces[0][self.scope_index] =
                self.table[(self.phases[pick] >> 20) as usize] * self.speed;
            self.traces[1][self.scope_index] = signal;
            self.scope_index = (self.scope_index + 1) & 31;
        }
        let pedal = self.panel[EXPRESSION] as f32 / 127.;
        let vol = if self.panel[QUIET] != 0 { 0.49 } else { 1. };
        let amp = if run {
            vol * (0.035 + pedal * pedal) * self.speed
        } else {
            0.
        };
        self.expression += (amp - self.expression) * self.gate;
        if self.expression < 1e-10 {
            self.expression = 0.
        }
        // The expression network retains more bass at quiet settings.
        self.bass += self.bass_pole * (signal - self.bass);
        if self.bass.abs() < 1e-12 {
            self.bass = 0.
        }
        let voiced = signal + (1. - pedal) * 0.57 * self.bass;
        let output =
            self.cabinet
                .sample(voiced * self.expression * 0.115, &self.panel, &self.table);
        // Leave normal playing untouched. Soften just the occasional peak
        // where the room return reinforces a heavily driven cabinet.
        let trim = self.cabinet.output_trim();
        self.room.process(output).map(|x| {
            let excess = x.abs() - 0.9;
            trim * if excess > 0. {
                (0.9 + excess / (1. + 10. * excess)).copysign(x)
            } else {
                x
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_set_both_banks_and_the_entire_signal_path() {
        let mut lush = Panel::default();
        assert_eq!(lush, Panel::lush());
        assert_eq!(lush.bars(0), [8, 8, 8, 6, 0, 0, 0, 0, 0]);
        assert_eq!(lush.bars(1), [0, 0, 8, 5, 3, 0, 0, 0, 0]);
        assert_eq!(lush.bars(2), [7, 0, 4, 0, 0, 0, 0, 0, 0]);
        assert!(lush.percussion());
        assert_eq!(MODES[lush[SCANNER] as usize], "C3");
        assert_eq!(
            [SWELL_VIB, GREAT_VIB, SOFT, FAST_DECAY, THIRD, FAST, DIRECT, ROOM].map(|i| lush[i]),
            [1, 0, 1, 1, 1, 0, 0, 48]
        );
        lush.set(UPPER, 10);
        lush.set(LOWER, 11);
        assert!(!lush.percussion());
        assert_eq!(lush.bars(0), [8, 8, 8, 0, 0, 0, 0, 0, 6]);
        assert_eq!(lush.bars(1), [8, 3, 8, 0, 0, 0, 0, 0, 0]);
        let dry = Panel::dry();
        assert_eq!(dry.bars(0), [8, 8, 8, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            [SWELL_VIB, GREAT_VIB, PERC, DIRECT, ROOM].map(|i| dry[i]),
            [0, 0, 0, 1, 0]
        );
    }

    #[test]
    fn factory_chord_levels_track_the_matching_rhodes_preset() {
        use crate::{
            studio::{Studio, DRY, LUSH},
            Instrument, Quality,
        };
        // One second at the Mac keyboard velocity includes the Rhodes attack
        // and decay as well as the sustained organ and moving Leslie.
        for (panel, levels) in [(Panel::dry(), DRY), (Panel::lush(), LUSH)] {
            let mut organ = Organ::new(48000.);
            organ.configure(panel);
            let mut rhodes = Instrument::new(48000., Quality::Live);
            let mut studio = Studio::new(48000., levels);
            for n in [60, 64, 67, 71] {
                organ.note(0, n, true);
                rhodes.strike(n, 84. / 127., 0.);
            }
            let energy = |pair: [f32; 2]| f64::from(pair[0] * pair[0] + pair[1] * pair[1]);
            let (mut organ_energy, mut rhodes_energy) = (0., 0.);
            for _ in 0..48000 {
                organ_energy += energy(organ.sample());
                rhodes_energy += energy(studio.process(rhodes.sample()));
            }
            let db = 10. * (organ_energy / rhodes_energy).log10();
            assert!(
                db.abs() < 3.,
                "Organ vs Rhodes {levels:?} differed by {db:.1} dB"
            );
        }
    }

    #[test]
    fn direct_is_centred_and_only_lush_leaves_a_stereo_room_tail() {
        for p in [Panel::dry(), Panel::lush()] {
            let mut o = Organ::new(48000.);
            o.configure(p);
            o.note(0, 67, true);
            let mut side = 0_f32;
            let mut peak = 0_f32;
            for _ in 0..12000 {
                let [l, r] = o.sample();
                peak = peak.max(l.abs());
                side = side.max((l - r).abs());
            }
            assert!(peak > 0.02);
            o.note(0, 67, false);
            for _ in 0..4800 {
                o.sample();
            }
            let mut tail = 0_f32;
            for _ in 0..4096 {
                let [l, r] = o.sample();
                tail = tail.max((l - r).abs());
            }
            if p == Panel::dry() {
                assert_eq!((side, tail), (0., 0.));
            } else {
                assert!(side > 0.01 && tail > 0.001);
            }
            o.clear();
            for _ in 0..4800 {
                assert_eq!(o.sample(), [0.; 2]);
            }
        }
    }

    #[test]
    fn live_recalls_keep_notes_and_do_not_retrigger_percussion() {
        let mut o = Organ::new(48000.);
        o.note(0, 60, true);
        o.note(1, 52, true);
        o.note(2, 41, true);
        let held = o.motion().held;
        for _ in 0..1600 {
            o.sample();
        }
        let mut prev = o.sample();
        for p in [Panel::dry(), Panel::lush(), Panel::dry()] {
            o.configure(p);
            assert_eq!(o.motion().held, held);
            assert_eq!(o.motion().percussion, 0.);
            for i in 0..3200 {
                let frame = o.sample();
                for j in 0..2 {
                    assert!((frame[j] - prev[j]).abs() < 0.08);
                }
                if p == Panel::dry() && i > 1800 {
                    assert_eq!(frame[0], frame[1]);
                }
                prev = frame;
            }
        }
        o.configure(Panel::lush());
        o.note(0, 60, false);
        o.note(0, 64, true);
        assert_eq!(o.rewire_samples, 0);
        assert_eq!(o.motion().percussion, 1.);
    }
    #[test]
    fn octave_foldback_and_shared_pitch() {
        assert_eq!(frequency(wheel(0, 69, 2)), 440.);
        assert_eq!(wheel(0, 36, 0), wheel(1, 36, 2));
        assert_eq!(wheel(2, 36, 0), 0);
        assert_eq!(wheel(0, 96, 8), wheel(0, 84, 8));
        for m in 0..3 {
            for k in 36..=if m == 2 { 60 } else { 96 } {
                for j in 0..9 {
                    assert!(wheel(m, k, j) < WHEELS)
                }
            }
        }
        for i in 0..WHEELS {
            let cents = 1200. * (frequency(i) / 440.).log2() - 100. * (i as f32 - 45.);
            assert!(cents.abs() < 2.5, "{i} {cents}")
        }
    }
    #[test]
    fn reverse_keys_cancel_and_switch_banks() {
        let mut p = Panel::default();
        for m in 0..2 {
            p.set(UPPER + m, 0);
            assert_eq!(p.bars(m), [0; 9]);
            for v in 1..=11 {
                p.set(UPPER + m, v);
                assert!(p.bars(m).iter().all(|x| *x <= 8));
                assert!(p.bars(m).iter().any(|x| *x > 0))
            }
            p.set(bank(m, false) + 2, 4);
            p.set(bank(m, true) + 2, 6);
            assert_eq!(p.bars(m)[2], 6);
            p.set(UPPER + m, 10);
            assert_eq!(p.bars(m)[2], 4);
        }
    }
    #[test]
    fn percussion_steals_one_foot_and_rearms_only_after_last_upper_release() {
        let mut o = Organ::new(48000.);
        let mut p = Panel::default();
        p.set(17, 8);
        o.configure(p);
        assert_eq!(p.bars(0)[8], 0);
        o.note(1, 60, true);
        assert_eq!(o.perc_env, 0.);
        o.note(0, 60, true);
        for _ in 0..4800 {
            o.sample();
        }
        let level = o.perc_env;
        assert!(level > 0. && level < 0.8);
        o.note(0, 67, true);
        o.note(0, 60, false);
        o.note(0, 70, true);
        assert_eq!(o.perc_env, level);
        o.note(0, 70, false);
        o.note(0, 67, false);
        o.note(0, 64, true);
        assert_eq!(o.perc_env, 1.);
        assert_eq!(o.target[wheel(0, 64, 4)][2], 1.);
        p.set(THIRD, 0);
        o.configure(p);
        assert_eq!(o.target[wheel(0, 64, 3)][2], 1.);
        p.set(PERC, 0);
        o.configure(p);
        assert_eq!(p.bars(0)[8], 8);
        assert_eq!(o.perc_env, 0.);
    }
    #[test]
    fn without_room_a_released_chord_decays_to_silence_while_the_generator_keeps_turning() {
        let mut o = Organ::new(48000.);
        let mut p = Panel::default();
        p.set(SWELL_VIB, 1);
        p.set(ROOM, 0);
        o.configure(p);
        for n in [60, 64, 67] {
            o.note(0, n, true);
        }
        for _ in 0..4800 {
            o.sample();
        }
        for n in [60, 64, 67] {
            o.note(0, n, false);
        }
        for _ in 0..4800 {
            o.sample();
        }
        let initial = o.motion();
        for _ in 0..2048 {
            assert_eq!(o.sample(), [0.; 2]);
        }
        let now = o.motion();
        assert_ne!(initial.rotors, now.rotors);
        assert_ne!(initial.traces[0], now.traces[0]);
        assert_eq!(now.traces[1], [0.; 32]);
    }
    #[test]
    fn motors_accelerate_and_brake_independently() {
        let mut o = Organ::new(44100.);
        let mut p = Panel::default();
        p.set(FAST, 1);
        o.configure(p);
        for _ in 0..44100 {
            o.sample();
        }
        let [(a, h), (b, d)] = o.motion().rotors;
        assert!((360. ..400.).contains(&h) && (145. ..200.).contains(&d));
        assert!(a != b);
        p.set(FAST, 0);
        o.configure(p);
        for _ in 0..44100 {
            o.sample();
        }
        let [(_, h), (_, d)] = o.motion().rotors;
        assert!(h < d && h > 40.);
    }
    #[test]
    fn start_motor_can_recapture_a_stopped_generator() {
        let mut o = Organ::new(32000.);
        let mut p = Panel::default();
        p.set(RUN, 0);
        o.configure(p);
        for _ in 0..160000 {
            o.sample();
        }
        assert_eq!(o.speed, 0.);
        p.set(RUN, 1);
        o.configure(p);
        for _ in 0..100 {
            o.sample();
        }
        assert_eq!(o.speed, 0.);
        p.set(START, 1);
        o.configure(p);
        for _ in 0..160000 {
            o.sample();
        }
        assert_eq!(o.speed, 1.);
    }
    #[test]
    fn play_change_stops_and_panic_at_device_rates() {
        for hz in [32000., 44100., 48000., 96000., 192000.] {
            let mut o = Organ::new(hz);
            let mut p = Panel::default();
            let mut peak = 0f32;
            let mut side = 0f32;
            for m in 0..3 {
                for n in 36..=96 {
                    o.note(m, n, true)
                }
            }
            assert_eq!(o.held.map(u64::count_ones), [61, 61, 25]);
            for mode in 0..6 {
                p.set(SCANNER, mode);
                p.set(SWELL_VIB, 1);
                p.set(GREAT_VIB, 1);
                p.set(UPPER, mode + 1);
                o.configure(p);
                for _ in 0..2400 {
                    let [l, r] = o.sample();
                    assert!(l.abs() <= 1. && r.abs() <= 1.);
                    peak = peak.max(l.abs());
                    side = side.max((l - r).abs());
                }
            }
            assert!(peak > 0.1 && side > 0.01);
            o.clear();
            for _ in 0..4096 {
                assert_eq!(o.sample(), [0.; 2])
            }
        }
    }
}
