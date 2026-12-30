//! Custom AppKit view, native typography and Core Graphics, on the main thread.
use super::*;
use paint::*;
use rhodium::studio::Room;
use settings::{Preset, Settings};
use std::{
    cell::RefCell,
    mem::transmute,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Size {
    w: f64,
    h: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    p: Point,
    s: Size,
}
fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        p: pt(x, y),
        s: Size { w, h },
    }
}
const W: f64 = 1120.;
const H: f64 = 700.;
use grand::install::{self, Task, Update};
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Page {
    #[default]
    Rhodes,
    Library,
    Grand,
    Organ,
    Local,
}
impl Page {
    fn playable(self) -> bool {
        matches!(self, Self::Rhodes | Self::Grand | Self::Organ)
    }
}
// Selector positions in points relative to the window's horizontal centre.
const BUTTONS: [(f64, f64, &str, Page); 4] = [
    (-187., 92., "Rhodes", Page::Rhodes),
    (-81., 120., "Grand Piano", Page::Grand),
    (43., 128., "Hammond B3", Page::Organ),
    (147., 80., "Local", Page::Local),
];
const SELECTOR_EDGE: f64 = 238.;
const SETTINGS_X: f64 = 191.;
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn objc_allocateClassPair(parent: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(c: Id);
    fn class_addMethod(c: Id, s: Id, imp: *const c_void, t: *const c_char) -> bool;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
}
#[link(name = "Foundation", kind = "framework")]
extern "C" {
    static NSRunLoopCommonModes: Id;
}
#[link(name = "AppKit", kind = "framework")]
extern "C" {
    static NSWorkspaceWillSleepNotification: Id;
    static NSWorkspaceDidWakeNotification: Id;
    static NSFontAttributeName: Id;
    static NSForegroundColorAttributeName: Id;
}
macro_rules! cstr {
    ($s:literal) => {
        concat!($s, "\0").as_ptr().cast()
    };
}
macro_rules! class {
    ($s:literal) => {
        objc_getClass(cstr!($s))
    };
}
macro_rules! sel {
    ($s:literal) => {
        sel_registerName(cstr!($s))
    };
}
// On Intel, a 32-byte Rect returns through a hidden result pointer.
// Point and Size use ordinary dispatch on both architectures.
macro_rules! msg {
    (Rect,$obj:expr,$s:literal $(,$t:ty=>$arg:expr)*)=>{{
        #[cfg(target_arch="x86_64")]
        let dispatch=objc_msgSend_stret as *const ();
        #[cfg(target_arch="aarch64")]
        let dispatch=objc_msgSend as *const ();
        let call=transmute::<*const (),unsafe extern "C" fn(Id,Id $(,$t)*)->Rect>(dispatch);
        call($obj,sel!($s) $(,$arg)*)
    }};
    ($ret:ty,$obj:expr,$s:literal $(,$t:ty=>$arg:expr)*)=>{{
        let call=transmute::<*const (),unsafe extern "C" fn(Id,Id $(,$t)*)->$ret>(objc_msgSend as *const ());
        call($obj,sel!($s) $(,$arg)*)
    }};
}
macro_rules! send {($($t:tt)*)=>{msg!((),$($t)*)}}
macro_rules! obj {($($t:tt)*)=>{msg!(Id,$($t)*)}}
mod organ;
mod paint;
mod secret;
mod stage;
use stage::Rig;
unsafe fn ns(s: &str) -> Id {
    let s = cf(s);
    obj!(s, "autorelease")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Midi,
    Keyboard,
}

// Select audio independently of the input mode. A MIDI-only controller
// still plays through the system default. Only manage a unique USB pair.
struct Route {
    input: Input,
    midi: Option<Device>,
    audio: Option<Device>,
    usb: bool,
}
impl Route {
    fn detect(requested: Option<Input>, sources: &[Device], outputs: &[Device]) -> Self {
        let unique = auto_input(sources, outputs);
        let pair = unique.as_ref().and_then(|m| matched(m, outputs));
        let candidate = unique.or_else(|| {
            sources
                .iter()
                .find(|s| s.physical)
                .or_else(|| sources.first())
                .cloned()
        });
        let input = requested.unwrap_or(if candidate.is_some() {
            Input::Midi
        } else {
            Input::Keyboard
        });
        Self {
            input,
            midi: if input == Input::Midi {
                candidate
            } else {
                None
            },
            usb: pair.is_some(),
            audio: pair.or_else(|| default_output(outputs)),
        }
    }
}
const USB_CONNECTED: &str = "USB Piano Connected";
// All positions below use the same panel coordinates for drawing and input.
const INPUT_Y: f64 = 82.;
const INPUT_SEGMENTS: [(f64, Input, &str); 2] = [
    (-171., Input::Midi, "MIDI"),
    (-70., Input::Keyboard, "Keyboard"),
];
const DIALS: [(f64, &str); 4] = [
    (-174., "Preamp"),
    (-58., "Modulation"),
    (58., "Delay"),
    (174., "Reverb"),
];
const DIAL_Y: f64 = -60.;
const AMBIENCE_X: f64 = 157.;
const ROOM_X: f64 = -73.;
const ROOM_WIDTH: f64 = 100.;
const ROOMS: [(f64, Room, &str); 3] = [
    (ROOM_X - ROOM_WIDTH, Room::Studio, "Studio"),
    (ROOM_X, Room::Recital, "Recital"),
    (ROOM_X + ROOM_WIDTH, Room::ConcertHall, "Concert Hall"),
];
const XRAY_X: f64 = 148.;
const XRAY_Y: f64 = -144.;
const FEEL_Y: f64 = 199.;
const FEEL_SWITCH_X: f64 = 96.;
const TOUCH_CENTRE: f64 = 121.;
const TOUCH_STEP: f64 = 22.;

fn over_xray(p: Point) -> bool {
    (p.x - XRAY_X).abs() <= 43. && (p.y - XRAY_Y).abs() <= 18.
}

