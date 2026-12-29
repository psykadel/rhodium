//! The 60 Hz generator has twelve gear ratios. Octaves on the same
//! gearing stay locked, even as the motor starts and coasts to a stop.
use super::LOW;

/// Mechanical wheels, excluding the electronically divided inputs.
pub const WHEELS: usize = 91;
/// Number of teeth by pitch group, from C1 through the top seven pitches.
pub const TEETH: [usize; 8] = [2, 4, 8, 16, 32, 64, 128, 192];

// The first three dividers supply A0–B0 to both manuals and pedals.
// The next twelve complete the extended pedalboard's 16′ rank.
const FIRST: u8 = 24;
const PEDAL_LOW: u8 = LOW - 12;
const PEDAL_DIVIDERS: usize = WHEELS + (FIRST - LOW) as usize;
pub(super) const SOURCES: usize = PEDAL_DIVIDERS + 12;
const OFFSETS: [i32; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
const GEARS: [(u8, u8); 12] = [
    (85, 104),
    (71, 82),
    (67, 73),
    (35, 36),
    (69, 67),
    (12, 11),
    (37, 32),
    (49, 40),
    (48, 37),
    (11, 8),
    (67, 46),
    (54, 35),
];

const fn divided_note(i: usize) -> u8 {
    if i < PEDAL_DIVIDERS {
        LOW + (i - WHEELS) as u8
    } else {
        PEDAL_LOW + (i - PEDAL_DIVIDERS) as u8
    }
}

/// Physical pickup feeding a drawbar, including the divided bass notes.
pub const fn pickup(i: usize) -> usize {
    if i < WHEELS {
        i
    } else {
        (divided_note(i) % 12) as usize
    }
}

// Revolutions per second at 1,200 rpm on the drive shaft.
fn speed(gear: usize) -> f64 {
    let (a, b) = GEARS[gear];
    20. * f64::from(a) / f64::from(b)
}

// Wheels 85–91 share F–B shafts with the 16-tooth wheels.
// A 192-tooth rim on the F gear produces high C, slightly sharp of
// twice the C below. Count cycles over two shaft revolutions so a
// 2-tooth pickup can be divided once or twice with integer gearing.
const fn gearing(i: usize) -> (usize, usize) {
    if i < 84 {
        (i % 12, 2 * TEETH[i / 12])
    } else if i < WHEELS {
        (5 + i - 84, 2 * TEETH[7])
    } else {
        (pickup(i), 1 << (divided_note(i) / 12))
    }
}

/// Pickup frequency in hertz at synchronous speed.
pub fn frequency(i: usize) -> f32 {
    let (gear, cycles) = gearing(i);
    (speed(gear) * (cycles as f64 / 2.)) as f32
}

/// Keep the original foldback within the B-3 range. Below it, extend
/// both manuals to A0, with the usual 16′ foldback. The separate
/// pedals keep the 16′ drawbar an octave below 8′ all the way down.
pub fn wheel(manual: usize, note: u8, bar: usize) -> usize {
    let bottom = if manual == 2 {
        PEDAL_LOW
    } else {
        note.clamp(LOW, 36)
    };
    let mut pitch = i32::from(note) + OFFSETS[bar];
    while pitch < i32::from(bottom) {
        pitch += 12;
    }
    while pitch >= i32::from(FIRST) + WHEELS as i32 {
        pitch -= 12;
    }
    let pitch = pitch as u8;
    if pitch >= FIRST {
        (pitch - FIRST) as usize
    } else if pitch >= LOW {
        WHEELS + (pitch - LOW) as usize
    } else {
        PEDAL_DIVIDERS + (pitch - PEDAL_LOW) as usize
    }
}

// One wrap represents two full revolutions on every shaft.
struct Drive {
    turns: [u64; 12],
    steps: [u64; 12],
}
impl Drive {
    pub fn new(rate: f32) -> Self {
        Self {
            turns: [0; 12],
            steps: std::array::from_fn(|i| {
                (0.5 * speed(i) * (u64::MAX as f64 / f64::from(rate))).round() as u64
            }),
        }
    }
    pub fn advance(&mut self, speed: f32) {
        for (turn, step) in self.turns.iter_mut().zip(self.steps) {
            let delta = if speed == 1. {
                step
            } else {
                (step as f64 * f64::from(speed)) as u64
            };
            *turn = turn.wrapping_add(delta);
        }
    }
    #[cfg(test)]
    fn phase(&self, rim: Rim) -> u32 {
        rim.phase(self.turns[rim.gear as usize])
    }
}

#[derive(Clone, Copy)]
struct Rim {
    gear: u8,
    cycles: u16,
    offset: u32,
}
impl Rim {
    fn phase(self, turn: u64) -> u32 {
        let phase = turn.wrapping_mul(u64::from(self.cycles));
        ((phase >> 32) as u32).wrapping_add(self.offset)
    }
    fn new(i: usize) -> Self {
        let (gear, cycles) = gearing(i);
        Self {
            gear: gear as u8,
            cycles: cycles as u16,
            // Fixed alignment of the pickup relative to the shaft.
            offset: (i as u32).wrapping_mul(2654435761),
        }
    }
}

// Approximate the solder strip by twelve groups in fourths, F through C.
// Most adjacent leads carry octaves. The 16-tooth connections change
// ends along the row, and the F–B groups also have 192-tooth rims.
fn terminal_strip() -> [usize; WHEELS] {
    let mut strip = [0; WHEELS];
    let mut slots = strip.iter_mut();
    let mut connect = |i| *slots.next().unwrap() = i;
    for group in 1..=12 {
        let gear = 5 * group % 12;
        if gear >= 5 {
            connect(84 + gear - 5);
        }
        if gear < 7 {
            connect(36 + gear);
        }
        for row in [2, 6, 5, 1, 0, 4] {
            connect(12 * row + gear);
        }
        if gear >= 7 {
            connect(36 + gear);
        }
    }
    strip
}

// A pole can hear the second rim on its shaft, either adjacent lead,
// or both paths from one source. Combine the latter as a single phasor
// at construction. During play it follows the source shaft exactly.
#[derive(Clone, Copy)]
struct Coupling {
    source: Rim,
    gain: f32,
}
impl Coupling {
    fn new(i: usize, magnetic: f32, adjacent: bool) -> Self {
        let mut source = Rim::new(i);
        // Estimate the capacitive path at synchronous speed as
        // 0.008 jx / (1 + jx), x = f / 1.2 kHz.
        let x = frequency(i) / 1200.;
        let imag = if adjacent {
            0.008 * x / (1. + x * x)
        } else {
            0.
        };
        let real = magnetic + x * imag;
        let advance = imag.atan2(real) / std::f32::consts::TAU;
        source.offset = source.offset.wrapping_add((advance * 4294967296.) as u32);
        Self {
            source,
            gain: real.hypot(imag),
        }
    }
}

// Magnetic pickup. The pole follows the varying reluctance of a shaped
// rim. Taking the time derivative of a slightly asymmetric flux gives a
// small second harmonic. The sharper lobes on the pedal wheels are quite
// different from the filtered manual ranks. The gaps, harmonic levels and filter
// responses approximate a well-regulated instrument.
const PERIOD: usize = 1024;
type Voltage = [f32; PERIOD + 1];

struct Pickup {
    rim: Rim,
    partner: Coupling,
    leads: [Coupling; 2],
    runout: f32,
}
impl Pickup {
    fn new(
        i: usize,
        rate: f32,
        sine: &super::Table,
        voltage: &mut Voltage,
        adjacent: [usize; 2],
    ) -> Self {
        let wheel = pickup(i);
        // Fixed differences in magnet gap and output, repeatable across
        // notes and devices. No independent tuning or phase modulation.
        let gap = ((wheel * 37 + 11) % 97) as f32 / 48. - 1.;
        let level = 1. + 0.038 * gap;
        let hz = frequency(i);
        let mut harmonic = [0.; 15];
        harmonic[0] = level;
        if wheel < 12 {
            // The divided notes below C1 keep the pedal's odd partials.
            harmonic[1] = 0.025 + 0.007 * gap;
            harmonic[2] = 0.202 + 0.022 * gap;
            harmonic[4] = 0.083 + 0.012 * gap;
            harmonic[6] = 0.036;
            harmonic[8] = 0.012;
            if i >= PEDAL_DIVIDERS {
                // A 16′ A0 pedal has a 13.75 Hz fundamental. Below
                // 27.5 Hz, gradually retain more of the divider's odd
                // harmonics so the pitch carries on smaller speakers.
                // Round the square wave with a 160 Hz roll-off.
                let blend = 1. - (hz / 27.5).powi(2);
                for n in (3..=harmonic.len()).step_by(2) {
                    let r = hz * n as f32 / 160.;
                    let divider = 1. / (n as f32 * (1. + r.powi(4)).sqrt());
                    let h = &mut harmonic[n - 1];
                    *h += blend * (divider - *h);
                }
            }
        } else {
            harmonic[1] = 0.025 + 0.010 * gap;
            harmonic[2] = -0.011 + 0.004 * gap;
            harmonic[3] = -0.0035;
        }
        // A lightly loaded coil in the low ranks, more selective
        // resonant filtering higher up. At x times the pitch a tuned
        // circuit has response 1 / (1 + j Q (x - 1/x)). Keep phase as
        // well as level. No time-varying filter is needed for a rim.
        let q = if wheel < 12 {
            0.
        } else {
            0.19 + 2.59 * hz / (hz + 1300.)
        };
        for (k, h) in harmonic.into_iter().enumerate() {
            if h == 0. {
                continue;
            }
            let ratio = (k + 1) as f32;
            let x = q * (ratio - 1. / ratio);
            let nyquist = ((0.48 - hz * ratio / rate) / 0.08).clamp(0., 1.);
            let real = h * nyquist / (1. + x * x);
            let imag = -x * real;
            let stride = (k + 1) * (super::TABLE / PERIOD);
            for (j, v) in voltage.iter_mut().enumerate() {
                let t = j * stride;
                let s = sine[t & (super::TABLE - 1)];
                let c = sine[(t + super::TABLE / 4) & (super::TABLE - 1)];
                *v += real * s + imag * c;
            }
        }
        // A small amount of the other pickup in the same compartment
        // reaches this terminal. Five 16-tooth rims have no treble mate.
        let partner = match i {
            0..=35 => i + 48,
            36..=40 => i,
            41..=47 => i + 43,
            48..=83 => i - 48,
            84..=90 => i - 43,
            _ => wheel,
        };
        let magnetic = if partner == i {
            0.
        } else {
            let ratio = frequency(partner) / hz;
            let reject = q * (ratio - 1. / ratio);
            // Some coupling occurs after the filter at the terminals.
            (0.005 + gap * 0.0018) * (0.64 + 0.50 / (1. + reject * reject).sqrt())
        };
        let mut leads = adjacent.map(|j| Coupling::new(j, 0., j != i && j != partner));
        if leads[0].gain == 0. {
            leads.swap(0, 1);
        }
        Self {
            rim: Rim::new(i),
            partner: Coupling::new(
                partner,
                magnetic,
                partner != i && adjacent.contains(&partner),
            ),
            leads,
            runout: 0.007 + gap * 0.003,
        }
    }

    fn read(voltage: &Voltage, phase: u32) -> f32 {
        let shift = 32 - PERIOD.ilog2();
        let slot = (phase >> shift) as usize;
        let frac = (phase & ((1 << shift) - 1)) as f32 / (1u32 << shift) as f32;
        voltage[slot] + (voltage[slot + 1] - voltage[slot]) * frac
    }
}

pub(super) struct Generator {
    drive: Drive,
    pickups: [Pickup; SOURCES],
    tables: Box<[Voltage]>,
}
impl Generator {
    pub fn new(rate: f32, sine: &super::Table) -> Self {
        // Keep the shaft and gain data together. Mixing a chord touches
        // only two adjacent samples in each of the active waveforms.
        let mut tables = vec![[0.; PERIOD + 1]; SOURCES].into_boxed_slice();
        // A self-reference denotes an open end or a divided input.
        let mut adjacent: [[usize; 2]; SOURCES] = std::array::from_fn(|i| [i; 2]);
        for pair in terminal_strip().windows(2) {
            adjacent[pair[0]][1] = pair[1];
            adjacent[pair[1]][0] = pair[0];
        }
        let pickups =
            std::array::from_fn(|i| Pickup::new(i, rate, sine, &mut tables[i], adjacent[i]));
        Self {
            drive: Drive::new(rate),
            pickups,
            tables,
        }
    }
    pub fn advance(&mut self, speed: f32) {
        self.drive.advance(speed)
    }
    #[inline(always)]
    pub fn voltage(&self, i: usize, sine: &super::Table) -> f32 {
        let p = &self.pickups[i];
        // Both rims in one compartment rotate on the same shaft.
        let turns = self.drive.turns[p.rim.gear as usize];
        let y = Pickup::read(&self.tables[i], p.rim.phase(turns));
        let theta = (turns >> 31) as u32;
        // Slight eccentricity changes the gap once per shaft revolution.
        let sin = |a: u32| sine[(a >> (32 - super::TABLE.ilog2())) as usize];
        let feed = |c: Coupling| {
            let turn = self.drive.turns[c.source.gear as usize];
            c.gain * sin(c.source.phase(turn))
        };
        let [a, b] = p.leads;
        let wiring = feed(a) + if b.gain == 0. { 0. } else { feed(b) };
        y * (1. + p.runout * sin(theta))
            + p.partner.gain * sin(p.partner.source.phase(turns))
            + wiring
    }
}

#[cfg(test)]
mod tests {
    use super::super::sine_table;
    use super::*;
    #[test]
    fn e_gearing_and_192_tooth_rims_follow_the_60_hz_drive() {
        assert!((frequency(40) - 329.55225).abs() < 0.0001);
        let top = [
            4189.091, 4440., 4704., 4981.6216, 5280., 5593.0435, 5924.5713,
        ];
        for (i, hz) in top.into_iter().enumerate() {
            assert!((frequency(84 + i) - hz).abs() < 0.001);
        }
    }

    #[test]
    fn paired_poles_share_a_shaft_and_only_the_five_empty_slots_are_quiet() {
        let t = sine_table();
        let generator = Generator::new(48000., &t);
        let mut empty = Vec::new();
        for (i, p) in generator.pickups.iter().enumerate() {
            let source = p.partner.source;
            assert_eq!(p.rim.gear, source.gear);
            assert_eq!(generator.tables[i][0], generator.tables[i][PERIOD]);
            if p.partner.gain == 0. {
                empty.push(i + 1);
                continue;
            }
            assert!((0.001..0.016).contains(&p.partner.gain));
            // The coupling is reciprocal on a mechanical shaft.
            if i < WHEELS {
                let other = generator
                    .pickups
                    .iter()
                    .find(|q| q.rim.gear == source.gear && q.rim.cycles == source.cycles)
                    .unwrap();
                assert_eq!(other.partner.source.cycles, p.rim.cycles);
                assert!(other.partner.gain > 0.);
            }
        }
        assert_eq!(empty, [37, 38, 39, 40, 41]);
    }

    #[test]
    fn each_terminal_hears_its_neighbours_once_including_shared_magnetic_paths() {
        let strip = terminal_strip();
        let mut sorted = strip;
        sorted.sort_unstable();
        assert_eq!(sorted, std::array::from_fn(|i| i));
        let generator = Generator::new(48000., &sine_table());
        for (slot, &i) in strip.iter().enumerate() {
            let p = &generator.pickups[i];
            let paths = [p.partner, p.leads[0], p.leads[1]];
            for &j in &strip[slot.saturating_sub(1)..(slot + 2).min(WHEELS)] {
                if i == j {
                    continue;
                }
                let rim = Rim::new(j);
                let mut paths = paths.iter().filter(|c| {
                    c.gain > 0. && c.source.gear == rim.gear && c.source.cycles == rim.cycles
                });
                let c = paths.next().unwrap();
                assert!(paths.next().is_none());
                // Only capacitive coupling contributes in quadrature.
                let phase = c.source.offset.wrapping_sub(rim.offset) as f32
                    * (std::f32::consts::TAU / 4294967296.);
                let hz = frequency(j);
                let quadrature = 0.008 * hz * 1200. / (1200_f32.powi(2) + hz * hz);
                assert!((c.gain * phase.sin() - quadrature).abs() < 1e-8);
            }
        }
        for p in &generator.pickups[WHEELS..] {
            assert!(p.leads.iter().all(|c| c.gain == 0.));
        }
    }

    #[test]
    fn a_wire_between_groups_follows_its_own_shaft_during_startup() {
        let s = sine_table();
        let mut g = Generator::new(48000., &s);
        // Neither C4 nor D4 has a magnetic mate. Each hears the fifth
        // above on the preceding shaft and the octave below on its own.
        for frame in 0..4096 {
            g.advance(frame as f32 / 4096.);
            let wire = |j| {
                let f = f64::from(frequency(j));
                let a = f64::from(g.drive.phase(Rim::new(j))) * std::f64::consts::TAU / 4294967296.;
                0.008 * f / f.hypot(1200.) * (a + 1200_f64.atan2(f)).sin()
            };
            for i in [36, 38] {
                let p = &g.pickups[i];
                let base = Pickup::read(&g.tables[i], g.drive.phase(p.rim));
                let turn = g.drive.turns[p.rim.gear as usize] as f64 / (u64::MAX as f64);
                let gap = 1. + f64::from(p.runout) * (2. * std::f64::consts::TAU * turn).sin();
                let expected = f64::from(base) * gap + wire(i + 7) + wire(i - 12);
                // Allow one 4096-step sine-table bin in gap and leakage.
                assert!((f64::from(g.voltage(i, &s)) - expected).abs() < 0.000022);
            }
        }
    }

    #[test]
    fn bass_partials_continue_down_to_a0_and_treble_respects_nyquist() {
        let t = sine_table();
        let generator = Generator::new(32000., &t);
        let level = |i: usize, h: usize| {
            let mut real = 0.;
            let mut imag = 0.;
            for (j, y) in generator.tables[i][..PERIOD].iter().enumerate() {
                let (s, c) = (std::f32::consts::TAU * (j * h) as f32 / PERIOD as f32).sin_cos();
                real += y * c;
                imag += y * s;
            }
            2. * real.hypot(imag) / PERIOD as f32
        };
        for i in 0..SOURCES {
            assert!((0.95..1.05).contains(&level(i, 1)));
            if pickup(i) < 12 {
                assert!(level(i, 3) > 0.16 && level(i, 5) > 0.06);
            } else {
                assert!(level(i, 2) > 0.002 && level(i, 3) < 0.015);
            }
            for h in 3..=15 {
                if frequency(i) * h as f32 > 16000. {
                    assert!(level(i, h) < 1e-5);
                }
            }
        }
    }

    #[test]
    fn the_extended_pedals_continue_the_16_foot_octave_below_the_board() {
        // The 25 real pedals use wheels 1–25 and 13–37.
        for key in 36..=60 {
            assert_eq!(wheel(2, key, 0), usize::from(key - 36));
            assert_eq!(wheel(2, key, 2), usize::from(key - 24));
        }
        for key in LOW..36 {
            let bass = wheel(2, key, 0);
            let octave = wheel(2, key, 2);
            assert_eq!(frequency(bass) * 2., frequency(octave));
            assert_eq!(pickup(bass), pickup(octave));
            assert_eq!(wheel(0, key, 0), octave);
            assert_eq!(wheel(1, key, 0), octave);
        }
        assert_eq!(frequency(wheel(2, LOW, 0)), 13.75);
    }
    #[test]
    fn octaves_remain_geared_together_through_run_up_and_wraparound() {
        let mut drive = Drive::new(44100.);
        let start: [u32; SOURCES] = std::array::from_fn(|i| drive.phase(Rim::new(i)));
        for speed in [0.37, 0.89, 1., 0.965, 0.] {
            for _ in 0..30000 {
                drive.advance(speed);
            }
            let angle = |i: usize| drive.phase(Rim::new(i)).wrapping_sub(start[i]);
            let coupled = |lo, hi, ratio| {
                let error = angle(hi).wrapping_sub(angle(lo).wrapping_mul(ratio));
                assert!(error < ratio, "{lo} → {hi}: {error}");
            };
            for i in 0..72 {
                coupled(i, i + 12, 2);
            }
            for i in 84..91 {
                coupled(i - 43, i, 12);
            }
            for i in WHEELS..SOURCES {
                let divisor = if divided_note(i) < 12 { 4 } else { 2 };
                coupled(i, pickup(i), divisor);
            }
        }
    }
}
