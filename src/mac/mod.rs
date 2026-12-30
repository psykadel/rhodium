//! macOS host. HAL output only, no capture or MIDI thru.
use rhodium::{
    midi::{Decoder, Event, Queue},
    studio::Studio,
    Instrument, Quality, HIGH, KEYS, LOW,
};
use std::{
    ffi::{c_char, c_void, CString},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*},
};
mod console;
mod grand;
mod hardware;
mod settings;
mod ui;
use hardware::*;
use settings::Controls;
use std::sync::Arc;
pub use ui::run;
type Id = *mut c_void;
type Status = i32;
type Result<T> = std::result::Result<T, String>;
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(a: Id, s: *const c_char, enc: u32) -> Id;
    fn CFStringGetCString(s: Id, buf: *mut c_char, n: isize, enc: u32) -> bool;
    fn CFRelease(s: Id);
    fn mach_absolute_time() -> u64;
    fn mach_timebase_info(info: *mut [u32; 2]) -> i32;
}
unsafe fn cf(s: &str) -> Id {
    let text = CString::new(s).unwrap();
    CFStringCreateWithCString(null_mut(), text.as_ptr(), 0x08000100)
}
unsafe fn take_string(s: Id) -> String {
    if s.is_null() {
        return String::new();
    }
    let mut buf = [0u8; 1024];
    let ok = CFStringGetCString(s, buf.as_mut_ptr().cast(), 1024, 0x08000100);
    CFRelease(s);
    if ok {
        String::from_utf8_lossy(&buf[..buf.iter().position(|&b| b == 0).unwrap_or(1024)])
            .into_owned()
    } else {
        String::new()
    }
}

const GRAND_KEYS: usize = KEYS;
static GRAND_HELD: [AtomicBool; GRAND_KEYS] = [const { AtomicBool::new(false) }; GRAND_KEYS];
static GRAND_ATTACK: [AtomicU32; GRAND_KEYS] = [const { AtomicU32::new(0) }; GRAND_KEYS];
static SOFT: AtomicU32 = AtomicU32::new(0);
static SOSTENUTO: AtomicU32 = AtomicU32::new(0);

fn motion(grand: bool) -> (&'static [AtomicU32], &'static [AtomicBool]) {
    if grand {
        (&GRAND_ATTACK, &GRAND_HELD)
    } else {
        (&ATTACK, &HELD)
    }
}

// Publish physical movement independently of the release samples and sustain.
// The stamp also captures taps entirely between two display refreshes.
fn grand_motion(event: Event) {
    match event {
        Event::Note(n @ 21..=108, v, _) => {
            let i = (n - 21) as usize;
            GRAND_HELD[i].store(v > 0., Relaxed);
            if v > 0. {
                let stamp = &GRAND_ATTACK[i];
                let next = (stamp.load(Relaxed) & !127).wrapping_add(128);
                stamp.store(next | (v * 127.).round().clamp(1., 127.) as u32, Release);
            }
        }
        Event::Control(66, v) => SOSTENUTO.store(v.into(), Relaxed),
        Event::Control(67, v) => SOFT.store(v.into(), Relaxed),
        Event::Control(121, _) => {
            SOFT.store(0, Relaxed);
            SOSTENUTO.store(0, Relaxed);
        }
        Event::Control(120 | 123..=127, _) | Event::Reset => {
            for (held, stamp) in GRAND_HELD.iter().zip(&GRAND_ATTACK) {
                held.store(false, Relaxed);
                stamp.store(0, Release);
            }
            if matches!(event, Event::Reset) {
                grand_motion(Event::Control(121, 0));
            }
        }
        _ => {}
    }
}
static MIDI: Queue = Queue::new();
static MOUSE: Queue = Queue::new();
static TOKEN: AtomicUsize = AtomicUsize::new(0);
static VOLUME: AtomicU32 = AtomicU32::new(800);
static BASS: AtomicU32 = AtomicU32::new(1000);
static LIGHTS: [AtomicBool; KEYS] = [const { AtomicBool::new(false) }; KEYS];
static HELD: [AtomicBool; KEYS] = [const { AtomicBool::new(false) }; KEYS];
static ATTACK: [AtomicU32; KEYS] = [const { AtomicU32::new(0) }; KEYS];
static PEDAL: AtomicU32 = AtomicU32::new(0);
static BEAT: AtomicU64 = AtomicU64::new(0);
static FADE: AtomicBool = AtomicBool::new(false);
static MUTE_TEST: AtomicBool = AtomicBool::new(false);
static MISSES: AtomicUsize = AtomicUsize::new(0);
static SUSTAIN: AtomicBool = AtomicBool::new(false);

