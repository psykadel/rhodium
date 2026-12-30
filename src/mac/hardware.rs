//! Minimal declarations from CoreAudio, AudioToolbox and CoreMIDI SDK headers.
//! Device discovery, connection changes and disposal are confined to AppKit.
use super::*;
use std::{mem::size_of, thread::sleep, time::Duration};

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}
fn code(c: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*c)
}
fn addr(s: &[u8; 4]) -> Address {
    Address {
        selector: code(s),
        scope: code(b"glob"),
        element: 0,
    }
}
#[repr(C)]
struct Buffer {
    channels: u32,
    bytes: u32,
    data: *mut f32,
}
#[repr(C)]
struct List {
    count: u32,
    buffer: Buffer,
}
type Render = unsafe extern "C" fn(Id, *mut u32, Id, u32, u32, *mut List) -> Status;
#[repr(C)]
struct Callback {
    render: Render,
    context: Id,
}
#[repr(C)]
struct Description {
    kind: u32,
    sub: u32,
    maker: u32,
    flags: u32,
    mask: u32,
}
#[repr(C)]
struct Format {
    hz: f64,
    format: u32,
    flags: u32,
    bpp: u32,
    fpp: u32,
    bpf: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        obj: u32,
        address: &Address,
        n: u32,
        q: Id,
        out: &mut u32,
    ) -> Status;
    fn AudioObjectGetPropertyData(
        obj: u32,
        address: &Address,
        n: u32,
        q: Id,
        size: &mut u32,
        out: Id,
    ) -> Status;
    fn AudioObjectSetPropertyData(
        obj: u32,
        address: &Address,
        n: u32,
        q: Id,
        size: u32,
        data: *const c_void,
    ) -> Status;
}
#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioComponentFindNext(prev: Id, desc: &Description) -> Id;
    fn AudioComponentInstanceNew(component: Id, out: &mut Id) -> Status;
    fn AudioComponentInstanceDispose(unit: Id) -> Status;
    fn AudioUnitSetProperty(
        unit: Id,
        key: u32,
        scope: u32,
        element: u32,
        data: *const c_void,
        n: u32,
    ) -> Status;
    fn AudioUnitInitialize(unit: Id) -> Status;
    fn AudioUnitUninitialize(unit: Id) -> Status;
    fn AudioOutputUnitStart(unit: Id) -> Status;
    fn AudioOutputUnitStop(unit: Id) -> Status;
}
#[link(name = "CoreMIDI", kind = "framework")]
extern "C" {
    static kMIDIPropertyDisplayName: Id;
    static kMIDIPropertyManufacturer: Id;
    static kMIDIPropertyModel: Id;
    static kMIDIPropertyOffline: Id;
    static kMIDIPropertyUniqueID: Id;
    fn MIDIClientCreate(name: Id, notify: Id, ctx: Id, client: &mut u32) -> Status;
    fn MIDIClientDispose(client: u32) -> Status;
    fn MIDIInputPortCreate(
        client: u32,
        name: Id,
        read: unsafe extern "C" fn(*const u8, Id, Id),
        ctx: Id,
        out: &mut u32,
    ) -> Status;
    fn MIDIOutputPortCreate(client: u32, name: Id, out: &mut u32) -> Status;
    fn MIDIPortConnectSource(port: u32, src: u32, ctx: Id) -> Status;
    fn MIDIPortDisconnectSource(port: u32, src: u32) -> Status;
    fn MIDIPortDispose(port: u32) -> Status;
    fn MIDIGetNumberOfSources() -> usize;
    fn MIDIGetSource(index: usize) -> u32;
    fn MIDIEndpointGetEntity(endpoint: u32, entity: &mut u32) -> Status;
    fn MIDIEntityGetDevice(entity: u32, dev: &mut u32) -> Status;
    fn MIDIEntityGetDestination(entity: u32, index: usize) -> u32;
    fn MIDIObjectGetStringProperty(obj: u32, key: Id, out: &mut Id) -> Status;
    fn MIDIObjectGetIntegerProperty(obj: u32, key: Id, out: &mut i32) -> Status;
    fn MIDISend(port: u32, dest: u32, list: *const u32) -> Status;
}
unsafe fn property<T: Default>(id: u32, s: &[u8; 4]) -> T {
    let mut v = T::default();
    let mut n = size_of::<T>() as u32;
    if AudioObjectGetPropertyData(
        id,
        &addr(s),
        0,
        null_mut(),
        &mut n,
        (&mut v as *mut T).cast(),
    ) == 0
        && n as usize == size_of::<T>()
    {
        v
    } else {
        T::default()
    }
}
unsafe fn frames(id: u32, n: u32) -> bool {
    AudioObjectSetPropertyData(
        id,
        &addr(b"fsiz"),
        0,
        null_mut(),
        4,
        (&n as *const u32).cast(),
    ) == 0
}

