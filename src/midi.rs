//! Timestamped MIDI byte stream. No allocation, waiting or syscalls on either end.
use crate::Instrument;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};

/// Continuous touch scaling after decoding MIDI (including the CC88 fraction).
/// A light action brings the hammer's high-energy range within reach without
/// clipping the strongest strikes. The bottom quarter stays exactly linear.
pub fn touch(velocity: f64, setting: i8) -> f64 {
    let v = velocity.clamp(0., 1.);
    if setting == 0 || v <= 32. / 127. {
        return v;
    }
    let n = setting.clamp(-4, 4);
    let (gain, knee) = match n {
        1 => (0.22, 1.00),
        2 => (0.44, 0.92),
        3 => (0.66, 0.86),
        4 => (0.88, 0.63),
        _ => (0.20 * f64::from(n), 1.12),
    };
    let x = (127. * v - 32.) / 95.;
    let y = knee * (1. - x);
    v + (1. - v) * gain * x * x / (x * x + y * y)
}
#[derive(Clone, Copy)]
pub enum Event {
    /// Key, strike velocity and articulation. For a release (zero
    /// velocity) articulation is the signed speed relative to MIDI 64.
    Note(u8, f64, f64),
    Control(u8, u8),
    /// Signed 14-bit wheel position, centered at zero.
    Bend(i16),
    Reset,
}
impl Event {
    pub fn apply(self, p: &mut Instrument) {
        match self {
            Self::Note(n, v, a) => p.strike(n, v, a),
            Self::Control(64, v) => p.sustain((v as f64 / 96.).min(1.)),
            Self::Control(121, _) => p.sustain(0.),
            Self::Control(120, _) | Self::Reset => p.panic(),
            Self::Control(123..=127, _) => p.all_off(),
            _ => (),
        }
    }
}
const CAP: usize = 4096;
pub struct Queue {
    data: [(AtomicU64, AtomicU64); CAP],
    write: AtomicUsize,
    read: AtomicUsize,
    busy: AtomicBool,
    pub overflow: AtomicBool,
}
impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}
impl Queue {
    pub const fn new() -> Self {
        Self {
            data: [const { (AtomicU64::new(0), AtomicU64::new(0)) }; CAP],
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            busy: AtomicBool::new(false),
            overflow: AtomicBool::new(false),
        }
    }
    pub fn push(&self, time: u64, bytes: &[u8]) {
        if self.busy.swap(true, Acquire) {
            self.overflow.store(true, Release);
            return;
        }
        let mut w = self.write.load(Relaxed);
        let r = self.read.load(Acquire);
        for chunk in bytes.chunks(7) {
            if w.wrapping_sub(r) >= CAP {
                self.overflow.store(true, Release);
                break;
            }
            let mut raw = [0; 8];
            raw[0] = chunk.len() as u8;
            raw[1..=chunk.len()].copy_from_slice(chunk);
            let slot = &self.data[w % CAP];
            slot.0.store(time, Relaxed);
            slot.1.store(u64::from_le_bytes(raw), Relaxed);
            w = w.wrapping_add(1);
        }
        self.write.store(w, Release);
        self.busy.store(false, Release);
    }
    pub fn clear(&self) {
        self.read.store(self.write.load(Acquire), Release);
    }
    pub fn dispatch(&self, until: u64, decoder: &mut Decoder, p: &mut Instrument) {
        self.events(until, decoder, |e| e.apply(p));
    }
    pub fn events(&self, until: u64, decoder: &mut Decoder, mut receive: impl FnMut(Event)) {
        self.routed(until, decoder, |_, event| receive(event))
    }
    /// Preserve the zero-based channel for instruments with multiple manuals.
    pub fn routed(&self, until: u64, decoder: &mut Decoder, mut receive: impl FnMut(u8, Event)) {
        let mut r = self.read.load(Relaxed);
        let w = self.write.load(Acquire);
        while r != w {
            let slot = &self.data[r % CAP];
            if slot.0.load(Relaxed) > until {
                break;
            }
            let raw = slot.1.load(Relaxed).to_le_bytes();
            for &b in &raw[1..=raw[0] as usize] {
                let ch = decoder.status & 15;
                decoder.byte(b, &mut |e| receive(ch, e));
            }
            r = r.wrapping_add(1);
        }
        self.read.store(r, Release);
    }
}

