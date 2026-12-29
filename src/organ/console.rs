//! The stop rail, from left to right, followed by switches and routing.
//! Each value is independently bounded, including while recalling a preset.
pub const UPPER: usize = 38;
pub const LOWER: usize = 39;
pub const SCANNER: usize = 40;
pub const SWELL_VIB: usize = 41;
pub const GREAT_VIB: usize = 42;
pub const PERC: usize = 43;
pub const SOFT: usize = 44;
pub const FAST_DECAY: usize = 45;
pub const THIRD: usize = 46;
pub const QUIET: usize = 47;
pub const EXPRESSION: usize = 48;
pub const FAST: usize = 49;
// Index 50 held the old cabinet volume in Settings-v1. Keep the file layout.
const LEGACY_VOLUME: usize = 50;
pub const RUN: usize = 51;
pub const START: usize = 52;
pub const FOCUS: usize = 53;
// Appended after the original B-3 controls so saved registrations keep
// their meaning. Both the direct tap and the room send are studio controls.
pub const DIRECT: usize = 54;
pub const ROOM: usize = 55;
pub const COUNT: usize = 56;
pub const FEET: [&str; 9] = ["16′", "5⅓′", "8′", "4′", "2⅔′", "2′", "1⅗′", "1⅓′", "1′"];
pub const PRESETS: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];
pub const MODES: [&str; 6] = ["V1", "V2", "V3", "C1", "C2", "C3"];
// The back of a console has a patch panel for the nine fixed voices on
// each manual. Use the A-102 standard wiring as a reference (see the
// Hammond report). C cancels and the two rightmost keys select live banks.
type Registration = (&'static str, &'static [u8; 9]);
const FIXED: [[Registration; 10]; 2] = [
    [
        ("Cancel", b"000000000"),
        ("Stopped Flute", b"005320000"),
        ("Dulciana", b"004432000"),
        ("French Horn", b"008740000"),
        ("Salicional", b"004544222"),
        ("Flutes 8′ and 4′", b"005403000"),
        ("Oboe Horn", b"004675300"),
        ("Swell Diapason", b"005644320"),
        ("Trumpet", b"006876540"),
        ("Full Swell", b"327645222"),
    ],
    [
        ("Cancel", b"000000000"),
        ("Cello", b"004545440"),
        ("Flute and String", b"004432220"),
        ("Clarinet", b"007373430"),
        ("Salicional", b"004544222"),
        ("Great without reeds", b"006644322"),
        ("Open Diapason", b"005642200"),
        ("Full Great", b"006845433"),
        ("Tibia Clausa", b"008030000"),
        ("Full Great with 16′", b"427866244"),
    ],
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panel([u8; COUNT]);
pub fn limit(i: usize) -> u8 {
    match i {
        0..38 => 8,
        UPPER | LOWER => 11,
        SCANNER => 5,
        EXPRESSION | ROOM => 127,
        LEGACY_VOLUME => 0,
        FOCUS => 2,
        _ => 1,
    }
}
pub fn bank(manual: usize, b: bool) -> usize {
    manual * 20 + 9 * usize::from(b)
}
impl Default for Panel {
    fn default() -> Self {
        Self::lush()
    }
}
impl std::ops::Index<usize> for Panel {
    type Output = u8;
    fn index(&self, i: usize) -> &u8 {
        &self.0[i]
    }
}
impl Panel {
    // Set the inactive banks too. Changing reverse keys after a recall must
    // never resurrect a drawbar from the previous registration.
    fn registration(upper: [&[u8; 9]; 2], pedals: [u8; 2], lower: [&[u8; 9]; 2]) -> Self {
        let mut p = Self([0; COUNT]);
        for (m, banks) in [upper, lower].into_iter().enumerate() {
            for (i, bars) in banks.into_iter().enumerate() {
                let start = bank(m, i == 1);
                p.0[start..start + 9].copy_from_slice(&bars.map(|v| v - b'0'));
            }
        }
        p.0[18..20].copy_from_slice(&pedals);
        p.set(UPPER, 11);
        p.set(LOWER, 10);
        // Leave the selector at C3 when bypassed so re-engaging
        // vibrato always starts from the same registration.
        p.set(SCANNER, 5);
        p.set(EXPRESSION, 104);
        p.set(RUN, 1);
        p
    }
    /// Jazz B with a little 4′, plus a gospel A♯ with the 1′ available.
    /// Keep the lower manual and pedals off the scanner to anchor the bass.
    pub fn lush() -> Self {
        let mut p = Self::registration(
            [b"888000006", b"888600000"],
            [7, 4],
            [b"008530000", b"838000000"],
        );
        for i in [SWELL_VIB, PERC, SOFT, THIRD, FAST_DECAY] {
            p.set(i, 1)
        }
        p.set(ROOM, 48);
        p
    }
    /// A direct line from the console. No scanner, percussion, rotary or room.
    pub fn dry() -> Self {
        let mut p = Self::registration(
            [b"888800000", b"888000000"],
            [7, 4],
            [b"008600000", b"838000000"],
        );
        p.set(DIRECT, 1);
        p
    }

    pub fn set(&mut self, i: usize, v: u8) {
        self.0[i] = v.min(limit(i))
    }
    pub fn from_values(mut values: [u8; COUNT]) -> Option<Self> {
        // Discard old slider positions, including muted or overdriven settings.
        values[LEGACY_VOLUME] = 0;
        values
            .iter()
            .enumerate()
            .all(|(i, v)| *v <= limit(i))
            .then_some(Self(values))
    }
    pub fn values(&self) -> &[u8; COUNT] {
        &self.0
    }
    /// Keep the old gain slot at its factory setting for older app versions.
    pub fn saved_values(&self) -> [u8; COUNT] {
        let mut values = self.0;
        values[LEGACY_VOLUME] = if self[DIRECT] != 0 { 81 } else { 94 };
        values
    }
    pub fn percussion(&self) -> bool {
        self[UPPER] == 11 && self[PERC] != 0
    }
    /// The selected reverse key's voice, including Cancel. The two
    /// adjustable banks and the pedals have no fixed registration.
    pub fn fixed_voice(&self, manual: usize) -> Option<&'static str> {
        FIXED
            .get(manual)?
            .get(usize::from(self[UPPER + manual]))
            .map(|r| r.0)
    }
    pub fn bars(&self, manual: usize) -> [u8; 9] {
        if manual == 2 {
            return [self[18], 0, self[19], 0, 0, 0, 0, 0, 0];
        }
        let p = self[UPPER + manual];
        if p < 10 {
            return FIXED[manual][p as usize].1.map(|digit| digit - b'0');
        }
        let start = bank(manual, p == 11);
        let mut bars: [u8; 9] = self.0[start..start + 9].try_into().unwrap();
        if manual == 0 && self.percussion() {
            bars[8] = 0
        }
        bars
    }
}