// A 64-frame period at 48 kHz is 1.33 ms. Keep that same processing
// window at double and quadruple rates. Leave shorter user buffers alone.
pub(super) fn preferred_frames(hz: f64) -> u32 {
    if hz <= 48_000. {
        64
    } else if hz <= 96_000. {
        128
    } else {
        256
    }
}

unsafe fn prop(id: u32, key: Id) -> String {
    let mut s = null_mut();
    if id != 0 && MIDIObjectGetStringProperty(id, key, &mut s) == 0 {
        take_string(s)
    } else {
        String::new()
    }
}
fn clean(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}
#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub id: u32,
    pub name: String,
    pub info: String,
    pub dest: u32,
    pub hz: f64,
    pub physical: bool,
    pub primary: bool,
}
impl Device {
    fn initial_touch(&self) -> i8 {
        let label = clean(&format!("{} {}", self.name, self.info));
        if self.physical
            && (label.contains("clavinova")
                || label.starts_with("clp")
                || label.contains("yamahaclp")
                || (label.contains("yamaha") && label.contains("piano")))
        {
            3
        } else {
            0
        }
    }
    pub fn profile(&self) -> (i32, i8) {
        let mut key = 0;
        unsafe {
            if MIDIObjectGetIntegerProperty(self.id, kMIDIPropertyUniqueID, &mut key) != 0 {
                key = self.id as i32;
            }
        }
        (key, self.initial_touch())
    }
}
pub fn outputs() -> Vec<Device> {
    unsafe {
        let a = addr(b"dev#");
        let mut bytes = 0;
        if AudioObjectGetPropertyDataSize(1, &a, 0, null_mut(), &mut bytes) != 0 {
            return vec![];
        }
        let mut ids = vec![0u32; bytes as usize / 4];
        if AudioObjectGetPropertyData(1, &a, 0, null_mut(), &mut bytes, ids.as_mut_ptr().cast())
            != 0
        {
            return vec![];
        }
        ids.into_iter()
            .filter_map(|id| {
                let mut s = addr(b"stm#");
                s.scope = code(b"outp");
                let mut size = 0;
                if AudioObjectGetPropertyDataSize(id, &s, 0, null_mut(), &mut size) != 0
                    || size == 0
                    || property::<u32>(id, b"livn") == 0
                {
                    return None;
                }
                let hz = property::<f64>(id, b"nsrt");
                if !(32000.0..=192000.0).contains(&hz) {
                    return None;
                }
                let name = take_string(property(id, b"lnam"));
                let info = take_string(property(id, b"lmak"));
                let usb = property::<u32>(id, b"tran") == code(b"usb ");
                Some(Device {
                    id,
                    name,
                    info,
                    hz,
                    dest: 0,
                    physical: usb,
                    primary: id == property::<u32>(1, b"dOut"),
                })
            })
            .collect()
    }
}
pub fn sources() -> Vec<Device> {
    unsafe {
        (0..MIDIGetNumberOfSources())
            .filter_map(|i| {
                let id = MIDIGetSource(i);
                let mut e = 0;
                let mut dev = 0;
                let mut offline = 0;
                MIDIEndpointGetEntity(id, &mut e);
                if e != 0 {
                    MIDIEntityGetDevice(e, &mut dev);
                }
                MIDIObjectGetIntegerProperty(id, kMIDIPropertyOffline, &mut offline);
                if id == 0 || offline != 0 {
                    return None;
                }
                let dest = if e != 0 {
                    MIDIEntityGetDestination(e, 0)
                } else {
                    0
                };
                let name = prop(id, kMIDIPropertyDisplayName);
                let info = format!(
                    "{} {} {}",
                    prop(dev, kMIDIPropertyManufacturer),
                    prop(dev, kMIDIPropertyModel),
                    prop(id, kMIDIPropertyManufacturer)
                );
                Some(Device {
                    id,
                    name,
                    info,
                    dest,
                    hz: 0.,
                    physical: dev != 0,
                    primary: false,
                })
            })
            .collect()
    }
}
// Only a unique matching hardware pair can receive Local Control messages.
// A plain MIDI controller also works with a completely unrelated audio output.
fn same_instrument(input: &Device, output: &Device) -> bool {
    if !input.physical || !output.physical {
        return false;
    }
    fn label(name: &str) -> String {
        let mut s = clean(name);
        for suffix in [
            "port1", "midi1", "midiin", "midi", "usbaudio", "audio", "usb",
        ] {
            if let Some(t) = s.strip_suffix(suffix) {
                s = t.into();
            }
        }
        s
    }
    let a = label(&input.name);
    let b = label(&output.name);
    let mut brand = clean(&output.info);
    for suffix in ["corporation", "limited", "inc", "corp", "ltd"] {
        if let Some(short) = brand.strip_suffix(suffix) {
            brand = short.into();
        }
    }
    let common = brand.len() >= 3 && clean(&input.info).contains(&brand);
    let generic = |s: &str| {
        matches!(
            s,
            "" | "piano"
                | "digitalpiano"
                | "keyboard"
                | "controller"
                | "device"
                | "interface"
                | "port"
        )
    };
    if a == b && !generic(&a) {
        return true;
    }
    if common {
        let x = a.strip_prefix(&brand).unwrap_or(&a);
        let y = b.strip_prefix(&brand).unwrap_or(&b);
        if x == y && !x.is_empty() {
            return true;
        }
        if (x.contains("piano") || y.contains("piano")) && (generic(x) || generic(y)) {
            return true;
        }
        if y.len() >= 4 && !generic(y) && clean(&input.info).contains(y) {
            return true;
        }
    }
    false
}
pub fn auto_input(ins: &[Device], outs: &[Device]) -> Option<Device> {
    let hardware = ins.iter().filter(|i| i.physical).collect::<Vec<_>>();
    if hardware.len() == 1 {
        return Some(hardware[0].clone());
    }
    if ins.len() == 1 {
        return Some(ins[0].clone());
    }
    let paired = hardware
        .into_iter()
        .filter(|i| outs.iter().any(|o| same_instrument(i, o)))
        .collect::<Vec<_>>();
    if let [only] = &paired[..] {
        Some((*only).clone())
    } else {
        None
    }
}
pub fn matched(input: &Device, outs: &[Device]) -> Option<Device> {
    let mut candidates = outs.iter().filter(|o| same_instrument(input, o));
    let first = candidates.next()?;
    candidates.next().is_none().then(|| first.clone())
}
pub fn default_output(outs: &[Device]) -> Option<Device> {
    outs.iter().find(|o| o.primary).cloned()
}
// Follow CoreMIDI MIDIPacketNext. Only ARM rounds the next packet up to 4 bytes.
// Packet data may contain several messages or partial running-status messages.
unsafe extern "C" fn receive(list: *const u8, _ctx: Id, token: Id) {
    if token as usize != TOKEN.load(Acquire) || token.is_null() || list.is_null() {
        return;
    }
    let count = list.cast::<u32>().read_unaligned();
    let mut p = list.add(4);
    for _ in 0..count {
        let time = p.cast::<u64>().read_unaligned();
        let n = p.add(8).cast::<u16>().read_unaligned() as usize;
        MIDI.push(time, std::slice::from_raw_parts(p.add(10), n));
        let stride = 10 + n;
        #[cfg(target_arch = "aarch64")]
        let stride = (stride + 3) & !3;
        p = p.add(stride);
    }
}
unsafe extern "C" fn render(
    ctx: Id,
    _flags: *mut u32,
    _stamp: Id,
    _bus: u32,
    n: u32,
    out: *mut List,
) -> Status {
    if out.is_null() || (*out).count != 1 {
        return -50;
    }
    let b = &mut (*out).buffer;
    if b.channels != 2 || b.bytes < n * 8 || b.data.is_null() {
        return -50;
    }
    let data = std::slice::from_raw_parts_mut(b.data, 2 * n as usize);
    (&mut *ctx.cast::<Player>()).render(data);
    if MUTE_TEST.load(Relaxed) {
        data.fill(0.);
    }
    0
}
fn check(code: Status, op: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("{op} ({code})"))
    }
}
unsafe fn set<T>(unit: Id, key: u32, scope: u32, value: &T) -> Result<()> {
    check(
        AudioUnitSetProperty(
            unit,
            key,
            scope,
            0,
            (value as *const T).cast(),
            size_of::<T>() as u32,
        ),
        "Audio format",
    )
}
pub struct Client(pub u32);
impl Client {
    pub fn open() -> Self {
        unsafe {
            let mut c = 0;
            let name = cf("Rhodium");
            MIDIClientCreate(name, null_mut(), null_mut(), &mut c);
            CFRelease(name);
            Self(c)
        }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                MIDIClientDispose(self.0);
            }
        }
    }
}

