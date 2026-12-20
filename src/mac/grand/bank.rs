//! Loader for the pinned Accurate-Salamander 6.3 live flat preset.
//! Resolve SFZ inheritance and decode each distinct FLAC once, off the audio thread.
use super::*;
use std::{collections::HashMap, mem::size_of, os::unix::ffi::OsStrExt, path::Path};

#[repr(C)]
struct Asbd {
    rate: f64,
    format: u32,
    flags: u32,
    bpp: u32,
    fpp: u32,
    bpf: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}
#[repr(C)]
struct AudioList {
    count: u32,
    // AudioBuffer is aligned to a pointer within AudioBufferList.
    pad: u32,
    channels: u32,
    bytes: u32,
    data: *mut Stereo,
}
#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(a: Id, path: *const u8, len: isize, dir: bool)
        -> Id;
    fn ExtAudioFileOpenURL(url: Id, file: *mut Id) -> i32;
    fn ExtAudioFileGetProperty(file: Id, key: u32, len: *mut u32, out: Id) -> i32;
    fn ExtAudioFileSetProperty(file: Id, key: u32, len: u32, src: Id) -> i32;
    fn ExtAudioFileRead(file: Id, n: *mut u32, out: *mut AudioList) -> i32;
    fn ExtAudioFileDispose(file: Id) -> i32;
}
struct Reader(Id);
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            ExtAudioFileDispose(self.0);
        }
    }
}
fn decode(path: &Path) -> Result<(Vec<Stereo>, f64)> {
    let path = path.canonicalize().map_err(|_| "Missing FLAC file")?;
    let bytes = path.as_os_str().as_bytes();
    let err = || {
        format!(
            "Cannot decode {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(
            null_mut(),
            bytes.as_ptr(),
            bytes.len() as isize,
            false,
        );
        if url.is_null() {
            return Err(format!("{} · url", err()));
        }
        let mut f = null_mut();
        let status = ExtAudioFileOpenURL(url, &mut f);
        CFRelease(url);
        if status != 0 || f.is_null() {
            return Err(format!("{} · open {status}", err()));
        }
        let file = Reader(f);
        let mut count = 0i64;
        let mut len = 8;
        if ExtAudioFileGetProperty(
            file.0,
            u32::from_be_bytes(*b"#frm"),
            &mut len,
            (&raw mut count).cast(),
        ) != 0
            || !(16..=48000 * 90).contains(&count)
        {
            return Err(format!("{} · count {count}", err()));
        }
        // The FLAC header embeds additional tuning. The native rates vary by sample.
        let mut source: Asbd = std::mem::zeroed();
        let mut n = size_of::<Asbd>() as u32;
        if ExtAudioFileGetProperty(
            file.0,
            u32::from_be_bytes(*b"ffmt"),
            &mut n,
            (&raw mut source).cast(),
        ) != 0
            || !(32000.0..=96000.0).contains(&source.rate)
        {
            return Err(format!("{} · format", err()));
        }
        let mut fmt = Asbd {
            rate: source.rate,
            format: u32::from_be_bytes(*b"lpcm"),
            flags: 9,
            bpp: 8,
            fpp: 1,
            bpf: 8,
            channels: 2,
            bits: 32,
            reserved: 0,
        };
        if ExtAudioFileSetProperty(
            file.0,
            u32::from_be_bytes(*b"cfmt"),
            size_of::<Asbd>() as u32,
            (&raw mut fmt).cast(),
        ) != 0
        {
            return Err(format!("{} · format", err()));
        }
        let mut data = vec![[0.; 2]; count as usize + TAPS];
        let mut total = 0;
        while total < count as usize {
            let mut n = (count as usize - total).min(32768) as u32;
            let mut list = AudioList {
                count: 1,
                pad: 0,
                channels: 2,
                bytes: n * 8,
                data: data.as_mut_ptr().add(total + TAPS / 2 - 1),
            };
            if ExtAudioFileRead(file.0, &mut n, &mut list) != 0 || n == 0 {
                return Err(format!("{} · read {total} of {count}", err()));
            }
            total += n as usize;
        }
        Ok((data, source.rate))
    }
}

