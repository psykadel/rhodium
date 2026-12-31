//! Stereo rooms for the grand and the brass synth. The grand keeps
//! fixed paths. The brass return moves as it decays.
use super::{pole, scatter, Band, Diffuser, Entrance, Field, FixedDelay, Line, MovingTap, PATHS};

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
    line: FixedDelay,
    diffuser: Diffuser,
    weights: [f64; 3],
    send: f64,
    bass: f64,
    body: f64,
}

impl Branch {
    fn new(rate: f64, scale: f64, decay: [f64; 3], i: usize) -> Self {
        let ms = [
            16.73, 25.51, 37.07, 20.27, 42.71, 32.63, 22.99, 48.79, 28.49, 17.93, 45.83, 35.11,
            30.13, 39.41, 53.17, 26.81,
        ][i] * scale;
        let diffuse_ms = (1.19 + 0.31 * ((7 * i) % PATHS) as f64) * scale;
        // A loss of 60 dB per nominal decay time, including allpass transit.
        let [low, mid, high] =
            decay.map(|seconds| 10f64.powf(-0.003 * (ms + diffuse_ms) / seconds));
        Self {
            line: FixedDelay::new(rate, ms),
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
    #[inline]
    fn next(&mut self) -> f64 {
        self.diffuser.process(self.line.read())
    }
    #[inline]
    fn feed(&mut self, x: f64, v: f64, low: f64, high: f64) {
        self.bass += low * (v - self.bass);
        self.body += high * (v - self.body);
        let [a, c, h] = self.weights;
        self.line
            .push(self.send * x + a * self.bass + c * self.body + h * v);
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
            branches: std::array::from_fn(|i| Branch::new(rate, d.scale, d.decay, i)),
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
        let returns: Field = std::array::from_fn(|i| self.branches[i].next());
        let field = scatter(returns);
        for (i, b) in self.branches.iter_mut().enumerate() {
            b.feed(send[i], field[(5 * i + 3) % PATHS], self.low, self.high);
        }
        [
            early[0] + self.late * field[6],
            early[1] + self.late * field[11],
        ]
    }
}

// Each output in the recording has its own decay. Share delay and
// absorption code with the fixed piano rooms but keep the fields independent.
struct BrassDesign {
    send: [f64; 2],
    decay: [f64; 3],
    scale: f64,
    pre_ms: f64,
    motion_hz: f64,
    mix_hz: f64,
    phase: f64,
    diffusion_ms: [f64; 4],
    band_hz: [f64; 2],
    early: f64,
    late: f64,
}

const BRASS: [BrassDesign; 2] = [
    BrassDesign {
        send: [0.83, 0.21],
        decay: [1.70, 1.62, 1.10],
        scale: 0.948,
        pre_ms: 11.9,
        motion_hz: 1.36,
        mix_hz: 2.88,
        phase: 0.33,
        diffusion_ms: [1.313, 3.557, 5.693, 8.123],
        band_hz: [230., 7420.],
        early: 0.051,
        late: 0.292,
    },
    BrassDesign {
        send: [0.388, 0.735],
        decay: [2.40, 2.24, 1.67],
        scale: 1.013,
        pre_ms: 17.6,
        motion_hz: 2.08,
        mix_hz: 3.48,
        phase: 0.93,
        diffusion_ms: [1.721, 2.893, 6.113, 9.271],
        band_hz: [112., 4300.],
        early: 0.084,
        late: 0.578,
    },
];

// Two slowly turning pairs keep a sustained pitch from ringing at
// fixed room resonances. The rotations preserve energy, leaving the
// decay times to the absorption filters. No moving feedback delays.
struct Rotation {
    angle: (f64, f64),
    step: (f64, f64),
}

impl Rotation {
    fn new(rate: f64, hz: f64, phase: f64) -> Self {
        use std::f64::consts::TAU;
        Self {
            angle: (phase * TAU).sin_cos(),
            step: (hz * TAU / rate).sin_cos(),
        }
    }

    #[inline]
    fn mix(&mut self, f: &mut [f64; 8]) {
        let (x, y) = self.angle;
        let (a, b) = self.step;
        let (s, c) = (b * x + a * y, b * y - a * x);
        self.angle = (s, c);
        // Complementary angles use a single oscillator per channel.
        (f[0], f[4]) = (c * f[0] + s * f[4], c * f[4] - s * f[0]);
        (f[1], f[5]) = (s * f[1] + c * f[5], s * f[5] - c * f[1]);
    }
}

struct BrassChannel {
    branches: [Branch; 8],
    entrance: Entrance,
    mid: Band,
    center: f64,
    tap: MovingTap,
    rotation: Rotation,
    low: f64,
    high: f64,
    hp: f64,
    lp: f64,
    design: &'static BrassDesign,
}
impl BrassChannel {
    fn new(rate: f64, channel: usize) -> Self {
        let d = &BRASS[channel];
        // Move only the combined return. Take the tap's nominal delay
        // out of the pre-delay so the first reflections stay in place.
        const TAP_MS: f64 = 1.85;
        Self {
            branches: std::array::from_fn(|i| Branch::new(rate, d.scale, d.decay, 8 * channel + i)),
            entrance: Entrance::new(rate, d.pre_ms - TAP_MS, d.diffusion_ms),
            mid: Band::default(),
            center: pole(906., rate),
            tap: MovingTap::new(rate, TAP_MS, 0.315, d.motion_hz, d.phase),
            rotation: Rotation::new(rate, d.mix_hz, [0.125, 0.81][channel]),
            low: pole(210., rate),
            high: pole(6350., rate),
            hp: pole(d.band_hz[0], rate),
            lp: pole(d.band_hz[1], rate),
            design: d,
        }
    }
    fn clear(&mut self) {
        self.entrance.clear();
        self.mid = Band::default();
        self.tap.line.clear();
        for b in &mut self.branches {
            b.clear();
        }
    }
    #[inline]
    fn sample(&mut self, [l, r]: [f64; 2]) -> f64 {
        let [a, b] = self.design.send;
        // The gaps in the recording have less energy around 1 kHz
        // than the held notes. Keep that cut off the direct path.
        let x = a * l + b * r;
        let send = x - 0.43 * self.mid.process(x, self.center, self.center);
        let y = self.entrance.process(send, self.hp, self.lp);
        let v: [f64; 8] = std::array::from_fn(|i| self.branches[i].next());
        let mut f = scatter(v);
        self.rotation.mix(&mut f);
        for (i, (b, x)) in self
            .branches
            .iter_mut()
            .zip([y, -y, y, y, -y, y, y, -y])
            .enumerate()
        {
            b.feed(x, f[(5 * i + 3) % 8], self.low, self.high);
        }
        let wet = self.tap.read();
        self.tap
            .line
            .push(self.design.late * f[6] + self.design.early * y);
        wet
    }
}

pub(crate) struct BrassRoom {
    channels: [BrassChannel; 2],
    tail: usize,
    limit: usize,
}
impl BrassRoom {
    pub fn new(rate: f64) -> Self {
        Self {
            channels: std::array::from_fn(|i| BrassChannel::new(rate, i)),
            tail: 0,
            limit: (rate * 5.) as usize,
        }
    }
    pub fn reset(&mut self) {
        for c in &mut self.channels {
            c.clear();
        }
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
        let input = dry.map(f64::from);
        std::array::from_fn(|i| dry[i] + self.channels[i].sample(input) as f32)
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