pub struct Session {
    pub input: Option<Device>,
    pub output: Device,
    pub block: u32,
    unit: Id,
    player: *mut Player,
    port: u32,
    control: u32,
    old: u32,
    pub local_off: bool,
    pub managed: bool,
    started: bool,
}
impl Session {
    pub fn open(
        client: &Client,
        input: Option<Device>,
        output: Device,
        manage: bool,
        controls: Arc<Controls>,
    ) -> Result<Self> {
        unsafe {
            static NEXT: AtomicUsize = AtomicUsize::new(1);
            let mut s = Self {
                unit: null_mut(),
                player: null_mut(),
                input,
                output,
                port: 0,
                control: 0,
                local_off: false,
                managed: manage,
                old: 0,
                block: 0,
                started: false,
            };
            let id = s.output.id;
            let desc = Description {
                kind: code(b"auou"),
                sub: code(b"ahal"),
                maker: code(b"appl"),
                flags: 0,
                mask: 0,
            };
            let component = AudioComponentFindNext(null_mut(), &desc);
            if component.is_null() {
                return Err("Core Audio unavailable".into());
            }
            check(
                AudioComponentInstanceNew(component, &mut s.unit),
                "Open audio",
            )?;
            set(s.unit, 2000, 0, &id)?;
            let fmt = Format {
                hz: s.output.hz,
                format: code(b"lpcm"),
                flags: 9,
                bpp: 8,
                fpp: 1,
                bpf: 8,
                channels: 2,
                bits: 32,
                reserved: 0,
            };
            set(s.unit, 8, 1, &fmt)?;
            if s.managed {
                let old = property::<u32>(id, b"fsiz");
                let target = preferred_frames(s.output.hz);
                if (old > target && frames(id, target))
                    || (old > target * 2 && frames(id, target * 2))
                {
                    s.old = old;
                }
            }
            s.block = property(id, b"fsiz");
            s.player = Box::into_raw(Box::new(Player::with_controls(s.output.hz, controls)));
            set(
                s.unit,
                23,
                1,
                &Callback {
                    render,
                    context: s.player.cast(),
                },
            )?;
            check(AudioUnitInitialize(s.unit), "Prepare audio")?;
            if let Some(m) = &s.input {
                let name = cf("Rhodium");
                let status = MIDIInputPortCreate(client.0, name, receive, null_mut(), &mut s.port);
                CFRelease(name);
                check(status, "Open MIDI")?;
                if s.managed {
                    if !m.physical || !s.output.physical || m.dest == 0 {
                        return Err("Select a matched USB instrument".into());
                    }
                    let name = cf("Local Control");
                    let status = MIDIOutputPortCreate(client.0, name, &mut s.control);
                    CFRelease(name);
                    check(status, "Open Local Control")?;
                }
                let token = NEXT.fetch_add(1, Relaxed);
                TOKEN.store(token, Release);
                check(
                    MIDIPortConnectSource(s.port, m.id, token as Id),
                    "Connect MIDI",
                )?;
            }
            MIDI.clear();
            MOUSE.clear();
            FADE.store(false, Relaxed);
            BEAT.store(0, Release);
            MISSES.store(0, Relaxed);
            check(AudioOutputUnitStart(s.unit), "Start audio")?;
            s.started = true;
            Ok(s)
        }
    }
    pub fn arm(&mut self) -> Result<()> {
        if self.managed && !self.local_off && BEAT.load(Acquire) >= 2 {
            self.local(false)?;
            self.local_off = true;
        }
        Ok(())
    }
    fn local(&self, on: bool) -> Result<()> {
        let Some(input) = &self.input else {
            return Ok(());
        };
        // One packet, timestamp zero, CC122 on the basic channel.
        let list = [
            1u32,
            0,
            0,
            u32::from_le_bytes([3, 0, 0xb0, 122]),
            if on { 127 } else { 0 },
        ];
        check(
            unsafe { MIDISend(self.control, input.dest, list.as_ptr()) },
            "Local Control",
        )
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            TOKEN.store(0, Release);
            if self.started {
                FADE.store(true, Release);
                sleep(Duration::from_millis(12));
            }
            if self.local_off {
                if self.local(true).is_err() {
                    let _ = self.local(true);
                }
                sleep(Duration::from_millis(6));
            }
            if self.port != 0 {
                if let Some(m) = &self.input {
                    MIDIPortDisconnectSource(self.port, m.id);
                }
                MIDIPortDispose(self.port);
            }
            if self.control != 0 {
                MIDIPortDispose(self.control);
            }
            if !self.unit.is_null() {
                if self.started {
                    AudioOutputUnitStop(self.unit);
                }
                AudioUnitUninitialize(self.unit);
                let disposed = AudioComponentInstanceDispose(self.unit) == 0;
                if disposed && !self.player.is_null() {
                    drop(Box::from_raw(self.player));
                }
            }
            if self.old > 0 && property::<u32>(self.output.id, b"fsiz") == self.block {
                frames(self.output.id, self.old);
            }
            for l in &LIGHTS {
                l.store(false, Relaxed);
            }
            for i in 0..KEYS {
                HELD[i].store(false, Relaxed);
                ATTACK[i].store(0, Release);
            }
            grand_motion(Event::Reset);
            PEDAL.store(0, Relaxed);
            SUSTAIN.store(false, Relaxed);
        }
    }
}
pub fn test_callback() {
    let mut panel = settings::Settings::default();
    panel.connect(Some((1, 3)));
    let mut player = Player::with_controls(44100., panel.controls.clone());
    let mut buf = [0f32; 128];
    let mut check_peak = 0f32;
    let mut side = 0f32;
    TOKEN.store(1, Release);
    let mut out = List {
        count: 1,
        buffer: Buffer {
            channels: 2,
            bytes: 512,
            data: buf.as_mut_ptr(),
        },
    };
    let list = [1u32, 0, 0, u32::from_le_bytes([3, 0, 144, 60]), 103];
    unsafe {
        receive(list.as_ptr().cast(), null_mut(), 1 as Id);
    }
    for _ in 0..100 {
        let code = unsafe {
            render(
                (&mut player as *mut Player).cast(),
                null_mut(),
                null_mut(),
                0,
                64,
                &mut out,
            )
        };
        assert_eq!(code, 0);
        for lr in buf.as_chunks::<2>().0 {
            assert!(lr.iter().all(|s| s.is_finite() && s.abs() <= 1.));
            side = side.max((lr[0] - lr[1]).abs());
            check_peak = lr[0].abs().max(check_peak);
        }
    }
    assert!(check_peak > 0.001 && side > 0.001);
    assert_eq!(panel.controls.touch.count(), 1);
    assert!(panel.controls.touch.last(false).unwrap().1 > 103);
    panel.select(settings::Preset::Dry);
    MOUSE.push(0, &[0x90, 65, 82]);
    for _ in 0..24 {
        player.render(&mut buf);
    }
    assert!(buf.as_chunks::<2>().0.iter().all(|lr| lr[0] == lr[1]));
    assert!(buf.iter().any(|s| s.abs() > 0.001));
    assert_eq!(panel.controls.touch.count(), 1);
    MIDI.push(0, &[0xb0, 120, 0]);
    player.render(&mut buf);
    assert!(buf.iter().all(|&v| v == 0.));
    // Exercise the same real-time routing and crossfade as the Hammond B3 selector.
    // The three parts must play together without affecting piano touch learning.
    console::SELECTED.store(true, Release);
    MIDI.push(0, &[0x90, 60, 91, 0x91, 55, 76, 0x92, 36, 94, 0xb0, 1, 127]);
    for _ in 0..20 {
        player.render(&mut buf);
    }
    let motion = panel.controls.console.motion();
    assert_eq!(motion.held, [60, 55, 36].map(|n| 1u128 << (n - LOW)));
    assert!(motion.rotors[0].1 > 40. && motion.rotors[1].1 > 36.);
    assert!(buf.iter().any(|s| s.abs() > 0.001));
    check_organ_keys(&mut player);
    // Enter over the organ, then return while both input sources are
    // playing. The hidden mode must capture the actual output and leave
    // both the manual state and the piano touch profile alone.
    panel.controls.jump.store(true, Release);
    MIDI.push(0, &[0x99, 63, 92]);
    MOUSE.push(0, &[0x91, 68, 84]);
    for _ in 0..40 {
        player.render(&mut buf);
    }
    assert!(buf.iter().any(|s| s.abs() > 0.001));
    let mut scope = rhodium::jump::spectrum::Spectrum::default();
    assert!(scope.update(&panel.controls.spectrum));
    assert!(scope.row(0).iter().any(|&v| v > 0.1));
    panel.controls.jump.store(false, Release);
    for _ in 0..8 {
        player.render(&mut buf);
    }
    assert_eq!(panel.controls.console.motion().held, [0; 3]);
    assert!(buf.iter().all(|&s| s == 0.));
    assert_eq!(panel.controls.touch.count(), 1);
    console::SELECTED.store(false, Release);
    for _ in 0..8 {
        player.render(&mut buf);
    }
    assert_eq!(player.organ.engine.motion().held, [0; 3]);
    assert!(buf.iter().all(|&v| v == 0.));
    println!("MIDI packet → Lush stereo, peak {check_peak:.4}. Dry, touch, panic, organ and synth routing verified. No audio device opened.");
}

