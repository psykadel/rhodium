//! The key click is the sound of joining moving pickup voltages to busbars.
//! A slow press spreads the nine contacts out in time. Neither key velocity
//! nor the rebound of a contact changes the level of a held note.
use super::filter::Shunt;
use super::generator::{Generator, SOURCES};
use super::{wheel, Panel, GREAT_VIB, SOFT, SWELL_VIB, THIRD};
use crate::{KEYS, LOW};

type Buses = [f32; 3]; // straight, scanner, percussion
type Stops = [[Tap; 9]; 3];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Tap {
    gains: [f64; 3],
    load: f64,
}

impl Tap {
    const OPEN: Self = Self {
        gains: [0.; 3],
        load: 0.,
    };
    fn blend(self, next: Self, t: f32) -> Self {
        let t = f64::from(t);
        Self {
            gains: std::array::from_fn(|i| self.gains[i] + t * (next.gains[i] - self.gains[i])),
            load: self.load + t * (next.load - self.load),
        }
    }
    fn voltage(self) -> Buses {
        let scale = 1. / (1. + self.load);
        self.gains.map(|g| (g * scale) as f32)
    }
    fn change(&mut self, tap: Tap, delta: f32) {
        let delta = f64::from(delta);
        for (dst, src) in self.gains.iter_mut().zip(tap.gains) {
            *dst += src * delta;
        }
        self.load += tap.load * delta;
    }
}

fn registration(p: Panel) -> Stops {
    // Matching transformer turns, referenced to the full 64-turn tap.
    // The early tap ratios approximate the lowest three B-3 positions.
    const TURNS: [u8; 9] = [0, 6, 8, 11, 16, 22, 32, 45, 64];
    std::array::from_fn(|m| {
        let stops = p.bars(m);
        let bus = p[if m == 0 { SWELL_VIB } else { GREAT_VIB }] as usize;
        let percussion = m == 0 && p.percussion();
        let trim = if m == 2 {
            87. / 64.
        } else if percussion && p[SOFT] == 0 {
            // R1 reduces the sustained upper manual on Normal. The tap
            // ratio here approximates a 4.3 dB cut.
            39. / 64.
        } else {
            1.
        };
        std::array::from_fn(|i| {
            let mut gains = [0.; 3];
            let turns = f64::from(TURNS[stops[i] as usize]) / 64.;
            gains[bus] = trim * turns;
            if percussion && i == 3 + p[THIRD] as usize {
                gains[2] = 1.;
            }
            // A resistance wire isolates each tap from other contacts on
            // the same pole. Model the reflected load as proportional to
            // squared turns. Compensate the single-tap divider here so a
            // drawbar on its own keeps its calibrated steps.
            // Estimate the full-tap source-to-wire resistance ratio at 1:8.
            let draw = turns.max(gains[2]);
            let load = draw * draw / 8.;
            Tap {
                gains: gains.map(|g| g * (1. + load)),
                load,
            }
        })
    })
}

const REST: u16 = u16::MAX;
const CLOSED: u8 = 16;
const SPRINGS: usize = 3 * KEYS * 9;
const _: () = assert!(SPRINGS < REST as usize);

// Fixed at assembly. A note, its rebounds and a mid-phrase change of
// registration all go to the same terminal. Only pedal wires 0 and 2
// are connected, but reserve the same nine slots for each key.
#[derive(Clone, Copy)]
struct Wire {
    manual: u8,
    key: u8,
    bar: u8,
    terminal: u8,
    height: f32,
}

impl Wire {
    fn new(id: usize) -> Self {
        let m = id / (9 * KEYS);
        let k = id / 9 % KEYS;
        let bar = id % 9;
        const HEIGHTS: [f32; 9] = [0.21, 0.55, 0.04, 0.33, 0.45, 0.80, 0.95, 0.69, 0.60];
        let offset = ((k * (bar * 2 + 9) + bar * 7 + m * 11) % 29) as f32 / 28. - 0.5;
        Self {
            manual: m as u8,
            key: k as u8,
            bar: bar as u8,
            terminal: wheel(m, LOW + k as u8, bar) as u8,
            // Keep some travel on either side of the first and last
            // contacts, even for a key pressed at full speed.
            height: (HEIGHTS[bar] + offset * 0.16).clamp(0.03, 0.97),
        }
    }
}