#[derive(Clone, Copy)]
enum Drag {
    Drawbar(usize, Rect),
    OrganDial(organ::Dial, f64, u16),
    Console(usize, f64, u8),
    Orbit(Point),
    Start,
    Hardware(usize, f64, u32),
    Studio(usize, f64, u16),
    Ambience(f64, u16),
    Touch,
}
struct PanelLayout {
    origin: Point,
    scale: f64,
    top: f64,
    bottom: f64,
}
impl PanelLayout {
    fn new(bounds: Rect, page: Page) -> Self {
        let top = if page.playable() { -180. } else { -29. };
        let bottom = if matches!(page, Page::Rhodes | Page::Organ) {
            228.
        } else {
            180.
        };
        let height = bottom - top;
        let scale = ((bounds.s.h - 16.) / height).min(1.);
        let origin = pt(
            bounds.s.w / 2.,
            bounds.s.h / 2. - (top + bottom) / 2. * scale,
        );
        Self {
            origin,
            scale,
            top,
            bottom,
        }
    }
    fn local(&self, p: Point) -> Point {
        pt(
            (p.x - self.origin.x) / self.scale,
            (p.y - self.origin.y) / self.scale,
        )
    }
}
struct State {
    stage: Option<Rig>,
    code: secret::Code,
    scope: Option<rhodium::jump::display::Display>,
    display_linked: bool,
    display_frames: u64,
    last_display: Option<Instant>,
    initial_full_screen: Option<(Instant, bool)>,
    page: Page,
    task: Option<Task>,
    progress: Option<(&'static str, f64)>,
    error: Option<String>,
    alpha: f64,
    cursor: Point,
    last_input: Instant,

    session: Option<Session>,
    client: Option<Client>,
    requested: Option<Input>,
    input: Input,
    usb: bool,
    status: String,
    sleeping: bool,
    settings: bool,
    panel: Settings,
    drag: Option<Drag>,
    key: Option<(u8, u8)>,
    console_rig: Option<stage::ConsoleRig>,
    organ_detail: Option<organ::Detail>,
    typed: [Option<(u8, u8)>; 13],
    jump_octave: i8,
    last: Instant,
    beat: u64,
    seen: Instant,
}
impl State {
    fn new() -> Self {
        Self {
            stage: None,
            code: Default::default(),
            scope: None,
            display_linked: false,
            display_frames: 0,
            last_display: None,
            initial_full_screen: None,
            page: Page::Rhodes,
            task: None,
            progress: None,
            error: None,
            alpha: 0.,
            cursor: pt(-1., -1.),
            last_input: Instant::now() - Duration::from_secs(10),

            client: None,
            session: None,
            requested: None,
            input: Input::Keyboard,
            usb: false,
            status: "Waiting for Audio".into(),
            sleeping: false,
            settings: false,
            panel: Settings::default(),
            drag: None,
            key: None,
            console_rig: None,
            organ_detail: None,
            typed: [None; 13],
            jump_octave: 0,
            last: Instant::now() - Duration::from_secs(5),
            beat: 0,
            seen: Instant::now(),
        }
    }
    fn close(&mut self) {
        self.code = Default::default();
        self.key = None;
        self.typed.fill(None);
        self.session = None;
        self.stop_drag();
        self.panel.controls.console.publish(rhodium::organ::Motion {
            last: (0, 60),
            ..Default::default()
        });
        self.panel.checkpoint();
        self.panel.connect(None);
        self.beat = 0;
        // A temporary synth session can also end on either silent page.
        match self.page {
            Page::Local => self.status = "Local · Rhodium is silent".into(),
            Page::Library => self.status = "Waiting for piano sounds".into(),
            _ => {}
        }
    }
    fn open(&mut self) -> Result<()> {
        if self.sleeping {
            return Ok(());
        }
        if !self.page.playable() && self.scope.is_none() {
            return Ok(());
        }
        let Route {
            input,
            midi,
            audio,
            usb,
        } = Route::detect(self.requested, &sources(), &outputs());
        if input != self.input {
            self.untype();
        }
        self.input = input;
        self.usb = usb;
        let managed = usb && midi.as_ref().is_some_and(|m| m.dest != 0);
        if let Some(s) = &self.session {
            if Some(&s.output) == audio.as_ref() && s.input == midi && s.managed == managed {
                if self.beat >= 2 {
                    self.status = self.connected_status().into();
                }
                return Ok(());
            }
            self.close();
        }
        let Some(output) = audio else {
            self.status = "Waiting for Audio".into();
            return Ok(());
        };
        self.status = "Opening audio…".into();
        if let Some(c) = &self.client {
            self.panel.connect(midi.as_ref().map(Device::profile));
            self.session = Some(Session::open(
                c,
                midi,
                output,
                managed,
                self.panel.controls.clone(),
            )?);
            self.seen = Instant::now();
            self.beat = 0;
        }
        Ok(())
    }
    fn connected_status(&self) -> &'static str {
        if self.usb {
            USB_CONNECTED
        } else if self.input == Input::Keyboard {
            "Keyboard Active"
        } else if self.session.as_ref().is_some_and(|s| s.input.is_some()) {
            "MIDI Connected"
        } else {
            "Waiting for MIDI"
        }
    }
    fn scan(&mut self) {
        self.last = Instant::now();
        if let Err(e) = self.open() {
            self.close();
            self.status = e;
        }
    }
    fn tick(&mut self) -> bool {
        if self.sleeping {
            return false;
        }
        let mut redraw = false;
        if self.last.elapsed() > Duration::from_millis(1100) {
            self.panel.checkpoint();
            self.scan();
            redraw = true;
        }
        if let Some(s) = self.session.as_mut() {
            let count = BEAT.load(Acquire);
            if count != self.beat {
                self.beat = count;
                self.seen = Instant::now();
                if let Err(e) = s.arm() {
                    self.close();
                    self.status = e;
                    return true;
                }
                if count >= 2 && self.status == "Opening audio…" {
                    self.status = self.connected_status().into();
                    redraw = true;
                }
            } else if self.seen.elapsed() > Duration::from_millis(800) {
                self.close();
                self.status = "Audio stopped · reconnecting".into();
                return true;
            }
        }
        if self.scope.is_none() {
            redraw |= self.update_task();
        }
        let old = self.alpha;
        let show = self.last_input.elapsed().as_secs_f64() < 2.25;
        self.alpha = if show {
            (old + 0.16).min(1.)
        } else {
            (old - 0.055).max(0.)
        };
        redraw |= old != self.alpha;
        if self
            .last_display
            .is_none_or(|t| t.elapsed() > Duration::from_millis(62))
        {
            redraw |= self.animate(None);
        }
        redraw
    }
    fn animate(&mut self, presentation: Option<f64>) -> bool {
        if let Some(scope) = &mut self.scope {
            return !self.sleeping && scope.update(&self.panel.controls.spectrum);
        }
        if !self.sleeping && self.page != Page::Library {
            if self.page == Page::Organ {
                let console = &self.panel.controls.console;
                if let Some(rig) = &mut self.console_rig {
                    rig.advance(
                        presentation,
                        console.panel(),
                        console.motion(),
                        self.panel.organ_xray,
                        self.key.is_some() || self.drag.is_some() || self.settings,
                    );
                }
                return true;
            }
            if let Some(stage) = &mut self.stage {
                stage.set_xray(self.page == Page::Rhodes && self.panel.xray());
                stage.advance(presentation);
                return true;
            }
        }
        false
    }
    fn reveal(&mut self) {
        self.last_input = Instant::now();
    }
    fn stop_drag(&mut self) {
        if matches!(self.drag, Some(Drag::Start)) {
            self.panel.controls.console.set(rhodium::organ::START, 0)
        }
        self.drag = None;
    }
    fn release_input(&mut self) {
        self.code = Default::default();
        self.lift();
        self.untype();
        self.stop_drag();
        self.settings = false;
    }
    fn local(&mut self) {
        self.release_input();
        console::SELECTED.store(false, Release);
        self.page = Page::Local;
        // Session::drop fades playback and restores Local Control for the
        // paired piano. Leave automatic routing disarmed across rescans.
        self.close();
        if let Some(rig) = &mut self.stage {
            rig.idle();
        }
    }
    fn choose(&mut self, grand_piano: bool) {
        self.release_input();
        console::SELECTED.store(false, Release);
        if grand_piano && grand::BANK.get().is_none() {
            self.page = Page::Library;
            self.close();
            if self.task.is_none() && self.error.is_none() && install::installed() {
                self.begin(false);
            }
            return;
        }
        self.page = if grand_piano {
            Page::Grand
        } else {
            Page::Rhodes
        };
        grand::SELECTED.store(grand_piano, Release);
        if self.session.is_none() && self.client.is_some() {
            self.scan();
        }
        if self.stage.as_ref().is_none_or(|m| m.grand() != grand_piano) {
            self.stage = None;
            self.stage = Some(Rig::new(grand_piano));
        }
    }
    fn begin(&mut self, download: bool) {
        if self.task.is_some() {
            return;
        }
        self.error = None;
        self.progress = Some((
            if download {
                "Downloading"
            } else {
                "Loading sounds"
            },
            0.,
        ));
        self.task = Some(Task::begin(download));
    }
    fn update_task(&mut self) -> bool {
        use std::sync::mpsc::TryRecvError;
        let mut redraw = false;
        while let Some(task) = &self.task {
            match task.updates.try_recv() {
                Ok(Update::Progress(msg, f)) => {
                    self.progress = Some((msg, f));
                    redraw = true;
                }
                Err(TryRecvError::Empty) => break,
                result => {
                    self.task = None;
                    self.progress = None;
                    match result {
                        Ok(Update::Complete(Ok(()))) => {
                            if self.page == Page::Library {
                                self.choose(true);
                            }
                        }
                        Ok(Update::Complete(Err(e))) => self.error = Some(e),
                        _ => self.error = Some("The download stopped. Please try again.".into()),
                    }
                    return true;
                }
            }
        }
        redraw
    }
    fn camera(&mut self) {
        if !self.page.playable() {
            return;
        }
        if self.page == Page::Organ {
            self.stop_drag();
            self.settings = false;
            self.panel.toggle_organ_xray();
            return;
        }
        self.release_input();
        if self.page == Page::Rhodes && self.panel.xray() {
            self.panel.toggle_xray();
        } else if let Some(stage) = &mut self.stage {
            stage.toggle();
        }
    }
    // The panel has no text fields. Keep the Mac keys playable while
    // adjusting a dial, using the same input path as the on-screen keys.
    fn play_key(&mut self, code: u16, pressed: bool, queue: &Queue) -> bool {
        let Some(i) = [0, 13, 1, 14, 2, 3, 17, 5, 16, 4, 32, 38, 40]
            .iter()
            .position(|&k| k == code)
        else {
            return false;
        };
        if !pressed {
            if let Some((ch, n)) = self.typed[i].take() {
                queue.push(0, &[0x80 + ch, n, 64]);
            }
        } else if self.typed[i].is_none() {
            let (ch, root) = if self.scope.is_some() {
                // Separate owners let the two ends of the keyboard
                // overlap when changing octave with a key held.
                (i as u8 + 1, (60 + 12 * self.jump_octave) as u8)
            } else if self.page.playable() && self.input == Input::Keyboard {
                let ch = if self.page == Page::Organ {
                    3 + self.panel.controls.console.get(rhodium::organ::FOCUS)
                } else {
                    0
                };
                (ch, if ch == 5 { 36 } else { 60 })
            } else {
                return true;
            };
            let n = root + i as u8;
            self.typed[i] = Some((ch, n));
            queue.push(0, &[0x90 + ch, n, 84]);
        }
        true
    }
    fn untype(&mut self) {
        for key in &mut self.typed {
            if let Some((ch, n)) = key.take() {
                MOUSE.push(0, &[0x80 + ch, n, 64]);
            }
        }
    }
    fn lift(&mut self) {
        if let Some((ch, key)) = self.key.take() {
            MOUSE.push(0, &[0x80 + ch, key, 64]);
        }
    }
    fn press(&mut self, note: u8) {
        self.press_on(0, note)
    }
    fn press_on(&mut self, ch: u8, note: u8) {
        if self.key != Some((ch, note)) {
            self.lift();
            if self.session.is_some() {
                MOUSE.push(0, &[0x90 + ch, note, 92]);
                self.key = Some((ch, note));
            }
        }
    }
    fn set_touch(&mut self, x: f64) {
        let step = ((x - TOUCH_CENTRE) / TOUCH_STEP).round().clamp(-4., 4.) as i8;
        self.panel.set_touch(self.page == Page::Grand, step);
    }
    fn open_settings(&mut self) {
        self.organ_detail = None;
        self.settings = true;
    }
    fn panel_press(&mut self, p: Point, bounds: Rect) {
        let layout = PanelLayout::new(bounds, self.page);
        let local = layout.local(p);
        let Point { x, y } = local;
        self.stop_drag();
        if x.abs() > 256.
            || y < layout.top
            || y > layout.bottom
            || (x - 221.).hypot(y - layout.top - 36.) <= 18.
        {
            self.settings = false;
            self.panel.checkpoint();
        } else if self.page == Page::Organ && self.organ_detail.is_some() {
            self.detail_press(local);
        } else if (y - INPUT_Y).abs() <= 19. && (x + 120.5).abs() <= 104. {
            let input = if x < -120.5 {
                Input::Midi
            } else {
                Input::Keyboard
            };
            if self.requested != Some(input) {
                self.requested = Some(input);
                self.input = input;
                self.lift();
                self.untype();
                self.scan();
            }
        } else if matches!(self.page, Page::Rhodes | Page::Organ) && over_xray(local) {
            if self.page == Page::Organ {
                self.panel.toggle_organ_xray();
            } else {
                self.panel.toggle_xray();
            }
            self.settings = false;
        } else if matches!(self.page, Page::Rhodes | Page::Organ)
            && (y - XRAY_Y).abs() <= 19.
            && x.abs() <= 91.
        {
            let preset = if x < 0. { Preset::Lush } else { Preset::Dry };
            if self.page == Page::Organ {
                self.panel.select_organ(preset);
            } else {
                self.panel.select(preset);
            }
        } else if self.page == Page::Organ {
            self.organ_panel_press(local, p.y);
        } else if (x - TOUCH_CENTRE).abs() <= 105.
            && (y - 105.).abs() < 20.
            && self.panel.connected()
            && self
                .panel
                .automatic_touch(self.page == Page::Grand)
                .is_none()
        {
            self.drag = Some(Drag::Touch);
            self.set_touch(x);
        } else if self.page == Page::Grand {
            if (x - AMBIENCE_X).hypot(y - DIAL_Y) < 44. {
                self.drag = Some(Drag::Ambience(p.y, self.panel.controls.ambience().1));
            } else if (y - DIAL_Y).abs() <= 19. {
                if let Some(&(_, room, _)) = ROOMS
                    .iter()
                    .find(|(cx, ..)| (x - cx).abs() <= ROOM_WIDTH / 2.)
                {
                    self.panel.set_ambience(room, room.amount());
                }
            }
        } else if self.page == Page::Rhodes {
            if (y - FEEL_Y).abs() <= 18. && x.abs() <= FEEL_SWITCH_X + 24. {
                self.panel.toggle_feel();
            } else if let Some(i) = DIALS
                .iter()
                .position(|(cx, _)| (x - cx).hypot(y - DIAL_Y) < 44.)
            {
                self.drag = Some(Drag::Studio(i, p.y, self.panel.controls.levels()[i]));
            }
        }
    }
    fn reset_drag(&mut self) {
        match self.drag {
            Some(Drag::Orbit(_)) => {
                if let Some(rig) = &mut self.console_rig {
                    rig.toggle()
                }
            }
            Some(Drag::OrganDial(d, ..)) => d.reset(
                &self.panel.controls.console,
                self.panel.organ_preset.organ(),
            ),
            Some(Drag::Drawbar(i, _) | Drag::Console(i, _, _)) => self
                .panel
                .controls
                .console
                .set(i, self.panel.organ_preset.organ()[i]),
            Some(Drag::Studio(i, ..)) => self.panel.turn(i, self.panel.preset.levels()[i]),
            Some(Drag::Ambience(..)) => {
                let (room, _) = self.panel.controls.ambience();
                self.panel.set_ambience(room, room.amount());
            }
            Some(Drag::Touch) => {
                let grand = self.page == Page::Grand;
                self.panel.set_touch(grand, self.panel.default_touch(grand));
            }
            _ => return,
        }
        self.stop_drag();
    }
    fn dragging(&mut self, p: Point, b: Rect) -> bool {
        let dial =
            |y: f64, base: u16| (f64::from(base) + 6. * (y - p.y)).round().clamp(0., 1000.) as u16;
        match self.drag {
            Some(Drag::OrganDial(d, y, base)) => {
                d.turn(&self.panel.controls.console, dial(y, base))
            }
            Some(Drag::Drawbar(i, r)) => self.panel.controls.console.set(
                i,
                organ::bar_value(PanelLayout::new(b, self.page).local(p), r),
            ),
            Some(Drag::Console(i, y, base)) => {
                let max = rhodium::organ::limit(i) as f64;
                let amount = if i == rhodium::organ::EXPRESSION {
                    (y - p.y) / 105.
                } else {
                    (p.y - y) / 62.
                };
                self.panel
                    .controls
                    .console
                    .set(i, (base as f64 + amount * max).round().clamp(0., max) as u8)
            }
            Some(Drag::Orbit(prev)) => {
                if let Some(rig) = &mut self.console_rig {
                    rig.orbit(p.x - prev.x, p.y - prev.y)
                }
                self.drag = Some(Drag::Orbit(p));
            }
            Some(Drag::Start) => {}
            Some(Drag::Hardware(i, y, base)) => knob(i).store(
                (base as f64 + 6. * (y - p.y)).clamp(0., 1000.) as u32,
                Relaxed,
            ),
            Some(Drag::Studio(i, y, base)) => self.panel.turn(i, dial(y, base)),
            Some(Drag::Ambience(y, base)) => {
                self.panel
                    .set_ambience(self.panel.controls.ambience().0, dial(y, base));
            }
            Some(Drag::Touch) => self.set_touch(PanelLayout::new(b, self.page).local(p).x),
            None => return false,
        }
        true
    }
    fn overlay_click(&mut self, p: Point, b: Rect) -> bool {
        let x = p.x - b.s.w * 0.5;
        let y = p.y - b.s.h * 0.5;
        if self.settings {
            self.panel_press(p, b);
            return true;
        }
        if self.alpha > 0.02 && (13. ..56.).contains(&p.y) && x.abs() < SELECTOR_EDGE {
            if x >= SETTINGS_X {
                self.open_settings();
            } else if let Some((_, _, _, page)) = BUTTONS
                .iter()
                .find(|(cx, w, _, _)| (x - cx).abs() <= w * 0.5)
            {
                match page {
                    Page::Local => self.local(),
                    Page::Grand => self.choose(true),
                    Page::Organ => self.select_organ(),
                    _ => self.choose(false),
                }
            }
            return true;
        }
        if self.page == Page::Library
            && self.progress.is_none()
            && x.abs() < 125.
            && (31. ..81.).contains(&y)
        {
            self.begin(true);
            return true;
        }
        !self.page.playable()
    }
}
fn knob(i: usize) -> &'static AtomicU32 {
    if i == 0 {
        &VOLUME
    } else {
        &BASS
    }
}
fn black(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::new());}
unsafe fn invalidate(v: Id) {
    send!(v,"setNeedsDisplay:",bool=>true);
}
extern "C" fn flipped(_: Id, _: Id) -> bool {
    true
}
extern "C" fn draw(v: Id, _: Id, _rect: Rect) {
    unsafe {
        let ctx = obj!(class!("NSGraphicsContext"), "currentContext");
        let g = obj!(ctx, "CGContext");
        let bounds = msg!(Rect, v, "bounds");
        STATE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                if let Some(scope) = &mut s.scope {
                    stage::draw_scope(g, bounds, scope);
                    return;
                }
                if s.page == Page::Organ {
                    paint::draw_organ(g, bounds, &mut s);
                } else if s.page != Page::Library {
                    if let Some(stage) = &mut s.stage {
                        stage.draw(g, bounds);
                    }
                } else {
                    fill(g, bounds, 0);
                }
                overlay(g, bounds, &s);
            }
        });
    }
}
extern "C" fn mouse(v: Id, action: Id, e: Id) {
    unsafe {
        let pos = msg!(Point, e, "locationInWindow");
        let p = msg!(Point,v,"convertPoint:fromView:",Point=>pos,Id=>null_mut());
        let b = msg!(Rect, v, "bounds");
        STATE.with_borrow_mut(|s| {
            if s.scope.is_some() {
                if action == sel!("mouseUp:") {
                    s.lift()
                } else if action == sel!("mouseDown:") || action == sel!("mouseDragged:") {
                    let key = (p.x / b.s.w * 48.).clamp(0., 48.).round() as u8;
                    s.press(36 + key);
                }
                return;
            }
            s.reveal();
            s.cursor = p;
            if action == sel!("mouseMoved:") {
                if s.settings
                    && s.page == Page::Rhodes
                    && !s.panel.xray()
                    && over_xray(PanelLayout::new(b, s.page).local(p))
                {
                    stage::prepare_xray();
                }
                return;
            }
            if action == sel!("mouseUp:") {
                s.lift();
                s.stop_drag();
                if s.settings {
                    s.panel.checkpoint();
                }
                return;
            }
            if s.dragging(p, b) {
                return;
            }
            let down = action == sel!("mouseDown:");
            if down && s.overlay_click(p, b) {
                if msg!(isize, e, "clickCount") == 2 {
                    s.reset_drag();
                }
                return;
            }
            if !s.page.playable() || s.settings {
                return;
            }
            if s.page == Page::Organ {
                s.organ_press(p, b, down);
                if down && msg!(isize, e, "clickCount") == 2 {
                    s.reset_drag()
                }
                return;
            }
            match s.stage.as_ref().and_then(|stage| stage.pick(p, b)) {
                Some(i @ (stage::LEVEL | stage::BOOST)) if down && s.page == Page::Rhodes => {
                    s.drag = Some(Drag::Hardware(
                        i - stage::LEVEL,
                        p.y,
                        knob(i - stage::LEVEL).load(Relaxed),
                    ))
                }
                Some(i) if down || s.key.is_some() => match s.page {
                    Page::Grand if i < GRAND_KEYS => s.press(21 + i as u8),
                    Page::Rhodes if i < KEYS => s.press(LOW + i as u8),
                    _ => s.lift(),
                },
                None if down && msg!(isize, e, "clickCount") == 2 => s.camera(),
                _ => s.lift(),
            }
        });
        invalidate(v);
    }
}
extern "C" fn command(v: Id, action: Id, e: Id) {
    unsafe {
        STATE.with_borrow_mut(|s| {
            s.reveal();
            if action == sel!("keyDown:") || action == sel!("keyUp:") {
                let key = msg!(u16, e, "keyCode");
                let pressed = action == sel!("keyDown:");
                if pressed {
                    if msg!(bool, e, "isARepeat") {
                        return;
                    }
                    let flags = msg!(usize, e, "modifierFlags");
                    let text = obj!(e, "charactersIgnoringModifiers");
                    // Allow Shift and Caps Lock. Command, Option and
                    // Control shortcuts never contribute to the code.
                    let letter = if flags & (0b111 << 18) == 0 && msg!(usize, text, "length") == 1 {
                        msg!(u16, text, "characterAtIndex:", usize => 0)
                    } else { 0 };
                    if s.secret_key(key, letter) {
                        return;
                    }
                }
                if s.play_key(key, pressed, &MOUSE) || !pressed || s.scope.is_some() {
                    return;
                }
                match key {
                    18 => s.choose(false),
                    19 => s.choose(true),
                    20 => s.local(),
                    21 => s.select_organ(),
                    49 if s.page == Page::Organ => {
                        let c = &s.panel.controls.console;
                        let i = rhodium::organ::FAST;
                        c.speed(1 - c.get(i));
                    },
                    53 if s.settings => {
                        s.stop_drag();
                        s.settings = false;
                        s.panel.checkpoint();
                    },
                    53 if s.page == Page::Library => s.choose(false),
                    53=>{
                       let win=obj!(v,"window");
                       if msg!(usize,win,"styleMask") & (1<<14)!=0{
                           send!(win,"performSelector:withObject:afterDelay:",Id=>sel!("toggleFullScreen:"),Id=>null_mut(),f64=>0.);
                       }
                    },
                    _ => (),
                }
                return;
            }
            s.code = Default::default();
            if s.scope.is_some() {
                s.toggle_jump();
            }
            s.lift();
            s.stop_drag();
            if action == sel!("switchAngle:") {
                s.camera();
            } else if action == sel!("selectStage:") {
                s.choose(false);
            } else if action == sel!("selectLocal:") {
                s.local();
            } else if action == sel!("selectOrgan:") {
                s.select_organ();
            } else if action == sel!("selectGrand:") {
                s.choose(true);
            } else {
                if s.settings {
                    s.settings = false;
                    s.panel.checkpoint();
                } else {
                    s.open_settings();
                }
            }
        });
        invalidate(v);
    }
}
#[repr(C)]
struct FrameRateRange {
    min: f32,
    max: f32,
    preferred: f32,
}