// The engine tests exercise individual contacts. Check the complete path
// from a MIDI channel through the player to the samples and the X-ray state.
fn check_organ_keys(player: &mut Player) {
    use std::time::Instant;
    const FRAMES: usize = 64;
    const HELD_BLOCKS: usize = 12;
    const BLOCKS: usize = HELD_BLOCKS + 4;
    let console = player.controls.console.clone();
    let mut buf = [0.; 2 * FRAMES];
    for preset in [settings::Preset::Dry, settings::Preset::Lush] {
        console.recall(preset.organ());
        let mut times = Vec::with_capacity(3 * KEYS * BLOCKS);
        for ch in 0..3 {
            for key in LOW..=HIGH {
                // Clear the previous room tail so it cannot mask a silent key.
                MIDI.push(0, &[0xb0, 120, 0]);
                player.render(&mut buf);
                assert!(buf.iter().all(|&x| x == 0.));
                MIDI.push(0, &[0x90 | ch, key, 84]);
                let mut peak = 0_f32;
                for block in 0..BLOCKS {
                    if block == HELD_BLOCKS {
                        MIDI.push(0, &[0x80 | ch, key, 64]);
                    }
                    let start = Instant::now();
                    player.render(&mut buf);
                    times.push(start.elapsed());
                    if block == 0 {
                        let mut held = [0; 3];
                        held[usize::from(ch)] = 1u128 << (key - LOW);
                        assert_eq!(console.motion().held, held);
                    }
                    for sample in buf {
                        assert!(sample.is_finite() && sample.abs() <= 1.);
                        if block < HELD_BLOCKS {
                            peak = peak.max(sample.abs());
                        }
                    }
                }
                assert!(peak > 0.001, "{preset:?}, part {ch}, silent key {key}");
                assert_eq!(console.motion().held, [0; 3]);
            }
        }
        times.sort_unstable();
        println!(
            "Hammond {preset:?}, {KEYS} keys on all three parts, {FRAMES} frames at 44.1 kHz, median {:?}, p99 {:?}",
            times[times.len() / 2],
            times[times.len() * 99 / 100]
        );
    }
}