// A change in conductance. Keep the fraction of a sample as well as
// the number of whole samples until the next change.
#[derive(Clone, Copy, Default)]
struct Edge {
    wait: u16,
    fraction: u8,
    value: u8,
}

// One pending motion per spring. A reversal unlinks it before the new
// motion starts at the current conductance. All links are array indices.
struct Spring {
    wire: Wire,
    due: u16,
    prev: u16,
    next: u16,
    value: u8,
    edges: [Edge; 3],
}
impl Spring {
    fn open(wire: Wire) -> Self {
        Self {
            wire,
            due: REST,
            prev: REST,
            next: REST,
            value: 0,
            edges: [Edge::default(); 3],
        }
    }

    fn travel(
        &mut self,
        down: bool,
        speed: f32,
        variation: f32,
        rate: f32,
        spread: f32,
    ) -> Option<usize> {
        let end = if down { CLOSED } else { 0 };
        if self.value == end {
            self.due = REST;
            return None;
        }
        // The first touch can pull away again before the gold wire
        // settles. Opening it gives a lighter, shorter return click.
        let first = if down {
            0.53 + 0.45 * speed
        } else {
            0.43 + 0.31 * speed
        };
        let rebound = if down {
            0.33 + 0.58 * variation
        } else {
            0.56 + 0.34 * variation
        };
        let position = |x: f32| {
            (f32::from(self.value) + x * (f32::from(end) - f32::from(self.value))).round() as u8
        };
        let values = [position(first), position(rebound), end];
        let interval = rate * (0.00007 + 0.00013 * variation) * (1.18 - 0.56 * speed);

        // The generator advances to the first sample before mixing.
        // Center a one-sample window on each voltage reading and keep
        // the portion of the window preceding each make or break.
        let height = self.wire.height;
        let travel = if down { height } else { 1. - height };
        let start = spread * travel - 0.5;
        let times = [start, start + interval, start + 2.65 * interval];
        let slot = times.map(|t| t as u16);
        // Even the shortest rebound takes 43.4 µs, over one sample at
        // 32 kHz. Round the absolute times only once to avoid drift.
        debug_assert!(start >= 0. && slot[0] < slot[1] && slot[1] < slot[2]);
        let waits = [slot[1] - slot[0], slot[2] - slot[1], 0];
        self.edges = std::array::from_fn(|i| Edge {
            wait: waits[i],
            fraction: ((times[i] - f32::from(slot[i])) * 256.) as u8,
            value: values[i],
        });
        Some(usize::from(slot[0]))
    }

    fn step(&mut self, mask: usize) -> (f32, f32) {
        let edge = self.edges[0];
        let delta = f32::from(edge.value) - f32::from(self.value);
        self.value = edge.value;
        self.edges.rotate_left(1);
        self.due = if edge.wait == 0 {
            REST
        } else {
            ((self.due as usize + edge.wait as usize) & mask) as u16
        };
        (
            delta / f32::from(CLOSED),
            (f32::from(edge.fraction) + 0.5) / 256.,
        )
    }
}

pub(super) struct Contacts {
    rate: f32,
    stops: Stops,
    springs: Box<[Spring]>,
    // A circular schedule. Each slot points at the first spring due
    // on that sample. Rebounds are always less than one revolution away.
    due: Box<[u16]>,
    clock: usize,
    triggers: u128,
    sequence: u32,
    // Only a registration change needs the previous tap of each wire.
    before: Box<[Tap]>,
    target: [Tap; SOURCES],
    previous: [Tap; SOURCES],
    remaining: usize,
    fade: usize,
    // Keep the settled gains beside their indices for the audio loop.
    active: [(u8, Buses); SOURCES],
    count: usize,
    carry: Buses,
    shunts: [Shunt; 3],
}

