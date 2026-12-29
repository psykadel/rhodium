//! A shared synchronous tonewheel generator, two manuals, pedal clavier,
//! scanner, percussion bus and a two-speed rotating speaker. No samples,
//! locks or allocation on the note or render paths.
mod amplifier;
mod console;
mod contacts;
mod filter;
mod generator;
mod leslie;
mod motor;
mod percussion;
mod scanner;
use crate::studio::{Ambience, Room};
use crate::{HIGH, LOW};
use amplifier::Amplifier;
pub use console::*;
use contacts::Contacts;
use generator::Generator;
pub use generator::{frequency, pickup, wheel, TEETH, WHEELS};
use leslie::Leslie;
use motor::Motor;
pub use motor::CAPTURE_SPEED;
use percussion::Percussion;
use scanner::Scanner;
pub use scanner::SCANNER_HZ;
use std::f32::consts::TAU;

const TABLE: usize = 4096;
type Table = [f32; TABLE + 1];
fn sine_table() -> Box<Table> {
    Box::new(std::array::from_fn(|i| {
        (i as f32 * TAU / TABLE as f32).sin()
    }))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// MIDI keys held on each part, with bit zero at A0.
    pub held: [u128; 3],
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
    held: [u128; 3],
    last: (usize, u8),
    table: Box<Table>,
    generator: Generator,
    contacts: Contacts,
    percussion: Percussion,
    amplifier: Amplifier,
    motor: Motor,
    scanner: Scanner,
    cabinet: Leslie,
    room: Ambience,
    traces: [[f32; 32]; 2],
    scope_index: usize,
    scope_clock: f32,
    scope_rate: f32,
}
// About two cycles across the X-ray trace. A fixed 8 kHz scope aliases
// the top C and barely sees any motion in the bottom octave.
fn scope_rate(manual: usize, note: u8, rate: f32) -> f32 {
    (18. * frequency(wheel(manual, note, 2)))
        .max(800.)
        .min(rate)
}
fn room_level(panel: Panel) -> u16 {
    ((panel[ROOM] as u32 * 1000 + 63) / 127) as u16
}
impl Organ {
    pub fn new(rate: f64) -> Self {
        Self::with_panel(rate, Panel::default())
    }
    /// A console restored with RUN off has already stopped. Opening
    /// an audio device should not replay its shutdown.
    pub fn with_panel(rate: f64, panel: Panel) -> Self {
        let rate = rate as f32;
        let table = sine_table();
        let mut room = Ambience::new(rate as f64);
        room.set(Room::Recital, room_level(panel));
        Self {
            room,
            rate,
            panel,
            held: [0; 3],
            last: (0, 60),
            generator: Generator::new(rate, &table),
            table,
            contacts: Contacts::new(rate, panel),
            percussion: Percussion::new(rate),
            amplifier: Amplifier::new(rate, panel),
            motor: Motor::new(rate, panel[RUN] != 0),
            scanner: Scanner::new(rate, panel[SCANNER]),
            cabinet: Leslie::new(rate),
            traces: [[0.; 32]; 2],
            scope_index: 0,
            scope_clock: 0.,
            scope_rate: scope_rate(0, 60, rate),
        }
    }
    pub fn motion(&self) -> Motion {
        Motion {
            held: self.held,
            last: self.last,
            rotors: self.cabinet.position(),
            shaft: self.motor.shaft(),
            scanner: self.scanner.position(),
            speed: self.motor.speed(),
            percussion: self
                .percussion
                .level(self.panel.percussion() && self.held[0] != 0),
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
        if !self.panel.percussion()
            && p.percussion()
            && (self.held[0] != 0 || self.contacts.triggered())
        {
            self.percussion.inhibit();
        }
        self.amplifier.configure(p);
        self.scanner.select(p[SCANNER]);
        self.panel = p;
        if rewire {
            self.contacts.register(p);
        }
    }
    pub fn clear(&mut self) {
        self.held = [0; 3];
        self.contacts.clear();
        self.percussion.clear();
        self.scanner.clear();
        self.cabinet.clear();
        self.room.reset();
        self.amplifier.clear();
        self.traces = [[0.; 32]; 2];
    }
    pub fn note(&mut self, m: usize, n: u8, down: bool) {
        self.key(m, n, if down { 84. / 127. } else { 0. }, 0.);
    }
    /// A normalized note-on velocity or zero to release. Release speed
    /// is centered on MIDI 64, matching the input decoder's articulation.
    pub fn key(&mut self, m: usize, n: u8, velocity: f32, release: f32) {
        let down = velocity > 0.;
        if m >= 3 || !(LOW..=HIGH).contains(&n) {
            return;
        }
        let bit = 1u128 << (n - LOW);
        if (self.held[m] & bit != 0) == down {
            return;
        }
        if down {
            self.held[m] |= bit;
            self.last = (m, n);
        } else {
            self.held[m] &= !bit;
            if self.last == (m, n) {
                if let Some(k) = self.held.iter().position(|&h| h != 0) {
                    self.last = (k, LOW + self.held[k].ilog2() as u8);
                }
            }
        }
        self.scope_rate = scope_rate(self.last.0, self.last.1, self.rate);
        let speed = if down { velocity } else { 0.5 * (1. + release) };
        self.contacts.key(m, n, down, speed.clamp(0., 1.));
    }
    pub fn sample(&mut self) -> [f32; 2] {
        let speed = self.motor.advance(&self.panel);
        self.generator.advance(speed);
        let buses = self.contacts.mix(&self.generator, &self.table, speed);
        let perc = self.percussion.sample(
            buses[2],
            &self.panel,
            self.contacts.triggered(),
            self.held[0] != 0,
        );
        let signal = buses[0] + self.scanner.sample(buses[1], speed) + perc;
        self.scope_clock += self.scope_rate;
        if self.scope_clock >= self.rate {
            self.scope_clock -= self.rate;
            let pick = wheel(self.last.0, self.last.1, 2);
            self.traces[0][self.scope_index] = self.generator.voltage(pick, &self.table) * speed;
            self.traces[1][self.scope_index] = signal;
            self.scope_index = (self.scope_index + 1) & 31;
        }
        let feeds = self.amplifier.sample(signal, self.motor.supply());
        let output = self.cabinet.sample(feeds, &self.panel);
        // Match levels before the safety knee. On a full registration
        // the line voltage can exceed unity while the actual output has
        // ample headroom. Clipping that voltage adds spurious harmonics.
        let trim = self.cabinet.output_trim();
        self.room.process(output).map(|v| {
            let x = trim * v;
            let excess = x.abs() - 0.9;
            if excess > 0. {
                (0.9 + excess / (1. + 10. * excess)).copysign(x)
            } else {
                x
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::generator::SOURCES;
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
        for _ in 0..192 {
            o.sample();
        }
        o.note(0, 64, true);
        // New springs use the destination setting immediately while the
        // earlier chord is still fading across banks.
        assert!(o.contacts.changing());
        assert!(o.motion().percussion > 0.99);
        for _ in 0..200 {
            o.sample();
        }
        assert_eq!(o.contacts.gain(wheel(0, 64, 4))[2], 1.);
    }
    #[test]
    fn scope_covers_at_least_one_cycle_even_on_the_dividers() {
        for rate in [32_000., 44_100., 48_000., 96_000., 192_000.] {
            for n in LOW..=HIGH {
                let clock = scope_rate(0, n, rate);
                let cycles = 31. * frequency(wheel(0, n, 2)) / clock;
                assert!(clock <= rate && (1.0..4.1).contains(&cycles));
            }
        }
    }

    #[test]
    fn octave_foldback_and_shared_pitch() {
        assert_eq!(frequency(wheel(0, 69, 2)), 440.);
        assert_eq!(wheel(0, 36, 0), wheel(1, 36, 2));
        assert_eq!(wheel(2, 36, 0), 0);
        assert_eq!(wheel(0, 96, 8), wheel(0, 84, 8));
        for m in 0..3 {
            for k in LOW..=HIGH {
                let cents =
                    1200. * (frequency(wheel(m, k, 2)) / 440.).log2() - 100. * (f32::from(k) - 69.);
                assert!(
                    cents.abs() < 2.5,
                    "8′ on part {m} note {k} is off by {cents} cents"
                );
                for j in 0..9 {
                    assert!(wheel(m, k, j) < SOURCES)
                }
            }
        }
        for i in 0..WHEELS {
            let cents = 1200. * (frequency(i) / 440.).log2() - 100. * (i as f32 - 45.);
            assert!(cents.abs() < 2.5, "{i} {cents}")
        }
    }
    #[test]
    fn every_piano_key_sounds_and_releases_on_each_part() {
        for panel in [Panel::dry(), Panel::lush()] {
            let mut o = Organ::new(48000.);
            o.configure(panel);
            for m in 0..3 {
                o.note(m, LOW - 1, true);
                o.note(m, HIGH + 1, true);
                assert_eq!(o.held, [0; 3]);
                for n in LOW..=HIGH {
                    o.clear();
                    o.note(m, n, true);
                    assert_eq!(o.held[m], 1u128 << (n - LOW));
                    let mut peak = 0f32;
                    for _ in 0..2048 {
                        for v in o.sample() {
                            assert!(v.is_finite());
                            peak = peak.max(v.abs());
                        }
                    }
                    assert!(peak > 0.001, "Silent part {m}, note {n}, peak {peak}");
                    o.note(m, n, false);
                    assert_eq!(o.held, [0; 3]);
                    for _ in 0..256 {
                        o.sample();
                    }
                    assert!(o.contacts.idle());
                }
            }
        }
    }

    #[test]
    fn reverse_keys_cancel_and_switch_banks() {
        let mut p = Panel::default();
        assert_eq!(p.fixed_voice(2), None);
        for m in 0..2 {
            p.set(UPPER + m, 0);
            assert_eq!(p.bars(m), [0; 9]);
            assert_eq!(p.fixed_voice(m), Some("Cancel"));
            for v in 1..=11 {
                p.set(UPPER + m, v);
                assert_eq!(p.fixed_voice(m).is_some(), v < 10);
                assert!(p.bars(m).iter().all(|x| *x <= 8));
                assert!(p.bars(m).iter().any(|x| *x > 0))
            }
            // The same reverse key selects different wiring on each manual.
            p.set(UPPER + m, 3);
            assert_eq!(p.fixed_voice(m), Some(["French Horn", "Clarinet"][m]));
            let board = p.bars(m);
            p.set(bank(m, false) + 2, 4);
            p.set(bank(m, true) + 2, 6);
            assert_eq!(p.bars(m), board);
            p.set(UPPER + m, 11);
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
        assert_eq!(o.motion().percussion, 0.);
        o.note(0, 60, true);
        for _ in 0..4800 {
            o.sample();
        }
        let level = o.motion().percussion;
        assert!(level > 0. && level < 0.8);
        o.note(0, 67, true);
        o.note(0, 60, false);
        o.note(0, 70, true);
        assert_eq!(o.motion().percussion, level);
        o.note(0, 70, false);
        o.note(0, 67, false);
        assert_eq!(o.motion().percussion, 0.);
        o.note(0, 64, true);
        // With no time between notes the capacitor cannot have recharged.
        assert_eq!(o.motion().percussion, level);
        o.note(0, 64, false);
        for _ in 0..14400 {
            o.sample();
        }
        o.note(0, 64, true);
        assert_eq!(o.motion().percussion, 1.);
        for _ in 0..200 {
            o.sample();
        }
        assert_eq!(o.contacts.gain(wheel(0, 64, 4))[2], 1.);
        p.set(THIRD, 0);
        o.configure(p);
        assert_eq!(o.contacts.gain(wheel(0, 64, 3))[2], 1.);
        p.set(PERC, 0);
        o.configure(p);
        assert_eq!(p.bars(0)[8], 8);
        assert_eq!(o.motion().percussion, 0.);
    }
    #[test]
    fn the_borrowed_harmonic_joins_after_the_scanner() {
        // No drawbars on the upper manual. The borrowed second and third
        // harmonics must still sound, unaffected by Swell Vibrato.
        let mut p = Panel::dry();
        p.set(PERC, 1);
        p.set(FAST_DECAY, 1);
        for bar in 0..9 {
            p.set(bank(0, true) + bar, 0);
        }
        for third in [0, 1] {
            p.set(THIRD, third);
            let mut plain = Organ::new(48000.);
            let mut scanned = Organ::new(48000.);
            plain.configure(p);
            let mut q = p;
            q.set(SWELL_VIB, 1);
            scanned.configure(q);
            for o in [&mut plain, &mut scanned] {
                o.note(0, 48, true);
            }
            let mut peak = 0_f32;
            for _ in 0..7200 {
                let line = plain.sample();
                assert_eq!(scanned.sample(), line);
                peak = peak.max(line[0].abs());
            }
            assert!(peak > 0.005);
            for tap in [0, 1] {
                let i = wheel(0, 48, 3 + tap);
                let keyed = if tap == usize::from(third) { 1. } else { 0. };
                assert_eq!(scanned.contacts.gain(i), [0., 0., keyed]);
            }
        }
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
    fn a_brief_run_interruption_bends_a_held_tone_and_resynchronizes() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut p = Panel::dry();
            p.set(9, 0);
            p.set(10, 0);
            let mut o = Organ::with_panel(rate as f64, p);
            o.note(0, 69, true);
            for _ in 0..rate / 10 {
                o.sample();
            }
            p.set(RUN, 0);
            o.configure(p);
            for _ in 0..rate / 4 {
                o.sample();
            }
            assert!((0.92..0.95).contains(&o.motion().speed));
            let mut last = o.sample()[0];
            let mut cycles = 0;
            for _ in 0..rate / 10 {
                let y = o.sample()[0];
                cycles += usize::from(last < 0. && y >= 0.);
                last = y;
            }
            assert!(
                (39..=42).contains(&cycles),
                "coasting A4 at {rate} Hz: {cycles} cycles"
            );
            p.set(RUN, 1);
            o.configure(p);
            for _ in 0..rate {
                o.sample();
            }
            assert_eq!(o.motion().speed, 1.);
            assert_ne!(o.motion().held[0], 0);
        }
    }

    #[test]
    fn restoring_a_stopped_console_does_not_replay_the_shutdown() {
        let mut p = Panel::dry();
        p.set(RUN, 0);
        let mut o = Organ::with_panel(48000., p);
        assert_eq!(o.motion().speed, 0.);
        o.note(0, 48, true);
        p.set(RUN, 1);
        o.configure(p);
        for _ in 0..4800 {
            assert_eq!(o.sample(), [0.; 2]);
        }
        assert_eq!(o.motion().traces, [[0.; 32]; 2]);
        p.set(START, 1);
        o.configure(p);
        let peak = (0..24000).map(|_| o.sample()[0].abs()).fold(0., f32::max);
        assert!(peak > 0.0001 && o.motion().speed > 0.);
    }

    #[test]
    fn start_motor_can_recapture_a_stopped_generator() {
        let mut o = Organ::new(32000.);
        o.note(0, 60, true);
        let mut p = Panel::default();
        p.set(RUN, 0);
        o.configure(p);
        for _ in 0..160000 {
            o.sample();
        }
        assert_eq!(o.motion().speed, 0.);
        assert_eq!(o.motion().traces, [[0.; 32]; 2]);
        p.set(RUN, 1);
        o.configure(p);
        for _ in 0..100 {
            o.sample();
        }
        assert_eq!(o.motion().speed, 0.);
        p.set(START, 1);
        o.configure(p);
        for _ in 0..160000 {
            o.sample();
        }
        assert_eq!(o.motion().speed, 1.);
    }
    #[test]
    fn play_change_stops_and_panic_at_device_rates() {
        for hz in [32000., 44100., 48000., 96000., 192000.] {
            let mut o = Organ::new(hz);
            let mut p = Panel::default();
            let mut peak = 0f32;
            let mut side = 0f32;
            for m in 0..3 {
                for n in LOW..=HIGH {
                    o.note(m, n, true)
                }
            }
            assert_eq!(o.held.map(u128::count_ones), [88; 3]);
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
