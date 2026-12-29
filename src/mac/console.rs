//! One shared stop rail per session. Main thread and MIDI can each move a
//! stop without copying an old snapshot over the other writer's changes.
use super::*;
use rhodium::organ::*;
use std::sync::atomic::AtomicU8;

pub static SELECTED: AtomicBool = AtomicBool::new(false);

pub struct Console {
    values: [AtomicU8; COUNT],
    recall_epoch: AtomicU32,
    pub changed: AtomicBool,
    // Each 88-key mask is sent in two lock-free words to the renderer.
    keys: [[AtomicU64; 2]; 3],
    last: AtomicU32,
    motors: [AtomicU32; 8],
    traces: [[AtomicU32; 32]; 2],
}
impl Default for Console {
    fn default() -> Self {
        let p = Panel::default();
        Self {
            values: std::array::from_fn(|i| AtomicU8::new(p[i])),
            recall_epoch: AtomicU32::new(0),
            changed: AtomicBool::new(false),
            keys: Default::default(),
            last: AtomicU32::new(60),
            motors: Default::default(),
            traces: Default::default(),
        }
    }
}
impl Console {
    pub fn get(&self, i: usize) -> u8 {
        self.values[i].load(Relaxed)
    }
    pub fn set(&self, i: usize, v: u8) {
        let v = v.min(limit(i));
        if self.values[i].swap(v, Relaxed) != v && i != START {
            self.changed.store(true, Release)
        }
    }
    pub fn panel(&self) -> Panel {
        Panel::from_values(std::array::from_fn(|i| self.get(i))).unwrap()
    }
    pub fn speed(&self, fast: u8) {
        self.set(FAST, fast);
        self.set(DIRECT, 0);
    }
    pub fn recall(&self, p: Panel) {
        // Only the main thread recalls a complete preset. Mark the whole
        // write so audio never wires a partially replaced bank.
        self.recall_epoch.fetch_add(1, Relaxed);
        std::sync::atomic::fence(Release);
        for i in 0..COUNT {
            self.set(i, if i == START { 0 } else { p[i] })
        }
        self.recall_epoch.fetch_add(1, Release);
    }
    pub fn apply(&self, engine: &mut Organ) {
        // If a recall overlaps this read, keep the last sound until the next
        // buffer. The audio thread must never wait for the main thread.
        let epoch = self.recall_epoch.load(Acquire);
        if epoch & 1 == 0 {
            let p = self.panel();
            std::sync::atomic::fence(Acquire);
            if epoch == self.recall_epoch.load(Relaxed) {
                engine.configure(p);
            }
        }
    }
    pub fn publish(&self, m: Motion) {
        for (a, k) in self.keys.iter().zip(m.held) {
            a[0].store(k as u64, Relaxed);
            a[1].store((k >> 64) as u64, Relaxed);
        }
        self.last
            .store((m.last.0 as u32) << 8 | m.last.1 as u32, Relaxed);
        for (out, value) in self.traces.iter().flatten().zip(m.traces.iter().flatten()) {
            out.store(value.to_bits(), Relaxed);
        }
        let [(a, b), (c, d)] = m.rotors;
        for (atomic, v) in
            self.motors
                .iter()
                .zip([a, b, c, d, m.shaft, m.scanner, m.speed, m.percussion])
        {
            atomic.store(v.to_bits(), Relaxed)
        }
    }
    pub fn motion(&self) -> Motion {
        let [a, b, c, d, shaft, scanner, speed, percussion] =
            std::array::from_fn(|i| f32::from_bits(self.motors[i].load(Relaxed)));
        let last = self.last.load(Relaxed);
        Motion {
            held: self.keys.each_ref().map(|[lo, hi]| {
                u128::from(lo.load(Relaxed)) | (u128::from(hi.load(Relaxed)) << 64)
            }),
            last: ((last >> 8) as usize, last as u8),
            rotors: [(a, b), (c, d)],
            shaft,
            scanner,
            speed,
            percussion,
            traces: std::array::from_fn(|j| {
                std::array::from_fn(|i| f32::from_bits(self.traces[j][i].load(Relaxed)))
            }),
        }
    }
}

