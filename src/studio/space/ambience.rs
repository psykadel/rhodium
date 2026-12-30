//! Rooms for the stereo grand. Fixed acoustic paths keep the pitch of
//! sustained strings steady. Only the reflected sound enters these filters.
use super::{pole, scatter, Band, Diffuser, Entrance, Field, Line, PATHS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum Room {
    Studio,
    #[default]
    Recital,
    ConcertHall,
}

impl Room {
    pub const ALL: [Self; 3] = [Self::Studio, Self::Recital, Self::ConcertHall];

    pub fn amount(self) -> u16 {
        [220, 420, 560][self as usize]
    }

    fn design(self) -> Design {
        match self {
            Self::Studio => Design {
                dimensions: [7.1, 8.9, 3.8],
                stage: 2.1,
                scale: 0.55,
                decay: [0.47, 0.73, 0.43],
                early: 0.78,
                late: 0.68,
            },
            Self::Recital => Design {
                dimensions: [15.8, 22.3, 9.6],
                stage: 3.5,
                scale: 1.,
                decay: [1.12, 1.75, 0.99],
                early: 0.61,
                late: 0.91,
            },
            Self::ConcertHall => Design {
                dimensions: [24.6, 36.6, 15.5],
                stage: 4.8,
                scale: 1.36,
                decay: [1.63, 2.53, 1.34],
                early: 0.49,
                late: 1.04,
            },
        }
    }
}

struct Design {
    // Width, depth, height and piano position in metres.
    dimensions: [f64; 3],
    stage: f64,
    scale: f64,
    // Target decay times in seconds for bass, middle and treble.
    decay: [f64; 3],
    early: f64,
    late: f64,
}

struct Reflection {
    delay: usize,
    gain: f64,
}

// First and second order image sources in a rectangular room. Refer travel
// times to the direct path. Omit the immediate floor bounce at the piano.
fn reflections(rate: f64, d: &Design, source: f64, ear: f64) -> Vec<Reflection> {
    let [w, _, _] = d.dimensions;
    let piano = [w * 0.465 + 0.58 * source, d.stage, 1.02];
    let seat = [w * 0.465 + 0.092 * ear, d.stage + 1.45, 1.24];
    let length = |x: f64, y: f64, z: f64| (x * x + y * y + z * z).sqrt();
    let direct = length(piano[0] - seat[0], piano[1] - seat[1], piano[2] - seat[2]);
    let mut taps = Vec::new();
    for x in -2i32..=2 {
        for y in -2i32..=2 {
            for z in -2i32..=2 {
                let order = x.abs() + y.abs() + z.abs();
                if !(1..=2).contains(&order) || [x, y, z] == [0, 0, -1] {
                    continue;
                }
                let [dx, dy, dz] = std::array::from_fn(|i| {
                    let n = [x, y, z][i];
                    let offset = if n % 2 == 0 {
                        piano[i]
                    } else {
                        d.dimensions[i] - piano[i]
                    };
                    f64::from(n) * d.dimensions[i] + offset - seat[i]
                });
                let distance = length(dx, dy, dz);
                let time = (distance - direct) / 343.;
                if time > 0.085 * d.scale {
                    continue;
                }
                let angle = (1. + 0.65 * ear * dx / distance).sqrt();
                let loss = if order == 1 { 1. } else { 0.57 };
                taps.push(Reflection {
                    delay: (time * rate).round() as usize,
                    gain: angle * loss / distance,
                });
            }
        }
    }
    taps
}

struct Branch {
    line: Line,
    delay: usize,
    diffuser: Diffuser,
    weights: [f64; 3],
    send: f64,
    bass: f64,
    body: f64,
}

impl Branch {
    fn new(rate: f64, d: &Design, i: usize) -> Self {
        let ms = [
            16.73, 25.51, 37.07, 20.27, 42.71, 32.63, 22.99, 48.79, 28.49, 17.93, 45.83, 35.11,
            30.13, 39.41, 53.17, 26.81,
        ][i] * d.scale;
        let diffuse_ms = (1.19 + 0.31 * ((7 * i) % PATHS) as f64) * d.scale;
        let delay = (ms * rate * 0.001).round() as usize;
        // A loss of 60 dB per nominal decay time, including allpass transit.
        let [low, mid, high] = d
            .decay
            .map(|seconds| 10f64.powf(-0.003 * (ms + diffuse_ms) / seconds));
        Self {
            line: Line::new(delay),
            delay,
            diffuser: Diffuser::new(
                rate,
                diffuse_ms,
                if i.is_multiple_of(2) { 0.57 } else { -0.57 },
            ),
            weights: [low - mid, mid - high, high],
            send: (1. - mid * mid).sqrt(),
            bass: 0.,
            body: 0.,
        }
    }
    fn clear(&mut self) {
        self.line.clear();
        self.diffuser.line.clear();
        self.bass = 0.;
        self.body = 0.;
    }
}

struct Venue {
    history: [Line; 2],
    taps: [[Vec<Reflection>; 2]; 2],
    filters: [Band; 2],
    entrance: [Entrance; 2],
    branches: [Branch; PATHS],
    hp: f64,
    lp: f64,
    low: f64,
    high: f64,
    late: f64,
}

impl Venue {
    fn new(rate: f64, room: Room) -> Self {
        Self::from_design(rate, room.design())
    }
    fn from_design(rate: f64, d: Design) -> Self {
        let s = d.scale;
        let mut longest = 0;
        let taps = [-1., 1.].map(|ear| {
            let mut paths = [-1., 1.].map(|source| reflections(rate, &d, source, ear));
            let energy: f64 = paths.iter().flatten().map(|p| p.gain * p.gain).sum();
            for p in paths.iter_mut().flatten() {
                p.gain *= d.early / energy.sqrt();
                longest = longest.max(p.delay);
            }
            paths
        });
        Self {
            history: std::array::from_fn(|_| Line::new(longest)),
            taps,
            filters: Default::default(),
            entrance: [
                Entrance::new(rate, 11.9 * s, [1.313, 3.557, 5.693, 8.123].map(|t| t * s)),
                Entrance::new(rate, 13.6 * s, [1.721, 2.893, 6.113, 9.271].map(|t| t * s)),
            ],
            branches: std::array::from_fn(|i| Branch::new(rate, &d, i)),
            hp: pole(105., rate),
            lp: pole(7600., rate),
            low: pole(165., rate),
            high: pole(3850., rate),
            late: d.late,
        }
    }
    fn clear(&mut self) {
        for line in &mut self.history {
            line.clear();
        }
        self.filters = Default::default();
        for e in &mut self.entrance {
            e.clear();
        }
        for b in &mut self.branches {
            b.clear();
        }
    }
    #[inline]
    fn process(&mut self, input: [f64; 2]) -> [f64; 2] {
        let mut early = [0.; 2];
        for (out, paths) in early.iter_mut().zip(&self.taps) {
            for (line, taps) in self.history.iter().zip(paths) {
                for t in taps {
                    *out += line.read(t.delay) * t.gain;
                }
            }
        }
        for (i, sample) in input.into_iter().enumerate() {
            self.history[i].push(self.filters[i].process(sample, self.hp, self.lp));
        }
        let [l, r] = std::array::from_fn(|i| self.entrance[i].process(input[i], self.hp, self.lp));
        // Balanced stereo injection, orthogonal mixing and a permutation
        // between bounces. No delay length changes while a note is ringing.
        let send = [l, r, -l, r, -r, l, r, l, r, -l, -r, -l, l, -r, -l, r];
        let returns: Field = std::array::from_fn(|i| {
            let path = &mut self.branches[i];
            path.diffuser.process(path.line.read(path.delay))
        });
        let field = scatter(returns);
        for (i, b) in self.branches.iter_mut().enumerate() {
            let v = field[(5 * i + 3) % PATHS];
            b.bass += self.low * (v - b.bass);
            b.body += self.high * (v - b.body);
            let [a, c, h] = b.weights;
            b.line
                .push(b.send * send[i] + a * b.bass + c * b.body + h * v);
        }
        [
            early[0] + self.late * field[6],
            early[1] + self.late * field[11],
        ]
    }
}

/// Fixed brass return. The recorded release loses the direct sound
/// quickly, then the midrange fades about 30 dB per second. Keep the
/// early reflections lower than in the piano rooms.
pub(crate) struct BrassRoom {
    venue: Venue,
    tail: usize,
    limit: usize,
}
impl BrassRoom {
    pub fn new(rate: f64) -> Self {
        let design = Design {
            decay: [1.50, 2.05, 1.43],
            scale: 1.27,
            early: 0.145,
            late: 0.48,
            ..Room::Recital.design()
        };
        Self {
            venue: Venue::from_design(rate, design),
            tail: 0,
            limit: (rate * 5.) as usize,
        }
    }
    pub fn reset(&mut self) {
        self.venue.clear();
        self.tail = 0;
    }
    pub fn process(&mut self, dry: [f32; 2]) -> [f32; 2] {
        if dry != [0.; 2] {
            self.tail = self.limit;
        } else if self.tail <= 1 {
            if self.tail == 1 {
                self.reset();
            }
            return dry;
        } else {
            self.tail -= 1;
        }
        let wet = self.venue.process(dry.map(f64::from));
        [dry[0] + wet[0] as f32, dry[1] + wet[1] as f32]
    }
}

/// Preallocate all rooms. A switch fades their returns, leaving the direct
/// signal in place. Once a return reaches zero its history is invalidated.
pub struct Ambience {
    rooms: [Venue; 3],
    room: Room,
    amount: u16,
    gain: [f64; 3],
    target: [f64; 3],
    delta: [f64; 3],
    remaining: usize,
    rate: f64,
    quiet: usize,
    idle: bool,
}

impl Ambience {
    pub fn new(rate: f64) -> Self {
        assert!((32000.0..=192000.0).contains(&rate));
        let room = Room::default();
        let mut ambience = Self {
            rooms: Room::ALL.map(|r| Venue::new(rate, r)),
            room,
            amount: 0,
            gain: [0.; 3],
            target: [0.; 3],
            delta: [0.; 3],
            remaining: 0,
            rate,
            quiet: 0,
            idle: true,
        };
        ambience.set(room, room.amount());
        ambience
    }
    /// Set room and dial position (0–1000) together at a buffer boundary.
    pub fn set(&mut self, room: Room, amount: u16) {
        let amount = amount.min(1000);
        if (self.room, self.amount) == (room, amount) {
            return;
        }
        let seconds = if room == self.room { 0.032 } else { 0.18 };
        self.room = room;
        self.amount = amount;
        self.target = [0.; 3];
        self.target[room as usize] = 0.00065 * f64::from(amount);
        if self.idle {
            self.gain = self.target;
            return;
        }
        self.remaining = (self.rate * seconds) as usize;
        self.delta =
            std::array::from_fn(|i| (self.target[i] - self.gain[i]) / self.remaining as f64);
    }
    pub fn reset(&mut self) {
        for room in &mut self.rooms {
            room.clear();
        }
        self.remaining = 0;
        self.gain = self.target;
        self.quiet = 0;
        self.idle = true;
    }
    #[inline]
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        if !input.iter().all(|v| v.is_finite()) {
            self.reset();
            return [0.; 2];
        }
        if self.remaining > 0 {
            self.remaining -= 1;
            for i in 0..3 {
                if self.remaining == 0 {
                    if self.gain[i] != 0. && self.target[i] == 0. {
                        self.rooms[i].clear();
                    }
                    self.gain[i] = self.target[i];
                } else {
                    self.gain[i] += self.delta[i];
                }
            }
        }
        if self.amount == 0 && self.remaining == 0 {
            self.idle = true;
            return input;
        }
        if input == [0.; 2] {
            if self.idle {
                return input;
            }
            self.quiet += 1;
            if self.quiet > (self.rate * 6.) as usize {
                self.reset();
                return input;
            }
        } else {
            self.quiet = 0;
            self.idle = false;
        }
        let dry = input.map(f64::from);
        let mut output = dry;
        for (room, gain) in self.rooms.iter_mut().zip(self.gain) {
            if gain > 0. {
                let wet = room.process(dry);
                for i in 0..2 {
                    output[i] += gain * wet[i];
                }
            }
        }
        output.map(|v| v as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_attack_precedes_the_first_stereo_reflection_at_all_rates() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut fx = Ambience::new(rate as f64);
            for (room, ms) in Room::ALL.into_iter().zip([11.54, 20.02, 27.58]) {
                fx.reset();
                fx.set(room, room.amount());
                assert_eq!(fx.process([1., 1.]), [1., 1.]);
                let mut arrival = None;
                let mut width = 0.;
                for t in 1..rate / 8 {
                    let [l, r] = fx.process([0.; 2]);
                    assert!(l.is_finite() && r.is_finite());
                    if l != 0. || r != 0. {
                        arrival.get_or_insert(t);
                    }
                    width += (l - r).powi(2);
                }
                assert!((arrival.unwrap() as f64 * 1000. / rate as f64 - ms).abs() < 0.05);
                assert!(width > 0.001);
            }
        }
    }

    #[test]
    fn rooms_have_distinct_decay_and_diffuse_stereo_tails() {
        let mut fx = Ambience::new(48000.);
        for (room, expected_db) in Room::ALL.into_iter().zip([-60., -26., -18.]) {
            fx.reset();
            fx.set(room, room.amount());
            fx.process([1., 1.]);
            let (mut total, mut tail, mut cross, mut late) = (0., 0., 0., 0.);
            for t in 1..144000 {
                let [l, r] = fx.process([0.; 2]).map(f64::from);
                let energy = l * l + r * r;
                total += energy;
                if t >= 3840 {
                    late += energy;
                    cross += 2. * l * r;
                }
                if t >= 28800 {
                    tail += energy;
                }
            }
            assert!((cross / late).abs() < 0.2);
            // Remaining energy 600 ms after the impulse, relative to the entire return.
            assert!((10. * (tail / total).log10() - expected_db).abs() < 3.);
        }
    }

    #[test]
    fn rapid_changes_fade_and_bypass_drops_all_stored_audio() {
        let mut fx = Ambience::new(48000.);
        let input = [0.33, -0.47];
        for n in 0..24 {
            fx.set(Room::ALL[n % 3], 1000);
            for _ in 0..715 {
                let old = fx.gain;
                assert!(fx.process(input).into_iter().all(f32::is_finite));
                for (a, b) in old.into_iter().zip(fx.gain) {
                    assert!((a - b).abs() < 0.0001);
                }
            }
        }
        fx.set(Room::ConcertHall, 0);
        for _ in 0..1536 {
            fx.process(input);
        }
        for _ in 0..4800 {
            assert_eq!(fx.process(input), input);
        }
        for room in Room::ALL {
            fx.set(room, room.amount());
            // Reopen the return and compare with a fresh instance.
            let mut fresh = Ambience::new(48000.);
            fresh.set(room, room.amount());
            for _ in 0..4800 {
                assert_eq!(fx.process(input), fresh.process(input));
            }
            fx.reset();
            assert_eq!(fx.process([0.; 2]), [0.; 2]);
        }
    }
}