// Manual host integration test. Only a temporary virtual MIDI source and
// the specifically named loopback output are allowed. Force silence at sink.
#[link(name = "CoreMIDI", kind = "framework")]
extern "C" {
    fn MIDISourceCreate(client: u32, name: Id, out: &mut u32) -> Status;
    fn MIDIDestinationCreate(
        client: u32,
        name: Id,
        read: unsafe extern "C" fn(*const u8, Id, Id),
        ctx: Id,
        out: &mut u32,
    ) -> Status;
    fn MIDIReceived(src: u32, list: *const u32) -> Status;
    fn MIDIEndpointDispose(ep: u32) -> Status;
}
static LOCAL_LOG: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn test_destination(p: *const u8, _: Id, _: Id) {
    if p.is_null()
        || p.cast::<u32>().read_unaligned() != 1
        || p.add(12).cast::<u16>().read_unaligned() != 3
    {
        return;
    }
    let msg = std::slice::from_raw_parts(p.add(14), 3);
    if msg[0] == 0xb0 && msg[1] == 122 {
        let value = match msg[2] {
            0 => 1,
            127 => 2,
            _ => 0,
        };
        LOCAL_LOG
            .try_update(AcqRel, Acquire, |old| Some(old * 10 + value))
            .ok();
    }
}
pub fn silent_check() {
    unsafe {
        MUTE_TEST.store(true, Release);
        let client = Client::open();
        let name = cf("Rhodium diagnostic source");
        let mut ep = 0;
        check(
            MIDISourceCreate(client.0, name, &mut ep),
            "Temporary MIDI source",
        )
        .unwrap();
        CFRelease(name);
        let name = cf("Rhodium diagnostic receiver");
        let mut sink = 0;
        check(
            MIDIDestinationCreate(client.0, name, test_destination, null_mut(), &mut sink),
            "Test destination",
        )
        .unwrap();
        CFRelease(name);
        let audio = outputs()
            .into_iter()
            .find(|d| d.name == "BlackHole 2ch" && d.info.contains("Existential Audio"))
            .expect("BlackHole 2ch");
        let input = Device {
            id: ep,
            name: "Test".into(),
            info: String::new(),
            dest: sink,
            hz: 0.,
            physical: false,
            primary: false,
        };
        let mut s =
            Session::open(&client, Some(input), audio, false, Controls::isolated()).unwrap();
        let name = cf("Rhodium loopback control");
        check(
            MIDIOutputPortCreate(client.0, name, &mut s.control),
            "Test port",
        )
        .unwrap();
        CFRelease(name);
        s.managed = true;
        sleep(Duration::from_millis(200));
        s.arm().unwrap();
        let packet = [1u32, 0, 0, u32::from_le_bytes([3, 0, 144, 60]), 103];
        check(MIDIReceived(ep, packet.as_ptr()), "MIDIReceived").unwrap();
        sleep(Duration::from_millis(300));
        let count = BEAT.load(Acquire);
        let active = LIGHTS[(60 - LOW) as usize].load(Acquire);
        let packet = [1u32, 0, 0, u32::from_le_bytes([3, 0, 128, 60]), 64];
        check(MIDIReceived(ep, packet.as_ptr()), "MIDIReceived").unwrap();
        sleep(Duration::from_millis(500));
        println!("Muted HAL test, {} Hz, {} frames, {} callbacks, note on {}, note off {}, processing overruns {}",s.output.hz,s.block,BEAT.load(Acquire),active,!LIGHTS[(60 - LOW) as usize].load(Acquire),MISSES.load(Acquire));
        let released = !LIGHTS[(60 - LOW) as usize].load(Acquire);
        let send = |status: u8, k: u8, value: u8| {
            let msg = [
                1u32,
                0,
                0,
                u32::from_le_bytes([3, 0, status, k]),
                value as u32,
            ];
            check(MIDIReceived(ep, msg.as_ptr()), "Stress packet").unwrap();
        };
        let before = BEAT.load(Acquire);
        send(176, 64, 127);
        for key in LOW..=HIGH {
            send(144, key, 104);
        }
        sleep(Duration::from_millis(420));
        let physically_down = HELD.iter().all(|h| h.load(Acquire));
        let voices = LIGHTS.iter().filter(|l| l.load(Acquire)).count();
        for key in LOW..=HIGH {
            send(128, key, 64);
        }
        sleep(Duration::from_millis(90));
        let sustain = SUSTAIN.load(Acquire);
        let lifted = HELD.iter().all(|h| !h.load(Acquire)) && PEDAL.load(Acquire) == 127;
        for _ in 0..3 {
            for key in LOW..=HIGH {
                send(144, key, 91);
                send(128, key, 64);
            }
            sleep(Duration::from_millis(350));
        }
        send(176, 64, 0);
        sleep(Duration::from_millis(500));
        let clear = LIGHTS.iter().all(|l| !l.load(Acquire));
        println!("Stress test, {} callbacks, {voices} keys, sustain {sustain}, released {clear}, processing overruns {}",BEAT.load(Acquire)-before,MISSES.load(Acquire));
        super::ui::check_local(s);
        sleep(Duration::from_millis(80));
        MIDIEndpointDispose(ep);
        MIDIEndpointDispose(sink);
        assert!(
            physically_down && lifted,
            "Key movement should be independent of sustain"
        );
        assert!(released && voices == KEYS && sustain && clear);
        assert_eq!(LOCAL_LOG.load(Acquire), 12);
        println!("Virtual destination received CC122 Off then On.");
        assert!(count > 2 && active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_physical_piano_can_start_with_a_lighter_rhodes_touch() {
        let mut source = Device {
            id: 1,
            name: "Digital Piano".into(),
            info: "YAMAHA".into(),
            dest: 0,
            hz: 0.,
            physical: true,
            primary: false,
        };
        assert_eq!(source.initial_touch(), 3);
        source.name = "Clavinova".into();
        source.info.clear();
        assert_eq!(source.initial_touch(), 3);
        source.physical = false;
        assert_eq!(source.initial_touch(), 0);
        source.physical = true;
        source.name = "USB MIDI Piano".into();
        assert_eq!(source.initial_touch(), 0);
        source.name = "Yamaha USB Synth".into();
        assert_eq!(source.initial_touch(), 0);
    }

    #[test]
    fn piano_buffer_duration_tracks_sample_rate() {
        for (base, duration) in [(44_100., 64. / 44_100.), (48_000., 64. / 48_000.)] {
            for hz in [base, base * 2., base * 4.] {
                assert_eq!(preferred_frames(hz) as f64 / hz, duration);
            }
        }
    }
}