#[derive(Default)]
pub struct Decoder {
    status: u8,
    first: Option<u8>,
    lsb: [Option<u8>; 16],
    acc: [Option<u8>; 16],
    pub pedal: u8,
}
impl Decoder {
    fn byte(&mut self, b: u8, send: &mut impl FnMut(Event)) {
        if b == 255 {
            send(Event::Reset);
            *self = Self::default();
            return;
        }
        if b >= 248 {
            return;
        }
        if b >= 128 {
            self.status = if b < 240 { b } else { 0 };
            self.first = None;
            return;
        }
        let ch = (self.status & 15) as usize;
        let code = self.status >> 4;
        if matches!(code, 0 | 12 | 13) {
            return;
        }
        let Some(a) = self.first.take() else {
            self.first = Some(b);
            return;
        };
        match code {
            8 | 9 => {
                let l = self.lsb[ch].take();
                let acc = self.acc[ch].take().map_or(0., |x| (x as f64 - 64.) / 64.);
                if code == 8 || b == 0 {
                    // Many controllers encode release as note-on zero
                    // or send a constant zero release velocity.
                    let speed = if b == 0 { 0. } else { (b as f64 - 64.) / 64. };
                    send(Event::Note(a, 0., speed));
                } else {
                    let velocity = if let Some(lsb) = l {
                        (128. * b as f64 + lsb as f64) / 16383.
                    } else {
                        b as f64 / 127.
                    };
                    send(Event::Note(a, velocity, acc));
                }
            }
            14 => send(Event::Bend((i16::from(b) << 7 | i16::from(a)) - 8192)),
            11 => {
                match a {
                    19 => self.acc[ch] = Some(b),
                    88 => self.lsb[ch] = Some(b),
                    64 => self.pedal = b,
                    120 | 121 => *self = Self::default(),
                    _ => (),
                }
                send(Event::Control(a, b));
            }
            _ => (),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Quality, LOW};
    #[test]
    fn pitch_bend_preserves_channel_center_and_running_status() {
        let q = Queue::new();
        q.push(0, &[0xe6, 0, 0, 0, 64, 127, 127]);
        let mut seen = vec![];
        q.routed(0, &mut Decoder::default(), |ch, e| {
            if let Event::Bend(v) = e {
                seen.push((ch, v));
            }
        });
        assert_eq!(seen, [(6, -8192), (6, 0), (6, 8191)]);
    }
    #[test]
    fn touch_preserves_endpoints_quiet_notes_and_every_high_resolution_step() {
        for n in -4..=4 {
            let mut prev = 0.;
            assert_eq!(touch(0., n), 0.);
            for i in 1..=16383 {
                let input = i as f64 / 16383.;
                let output = touch(input, n);
                assert!(output > prev && output <= 1.);
                assert!(output >= touch(input, n - 1));
                if input <= 32. / 127. || n == 0 {
                    assert_eq!(input, output);
                }
                prev = output;
            }
            assert_eq!(prev, 1.);
        }
        assert!((touch(92. / 127., 3) * 127. - 111.).abs() < 0.6);
    }
    #[test]
    fn release_velocity_and_neutral_note_off_encodings() {
        let mut d = Decoder::default();
        let mut speeds = Vec::new();
        for b in [0x80, 60, 32, 60, 96, 60, 64, 60, 0, 0x90, 60, 0] {
            d.byte(b, &mut |e| match e {
                Event::Note(60, 0., speed) => speeds.push(speed),
                _ => panic!("expected note release"),
            });
        }
        assert_eq!(speeds, [-0.5, 0.5, 0., 0., 0.]);
    }
    #[test]
    fn running_and_fragmented() {
        let q = Queue::new();
        let mut p = Instrument::new(44100., Quality::Live);
        let mut d = Decoder::default();
        q.push(20, &[0xb0, 88, 42, 19, 73, 0x90, 60]);
        q.push(21, &[0xf8, 92, 64, 49, 0xb0, 64, 127]);
        q.dispatch(20, &mut d, &mut p);
        assert!(!p.sounding((60 - LOW) as usize));
        q.dispatch(21, &mut d, &mut p);
        assert!(p.sounding((60 - LOW) as usize) && p.sounding((64 - LOW) as usize));
        assert_eq!(d.pedal, 127);
        q.push(22, &[0x90, 60, 0, 0x80, 64, 64, 0xb0, 64, 0]);
        q.dispatch(22, &mut d, &mut p);
        for _ in 0..22050 {
            p.sample();
        }
        assert!(!p.sounding((60 - LOW) as usize) && !p.sounding((64 - LOW) as usize));
    }
}