extern "C" fn display_frame(v: Id, _: Id, link: Id) {
    unsafe {
        let time = msg!(f64, link, "targetTimestamp");
        if STATE.with_borrow_mut(|s| {
            s.display_frames += 1;
            s.last_display = Some(Instant::now());
            s.animate(Some(time))
        }) {
            invalidate(v);
        }
    }
}

// Display links pause when the view is hidden. Keep audio, device changes
// and the library task on the independent timer, including on macOS 13.
unsafe fn link_display(view: Id) {
    if !msg!(bool,view,"respondsToSelector:",Id=>sel!("displayLinkWithTarget:selector:")) {
        return;
    }
    let link = obj!(view,"displayLinkWithTarget:selector:",Id=>view,Id=>sel!("displayFrame:"));
    if link.is_null() {
        return;
    }
    let range = FrameRateRange {
        min: 30.,
        max: 60.,
        preferred: 60.,
    };
    send!(link,"setPreferredFrameRateRange:",FrameRateRange=>range);
    send!(link,"addToRunLoop:forMode:",Id=>obj!(class!("NSRunLoop"),"mainRunLoop"),Id=>NSRunLoopCommonModes);
    STATE.with_borrow_mut(|s| s.display_linked = true);
}
extern "C" fn timer(v: Id, _: Id, _t: Id) {
    unsafe {
        let (redraw, pending) = STATE.with_borrow_mut(|s| (s.tick(), s.initial_full_screen));
        // AppKit can decline a toggle while activation or a Spaces transition
        // is in progress. Retry once only if full screen was never entered.
        if let Some((start, retried)) = pending {
            let win = obj!(v, "window");
            let app = obj!(class!("NSApplication"), "sharedApplication");
            let ready = msg!(bool, app, "isActive") && msg!(bool, win, "isKeyWindow");
            let elapsed = start.elapsed();
            if msg!(usize, win, "styleMask") & (1 << 14) != 0 || elapsed > Duration::from_secs(4) {
                STATE.with_borrow_mut(|s| s.initial_full_screen = None);
            } else if ready && elapsed >= Duration::from_millis(if retried { 1450 } else { 300 }) {
                STATE.with_borrow_mut(|s| {
                    s.initial_full_screen = if retried {
                        None
                    } else {
                        Some((Instant::now(), true))
                    }
                });
                send!(win,"performSelector:withObject:afterDelay:",Id=>sel!("toggleFullScreen:"),Id=>null_mut(),f64=>0.);
            }
        }
        if redraw {
            invalidate(v);
        }
    }
}
extern "C" fn lifecycle(v: Id, action: Id, _: Id) {
    unsafe {
        STATE.with_borrow_mut(|s| {
            if action == sel!("wake:") {
                s.sleeping = false;
                s.scan();
            } else if action == sel!("windowDidResignKey:") {
                s.code = Default::default();
                s.lift();
                s.untype();
                s.stop_drag();
            } else {
                if action == sel!("applicationWillTerminate:") {
                    s.task = None;
                }
                s.sleeping = true;
                s.close();
                s.status = "Sleeping".into();
            }
        });
        invalidate(v);
    }
}
extern "C" fn verify_screen(v: Id, _: Id, _: Id) {
    unsafe {
        let win = obj!(v, "window");
        let b = msg!(Rect, v, "bounds");
        let screen = msg!(Rect, obj!(win, "screen"), "frame");
        let full = msg!(usize, win, "styleMask") & (1 << 14) != 0;
        let app = obj!(class!("NSApplication"), "sharedApplication");
        println!(
            "Active {}, key window {}, pending {}",
            msg!(bool, app, "isActive"),
            msg!(bool, win, "isKeyWindow"),
            STATE.with_borrow(|s| s.initial_full_screen.is_some())
        );
        println!(
            "Full screen {full}, view {} × {}, display {} × {}",
            b.s.w, b.s.h, screen.s.w, screen.s.h
        );
        let active = STATE.with_borrow(|s| {
            println!(
                "Display link {}, {} frames",
                s.display_linked, s.display_frames
            );
            !s.display_linked || s.display_frames > 0
        });
        if !active || !full || b.s.w < screen.s.w - 1. || b.s.h < screen.s.h * 0.9 {
            std::process::exit(1);
        }
        send!(obj!(class!("NSApplication"),"sharedApplication"),"terminate:",Id=>v);
    }
}
extern "C" fn quit(_: Id, _: Id, _: Id) -> bool {
    true
}
unsafe fn make_view(frame: Rect) -> Id {
    let c = objc_allocateClassPair(class!("NSView"), cstr!("RhodiumPanel"), 0);
    macro_rules! method {
        ($sel:literal,$imp:ident,$enc:literal) => {
            assert!(class_addMethod(
                c,
                sel!($sel),
                $imp as *const c_void,
                cstr!($enc)
            ))
        };
    }
    method!("isFlipped", flipped, "B@:");
    method!("drawRect:", draw, "v@:{CGRect={CGPoint=dd}{CGSize=dd}}");
    method!("rightMouseDown:", command, "v@:@");
    method!("switchAngle:", command, "v@:@");
    method!("selectStage:", command, "v@:@");
    method!("selectLocal:", command, "v@:@");
    method!("selectOrgan:", command, "v@:@");
    method!("selectGrand:", command, "v@:@");
    method!("mouseMoved:", mouse, "v@:@");
    method!("acceptsFirstResponder", flipped, "B@:");
    method!("keyDown:", command, "v@:@");
    method!("keyUp:", command, "v@:@");
    method!("routing:", command, "v@:@");
    method!("mouseDown:", mouse, "v@:@");
    method!("mouseUp:", mouse, "v@:@");
    method!("mouseDragged:", mouse, "v@:@");
    method!("verifyScreen:", verify_screen, "v@:@");
    method!("displayFrame:", display_frame, "v@:@");
    method!("refresh:", timer, "v@:@");
    method!("sleep:", lifecycle, "v@:@");
    method!("wake:", lifecycle, "v@:@");
    method!("windowDidResignKey:", lifecycle, "v@:@");
    method!(
        "applicationShouldTerminateAfterLastWindowClosed:",
        quit,
        "B@:@"
    );
    method!("applicationWillTerminate:", lifecycle, "v@:@");
    objc_registerClassPair(c);
    obj!(obj!(c,"alloc"),"initWithFrame:",Rect=>frame)
}
unsafe fn menu(app: Id, view: Id) {
    let main = obj!(class!("NSMenu"), "new");
    let item = obj!(class!("NSMenuItem"), "new");
    send!(main,"addItem:",Id=>item);
    let menu = obj!(class!("NSMenu"), "new");
    for (name, action, key) in [
        ("Input…", sel!("routing:"), ","),
        ("Switch Camera", sel!("switchAngle:"), "k"),
        ("Rhodes", sel!("selectStage:"), "1"),
        ("Grand Piano", sel!("selectGrand:"), "2"),
        ("Hammond B3", sel!("selectOrgan:"), "4"),
        ("Local", sel!("selectLocal:"), "3"),
    ] {
        let entry =
            obj!(menu,"addItemWithTitle:action:keyEquivalent:",Id=>ns(name),Id=>action,Id=>ns(key));
        send!(entry,"setTarget:",Id=>view);
    }
    send!(menu,"addItem:",Id=>obj!(class!("NSMenuItem"),"separatorItem"));
    for (name, action, key) in [
        ("Toggle Full Screen", sel!("toggleFullScreen:"), "f"),
        ("Hide Rhodium", sel!("hide:"), "h"),
        ("Quit Rhodium", sel!("terminate:"), "q"),
    ] {
        obj!(menu,"addItemWithTitle:action:keyEquivalent:",Id=>ns(name),Id=>action,Id=>ns(key));
    }
    send!(item,"setSubmenu:",Id=>menu);
    send!(app,"setMainMenu:",Id=>main);
}
// Exercise the same Local target as a mouse click, using only the diagnostic
// session supplied by the virtual MIDI test. No real piano is selected.
pub(super) fn check_local(session: Session) {
    let mut state = State::new();
    state.session = Some(session);
    state.alpha = 1.;
    assert!(state.overlay_click(pt(W / 2. + BUTTONS[3].0, 35.), rect(0., 0., W, H)));
    assert_eq!(state.page, Page::Local);
    assert!(state.session.is_none());
    state.scan();
    assert!(state.session.is_none() && state.status.starts_with("Local"));
}