const PRESET: &str = "sfz_live/Accurate-SalamanderGrandPiano_flat.Recommended.sfz";
pub fn present(root: &Path) -> bool {
    root.join(PRESET).is_file() && root.join("48khz24bit").is_dir()
}
#[derive(Clone, Copy)]
struct Params<'a> {
    sample: &'a str,
    group: i32,
    lo: u8,
    hi: u8,
    key: i32,
    root: i32,
    offset: usize,
    cents: f32,
    vol: f32,
    group_vol: f32,
    attack: f32,
    release: f32,
    decay: f32,
    tracking: bool,
}
impl Default for Params<'_> {
    fn default() -> Self {
        Self {
            sample: "",
            group: 0,
            lo: 1,
            hi: 127,
            key: -1,
            root: 60,
            offset: 0,
            cents: 0.,
            vol: 0.,
            group_vol: 0.,
            attack: 0.001,
            release: 0.5,
            decay: 0.,
            tracking: true,
        }
    }
}
impl<'a> Params<'a> {
    fn read(&mut self, words: impl Iterator<Item = &'a str>) -> Result<()> {
        for word in words {
            let Some((k, v)) = word.split_once('=') else {
                continue;
            };
            macro_rules! value {
                () => {
                    v.parse().map_err(|_| format!("Bad SFZ setting {k}"))?
                };
            }
            match k {
                "sample" => self.sample = v.rsplit(['\\', '/']).next().unwrap_or(""),
                "group" => self.group = value!(),
                "lokey" => self.key = value!(),
                "lovel" => self.lo = value!(),
                "hivel" => self.hi = value!(),
                "pitch_keycenter" => self.root = value!(),
                "pitch_keytrack" => self.tracking = v != "0",
                "offset" => self.offset = value!(),
                "tune" => self.cents = value!(),
                "volume" => self.vol = value!(),
                "group_volume" => self.group_vol = value!(),
                "ampeg_attack" => self.attack = value!(),
                "ampeg_release" => self.release = value!(),
                "rt_decay" => self.decay = value!(),
                _ => (),
            }
        }
        Ok(())
    }
}
impl Bank {
    pub fn load(root: &Path, progress: impl Fn(usize)) -> Result<Self> {
        let text =
            std::fs::read_to_string(root.join(PRESET)).map_err(|_| "Missing live piano preset")?;
        let mut bank = Self {
            clips: Vec::new(),
            notes: (0..88).map(|_| Vec::new()).collect(),
            pedals: Vec::new(),
        };
        let mut rates = Vec::new();
        let mut ids = HashMap::<&str, usize>::new();
        let mut master = Params::default();
        let mut group = master;
        let mut in_group = false;
        let mut globals = master;
        let mut part = "";
        let mut paths = Vec::new();
        for row in text.lines() {
            let mut words = row.split("//").next().unwrap_or("").split_whitespace();
            let Some(head) = words.next() else {
                continue;
            };
            match head {
                "<global>" => part = "global",
                "<curve>" => part = "",
                "<master>" => {
                    part = "master";
                    in_group = false;
                    master = globals;
                    master.read(words)?;
                }
                "<group>" => {
                    part = "group";
                    in_group = true;
                    group = master;
                    group.read(words)?;
                }
                "<region>" if in_group => {
                    let mut p = group;
                    p.read(words)?;
                    let kind = match p.group {
                        21..=108 => Kind::Main,
                        221..=288 => Kind::Release,
                        301..=322 => Kind::Resonance,
                        401 => Kind::Hammer,
                        1 => Kind::Down,
                        2 => Kind::Up,
                        _ => return Err("Unrecognized preset group".into()),
                    };
                    let clip = if let Some(&id) = ids.get(p.sample) {
                        id
                    } else {
                        if !p.sample.ends_with(".flac") {
                            return Err("Expected a FLAC sample".into());
                        }
                        let id = paths.len();
                        if id >= 641 {
                            return Err("Unexpected number of samples".into());
                        }
                        paths.push(root.join("48khz24bit").join(p.sample));
                        ids.insert(p.sample, id);
                        id
                    };
                    let interval = if p.tracking && p.key >= 0 {
                        (p.key - p.root) as f64
                    } else {
                        0.
                    };
                    let r = Region {
                        kind,
                        clip,
                        lo: p.lo,
                        hi: p.hi,
                        offset: p.offset,
                        step: 2f64.powf((interval + p.cents as f64 / 100.) / 12.),
                        gain: db(p.vol + p.group_vol),
                        attack: p.attack,
                        release: p.release,
                        decay: p.decay,
                    };
                    if matches!(kind, Kind::Down | Kind::Up) {
                        bank.pedals.push(r);
                    } else if (21..=108).contains(&p.key) {
                        bank.notes[(p.key - 21) as usize].push(r);
                    } else {
                        return Err("Invalid note number".into());
                    }
                }
                _ => {
                    let line = std::iter::once(head).chain(words);
                    match part {
                        "global" => globals.read(line)?,
                        "master" => master.read(line)?,
                        "group" => group.read(line)?,
                        _ => (),
                    }
                }
            }
        }
        if paths.len() != 641
            || bank.pedals.len() != 4
            || bank.notes.iter().any(|note| {
                note.iter().filter(|r| r.kind == Kind::Main).count() != 16
                    || (2..=127).any(|v| {
                        note.iter()
                            .filter(|r| r.kind == Kind::Main && r.matches(v))
                            .count()
                            != 1
                    })
            })
        {
            return Err("Incomplete live piano preset".into());
        }
        // A bounded decoder pool keeps the main thread available to play the Rhodes.
        let mut bytes = 0;
        for block in paths.chunks(16) {
            let loaded = std::thread::scope(|scope| {
                let jobs: Vec<_> = block
                    .chunks(4)
                    .map(|chunk| {
                        scope.spawn(move || {
                            chunk.iter().map(|p| decode(p)).collect::<Result<Vec<_>>>()
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .map(|job| job.join().map_err(|_| "Decoder stopped")?)
                    .collect::<Result<Vec<_>>>()
            })?;
            for (samples, rate) in loaded.into_iter().flatten() {
                bytes += samples.len() * 8;
                if bytes > 3_500_000_000 {
                    return Err("Unexpected sample size".into());
                }
                rates.push(rate);
                bank.clips.push(samples);
            }
            progress(bank.clips.len());
        }
        for r in bank.notes.iter_mut().flatten().chain(&mut bank.pedals) {
            if r.offset >= bank.clips[r.clip].len() - TAPS {
                return Err("Invalid note offset".into());
            }
            r.step *= rates[r.clip] / 48000.;
        }
        Ok(bank)
    }
}
