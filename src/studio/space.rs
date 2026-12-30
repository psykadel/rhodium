//! Dark stereo repeats and a diffuse late field. Buffers are allocated only
//! at device open. Invalidating their history takes constant time on panic.
use std::f64::consts::TAU;

struct Line {
    data: Vec<f64>,
    mask: usize,
    pos: usize,
    valid: usize,
}
impl Line {
    fn new(longest: usize) -> Self {
        let size = (longest + 4).next_power_of_two();
        Self {
            data: vec![0.; size],
            mask: size - 1,
            pos: 0,
            valid: 0,
        }
    }
    fn clear(&mut self) {
        self.valid = 0;
    }
    #[inline]
    fn push(&mut self, x: f64) {
        self.data[self.pos] = x;
        self.pos = (self.pos + 1) & self.mask;
        self.valid = (self.valid + 1).min(self.data.len());
    }
    #[inline]
    fn read(&self, n: usize) -> f64 {
        if n > self.valid {
            0.
        } else {
            self.data[self.pos.wrapping_sub(n) & self.mask]
        }
    }
    #[inline]
    fn fractional(&self, delay: f64) -> f64 {
        let i = delay as usize;
        let t = delay - i as f64;
        // Four-point Lagrange interpolation for moving read heads.
        let [a, b, c, d] = [i - 1, i, i + 1, i + 2].map(|n| self.read(n));
        (t - 1.) * (t - 2.) * ((t + 1.) * 0.5 * b - t * (a / 6.))
            + t * (t + 1.) * ((2. - t) * 0.5 * c + (t - 1.) * (d / 6.))
    }
}

struct MovingTap {
    line: Line,
    samples: f64,
    sin: f64,
    cos: f64,
    step: f64,
}
impl MovingTap {
    fn new(rate: f64, ms: f64, excursion: f64, hz: f64, phase: f64) -> Self {
        Self::with_history(rate, ms, excursion, hz, phase, 0)
    }
    fn with_history(
        rate: f64,
        ms: f64,
        excursion: f64,
        hz: f64,
        phase: f64,
        history: usize,
    ) -> Self {
        let base = rate * ms * 0.001;
        let amplitude = rate * excursion * 0.001;
        let (s, c) = (phase * TAU).sin_cos();
        Self {
            line: Line::new(history.max((base + amplitude).ceil() as usize)),
            samples: base,
            sin: s * amplitude,
            cos: c * amplitude,
            step: 2. * (TAU * hz / (2. * rate)).sin(),
        }
    }
    #[inline]
    fn read(&mut self) -> f64 {
        self.sin += self.step * self.cos;
        self.cos -= self.step * self.sin;
        self.line.fractional(self.samples + self.sin)
    }
}

fn pole(hz: f64, rate: f64) -> f64 {
    1. - (-TAU * hz / rate).exp()
}
#[derive(Default)]
struct Band {
    bass: f64,
    body: f64,
}
impl Band {
    #[inline]
    fn process(&mut self, x: f64, hp: f64, lp: f64) -> f64 {
        self.bass += hp * (x - self.bass);
        self.body += lp * (x - self.bass - self.body);
        self.body
    }
}

/// Two swept taps and a single darker return on the same delay lines.
/// Leave the dry path intact so mono playback keeps its centre.
pub(crate) struct Chorus {
    taps: [MovingTap; 2],
    returns: [usize; 2],
    filters: [Band; 2],
    hp: f64,
    lp: f64,
}
impl Chorus {
    pub fn new(rate: f64) -> Self {
        let returns = [0.086, 0.113].map(|s| (rate * s).round() as usize);
        Self {
            taps: [
                MovingTap::with_history(rate, 14.3, 1.13, 0.39, 0.17, returns[0]),
                MovingTap::with_history(rate, 18.7, 1.06, 0.46, 0.65, returns[1]),
            ],
            filters: Default::default(),
            returns,
            hp: pole(120., rate),
            lp: pole(3430., rate),
        }
    }
    pub fn clear(&mut self) {
        self.filters = Default::default();
        for tap in &mut self.taps {
            tap.line.clear();
        }
    }
    pub fn process(&mut self, dry: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| {
            let tap = &mut self.taps[i];
            let wet = tap.read();
            let echo = self.filters[i].process(tap.line.read(self.returns[i]), self.hp, self.lp);
            if echo.abs() < 1e-18 && self.filters[i].bass.abs() < 1e-18 {
                self.filters[i] = Band::default();
            }
            tap.line.push(f64::from(0.7 * dry[i] + 0.3 * dry[1 - i]));
            dry[i] + (0.28 * wet + 0.092 * echo) as f32
        })
    }
}