pub fn run() {
    unsafe {
        let arg = std::env::args().nth(1).unwrap_or_default();
        if arg == "--self-test" {
            test_callback();
            return;
        }
        if arg == "--silent-check" {
            silent_check();
            return;
        }
        if arg == "--devices" {
            let _client = Client::open();
            println!("{:?}\n{:?}", sources(), outputs());
            return;
        }
        let pool = obj!(class!("NSAutoreleasePool"), "new");
        let app = obj!(class!("NSApplication"), "sharedApplication");
        let frame = rect(0., 0., W, H);
        let view = make_view(frame);
        if arg != "--icon" {
            STATE.with_borrow_mut(|s| {
                if !arg.starts_with("--organ") {
                    let mut stage = Rig::new(arg.starts_with("--grand"));
                    stage.preview(&arg);
                    s.stage = Some(stage);
                }
                if matches!(
                    arg.as_str(),
                    "--selector" | "--library" | "--grand-menu" | "--progress" | "--local"
                ) {
                    s.alpha = 1.;
                }
                if matches!(arg.as_str(), "--library" | "--progress") {
                    s.page = Page::Library;
                }
                if arg == "--local" {
                    s.local();
                }
                if arg.starts_with("--grand") {
                    s.page = Page::Grand;
                }
                if arg.starts_with("--organ") {
                    s.select_organ();
                    s.alpha = 1.;
                    if arg == "--organ-xray" {
                        s.panel.toggle_organ_xray();
                        let mut engine = rhodium::organ::Organ::new(48000.);
                        for (part, key) in [(2, 41), (1, 57), (1, 65), (0, 72), (0, 76)] {
                            engine.note(part, key, true)
                        }
                        for _ in 0..4800 {
                            engine.sample();
                        }
                        s.panel.controls.console.publish(engine.motion());
                    }
                    s.animate(None);
                }
                if arg == "--progress" {
                    s.progress = Some(("Downloading", 0.415));
                }
            });
        }
        if matches!(
            arg.as_str(),
            "--snapshot"
                | "--icon"
                | "--settings"
                | "--settings-usb"
                | "--stage"
                | "--playing"
                | "--keys"
                | "--keys-playing"
                | "--selector"
                | "--library"
                | "--progress"
                | "--grand"
                | "--grand-menu"
                | "--grand-settings"
                | "--grand-playing"
                | "--tracking"
                | "--xray"
                | "--organ"
                | "--organ-settings"
                | "--organ-xray"
                | "--local"
                | "--left"
                | "--right"
        ) {
            snapshot(view, &arg);
            send!(pool, "drain");
            return;
        }
        if arg != "--window-test" {
            msg!(bool,app,"setActivationPolicy:",isize=>0);
        }
        menu(app, view);
        let window = obj!(obj!(class!("NSWindow"),"alloc"),"initWithContentRect:styleMask:backing:defer:",Rect=>frame,usize=>1|2|4|8|32768,usize=>2,bool=>false);
        send!(window,"setTitle:",Id=>ns("Rhodium"));
        send!(window,"setTitleVisibility:",isize=>1);
        send!(window,"setTitlebarAppearsTransparent:",bool=>true);
        send!(window,"setContentView:",Id=>view);
        send!(window,"setAcceptsMouseMovedEvents:",bool=>true);
        msg!(bool,window,"makeFirstResponder:",Id=>view);
        send!(window,"setCollectionBehavior:",usize=>1<<7);
        send!(window,"setBackgroundColor:",Id=>obj!(class!("NSColor"),"blackColor"));
        send!(window,"setContentMinSize:",Size=>Size{w:784.,h:280.});
        send!(window,"setDelegate:",Id=>view);
        send!(app,"setDelegate:",Id=>view);
        let center = obj!(
            obj!(class!("NSWorkspace"), "sharedWorkspace"),
            "notificationCenter"
        );
        for (name, action) in [
            (NSWorkspaceWillSleepNotification, sel!("sleep:")),
            (NSWorkspaceDidWakeNotification, sel!("wake:")),
        ] {
            send!(center,"addObserver:selector:name:object:",Id=>view,Id=>action,Id=>name,Id=>null_mut());
        }
        let timer = obj!(class!("NSTimer"),"timerWithTimeInterval:target:selector:userInfo:repeats:",f64=>1./60.,Id=>view,Id=>sel!("refresh:"),Id=>null_mut(),bool=>true);
        send!(obj!(class!("NSRunLoop"),"mainRunLoop"),"addTimer:forMode:",Id=>timer,Id=>NSRunLoopCommonModes);
        if arg == "--window-test" {
            STATE.with_borrow_mut(|s| {
                s.last = Instant::now() - Duration::from_secs(2);
            });
            let until = obj!(class!("NSDate"),"dateWithTimeIntervalSinceNow:",f64=>0.12);
            send!(obj!(class!("NSRunLoop"),"mainRunLoop"),"runUntilDate:",Id=>until);
            STATE.with_borrow(|s| {
                assert!(
                    s.last.elapsed() < Duration::from_secs(1),
                    "refresh timer missing"
                )
            });

            send!(window, "display");
            assert_eq!(obj!(window, "contentView"), view);
            assert_eq!(obj!(app, "delegate"), view);
            let b = msg!(Rect, view, "bounds");
            assert!(b.s.w > 700. && b.s.h > 275.);
            send!(view,"switchAngle:",Id=>null_mut());
            STATE.with_borrow(|s| assert!(s.stage.as_ref().unwrap().pinned()));
            send!(window, "display");
            send!(view,"routing:",Id=>null_mut());
            STATE.with_borrow(|s| assert!(s.settings));
            send!(view,"routing:",Id=>null_mut());
            STATE.with_borrow_mut(|s| {
                assert!(!s.settings);
                s.press(60);
                assert!(!s.settings);
                s.settings = true;
            });
            invalidate(view);
            send!(window, "display");
            println!(
                "AppKit window {} × {}, native delegates and routing view ready",
                b.s.w, b.s.h
            );
            send!(window,"setDelegate:",Id=>null_mut());
            send!(app,"setDelegate:",Id=>null_mut());
            send!(pool, "drain");
            return;
        }
        send!(window, "center");
        send!(window,"makeKeyAndOrderFront:",Id=>null_mut());
        send!(app,"activateIgnoringOtherApps:",bool=>true);
        link_display(view);
        if arg == "--fullscreen-test" {
            send!(view,"performSelector:withObject:afterDelay:",Id=>sel!("verifyScreen:"),Id=>null_mut(),f64=>4.0);
        } else {
            STATE.with_borrow_mut(|s| {
                s.panel = Settings::open();
                s.client = Some(Client::open());
                s.scan();
            });
        }
        STATE.with_borrow_mut(|s| s.initial_full_screen = Some((Instant::now(), false)));
        send!(app, "run");
        send!(pool, "drain");
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organ_preset_buttons_and_controls_follow_the_rhodes_layout() {
        use rhodium::organ::{FOCUS, LOWER, ROOM, START};
        for b in [rect(0., 0., 784., 280.), rect(0., 0., W, H)] {
            let mut s = State::new();
            s.page = Page::Organ;
            s.open_settings();
            let layout = PanelLayout::new(b, Page::Rhodes);
            let at = |x: f64, y: f64| {
                pt(
                    layout.origin.x + x * layout.scale,
                    layout.origin.y + y * layout.scale,
                )
            };
            let c = s.panel.controls.console.clone();
            for (x, preset) in [(44., Preset::Dry), (44., Preset::Dry), (-44., Preset::Lush)] {
                c.set(ROOM, 99);
                assert!(s.overlay_click(at(x, XRAY_Y), b));
                assert!(s.settings);
                assert_eq!(s.panel.organ_preset, preset);
                assert_eq!(c.panel(), preset.organ());
                for (i, (x, _)) in DIALS.into_iter().enumerate() {
                    s.overlay_click(at(x, DIAL_Y), b);
                    assert!(
                        matches!(s.drag, Some(Drag::OrganDial(d, ..)) if d == organ::Dial::ALL[i])
                    );
                    assert!(s.dragging(at(x, DIAL_Y - 100.), b));
                    s.reset_drag();
                    assert_eq!(c.panel(), preset.organ());
                }
            }
            s.overlay_click(at(organ::PART_X, INPUT_Y), b);
            assert_eq!(c.get(FOCUS), 1);
            s.overlay_click(at(0., organ::MORE_Y), b);
            assert_eq!(s.organ_detail, Some(organ::Detail::Lower));
            s.overlay_click(at(203., -40.), b);
            assert_eq!(c.get(LOWER), 11);
            s.overlay_click(at(-200., 24.), b);
            assert_eq!(c.get(29), 0);
            assert!(s.dragging(at(-200., 150.), b));
            assert_eq!(c.get(29), 8);
            s.stop_drag();
            s.overlay_click(at(112., -91.), b);
            assert_eq!(s.organ_detail, Some(organ::Detail::Switches));
            s.overlay_click(at(159., 177.), b);
            assert_eq!(c.get(START), 1);
            s.stop_drag();
            assert_eq!(c.get(START), 0);
            s.overlay_click(at(-188., XRAY_Y), b);
            assert!(s.organ_detail.is_none() && s.settings);
            s.overlay_click(at(XRAY_X, XRAY_Y), b);
            assert!(s.panel.organ_xray && !s.settings && !s.panel.xray());
            s.open_settings();
            s.overlay_click(at(0., organ::MORE_Y), b);
            s.overlay_click(at(221., XRAY_Y), b);
            assert!(!s.settings);
            s.open_settings();
            assert!(s.organ_detail.is_none());
        }
    }

    #[test]
    fn audition_from_settings_keeps_the_panel_open_and_ignores_key_repeat() {
        let mut state = State::new();
        let q = Queue::new();
        state.settings = true;
        assert!(state.play_key(0, true, &q));
        state.panel.select(Preset::Dry);
        assert!(state.play_key(0, true, &q));
        state.panel.turn(1, 320);
        assert!(state.play_key(0, false, &q));
        assert!(state.settings && state.typed[0].is_none());
        state.input = Input::Midi;
        state.play_key(0, true, &q);
        state.input = Input::Keyboard;
        state.page = Page::Local;
        state.play_key(0, true, &q);
        assert!(!state.play_key(53, true, &q));
        let mut velocities = vec![];
        q.events(1, &mut Decoder::default(), |event| match event {
            Event::Note(60, v, _) => velocities.push(v),
            _ => panic!("unexpected keyboard event"),
        });
        assert_eq!(velocities, [84. / 127., 0.]);
        assert_eq!(state.panel.controls.touch.count(), 0);
    }

    #[test]
    fn selector_and_inactivity() {
        let mut s = State::new();
        let b = rect(0., 0., W, H);
        assert_eq!(s.alpha, 0.);
        s.last = Instant::now();
        s.reveal();
        s.tick();
        assert!(s.alpha > 0.);
        s.last_input = Instant::now() - Duration::from_secs(5);
        for _ in 0..20 {
            s.tick();
        }
        assert_eq!(s.alpha, 0.);
        assert!(!s.overlay_click(pt(W / 2., 35.), b));
        s.alpha = 1.;
        assert!(s.overlay_click(pt(W / 2. + BUTTONS[1].0, 35.), b));
        assert_eq!(s.page, Page::Library);
        s.last_input = Instant::now() - Duration::from_secs(5);
        for _ in 0..22 {
            s.tick();
        }
        assert_eq!(s.alpha, 0.);
        assert!(!s.settings);
        s.alpha = 1.;
        assert!(s.overlay_click(pt(W / 2. + BUTTONS[2].0, 35.), b));
        assert_eq!(s.page, Page::Organ);
        assert!(s.animate(None));
        assert!(s.console_rig.is_some());
        s.camera();
        assert!(s.panel.organ_xray && s.animate(None) && s.animate(None));
        assert!(s.overlay_click(pt(W / 2. + BUTTONS[3].0, 35.), b));
        assert_eq!(s.page, Page::Local);
        s.scan();
        assert!(s.session.is_none());
        s.choose(false);
        assert_eq!(s.page, Page::Rhodes);
        s.press(60);
        assert!(!s.settings);
    }
    #[test]
    fn automatic_routing() {
        let mut d = Device {
            id: 1,
            name: "Studio Keys".into(),
            info: "Test instruments".into(),
            dest: 2,
            hz: 44100.,
            physical: true,
            primary: false,
        };
        let one = std::slice::from_ref(&d);
        assert_eq!(auto_input(one, &[]), Some(d.clone()));
        assert!(matched(&d, one).is_some());
        let mut usb = d.clone();
        usb.info = "Acme Corporation".into();
        usb.name = "Digital Piano".into();
        usb.hz = 48000.;
        let mut midi = d.clone();
        midi.info = "Acme".into();
        midi.name = "Acme Digital Piano Port 1".into();
        let ins = std::slice::from_ref(&midi);
        let outs = std::slice::from_ref(&usb);
        let automatic = Route::detect(None, ins, outs);
        assert_eq!(automatic.input, Input::Midi);
        assert_eq!(automatic.midi, Some(midi.clone()));
        assert!(automatic.usb && automatic.audio == Some(usb.clone()));
        let keyboard = Route::detect(Some(Input::Keyboard), ins, outs);
        assert!(keyboard.midi.is_none() && keyboard.usb && keyboard.audio == Some(usb.clone()));
        let unplugged = Route::detect(None, &[], &[]);
        assert_eq!(unplugged.input, Input::Keyboard);
        assert!(matched(&d, &[d.clone(), d.clone()]).is_none());
        assert!(auto_input(&[d.clone(), d.clone()], one).is_none());
        let mut output = d.clone();
        output.name = "Computer Audio".into();
        output.primary = true;
        let outs = std::slice::from_ref(&output);
        assert!(matched(&d, outs).is_none());
        assert_eq!(default_output(outs), Some(output.clone()));
        let route = Route::detect(None, one, outs);
        assert!(!route.usb && route.midi.is_some() && route.audio == Some(output));
        d.physical = false;
        d.dest = 0;
        assert_eq!(auto_input(std::slice::from_ref(&d), &[]), Some(d.clone()));
        assert!(matched(&d, std::slice::from_ref(&d)).is_none());
    }
    #[test]
    fn controls_match_the_faceplate_in_a_small_window_and_full_size() {
        for b in [rect(0., 0., 784., 280.), rect(0., 0., W, H)] {
            let mut s = State::new();
            s.settings = true;
            s.panel.connect(Some((77, 3)));
            let layout = PanelLayout::new(b, Page::Rhodes);
            let at = |x: f64, y: f64| {
                pt(
                    layout.origin.x + x * layout.scale,
                    layout.origin.y + y * layout.scale,
                )
            };
            assert!(at(0., -180.).y >= 0. && at(0., layout.bottom).y <= b.s.h);
            assert!(s.panel.replicating());
            s.overlay_click(at(FEEL_SWITCH_X, FEEL_Y), b);
            assert!(!s.panel.replicating() && s.settings);
            s.overlay_click(at(99., 105.), b);
            assert_eq!(s.panel.touch(false), -1);
            s.overlay_click(at(-70., FEEL_Y), b);
            assert!(s.panel.replicating() && s.settings);
            s.overlay_click(at(209., 105.), b);
            assert!(!s.dragging(at(33., 105.), b));
            s.reset_drag();
            assert_eq!(s.panel.touch(false), -1);
            s.overlay_click(at(FEEL_SWITCH_X, FEEL_Y), b);
            assert_eq!(s.panel.touch(false), -1);
            s.overlay_click(at(44., -144.), b);
            assert_eq!(s.panel.controls.levels(), rhodium::studio::DRY);
            for (i, (x, _)) in DIALS.into_iter().enumerate() {
                s.overlay_click(at(x, DIAL_Y), b);
                assert!(s.dragging(at(x, DIAL_Y - 50.), b));
                assert!(s.panel.controls.levels()[i] > 0);
                s.reset_drag();
                assert_eq!(s.panel.controls.levels(), rhodium::studio::DRY);
            }
            s.overlay_click(at(-44., -144.), b);
            assert_eq!(s.panel.controls.levels(), rhodium::studio::LUSH);
            s.overlay_click(at(33., 105.), b);
            assert_eq!(s.panel.touch(false), -4);
            s.dragging(at(290., 105.), b);
            assert_eq!(s.panel.touch(false), 4);
            s.reset_drag();
            assert_eq!(s.panel.touch(false), 3);
            s.overlay_click(at(FEEL_SWITCH_X, FEEL_Y), b);
            assert!(s.panel.replicating());
            for expected in [true, false] {
                s.overlay_click(at(XRAY_X, XRAY_Y), b);
                assert_eq!(s.panel.xray(), expected);
                assert!(!s.settings && s.drag.is_none());
                s.settings = true;
            }
            s.overlay_click(at(221., -144.), b);
            assert!(!s.settings);
            s.settings = true;
            s.page = Page::Grand;
            let compact = PanelLayout::new(b, s.page);
            let at = |x: f64, y: f64| {
                pt(
                    compact.origin.x + x * compact.scale,
                    compact.origin.y + y * compact.scale,
                )
            };
            for (x, room, _) in ROOMS {
                s.overlay_click(at(x, DIAL_Y), b);
                assert_eq!(s.panel.controls.ambience(), (room, room.amount()));
                s.overlay_click(at(AMBIENCE_X, DIAL_Y), b);
                assert!(s.dragging(at(AMBIENCE_X, DIAL_Y + 350.), b));
                assert_eq!(s.panel.controls.ambience(), (room, 0));
                assert!(s.dragging(at(AMBIENCE_X, DIAL_Y - 350.), b));
                assert_eq!(s.panel.controls.ambience(), (room, 1000));
                s.reset_drag();
                assert_eq!(s.panel.controls.ambience(), (room, room.amount()));
            }
            assert_eq!(s.panel.controls.levels(), rhodium::studio::LUSH);
            s.overlay_click(at(209., 105.), b);
            assert_eq!(s.panel.touch(true), 4);
            assert_eq!(s.panel.touch(false), 3);
        }
    }
    #[test]
    fn routing_buttons() {
        let mut s = State::new();
        s.alpha = 1.;
        let b = rect(0., 0., W, H);
        s.overlay_click(pt(W / 2. + SETTINGS_X + 6., 35.), b);
        assert!(s.settings);
        let layout = PanelLayout::new(b, s.page);
        for (dx, input, _) in INPUT_SEGMENTS {
            s.overlay_click(
                pt(
                    layout.origin.x + dx * layout.scale,
                    layout.origin.y + INPUT_Y * layout.scale,
                ),
                b,
            );
            assert_eq!(s.input, input);
            assert_eq!(s.requested, Some(input));
            assert!(s.settings);
        }
        s.overlay_click(pt(0., 0.), b);
        assert!(!s.settings);
    }
}

#[cfg(test)]
mod walkthrough {
    use super::*;
    // Runs only against the test library in target/grand. Uses the same
    // selector, installer worker, audio callback and CC decoder as the app.
    #[test]
    #[ignore = "requires the Accurate Salamander archive or an internet connection"]
    fn first_use() {
        let mut s = State::new();
        let b = rect(0., 0., W, H);
        s.alpha = 1.;
        let cached = install::installed();
        assert!(s.overlay_click(pt(W / 2. + BUTTONS[1].0, 35.), b));
        if !cached {
            assert!(s.task.is_none());
            assert!(s.overlay_click(pt(W / 2., H / 2. + 52.), b));
        }
        let start = Instant::now();
        let mut prev = "";
        while s.task.is_some() {
            s.update_task();
            if let Some((status, _)) = s.progress {
                if status != prev {
                    println!("{status}");
                    prev = status;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(s.error.is_none(), "{:?}", s.error);
        assert_eq!(s.page, Page::Grand);
        assert!(grand::SELECTED.load(Acquire));
        println!(
            "Ready in {:?}, previously installed {cached}",
            start.elapsed()
        );
        let mut settings = Settings::default();
        settings.set_ambience(Room::Recital, 0);
        let audio = passage(&settings, 7, 13700, |ms| {
            s.stage.as_mut().unwrap().walkthrough_frame(ms);
        });
        s.local();
        assert_eq!(s.page, Page::Local);
        s.choose(false);
        assert!(!s.stage.as_ref().unwrap().grand());
        assert!(!grand::SELECTED.load(Acquire));
        s.choose(true);
        assert_eq!(s.page, Page::Grand);
        assert!(s.task.is_none());
        std::fs::create_dir_all("dist").unwrap();
        write_wave("dist/Grand Piano.wav", &audio);
    }

    fn passage(
        settings: &Settings,
        bars: usize,
        duration: usize,
        mut frame: impl FnMut(usize),
    ) -> Vec<u8> {
        let mut player = Player::with_controls(48000., settings.controls.clone());
        let mut events = Vec::<(usize, [u8; 3])>::new();
        let mut key = |time: usize, n: u8, vel: u8, len: usize| {
            events.push((time, [144, n, vel]));
            events.push((time + len, [128, n, 64]));
        };
        for (i, (left, right, melody)) in [
            ([38, 45, 52], [57, 60, 65], [76, 74, 72, 69]),
            ([31, 43, 50], [55, 59, 65], [74, 71, 69, 67]),
            ([36, 43, 52], [55, 59, 64], [72, 76, 79, 83]),
            ([33, 40, 48], [55, 60, 64], [81, 79, 76, 72]),
            ([29, 36, 45], [53, 57, 64], [79, 77, 76, 74]),
            ([31, 38, 47], [55, 59, 65], [74, 72, 71, 67]),
            ([36, 43, 52], [55, 59, 64], [72, 76, 79, 86]),
        ]
        .into_iter()
        .take(bars)
        .enumerate()
        {
            let t = 120 + i * 1570;
            let accent = [0, 3, 7, 1, 10, 6, 0][i];
            for j in 0..3 {
                key(t + [0, 196, 400][j], left[j], [67, 48, 56][j] + accent, 600);
            }
            for j in 0..3 {
                key(t + 46 + j * 24, right[j], [50, 54, 61][j] + accent, 940);
            }
            for j in 0..4 {
                key(
                    t + [90, 604, 804, 1200][j],
                    melody[j],
                    [81, 67, 74, 58][j] + accent,
                    if i == 6 {
                        1300
                    } else {
                        [470, 176, 340, 280][j]
                    },
                );
            }
        }
        for i in 0..bars {
            let t = 120 + i * 1570;
            events.push((t + 12, [176, 64, 127]));
            events.push((t + if i == 6 { 3130 } else { 1545 }, [176, 64, 0]));
        }
        events.sort_by_key(|e| e.0);
        let mut events = events.into_iter().peekable();
        let mut audio = Vec::new();
        let mut peak = 0f32;
        let mut width = 0.;
        for ms in 0..duration {
            while let Some((_, packet)) = events.next_if(|e| e.0 == ms) {
                MIDI.push(0, &packet);
            }
            let mut block = [0.; 96];
            player.render(&mut block);
            if ms % 25 == 0 {
                frame(ms);
            }
            for frame in block.as_chunks::<2>().0 {
                width += (frame[0] - frame[1]).abs();
                for &sample in frame {
                    assert!(sample.is_finite() && sample.abs() <= 1.);
                    peak = peak.max(sample.abs());
                    let q = (sample * 8388607.).round() as i32;
                    audio.extend_from_slice(&q.to_le_bytes()[..3]);
                }
            }
        }
        println!("Stereo preview peak {peak:.4}");
        assert!(width > 10. && peak > 0.015);
        audio
    }

    fn write_wave(path: &str, audio: &[u8]) {
        use std::io::Write;
        let mut f = std::fs::File::create(path).unwrap();
        let bytes = audio.len() as u32;
        for data in [
            &b"RIFF"[..],
            &(bytes + 36).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &1u16.to_le_bytes(),
            &2u16.to_le_bytes(),
            &48000u32.to_le_bytes(),
            &288000u32.to_le_bytes(),
            &6u16.to_le_bytes(),
            &24u16.to_le_bytes(),
            b"data",
            &bytes.to_le_bytes(),
            audio,
        ] {
            f.write_all(data).unwrap();
        }
    }

    #[test]
    #[ignore = "requires the isolated first_use piano bank"]
    fn grand_ambience_preview() {
        assert!(install::installed());
        let task = Task::begin(false);
        loop {
            if let Update::Complete(result) = task.updates.recv().unwrap() {
                result.unwrap();
                break;
            }
        }
        grand::SELECTED.store(true, Release);
        std::fs::create_dir_all("target/ambience").unwrap();
        let mut settings = Settings::default();
        settings.set_ambience(Room::Recital, 0);
        let direct = passage(&settings, 7, 15700, |_| {});
        write_wave("target/ambience/Direct.wav", &direct);
        let mut comparison = passage(&settings, 2, 5000, |_| {});
        for room in Room::ALL {
            settings.set_ambience(room, room.amount());
            let audio = passage(&settings, 7, 15700, |_| {});
            // The first strike at 120 ms must precede even the closest reflection.
            let onset = 130 * 48 * 6;
            assert!(direct[..onset].iter().any(|&x| x != 0));
            assert!(audio[..onset] == direct[..onset]);
            assert!(audio[onset..] != direct[onset..]);
            write_wave(&format!("target/ambience/{room:?}.wav"), &audio);
            comparison.extend(passage(&settings, 2, 5000, |_| {}));
        }
        write_wave("target/ambience/Rooms.wav", &comparison);

        // All Sound Off must silence both the piano and a room change in flight.
        let mut player = Player::with_controls(48000., settings.controls.clone());
        let mut block = [0.; 256];
        MIDI.push(0, &[144, 60, 100]);
        for _ in 0..75 {
            player.render(&mut block);
        }
        settings.set_ambience(Room::Studio, 1000);
        player.render(&mut block);
        assert!(block.iter().any(|x| x.abs() > 0.0001));
        MIDI.push(0, &[176, 120, 0]);
        for _ in 0..100 {
            player.render(&mut block);
            assert!(block.iter().all(|&x| x == 0.));
        }
        grand::SELECTED.store(false, Release);
    }
}