fn add(dst: &mut Buses, src: Buses, delta: f32) {
    for (x, y) in dst.iter_mut().zip(src) {
        *x += delta * y;
    }
}
impl Contacts {
    pub fn new(rate: f32, panel: Panel) -> Self {
        let size = ((rate * 0.006).ceil() as usize).next_power_of_two();
        Self {
            rate,
            stops: registration(panel),
            before: vec![Tap::OPEN; SPRINGS].into_boxed_slice(),
            springs: (0..SPRINGS).map(|i| Spring::open(Wire::new(i))).collect(),
            due: vec![REST; size].into_boxed_slice(),
            clock: 0,
            triggers: 0,
            sequence: 0,
            target: [Tap::OPEN; SOURCES],
            previous: [Tap::OPEN; SOURCES],
            remaining: 0,
            fade: (rate * 0.012).round() as usize,
            count: 0,
            active: [(0, [0.; 3]); SOURCES],
            carry: [0.; 3],
            shunts: [Shunt::new(rate, 7400.); 3],
        }
    }
    #[cfg(test)]
    pub fn gain(&self, i: usize) -> Buses {
        self.target[i].voltage()
    }
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.count == 0 && self.target.iter().all(|v| *v == Tap::OPEN)
    }
    pub fn clear(&mut self) {
        for s in &mut self.springs {
            *s = Spring::open(s.wire);
        }
        self.due.fill(REST);
        self.triggers = 0;
        self.target.fill(Tap::OPEN);
        self.remaining = 0;
        self.count = 0;
        self.carry = [0.; 3];
        for f in &mut self.shunts {
            f.clear();
        }
    }
    /// The 1′ wire is still keyed when its drawbar is silent. Percussion
    /// borrows those contacts for the common control circuit.
    pub fn triggered(&self) -> bool {
        self.triggers != 0
    }
    #[cfg(test)]
    pub fn changing(&self) -> bool {
        self.remaining != 0
    }
    fn progress(&self) -> f32 {
        1. - self.remaining as f32 / self.fade as f32
    }

    pub fn register(&mut self, p: Panel) {
        let stops = registration(p);
        if self.stops == stops {
            return;
        }
        // Crossfade only contacts already conducting. Recalling another
        // bank part-way through starts from its current intermediate mix.
        let t = self.progress();
        self.previous.fill(Tap::OPEN);
        self.target.fill(Tap::OPEN);
        self.remaining = 0;
        for (spring, before) in self.springs.iter().zip(&mut self.before) {
            if spring.value == 0 {
                continue;
            }
            let w = spring.wire;
            let m = usize::from(w.manual);
            let bar = usize::from(w.bar);
            let gain = f32::from(spring.value) / f32::from(CLOSED);
            let i = usize::from(w.terminal);
            *before = if t == 1. {
                self.stops[m][bar]
            } else {
                before.blend(self.stops[m][bar], t)
            };
            self.previous[i].change(*before, gain);
            self.target[i].change(stops[m][bar], gain);
            self.remaining = self.fade;
        }
        self.stops = stops;
        self.index();
    }

    fn enqueue(&mut self, id: usize, slot: u16) {
        let next = std::mem::replace(&mut self.due[usize::from(slot)], id as u16);
        if next != REST {
            self.springs[usize::from(next)].prev = id as u16;
        }
        let s = &mut self.springs[id];
        s.prev = REST;
        s.next = next;
        s.due = slot;
    }

    fn unlink(&mut self, id: usize) {
        let Spring {
            prev, next, due, ..
        } = self.springs[id];
        if prev == REST {
            self.due[usize::from(due)] = next;
        } else {
            self.springs[usize::from(prev)].next = next;
        }
        if next != REST {
            self.springs[usize::from(next)].prev = prev;
        }
    }

    pub fn key(&mut self, m: usize, n: u8, down: bool, speed: f32) {
        let first = (m * KEYS + usize::from(n - LOW)) * 9;
        let mask = self.due.len() - 1;
        let spread = self.rate * (0.00054 + 0.003 * (1. - speed) * (1. - speed));
        for bar in 0..9 {
            if m == 2 && bar != 0 && bar != 2 {
                continue;
            }
            let id = first + bar;
            if self.springs[id].due != REST {
                self.unlink(id);
            }
            let spring = &mut self.springs[id];
            // Contact height stays fixed. The elastic rebound varies.
            self.sequence = self.sequence.wrapping_mul(1664525).wrapping_add(1013904223);
            let variation = (self.sequence >> 16) as f32 / 65536.;
            if let Some(delay) = spring.travel(down, speed, variation, self.rate, spread) {
                let slot = (self.clock + delay) & mask;
                self.enqueue(id, slot as u16);
            }
        }
    }

    fn loaded_gain(&self, i: usize) -> Buses {
        if self.remaining == 0 {
            self.target[i].voltage()
        } else {
            self.previous[i]
                .blend(self.target[i], self.progress())
                .voltage()
        }
    }

    fn advance(&mut self, correction: &mut Buses, read: impl Fn(usize) -> f32) {
        let mask = self.due.len() - 1;
        let mut head = std::mem::replace(&mut self.due[self.clock], REST);
        let mut dirty = false;
        while head != REST {
            let id = usize::from(head);
            let spring = &mut self.springs[id];
            head = spring.next;
            let wire = spring.wire;
            let new = spring.value == 0;
            let (delta, fraction) = spring.step(mask);
            let open = spring.value == 0;
            let slot = spring.due;
            if slot != REST {
                self.enqueue(id, slot);
            }
            if delta == 0. {
                continue;
            }
            let m = usize::from(wire.manual);
            let bar = usize::from(wire.bar);
            let k = wire.key;
            if m == 0 && bar == 8 {
                if open {
                    self.triggers &= !(1 << k);
                } else {
                    self.triggers |= 1 << k;
                }
            }
            let gains = self.stops[m][bar];
            if gains.load == 0. && self.remaining == 0 {
                continue;
            }
            let i = usize::from(wire.terminal);
            let before = self.loaded_gain(i);
            if self.remaining > 0 {
                if new {
                    self.before[id] = gains;
                }
                self.previous[i].change(self.before[id], delta);
            }
            // Turns, trim and contact positions all use power-of-two
            // denominators, so repeated makes and breaks cancel exactly.
            self.target[i].change(gains, delta);

            // The new tap applies to the full sample in sum(). Restore
            // the old voltage for the fraction before the contact moved.
            // Shift a little of the step to the next sample to preserve
            // the click's treble. The weight f(1-f)/4 vanishes at both
            // ends and averages 1/24, the leading coefficient of the
            // aperture loss. The two corrections sum to zero.
            let after = self.loaded_gain(i);
            let change = std::array::from_fn(|k| before[k] - after[k]);
            let y = read(i);
            let next = 0.25 * fraction * (1. - fraction);
            add(correction, change, y * (fraction + next));
            add(&mut self.carry, change, -y * next);
            dirty = true;
        }

        if dirty {
            self.index();
        }
    }

    // Called once after all the changes on a sample, including bounces
    // that affect the load of a terminal already in use by another key.
    fn index(&mut self) {
        self.count = 0;
        for i in 0..SOURCES {
            if self.target[i].load > 0. || self.remaining > 0 && self.previous[i].load > 0. {
                self.active[self.count] = (i as u8, self.target[i].voltage());
                self.count += 1;
            }
        }
    }

    #[inline]
    fn sum(
        &self,
        generator: &Generator,
        table: &super::Table,
        gains: impl Fn(usize, Buses) -> Buses,
    ) -> Buses {
        let mut buses = [0.; 3];
        for &(id, w) in &self.active[..self.count] {
            let i = usize::from(id);
            let y = generator.voltage(i, table);
            add(&mut buses, gains(i, w), y);
        }
        buses
    }

    fn frame(&mut self, read: impl Fn(usize) -> f32) -> Buses {
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.index();
            }
        }
        let mut correction = std::mem::take(&mut self.carry);
        if self.due[self.clock] != REST {
            self.advance(&mut correction, read);
        }
        self.clock = (self.clock + 1) & (self.due.len() - 1);
        correction
    }

    #[cfg(test)]
    fn tick(&mut self) {
        self.frame(|_| 0.);
    }

    pub fn mix(&mut self, generator: &Generator, table: &super::Table, speed: f32) -> Buses {
        let correction = self.frame(|i| generator.voltage(i, table));
        let mut buses = if self.remaining == 0 {
            self.sum(generator, table, |_, w| w)
        } else {
            let t = self.progress();
            self.sum(generator, table, |i, _| {
                self.previous[i].blend(self.target[i], t).voltage()
            })
        };
        for i in 0..3 {
            buses[i] += correction[i];
        }
        // The finite bandwidth of the bus and transformer rounds the
        // edges. Nothing oscillates or hisses independently of the wheels.
        // The induced voltage is proportional to shaft speed. Applying
        // it here also brings the scope and both effect sends to zero
        // when a stationary tooth sits under a pickup.
        std::array::from_fn(|i| self.shunts[i].low(speed * buses[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::{PERC, UPPER};

    #[test]
    fn every_stop_reaches_the_expected_pitch_and_transformer_tap() {
        use crate::organ::{bank, frequency};
        fn strike(c: &mut Contacts, m: usize, key: u8, down: bool) {
            c.key(m, key, down, 1.);
            for _ in 0..64 {
                c.tick();
            }
        }

        // Measure the terminal that actually conducts, independently of
        // the generator's wiring map. Intervals are relative to the key.
        let manual = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
        let ranks = [
            (0, bank(0, true), manual.as_slice()),
            (1, bank(1, false), &manual),
            (2, 18, &[-12, 0]),
        ];
        let taps = [6., 8., 11., 16., 22., 32., 45., 64.];
        let mut p = Panel::dry();
        for i in 0..UPPER {
            p.set(i, 0);
        }
        for (m, start, intervals) in ranks {
            let trim = if m == 2 { 87. / 64. } else { 1. };
            for (bar, interval) in intervals.iter().enumerate() {
                for (tap, turns) in taps.iter().enumerate() {
                    p.set(start + bar, tap as u8 + 1);
                    let mut c = Contacts::new(48000., p);
                    for key in LOW..=crate::HIGH {
                        strike(&mut c, m, key, true);
                        assert_eq!(c.count, 1);
                        let (terminal, gains) = c.active[0];
                        assert_eq!(gains, [trim * turns / 64., 0., 0.]);
                        let hz = frequency(usize::from(terminal));
                        let midi = 69. + 12. * (hz / 440.).log2();
                        let mut expected = i16::from(key) + interval;
                        if m != 2 && bar == 0 && key < 48 {
                            expected += 12;
                        }
                        while expected > 114 {
                            expected -= 12;
                        }
                        assert!(
                            (midi - f32::from(expected)).abs() < 0.025,
                            "part {m}, bar {bar}, key {key}: {hz} Hz vs MIDI {expected}"
                        );
                        strike(&mut c, m, key, false);
                        assert!(c.idle());
                    }
                }
                p.set(start + bar, 0);
            }
        }
    }

    #[test]
    fn the_shared_pole_remains_monotone_when_drawbars_fold_back() {
        // The two low C contacts coincide. So do 8′, 4′, 2′ and 1′
        // at the top of the extended keyboard. Pull the final stop
        // through every position, including the first, weakest tap.
        for (key, bars) in [(36, &[0, 2][..]), (108, &[2, 3, 5, 8][..])] {
            let pitch = wheel(0, key, 2);
            let mut last = 0.;
            for amount in 0..=8 {
                let mut p = Panel::dry();
                for b in 0..9 {
                    p.set(9 + b, 0);
                }
                for &bar in bars {
                    assert_eq!(wheel(0, key, bar), pitch);
                    p.set(9 + bar, 8);
                }
                p.set(9 + bars[bars.len() - 1], amount);
                let mut c = Contacts::new(48000., p);
                c.key(0, key, true, 0.67);
                for _ in 0..244 {
                    c.tick();
                }
                let current = c.gain(pitch)[0];
                assert!(current > last);
                last = current;
            }
            assert!(last < bars.len() as f32);
        }
    }

    #[test]
    fn a_single_tap_preserves_its_turn_ratio_and_another_manual_shares_the_load() {
        let mut p = Panel::dry();
        p.set(9, 0);
        p.set(10, 0);
        p.set(23, 0);
        p.set(GREAT_VIB, 1);
        let mut c = Contacts::new(48000., p);
        let pitch = wheel(0, 60, 2);
        c.key(0, 60, true, 0.53);
        for _ in 0..240 {
            c.tick();
        }
        assert_eq!(c.gain(pitch), [1., 0., 0.]);
        c.key(1, 60, true, 0.32);
        for _ in 0..240 {
            c.tick();
        }
        let [plain, vibrato, _] = c.gain(pitch);
        assert_eq!(plain, vibrato);
        assert!((0.8..0.98).contains(&plain));
        c.key(0, 60, false, 0.71);
        for _ in 0..240 {
            c.tick();
        }
        assert_eq!(c.gain(pitch), [0., 1., 0.]);
        p.set(22, 6);
        c.register(p);
        for _ in 0..600 {
            c.tick();
        }
        assert_eq!(c.gain(pitch), [0., 0.5, 0.]);
    }

    #[test]
    fn opening_and_closing_keep_their_time_between_samples() {
        // Feed a constant voltage to one 8′ stop. Integrate the missing
        // area on make and the remaining area on break, including both
        // rebounds. This measures the edge time between device samples.
        let measure = |rate: usize| {
            let mut p = Panel::dry();
            p.set(9, 0);
            p.set(10, 0);
            let mut c = Contacts::new(rate as f32, p);
            let mut times = Vec::new();
            for key in LOW..=crate::HIGH {
                let terminal = wheel(0, key, 2);
                for speed in [0., 0.37, 0.82, 1.] {
                    for down in [true, false] {
                        c.key(0, key, down, speed);
                        // The first window begins half a sample after the event.
                        let mut area = 0.5_f64;
                        for _ in 0..rate / 200 {
                            let edge = c.frame(|i| {
                                assert_eq!(i, terminal);
                                1.
                            });
                            let gain = f64::from(c.gain(terminal)[0] + edge[0]);
                            area += if down { 1. - gain } else { gain };
                        }
                        assert_eq!(c.gain(terminal)[0], if down { 1. } else { 0. });
                        assert_eq!(c.carry, [0.; 3]);
                        times.push(area * 1e6 / rate as f64);
                    }
                }
                assert!(c.idle() && !c.triggered());
            }
            times
        };
        let reference = measure(192000);
        for rate in [32000, 44100, 48000, 96000] {
            for (time, expected) in measure(rate).iter().zip(&reference) {
                assert!(
                    (time - expected).abs() < 0.25,
                    "{rate} Hz, {time} vs {expected} µs"
                );
            }
        }
    }

    #[test]
    fn stroke_speed_moves_edges_without_changing_the_registration() {
        let mut panel = Panel::dry();
        for i in 9..18 {
            panel.set(i, 8);
        }
        let mut slow = Contacts::new(48000., panel);
        let mut fast = Contacts::new(48000., panel);
        let leaves = |c: &Contacts| -> [u8; 9] {
            std::array::from_fn(|bar| c.springs[usize::from(60 - LOW) * 9 + bar].value)
        };
        slow.key(0, 60, true, 0.12);
        fast.key(0, 60, true, 1.);
        let mut difference = 0;
        for _ in 0..256 {
            slow.tick();
            fast.tick();
            if leaves(&slow) != leaves(&fast) {
                difference += 1;
            }
        }
        assert!(difference > 70);
        assert_eq!(leaves(&slow), [CLOSED; 9]);
        assert_eq!(slow.target, fast.target);
        slow.key(0, 60, false, 0.12);
        fast.key(0, 60, false, 1.);
        for _ in 0..60 {
            slow.tick();
            fast.tick();
        }
        assert!(fast.idle() && !slow.idle());
        for _ in 0..196 {
            slow.tick();
        }
        assert!(slow.idle());
    }

    #[test]
    fn new_keys_use_the_destination_bank_while_a_held_chord_crossfades() {
        let mut p = Panel::dry();
        p.set(UPPER, 0);
        let mut contacts = Contacts::new(48000., p);
        contacts.key(0, 60, true, 0.6);
        for _ in 0..250 {
            contacts.tick();
        }
        // The cancel key disconnects every drawbar. The trigger wire
        // still follows the finger, independently of the chosen bank.
        assert!(contacts.idle() && contacts.triggered());
        p.set(UPPER, 11);
        contacts.register(p);
        contacts.key(0, 65, true, 0.6);
        for _ in 0..230 {
            contacts.tick();
        }
        assert!(contacts.changing());
        let held = wheel(0, 60, 2);
        let attack = wheel(0, 65, 2);
        assert_eq!(contacts.previous[held].voltage(), [0.; 3]);
        assert_eq!(contacts.target[held].voltage(), [1., 0., 0.]);
        assert_eq!(contacts.previous[attack], contacts.target[attack]);
        assert_eq!(contacts.target[attack].voltage(), [1., 0., 0.]);
    }

    fn check_schedule(c: &Contacts) {
        let mut linked = [false; SPRINGS];
        for (slot, &head) in c.due.iter().enumerate() {
            let mut id = head;
            let mut prev = REST;
            while id != REST {
                let i = usize::from(id);
                assert!(!linked[i], "spring {i} scheduled twice");
                linked[i] = true;
                let s = &c.springs[i];
                assert_eq!(usize::from(s.due), slot);
                assert_eq!(s.prev, prev);
                prev = id;
                id = s.next;
            }
        }
        for (spring, scheduled) in c.springs.iter().zip(linked) {
            assert_eq!(spring.due != REST, scheduled);
        }
        for &(i, gain) in &c.active[..c.count] {
            assert_eq!(gain, c.target[usize::from(i)].voltage());
        }
    }

    #[test]
    fn simultaneous_strikes_can_reverse_across_wraparound_and_panic() {
        let mut c = Contacts::new(192000., Panel::lush());
        c.clock = c.due.len() - 2;
        for down in [true, false, true] {
            for n in LOW..=crate::HIGH {
                for m in 0..3 {
                    c.key(m, n, down, 1.);
                }
            }
            check_schedule(&c);
            for _ in 0..48 {
                c.tick();
            }
            check_schedule(&c);
        }
        c.clear();
        check_schedule(&c);
        for _ in 0..c.due.len() {
            c.tick();
        }
        assert!(c.idle() && !c.triggered());
    }

    #[test]
    fn reversed_strokes_and_interrupting_recalls_leave_no_latent_contact() {
        for rate in [32_000., 44_100., 48_000., 96_000., 192_000.] {
            let mut c = Contacts::new(rate, Panel::lush());
            let mut seed = 129u32;
            for step in 0..1400 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let m = step % 3;
                let n = LOW + ((seed >> 16) % KEYS as u32) as u8;
                c.key(m, n, true, (seed & 127) as f32 / 127.);
                for _ in 0..(seed >> 25) % 37 {
                    c.tick();
                }
                c.key(m, n, false, ((seed >> 7) & 127) as f32 / 127.);
                if step % 11 == 0 {
                    let mut p = if step % 2 == 0 {
                        Panel::dry()
                    } else {
                        Panel::lush()
                    };
                    p.set(PERC, (seed & 1) as u8);
                    p.set(UPPER, (step % 12) as u8);
                    c.register(p);
                }
                if step % 37 == 0 {
                    check_schedule(&c);
                }
            }
            for _ in 0..(rate * 0.024) as usize {
                c.tick();
            }
            assert!(c.idle() && !c.triggered());
            assert!(c.springs.iter().all(|s| s.due == REST && s.value == 0));
            assert!(c.due.iter().all(|row| *row == REST));
        }
    }
}