pub(super) struct Echo {
    taps: [MovingTap; 2],
    diffusers: [[Diffuser; 3]; 2],
    filters: [Band; 2],
    hp: f64,
    lp: f64,
}
impl Echo {
    pub fn new(rate: f64) -> Self {
        Self {
            taps: [
                MovingTap::new(rate, 305., 1.27, 0.325, 0.15),
                MovingTap::new(rate, 402., 1.76, 0.235, 0.81),
            ],
            diffusers: [[1.627, 5.429, 12.283], [2.059, 4.738, 11.045]].map(|ms| {
                std::array::from_fn(|i| Diffuser::new(rate, ms[i], [0.58, 0.525, -0.484][i]))
            }),
            filters: Default::default(),
            hp: pole(169., rate),
            lp: pole(1520., rate),
        }
    }
    pub fn clear(&mut self) {
        self.filters = Default::default();
        for t in &mut self.taps {
            t.line.clear();
        }
        for section in self.diffusers.iter_mut().flatten() {
            section.line.clear();
        }
    }
    #[inline]
    pub fn process(&mut self, input: [f64; 2], amount: f64, send: f64) -> [f64; 2] {
        // Scatter only the returns. Each trip through the loop diffuses
        // and darkens the attack, without softening the original note.
        let mut echoes = [self.taps[0].read(), self.taps[1].read()];
        for (x, chain) in echoes.iter_mut().zip(&mut self.diffusers) {
            for section in chain {
                *x = section.process(*x);
            }
        }
        let feedback = 0.253 + 0.46 * amount;
        std::array::from_fn(|i| {
            let feed = send * (0.78 * input[i] + 0.22 * input[1 - i]);
            let loopback = 0.285 * echoes[i] + 0.715 * echoes[1 - i];
            let v = self.filters[i].process(feed + feedback * loopback, self.hp, self.lp);
            self.taps[i].line.push(v / (1. + 1.8 * v * v).sqrt());
            input[i] + (0.438 + 0.18 * amount) * amount * echoes[i]
        })
    }
}

struct Diffuser {
    line: Line,
    time: usize,
    g: f64,
}
impl Diffuser {
    fn new(rate: f64, ms: f64, g: f64) -> Self {
        let time = (rate * ms * 0.001).round() as usize;
        Self {
            line: Line::new(time),
            time,
            g,
        }
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.line.read(self.time) - self.g * x;
        self.line.push(x + self.g * y);
        y
    }
}

struct Entrance {
    delay: Line,
    time: usize,
    scatter: [Diffuser; 4],
    filter: Band,
}
impl Entrance {
    fn new(rate: f64, ms: f64, times: [f64; 4]) -> Self {
        let time = (rate * ms * 0.001).round() as usize;
        Self {
            delay: Line::new(time),
            time,
            scatter: std::array::from_fn(|i| {
                Diffuser::new(rate, times[i], [0.71, 0.69, -0.63, 0.58][i])
            }),
            filter: Default::default(),
        }
    }
    fn clear(&mut self) {
        self.delay.clear();
        self.filter = Default::default();
        for section in &mut self.scatter {
            section.line.clear();
        }
    }
    #[inline]
    fn process(&mut self, x: f64, hp: f64, lp: f64) -> f64 {
        let mut y = self.delay.read(self.time);
        self.delay.push(self.filter.process(x, hp, lp));
        for section in &mut self.scatter {
            y = section.process(y);
        }
        y
    }
}

const PATHS: usize = 16;
type Field = [f64; PATHS];

struct Path {
    tap: MovingTap,
    low: f64,
    mid: f64,
    high: f64,
    send: f64,
    bass: f64,
    body: f64,
}
impl Path {
    fn new(rate: f64, i: usize) -> Self {
        let ms = [
            28.986, 33.280, 40.992, 43.116, 50.625, 54.971, 64.157, 72.100, 22.414, 28.509, 38.648,
            41.659, 45.372, 53.388, 60.725, 66.869,
        ][i];
        let hz = [
            0.17, 0.41, 0.25, 0.34, 0.29, 0.14, 0.19, 0.38, 0.22, 0.13, 0.35, 0.16, 0.31, 0.43,
            0.15, 0.27,
        ][i];
        let excursion = [
            0.31, 0.23, 0.37, 0.25, 0.27, 0.44, 0.40, 0.29, 0.36, 0.45, 0.34, 0.33, 0.27, 0.21,
            0.36, 0.35,
        ][i];
        // Include the mean transit time through both scattering stages.
        let gain = |t60: f64| 10f64.powf(-0.003 * (ms + 6.429) / t60);
        let mid = gain(4.64);
        Self {
            tap: MovingTap::new(
                rate,
                ms,
                2.43 * excursion,
                0.97 * hz,
                i as f64 * 0.38197 + 0.878,
            ),
            low: gain(2.51),
            mid,
            high: gain(1.67),
            send: (1. - mid * mid).sqrt(),
            bass: 0.,
            body: 0.,
        }
    }
    #[inline]
    fn feed(&mut self, input: f64, y: f64, hp: f64, lp: f64) {
        self.bass += hp * (y - self.bass);
        self.body += lp * (y - self.body);
        let v =
            self.high * y + (self.mid - self.high) * self.body + (self.low - self.mid) * self.bass;
        self.tap.line.push(input * self.send + v);
    }
    fn clear(&mut self) {
        self.tap.line.clear();
        self.bass = 0.;
        self.body = 0.;
    }
}

