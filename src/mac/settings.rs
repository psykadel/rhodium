//! Per-MIDI-source touch, session diagnostics and instrument controls.
//! AppKit owns persistence. Audio reads an atomic preset and counts strikes.
mod feel;
use super::console::Console;
use rhodium::organ::{Panel, COUNT, START};
mod touch;
use rhodium::studio::{Levels, Room, DRY, LUSH};
use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    io::{self, Write as _},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*},
        Arc,
    },
};
use touch::Touch;

pub struct Controls {
    pub touch: Touch,
    // Secret performance mode is session-only and never part of a preset.
    pub jump: AtomicBool,
    pub spectrum: rhodium::jump::spectrum::Feed,
    pub console: Arc<Console>,
    levels: AtomicU64,
    ambience: AtomicU32,
}

// Keep preset changes and their new dial level in the same callback.
fn pack_ambience(room: Room, amount: u16) -> u32 {
    (room as u32) << 16 | u32::from(amount.min(1000))
}

fn pack(values: Levels) -> u64 {
    values
        .into_iter()
        .fold(0, |word, v| word << 16 | u64::from(v))
}
impl Controls {
    pub fn ambience(&self) -> (Room, u16) {
        let bits = self.ambience.load(Relaxed);
        (Room::ALL[(bits >> 16) as usize], bits as u16)
    }
    pub fn levels(&self) -> Levels {
        let bits = self.levels.load(Relaxed);
        std::array::from_fn(|i| (bits >> (48 - 16 * i)) as u16)
    }
    fn new(
        curves: [i8; 2],
        levels: Levels,
        feel: feel::Feel,
        ambience: (Room, u16),
        console: Arc<Console>,
    ) -> Arc<Self> {
        Arc::new(Self {
            touch: Touch::new(curves, feel),
            jump: AtomicBool::new(false),
            spectrum: Default::default(),
            console,
            levels: AtomicU64::new(pack(levels)),
            ambience: AtomicU32::new(pack_ambience(ambience.0, ambience.1)),
        })
    }
    pub fn isolated() -> Arc<Self> {
        let room = Room::default();
        Self::new(
            [0, 0],
            LUSH,
            feel::Feel::default(),
            (room, room.amount()),
            Arc::default(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Lush,
    Dry,
}
impl Preset {
    pub fn organ(self) -> Panel {
        match self {
            Self::Lush => Panel::lush(),
            Self::Dry => Panel::dry(),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Lush => "lush",
            Self::Dry => "dry",
        }
    }
    pub fn levels(self) -> Levels {
        match self {
            Self::Lush => LUSH,
            Self::Dry => DRY,
        }
    }
}

pub struct Settings {
    pub controls: Arc<Controls>,
    pub preset: Preset,
    pub organ_preset: Preset,
    pub warning: Option<&'static str>,
    root: Option<PathBuf>,
    curves: BTreeMap<i32, [i8; 2]>,
    xray: bool,
    pub organ_xray: bool,
    replicate: bool,
    learned: BTreeMap<i32, feel::Range>,
    window: [u32; 128],
    source: Option<(i32, i8)>,
    dirty: bool,
    session: Option<PathBuf>,
    saved: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            controls: Controls::isolated(),
            preset: Preset::Lush,
            organ_preset: Preset::Lush,
            warning: None,
            root: None,
            curves: BTreeMap::new(),
            xray: false,
            organ_xray: false,
            replicate: true,
            learned: BTreeMap::new(),
            window: [0; 128],
            source: None,
            dirty: false,
            session: None,
            saved: 0,
        }
    }
}

const PREFS: &str = "Application Support/Rhodium/Settings-v1.txt";
const LOGS: &str = "Logs/Rhodium/Touch";

impl Settings {
    /// Only normal interactive startup can read or write the user's Library.
    pub fn open() -> Self {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| Self::load(p.join("Library")))
            .unwrap_or_default()
    }
    fn load(root: PathBuf) -> Self {
        let text = fs::read_to_string(root.join(PREFS)).unwrap_or_default();
        let mut s = Self {
            root: Some(root),
            ..Self::default()
        };
        for line in text.lines() {
            let fields: Vec<_> = line.split_whitespace().collect();
            match fields.as_slice() {
                ["ambience", room, amount] => {
                    if let (Ok(i), Ok(v @ 0..=1000)) =
                        (room.parse::<usize>(), amount.parse::<u16>())
                    {
                        if let Some(&room) = Room::ALL.get(i) {
                            s.controls.ambience.store(pack_ambience(room, v), Relaxed);
                        }
                    }
                }
                ["organ-xray", flag] => s.organ_xray = *flag == "on",
                ["organ-sound", name @ ("lush" | "dry")] => {
                    s.organ_preset = if *name == "dry" {
                        Preset::Dry
                    } else {
                        Preset::Lush
                    };
                }
                ["organ", values @ ..] if matches!(values.len(), 54 | COUNT) => {
                    if let Some(p) = values
                        .iter()
                        .map(|v| v.parse::<u8>())
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .ok()
                        .map(|mut v| {
                            // Pre-preset files played through the Leslie, with no room.
                            v.resize(COUNT, 0);
                            v
                        })
                        .and_then(|v| v.try_into().ok())
                        .and_then(Panel::from_values)
                    {
                        s.controls.console.recall(p);
                    }
                }
                ["xray", flag @ ("on" | "off")] => s.xray = *flag == "on",
                ["replicate", flag @ ("on" | "off")] => s.replicate = *flag == "on",
                ["feel", id, a, b] => {
                    if let (Ok(key), Ok(mid), Ok(high)) = (id.parse(), a.parse(), b.parse()) {
                        let range = feel::Range(mid, high);
                        if range.valid() {
                            s.learned.insert(key, range);
                        }
                    }
                }
                ["sound", preset @ ("dry" | "lush"), a, b, c, d] => {
                    let parsed = [a, b, c, d].map(|v| v.parse::<u16>());
                    if let [Ok(a), Ok(b), Ok(c), Ok(d)] = parsed {
                        let levels = [a, b, c, d];
                        if levels.iter().all(|v| *v <= 1000) {
                            s.preset = if *preset == "dry" {
                                Preset::Dry
                            } else {
                                Preset::Lush
                            };
                            s.controls.levels.store(pack(levels), Relaxed);
                        }
                    }
                }
                ["touch", id, a, b] => {
                    if let (Ok(id), Ok(a @ -4..=4), Ok(b @ -4..=4)) =
                        (id.parse::<i32>(), a.parse::<i8>(), b.parse::<i8>())
                    {
                        s.curves.insert(id, [a, b]);
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn connect(&mut self, source: Option<(i32, i8)>) {
        if self.source != source {
            self.checkpoint();
            self.source = source;
            let curves = source
                .map(|(id, default)| self.curves.get(&id).copied().unwrap_or([default, 0]))
                .unwrap_or([0, 0]);
            let feel = source
                .map(|(id, default)| {
                    feel::Feel::new(default, self.range(id, default), self.replicate)
                })
                .unwrap_or_default();
            self.controls = Controls::new(
                curves,
                self.controls.levels(),
                feel,
                self.controls.ambience(),
                self.controls.console.clone(),
            );
            self.window.fill(0);
            self.session = None;
            self.saved = 0;
        }
    }
    fn range(&self, id: i32, default: i8) -> feel::Range {
        self.learned
            .get(&id)
            .copied()
            .unwrap_or_else(|| feel::Range::initial(default))
    }
    pub fn xray(&self) -> bool {
        self.xray
    }
    pub fn toggle_xray(&mut self) {
        self.xray = !self.xray;
        self.dirty = true;
        self.checkpoint();
    }
    pub fn toggle_organ_xray(&mut self) {
        self.organ_xray = !self.organ_xray;
        self.dirty = true;
        self.checkpoint();
    }
    pub fn replicating(&self) -> bool {
        self.replicate
    }
    pub fn toggle_feel(&mut self) {
        self.replicate = !self.replicate;
        self.window.fill(0);
        if let Some((id, default)) = self.source {
            let feel = &self.controls.touch.feel;
            feel.set(self.replicate.then(|| self.range(id, default)));
        }
        self.dirty = true;
        self.checkpoint();
    }
    pub fn connected(&self) -> bool {
        self.source.is_some()
    }
    pub fn touch(&self, grand: bool) -> i8 {
        self.controls.touch.curve[usize::from(grand)].load(Relaxed)
    }
    pub fn automatic_touch(&self, grand: bool) -> Option<f64> {
        if grand {
            return None;
        }
        self.controls.touch.feel.position(self.touch(false))
    }
    pub fn set_touch(&mut self, grand: bool, value: i8) {
        if let Some((id, _)) = self.source {
            self.controls.touch.curve[usize::from(grand)].store(value.clamp(-4, 4), Relaxed);
            self.curves
                .insert(id, [self.touch(false), self.touch(true)]);
            self.dirty = true;
        }
    }
    pub fn default_touch(&self, grand: bool) -> i8 {
        if grand {
            0
        } else {
            self.source.map_or(0, |(_, v)| v)
        }
    }
    pub fn select_organ(&mut self, preset: Preset) {
        self.organ_preset = preset;
        self.controls.console.recall(preset.organ());
        self.dirty = true;
    }
    pub fn select(&mut self, preset: Preset) {
        self.preset = preset;
        self.controls.levels.store(pack(preset.levels()), Relaxed);
        self.dirty = true;
    }
    pub fn turn(&mut self, dial: usize, value: u16) {
        let mut levels = self.controls.levels();
        levels[dial] = value.min(1000);
        self.controls.levels.store(pack(levels), Relaxed);
        self.dirty = true;
    }
    pub fn set_ambience(&mut self, room: Room, amount: u16) {
        self.controls
            .ambience
            .store(pack_ambience(room, amount), Relaxed);
        self.dirty = true;
    }

    /// Called periodically on the main thread, on disconnect and on quit.
    pub fn checkpoint(&mut self) {
        if let Some((id, _)) = self.source {
            if let Some(range) = self.controls.touch.feel.collect(&mut self.window) {
                self.learned.insert(id, range);
                self.dirty = true;
            }
        }
        let Some(root) = &self.root else { return };
        self.dirty |= self.controls.console.changed.swap(false, AcqRel);
        if self.dirty {
            let preset = self.preset.name();
            let [a, b, c, d] = self.controls.levels();
            let mut prefs = format!("sound {preset} {a} {b} {c} {d}\n");
            let (room, amount) = self.controls.ambience();
            writeln!(&mut prefs, "ambience {} {amount}", room as usize).unwrap();
            writeln!(
                &mut prefs,
                "replicate {}",
                if self.replicate { "on" } else { "off" }
            )
            .unwrap();
            writeln!(&mut prefs, "xray {}", if self.xray { "on" } else { "off" }).unwrap();
            writeln!(
                &mut prefs,
                "organ-xray {}",
                if self.organ_xray { "on" } else { "off" }
            )
            .unwrap();
            writeln!(&mut prefs, "organ-sound {}", self.organ_preset.name()).unwrap();
            prefs.push_str("organ");
            let mut console = self.controls.console.panel();
            console.set(START, 0);
            for v in console.saved_values() {
                write!(&mut prefs, " {v}").unwrap();
            }
            prefs.push('\n');
            for (id, range) in &self.learned {
                writeln!(&mut prefs, "feel {id} {} {}", range.0, range.1).unwrap();
            }
            for (id, [rhodes, grand]) in &self.curves {
                writeln!(&mut prefs, "touch {id} {rhodes} {grand}").unwrap();
            }
            self.dirty = replace(&root.join(PREFS), &prefs).is_err();
        }
        let count = self.controls.touch.count();
        if count != self.saved {
            if let Some(csv) = self.controls.touch.snapshot(count) {
                let path = self
                    .session
                    .get_or_insert_with(|| next_slot(&root.join(LOGS)));
                if replace(path, &csv).is_err() {
                    self.warning = Some("Couldn’t save touch log");
                    return;
                }
                self.saved = count;
            }
        }
        self.warning = self.dirty.then_some("Couldn’t save settings");
    }
}

// Rotate just the twelve app-owned slots. An old complete file survives a
// failed write. Never record a silent session over a useful one.
fn next_slot(dir: &Path) -> PathBuf {
    (1..=12)
        .map(|i| dir.join(format!("session-{i:02}.csv")))
        .min_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
        .unwrap()
}

fn replace(path: &Path, contents: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    // Use a fresh private inode even if an interrupted write left its temp
    // behind. In particular, never truncate a file reached through a link.
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = path.with_extension(format!("{}.{nonce}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = f.write_all(contents.as_bytes()).and_then(|()| {
        drop(f);
        fs::rename(&tmp, path)
    });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rhodium::{
        midi::{touch, Decoder, Event, Queue},
        studio::LUSH,
    };
    use std::os::unix::fs::PermissionsExt;

    fn scratch(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("rhodium-{name}-{unique}"))
    }

    #[test]
    fn organ_recall_resets_edits_and_persists_separately_from_the_pianos() {
        use rhodium::organ::{limit, ROOM};
        let root = scratch("organ-preset");
        let mut s = Settings::load(root.clone());
        assert_eq!(s.organ_preset, Preset::Lush);
        assert_eq!(s.controls.console.panel(), Panel::lush());
        s.toggle_organ_xray();
        s.set_ambience(Room::Studio, 173);
        for preset in [Preset::Dry, Preset::Lush, Preset::Dry] {
            for i in 0..COUNT {
                s.controls.console.set(i, limit(i) - preset.organ()[i]);
            }
            s.select_organ(preset);
            assert_eq!(s.controls.console.panel(), preset.organ());
            assert_eq!(s.controls.levels(), LUSH);
            assert_eq!(s.controls.ambience(), (Room::Studio, 173));
            assert!(s.organ_xray);
        }
        s.controls.console.set(ROOM, 37);
        s.connect(Some((29, 0)));
        s.checkpoint();
        let mut loaded = Settings::load(root.clone());
        assert_eq!(loaded.organ_preset, Preset::Dry);
        assert_eq!(loaded.controls.console.get(ROOM), 37);
        assert_eq!(loaded.preset, Preset::Lush);
        loaded.select_organ(Preset::Dry);
        assert_eq!(loaded.controls.console.panel(), Panel::dry());
        loaded.select(Preset::Dry);
        loaded.select_organ(Preset::Lush);
        assert_eq!(loaded.controls.levels(), DRY);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pre_preset_files_keep_their_original_stops_and_unprocessed_leslie() {
        use rhodium::organ::{DIRECT, ROOM};
        let root = scratch("organ-v1");
        let path = root.join(PREFS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut old = Panel::lush();
        old.set(7, 6);
        old.set(ROOM, 0);
        let mut values = old.saved_values();
        values[50] = 127; // The retired master level must not override calibration.
        let line = values[..54]
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        fs::write(
            &path,
            format!("organ {line}\norgan {line} 1\norgan {line} 1 128\n"),
        )
        .unwrap();
        let s = Settings::load(root.clone());
        assert_eq!(s.controls.console.panel(), old);
        assert_eq!(s.controls.console.get(DIRECT), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn midi_touch_keeps_fraction_and_articulation_and_tracks_distributions() {
        let meter = Touch::new([3, 0], feel::Feel::default());
        let q = Queue::new();
        let mut dec = Decoder::default();
        q.push(0, &[0xb0, 88, 9, 19, 96, 0x90, 42, 92, 42, 0]);
        let mut notes = vec![];
        q.events(1, &mut dec, |e| {
            if let Event::Note(_, v, a) = meter.map(e, false) {
                notes.push((v, a));
            }
        });
        assert_eq!(
            notes,
            vec![(touch((92. * 128. + 9.) / 16383., 3), 0.5), (0., 0.)]
        );
        assert_eq!(meter.count(), 1);
        assert_eq!(meter.last(false), Some((91, 110)));
        meter.map(Event::Note(108, 1., -0.3), true);
        meter.map(Event::Note(77, 40. / 127., 0.), false);
        meter.map(Event::Note(60, 1., 0.), false);
        meter.map(Event::Note(109, 1., 0.), false);
        meter.map(Event::Note(20, 1., 0.), false);
        meter.map(Event::Reset, true);
        assert_eq!(meter.count(), 4);
        assert!(meter.snapshot(3).is_none());
        let text = meter.snapshot(4).unwrap();
        assert!(text.contains("Rhodes,3,all,input,3,91,127,127,127,1,1,40:1 91:1 127:1"));
        assert!(text.contains("Grand,0,high,played,1,127,127,127,127,1,1,127:1"));
        assert!(text.contains("Rhodes,3,low,played,1,110,110,110,110,1,0,110:1"));
        assert_eq!(text.lines().count(), 13);
    }

    #[test]
    fn feel_uses_only_raw_rhodes_input_and_survives_reconnect_and_restart() {
        let root = scratch("feel");
        let mut s = Settings::load(root.clone());
        assert!(s.replicating());
        s.connect(Some((1, 3)));
        let hit = |s: &Settings, grand: bool, v: u8| {
            let Event::Note(k, v, a) = s
                .controls
                .touch
                .map(Event::Note(63, v as f64 / 127., 0.37), grand)
            else {
                panic!()
            };
            assert_eq!((k, a), (63, 0.37));
            v
        };
        let window = |s: &mut Settings, grand: bool| {
            for i in 0..192 {
                hit(s, grand, 45 + (i % 48) as u8);
            }
            s.checkpoint();
        };
        let start = hit(&s, false, 92);
        let position = s.automatic_touch(false).unwrap();
        assert_eq!(s.automatic_touch(true), None);
        for _ in 0..5 {
            window(&mut s, true);
        }
        assert!(s.learned.is_empty());
        for _ in 0..12 {
            window(&mut s, false);
        }
        let after = hit(&s, false, 92);
        assert!(after > start);
        let learned = s.automatic_touch(false).unwrap();
        assert!(learned > position);
        assert_eq!(hit(&s, true, 92), 92. / 127.);
        assert_eq!(hit(&s, false, 0), 0.);
        assert!(s.session.as_ref().unwrap().is_file());
        let first = s.learned[&1];
        s.toggle_feel();
        assert_eq!(s.automatic_touch(false), None);
        assert_eq!(hit(&s, false, 92), touch(92. / 127., 3));
        for _ in 0..16 {
            window(&mut s, false);
        }
        assert_eq!(s.learned[&1], first);
        let mut loaded = Settings::load(root.clone());
        assert!(!loaded.replicating());
        loaded.connect(Some((1, 3)));
        loaded.toggle_feel();
        assert_eq!(loaded.automatic_touch(false), Some(learned));
        assert_eq!(hit(&loaded, false, 92), after);
        loaded.connect(Some((2, 3)));
        assert_eq!(hit(&loaded, false, 92), start);
        loaded.set_touch(false, -3);
        for _ in 0..12 {
            window(&mut loaded, false);
        }
        assert_eq!(loaded.learned[&2], first);
        loaded.connect(Some((1, 3)));
        assert_eq!(hit(&loaded, false, 92), after);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn grand_room_survives_reconnect_and_restart_independently_of_rhodes() {
        let root = scratch("ambience");
        let path = root.join(PREFS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "sound dry 0 0 0 0\nambience 9 50\nambience 2 1001\n").unwrap();
        let mut s = Settings::load(root.clone());
        assert_eq!(
            s.controls.ambience(),
            (Room::Recital, Room::Recital.amount())
        );
        s.set_ambience(Room::ConcertHall, 339);
        s.connect(Some((92, 0)));
        assert_eq!(s.controls.levels(), DRY);
        s.select(Preset::Lush);
        s.connect(None);
        assert_eq!(s.controls.ambience(), (Room::ConcertHall, 339));
        let mut loaded = Settings::load(root.clone());
        assert_eq!(loaded.controls.ambience(), (Room::ConcertHall, 339));
        loaded.set_ambience(Room::Studio, 0);
        loaded.checkpoint();
        let loaded = Settings::load(root.clone());
        assert_eq!(loaded.controls.ambience(), (Room::Studio, 0));
        assert_eq!(loaded.controls.levels(), LUSH);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn organ_stops_survive_reconnect_and_restart_but_starter_does_not_latch() {
        use rhodium::organ::{FAST, LOWER, START};
        let root = scratch("organ");
        let mut prefs = Settings::load(root.clone());
        prefs.toggle_organ_xray();
        for (i, v) in [(14, 7), (FAST, 1), (START, 1), (LOWER, 11)] {
            prefs.controls.console.set(i, v)
        }
        prefs.connect(Some((12, 0)));
        assert_eq!(prefs.controls.console.get(14), 7);
        let loaded = Settings::load(root.clone());
        assert!(loaded.organ_xray && !loaded.xray());
        let stops = loaded.controls.console.panel();
        assert_eq!(
            (stops[14], stops[FAST], stops[LOWER], stops[START]),
            (7, 1, 11, 0)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profiles_and_sound_survive_restart() {
        let root = scratch("prefs");
        let mut s = Settings::load(root.clone());
        assert!(!s.xray());
        s.toggle_xray();
        assert_eq!(s.controls.levels(), LUSH);
        assert_eq!(s.preset, Preset::Lush);
        s.connect(Some((-11, 3)));
        assert_eq!([s.touch(false), s.touch(true)], [3, 0]);
        s.set_touch(true, -2);
        s.set_touch(false, 1);
        s.select(Preset::Dry);
        assert_eq!(s.controls.levels(), DRY);
        s.turn(2, 808);
        s.connect(Some((12, 0)));
        assert_eq!([s.touch(false), s.touch(true)], [0, 0]);
        s.set_touch(false, -4);
        s.checkpoint();
        let mut loaded = Settings::load(root.clone());
        assert!(loaded.xray());
        loaded.connect(Some((-11, 3)));
        assert_eq!([loaded.touch(false), loaded.touch(true)], [1, -2]);
        assert_eq!(loaded.controls.levels(), [0, 0, 808, 0]);
        assert_eq!(loaded.preset, Preset::Dry);
        loaded.select(Preset::Dry);
        assert_eq!(loaded.controls.levels(), DRY);
        loaded.select(Preset::Lush);
        assert_eq!(loaded.controls.levels(), LUSH);
        loaded.connect(Some((12, 3)));
        assert_eq!(loaded.touch(false), -4);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn old_log_preference_cannot_disable_strike_counts() {
        let root = scratch("legacy-log");
        replace(&root.join(PREFS), "log off\nreplicate off\n").unwrap();
        let mut s = Settings::load(root.clone());
        s.connect(Some((1, 3)));
        assert!(!s.replicating());
        for grand in [false, true] {
            s.controls.touch.map(Event::Note(60, 1., 0.), grand);
        }
        s.set_touch(false, 2);
        s.checkpoint();
        let csv = fs::read_to_string(s.session.as_ref().unwrap()).unwrap();
        assert!(csv.contains("Rhodes,3,all,input,1,127,"));
        assert!(csv.contains("Grand,0,all,input,1,127,"));
        let saved = fs::read_to_string(root.join(PREFS)).unwrap();
        assert!(!saved.lines().any(|line| line.starts_with("log ")));
        assert!(saved.contains("replicate off"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn log_rotation_is_bounded_and_empty_sessions_do_not_replace_playing() {
        let root = scratch("logs");
        let mut s = Settings::load(root.clone());
        for id in 0..14 {
            s.connect(Some((id, 0)));
            for _ in 0..=id {
                s.controls.touch.map(Event::Note(65, 1., 0.), false);
            }
            s.checkpoint();
            assert!(s.warning.is_none());
        }
        let path = s.session.clone().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("Rhodes,0,all,played,14,"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        s.connect(Some((20, 3)));
        s.checkpoint();
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert_eq!(fs::read_dir(root.join(LOGS)).unwrap().count(), 12);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_touch_write_retries_without_losing_or_duplicating_strikes() {
        let root = scratch("retry");
        let path = root.join(LOGS).join("session-01.csv");
        let mut s = Settings::load(root.clone());
        s.connect(Some((1, 3)));
        // A directory at the chosen destination makes rename fail.
        s.session = Some(path.clone());
        fs::create_dir_all(&path).unwrap();
        s.controls.touch.map(Event::Note(65, 1., 0.), false);
        s.checkpoint();
        assert!(s.warning.is_some());
        assert_eq!(s.saved, 0);
        assert_eq!(fs::read_dir(root.join(LOGS)).unwrap().count(), 1);
        fs::remove_dir(&path).unwrap();
        s.controls.touch.map(Event::Note(71, 1., 0.), false);
        s.checkpoint();
        assert!(s.warning.is_none());
        assert_eq!(s.saved, 2);
        assert!(fs::read_to_string(path)
            .unwrap()
            .contains("Rhodes,3,all,input,2,127,127,127,127,2,2,127:2"));
        fs::remove_dir_all(root).unwrap();
    }
}