struct Player {
    controls: Arc<Controls>,
    piano: Instrument,
    studio: Studio,
    sampler: grand::Grand,
    organ: console::PlayerOrgan,
    brass: rhodium::jump::Synth,
    rate: u32,
    selected: usize,
    mix: [f32; 4],
    midi: Decoder,
    mouse: Decoder,
    ticks: f64,
    gain: f32,
}
impl Player {
    #[cfg(test)]
    fn new(rate: f64) -> Self {
        Self::with_controls(rate, Controls::isolated())
    }
    fn with_controls(rate: f64, controls: Arc<Controls>) -> Self {
        let mut info = [0; 2];
        unsafe {
            mach_timebase_info(&mut info);
        }
        Self {
            studio: Studio::new(rate, controls.levels()),
            organ: console::PlayerOrgan::new(rate, controls.console.panel()),
            controls,
            piano: Instrument::new(rate, Quality::Live),
            sampler: grand::Grand::new(rate),
            brass: rhodium::jump::Synth::new(rate),
            rate: rate.round() as u32,
            selected: 0,
            mix: [1., 0., 0., 0.],
            midi: Decoder::default(),
            mouse: Decoder::default(),
            ticks: 1e9 * info[1] as f64 / (info[0] as f64 * rate),
            gain: 0.,
        }
    }
    fn render(&mut self, buf: &mut [f32]) {
        let start = unsafe { mach_absolute_time() };
        if MIDI.overflow.swap(false, AcqRel) | MOUSE.overflow.swap(false, AcqRel) {
            MIDI.clear();
            MOUSE.clear();
            self.piano.panic();
            self.studio.reset();
            self.sampler.clear();
            self.organ.clear();
            self.brass.clear();
            grand_motion(Event::Reset);
            self.midi = Decoder::default();
            self.mouse = Decoder::default();
        }
        self.piano.controls(
            VOLUME.load(Relaxed) as f64 * 0.001,
            BASS.load(Relaxed) as f64 * 0.001,
        );
        self.studio.set(self.controls.levels());
        let (room, amount) = self.controls.ambience();
        self.sampler.ambience.set(room, amount);
        let fading = FADE.load(Relaxed);
        let grand = grand::SELECTED.load(Acquire) && grand::BANK.get().is_some();
        let organ = console::SELECTED.load(Acquire);
        let jump = self.controls.jump.load(Acquire);
        let selected = if jump {
            3
        } else if organ {
            2
        } else {
            usize::from(grand)
        };
        if selected != self.selected {
            if jump || self.selected == 3 {
                self.controls.spectrum.reset(self.rate);
            }
            self.selected = selected;
            grand_motion(Event::Reset);
            match selected {
                3 => {
                    self.brass.clear();
                    self.brass.event(0, Event::Control(64, self.midi.pedal));
                }
                2 => self.organ.clear(),
                1 => self.sampler.activate(self.midi.pedal),
                _ => {
                    self.piano.panic();
                    self.studio.reset();
                    self.piano.sustain((self.midi.pedal as f64 / 96.).min(1.));
                }
            }
        }
        let console = &self.controls.console;
        if selected == 2 {
            console.apply(&mut self.organ.engine);
        }
        for (i, lr) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let t = start + (self.ticks * i as f64) as u64;
            let mut event = |e: Event| {
                if matches!(e, Event::Control(120, _) | Event::Reset) {
                    self.studio.reset();
                }
                if grand {
                    grand_motion(e);
                    match e {
                        Event::Note(n, v, _) => self.sampler.note(
                            n,
                            if v > 0. {
                                (v * 127.).round().max(1.) as u8
                            } else {
                                0
                            },
                        ),
                        Event::Control(c, v) => self.sampler.controller(c, v),
                        Event::Bend(_) => {}
                        Event::Reset => {
                            self.sampler.clear();
                            self.sampler.controller(121, 0);
                        }
                    }
                } else {
                    e.apply(&mut self.piano);
                }
            };
            if jump {
                MIDI.routed(t, &mut self.midi, |ch, e| self.brass.event(ch, e));
                MOUSE.routed(t, &mut self.mouse, |ch, e| self.brass.event(16 + ch, e));
            } else if organ {
                MIDI.routed(t, &mut self.midi, |ch, e| {
                    self.organ.event(console, ch, false, e)
                });
                MOUSE.routed(t, &mut self.mouse, |ch, e| {
                    self.organ.event(console, ch, true, e)
                });
            } else {
                MIDI.events(t, &mut self.midi, |e| {
                    event(self.controls.touch.map(e, grand))
                });
                MOUSE.events(t, &mut self.mouse, event);
            }
            self.gain = (self.gain + if fading { -0.006 } else { 0.006 }).clamp(0., 1.);
            // Move the weight of the previous engines to the selected one.
            // The weights also sum to one during rapid changes.
            let mut remaining = 1.;
            for (j, w) in self.mix.iter_mut().enumerate() {
                if j == selected || *w == 0. {
                    continue;
                }
                *w = (*w - 0.003).max(0.);
                remaining -= *w;
                if *w == 0. {
                    match j {
                        0 => {
                            self.piano.panic();
                            self.studio.reset();
                        }
                        1 => self.sampler.clear(),
                        2 => self.organ.clear(),
                        _ => self.brass.clear(),
                    }
                }
            }
            self.mix[selected] = remaining;
            let [r, g, o, b] = self.mix;
            let rhodes = if r > 0. {
                self.studio.process(self.piano.sample())
            } else {
                [0.; 2]
            };
            let piano = if g > 0. {
                self.sampler.sample()
            } else {
                [0.; 2]
            };
            let rotary = if o > 0. {
                self.organ.engine.sample()
            } else {
                [0.; 2]
            };
            let synth = if b > 0. { self.brass.sample() } else { [0.; 2] };
            for j in 0..2 {
                lr[j] = (r * rhodes[j] + g * piano[j] + o * rotary[j] + b * synth[j]) * self.gain;
            }
        }
        if jump {
            self.controls.spectrum.publish(buf);
        } else if organ {
            console.publish(self.organ.engine.motion());
        }
        for (i, l) in LIGHTS.iter().enumerate() {
            l.store(self.piano.sounding(i), Relaxed);
            let (held, stamp) = self.piano.key_motion(i);
            HELD[i].store(held, Relaxed);
            ATTACK[i].store(stamp, Release);
        }
        PEDAL.store(u32::from(self.midi.pedal), Relaxed);
        SUSTAIN.store(self.midi.pedal >= 64, Relaxed);
        BEAT.fetch_add(1, Release);
        if (unsafe { mach_absolute_time() } - start) as f64 > self.ticks * (buf.len() / 2) as f64 {
            MISSES.fetch_add(1, Relaxed);
        }
    }
}