/// Orthonormal diffusion. The delay lengths and absorption set decay,
/// independently of how many paths contribute to a given sample.
#[inline]
fn scatter(mut v: Field) -> Field {
    for stride in [1, 2, 4, 8] {
        for chunk in v.chunks_exact_mut(2 * stride) {
            let (first, second) = chunk.split_at_mut(stride);
            for (a, b) in first.iter_mut().zip(second) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
    }
    v.map(|x| 0.25 * x)
}

/// Short allpasses between orthogonal mixes raise echo density without
/// adding gain to the loop. Polarity decorrelates the two output taps.
struct Scattering {
    cells: [Diffuser; PATHS],
    inverted: u16,
}
impl Scattering {
    fn new(rate: f64, times: Field, g: f64, inverted: u16) -> Self {
        Self {
            cells: times.map(|ms| Diffuser::new(rate, ms, g)),
            inverted,
        }
    }
    #[inline]
    fn process(&mut self, mut v: Field) -> Field {
        for (i, (x, cell)) in v.iter_mut().zip(&mut self.cells).enumerate() {
            let y = cell.process(*x);
            *x = if self.inverted & (1 << i) != 0 { -y } else { y };
        }
        scatter(v)
    }
}

pub(super) struct Reverb {
    entrance: [Entrance; 2],
    paths: [Path; PATHS],
    stages: [Scattering; 2],
    hp: f64,
    lp: f64,
    low: f64,
    high: f64,
}
impl Reverb {
    pub fn new(rate: f64) -> Self {
        Self {
            entrance: [
                Entrance::new(rate, 17.7, [3.449, 1.663, 5.998, 8.014]),
                Entrance::new(rate, 20.4, [3.722, 2.110, 5.551, 9.166]),
            ],
            paths: std::array::from_fn(|i| Path::new(rate, i)),
            stages: [
                Scattering::new(
                    rate,
                    [
                        0.52, 2.49, 6.25, 7.49, 3.44, 1.90, 6.35, 4.09, 5.03, 6.87, 1.02, 3.90,
                        5.54, 2.84, 4.67, 1.40,
                    ],
                    -0.58,
                    0x3859,
                ),
                Scattering::new(
                    rate,
                    [
                        0.77, 4.30, 2.03, 4.08, 1.24, 3.08, 0.15, 2.83, 3.56, 2.31, 1.65, 0.58,
                        1.51, 3.65, 4.69, 2.63,
                    ],
                    -0.32,
                    0x4266,
                ),
            ],
            hp: pole(158., rate),
            lp: pole(3350., rate),
            low: pole(215., rate),
            high: pole(2580., rate),
        }
    }
    pub fn clear(&mut self) {
        for d in &mut self.entrance {
            d.clear();
        }
        for p in &mut self.paths {
            p.clear();
        }
        for stage in &mut self.stages {
            for cell in &mut stage.cells {
                cell.line.clear();
            }
        }
    }
    #[inline]
    pub fn process(&mut self, input: [f64; 2], amount: f64, feed: f64) -> [f64; 2] {
        let [a, b] =
            std::array::from_fn(|i| self.entrance[i].process(feed * input[i], self.hp, self.lp));
        let send = [a, b, -b, a, -a, b, a, -b, b, -a, -b, -a, a, b, b, a];
        let v = std::array::from_fn(|i| self.paths[i].tap.read());
        let mut field = scatter(v);
        for stage in &mut self.stages {
            field = stage.process(field);
        }
        for (i, path) in self.paths.iter_mut().enumerate() {
            path.feed(send[i], field[i], self.low, self.high);
        }
        // Separate pickup vectors for the early and diffuse fields.
        let gain = amount * (0.779 + 0.21 * amount);
        let l = field[3] + 0.28 * b;
        let r = field[7] + 0.28 * a;
        let middle = (l + r) * 0.5;
        let side = (l - r) * (0.83 * 0.5);
        [
            input[0] + gain * (middle + side),
            input[1] + gain * (middle - side),
        ]
    }
}

mod ambience;
pub use ambience::{Ambience, Room};
