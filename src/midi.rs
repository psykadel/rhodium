//! Timestamped MIDI byte stream. No allocation, waiting or syscalls on either end.
use crate::Instrument;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
#[derive(Clone, Copy)]
pub enum Event {
    Note(u8, f64, f64),
    Control(u8, u8),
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
        let mut r = self.read.load(Relaxed);
        let w = self.write.load(Acquire);
        while r != w {
            let slot = &self.data[r % CAP];
            if slot.0.load(Relaxed) > until {
                break;
            }
            let raw = slot.1.load(Relaxed).to_le_bytes();
            for &b in &raw[1..=raw[0] as usize] {
                decoder.byte(b, &mut receive);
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
                    send(Event::Note(a, 0., 0.));
                } else {
                    let velocity = if let Some(lsb) = l {
                        (128. * b as f64 + lsb as f64) / 16383.
                    } else {
                        b as f64 / 127.
                    };
                    send(Event::Note(a, velocity, acc));
                }
            }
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
    use crate::Quality;
    #[test]
    fn running_and_fragmented() {
        let q = Queue::new();
        let mut p = Instrument::new(44100., Quality::Live);
        let mut d = Decoder::default();
        q.push(20, &[0xb0, 88, 42, 19, 73, 0x90, 60]);
        q.push(21, &[0xf8, 92, 64, 49, 0xb0, 64, 127]);
        q.dispatch(20, &mut d, &mut p);
        assert!(!p.sounding(32));
        q.dispatch(21, &mut d, &mut p);
        assert!(p.sounding(32) && p.sounding(36));
        assert_eq!(d.pedal, 127);
        q.push(22, &[0x90, 60, 0, 0x80, 64, 64, 0xb0, 64, 0]);
        q.dispatch(22, &mut d, &mut p);
        for _ in 0..22050 {
            p.sample();
        }
        assert!(!p.sounding(32) && !p.sounding(36));
    }
}