// Keep ownership separate for the MIDI channels, typing and mouse. A note
// held on channel 1 stays on its original manual when the focus moves.
pub struct PlayerOrgan {
    pub engine: Organ,
    owners: [[u8; KEYS]; 3],
}
impl PlayerOrgan {
    pub fn new(rate: f64, panel: Panel) -> Self {
        Self {
            engine: Organ::with_panel(rate, panel),
            owners: [[0; KEYS]; 3],
        }
    }
    pub fn clear(&mut self) {
        self.owners = [[0; KEYS]; 3];
        self.engine.clear()
    }
    fn key(&mut self, m: usize, n: u8, source: u8, velocity: f32, release: f32) {
        let mask = &mut self.owners[m][(n - LOW) as usize];
        let was_down = *mask != 0;
        if velocity > 0. {
            *mask |= source
        } else {
            *mask &= !source
        }
        if was_down != (*mask != 0) {
            self.engine.key(m, n, velocity, release);
        }
    }
    pub fn event(&mut self, c: &Console, ch: u8, mouse: bool, e: Event) {
        if matches!(e, Event::Reset | Event::Control(120, _)) {
            self.clear();
            return;
        }
        if ch > 2 && !mouse {
            return;
        }
        let manual = if ch == 0 && !mouse {
            c.get(FOCUS) as usize
        } else {
            ch as usize % 3
        };
        let source = if mouse {
            if ch < 3 {
                8
            } else {
                16
            }
        } else {
            1 << ch
        };
        match e {
            // The reverse preset keys are separate controls on the model.
            // Every piano note, including C1–B1, belongs to the player.
            Event::Note(n @ LOW..=HIGH, v, release) => {
                if v > 0. {
                    self.key(manual, n, source, v as f32, 0.);
                } else {
                    for m in 0..3 {
                        self.key(m, n, source, 0., release as f32)
                    }
                }
                return;
            }
            Event::Control(1, v) => c.speed(u8::from(v >= 64)),
            Event::Control(11, v) => c.set(EXPRESSION, v),
            Event::Control(121, _) => {
                c.set(EXPRESSION, 104);
                c.set(FAST, 0)
            }
            Event::Control(123..=127, _) => {
                for m in 0..3 {
                    for n in LOW..=HIGH {
                        if self.owners[m][(n - LOW) as usize] & source != 0 {
                            self.key(m, n, source, 0., 0.)
                        }
                    }
                }
                return;
            }
            _ => return,
        }
        c.apply(&mut self.engine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rhodium::midi::{Decoder, Queue};

    #[test]
    fn audio_skips_incomplete_recalls_and_speed_reconnects_the_leslie() {
        let c = Console::default();
        let mut player = PlayerOrgan::new(48000., c.panel());
        c.recall_epoch.store(1, Release);
        c.set(PERC, 0);
        c.apply(&mut player.engine);
        player.engine.note(0, 60, true);
        assert_eq!(player.engine.motion().percussion, 1.);
        c.recall_epoch.store(2, Release);
        c.recall(Panel::dry());
        c.apply(&mut player.engine);
        assert_eq!(player.engine.motion().percussion, 0.);
        assert_eq!(c.get(DIRECT), 1);
        player.event(&c, 0, false, Event::Control(1, 127));
        assert_eq!((c.get(DIRECT), c.get(FAST)), (0, 1));
        assert_eq!(player.engine.motion().held, [1 << (60 - LOW), 0, 0]);
    }
    #[test]
    fn all_piano_keys_route_and_release_without_selecting_registrations() {
        let c = Console::default();
        let mut player = PlayerOrgan::new(48000., c.panel());
        let q = Queue::new();
        let mut d = Decoder::default();
        for (ch, part) in [(0, 0), (0, 1), (0, 2), (1, 1), (2, 2)] {
            c.set(FOCUS, if ch == 0 { part } else { 0 });
            let before = c.panel();
            for n in LOW..=HIGH {
                q.push(0, &[0x90 | ch, n, 80]);
            }
            q.routed(0, &mut d, |ch, e| player.event(&c, ch, false, e));
            c.publish(player.engine.motion());
            let mut held = [0; 3];
            held[part as usize] = (1u128 << KEYS) - 1;
            assert_eq!(c.motion().held, held);
            assert_eq!(c.panel(), before);
            c.set(FOCUS, (part + 1) % 3);
            q.push(0, &[0x80 | ch, HIGH, 64, 0x90 | ch, LOW, 0]);
            q.routed(0, &mut d, |ch, e| player.event(&c, ch, false, e));
            held[part as usize] = (1u128 << (KEYS - 1)) - 2;
            assert_eq!(player.engine.motion().held, held);
            assert_eq!(player.engine.motion().last, (part as usize, HIGH - 1));
            player.event(&c, ch, false, Event::Control(123, 0));
            assert_eq!(player.engine.motion().held, [0; 3]);
        }
    }
    #[test]
    fn press_and_release_speeds_reach_the_contacts_once_per_physical_key() {
        let play = |attack: u8, release: u8, overlap: bool| {
            let c = Console::default();
            c.recall(Panel::dry());
            let mut player = PlayerOrgan::new(48000., c.panel());
            c.apply(&mut player.engine);
            let q = Queue::new();
            let mut decoder = Decoder::default();
            let mut samples = Vec::new();
            for step in 0..6 {
                match step {
                    0 => q.push(0, &[0x90, 60, attack]),
                    1 if overlap => player.event(&c, 0, true, Event::Note(60, 1., 0.)),
                    2 if overlap => player.event(&c, 0, true, Event::Note(60, 0., 1.)),
                    4 => q.push(0, &[0x80, 60, release]),
                    _ => (),
                }
                q.routed(0, &mut decoder, |ch, e| player.event(&c, ch, false, e));
                for _ in 0..512 {
                    samples.push(player.engine.sample());
                }
            }
            assert_eq!(player.engine.motion().held, [0; 3]);
            samples
        };
        let normal = play(84, 64, false);
        assert_eq!(play(84, 64, true), normal);
        assert_ne!(play(16, 64, false)[..256], normal[..256]);
        let quick = play(84, 126, false);
        assert_eq!(quick[..2048], normal[..2048]);
        assert_ne!(quick[2048..], normal[2048..]);
    }

    #[test]
    fn channels_running_status_and_overlapping_inputs() {
        let c = Console::default();
        let mut player = PlayerOrgan::new(48000., c.panel());
        let q = Queue::new();
        let mut d = Decoder::default();
        c.set(LOWER, 11);
        q.push(1, &[0x90, 60, 80, 64, 40, 0x91, 60, 72, 0x92, 36, 100]);
        q.push(2, &[0xB0, 1, 127, 11, 70, 0x91, 34, 94]);
        q.routed(1, &mut d, |ch, e| player.event(&c, ch, false, e));
        assert_eq!(
            player.engine.motion().held,
            [17 << (60 - LOW), 1 << (60 - LOW), 1 << (36 - LOW)]
        );
        assert_eq!(c.get(FAST), 0);
        q.routed(2, &mut d, |ch, e| player.event(&c, ch, false, e));
        assert_eq!((c.get(FAST), c.get(EXPRESSION), c.get(LOWER)), (1, 70, 11));
        assert_eq!(
            player.engine.motion().held[1],
            (1 << (60 - LOW)) | (1 << (34 - LOW))
        );
        c.set(FOCUS, 1);
        player.event(&c, 1, true, Event::Note(60, 1., 0.));
        q.push(3, &[0x90, 60, 0, 64, 0, 0xb1, 123, 0]);
        q.routed(3, &mut d, |ch, e| player.event(&c, ch, false, e));
        assert_eq!(
            player.engine.motion().held,
            [0, 1 << (60 - LOW), 1 << (36 - LOW)]
        );
        player.event(&c, 1, true, Event::Note(60, 0., 0.));
        assert_eq!(player.engine.motion().held, [0, 0, 1 << (36 - LOW)]);
        player.event(&c, 0, false, Event::Reset);
        assert_eq!(player.engine.motion().held, [0; 3]);
        for _ in 0..4096 {
            assert_eq!(player.engine.sample(), [0.; 2])
        }
    }
}
