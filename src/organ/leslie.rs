//! Two independently accelerating radiators. Read each microphone's
//! pressure from a fractional delay line at the instant of emission.
mod delay;
use super::{
    filter::{Pole, Resonator},
    Panel, DIRECT, FAST,
};
use delay::{History, Pressure, CAPACITY};

// Integrate in turns. A 32-bit rpm accumulator stalls several rpm
// short of the drum's target at high sample rates.
struct Rotation {
    angle: f64,
    rpm: f64,
    slow: f64,
    fast: f64,
    rise: f64,
    fall: f64,
    step: f64,
    follow: f32,
    curvature: f32,
}
impl Rotation {
    fn new(rate: f32, horn: bool) -> Self {
        let (slow, fast, up, down) = if horn {
            (40., 400., 0.39, 0.64)
        } else {
            (36., 342., 1.75, 2.4)
        };
        let dt = 1. / f64::from(rate);
        Self {
            angle: if horn { 0. } else { 0.3 },
            rpm: slow,
            slow,
            fast,
            rise: 1. - (-dt / up).exp(),
            fall: 1. - (-dt / down).exp(),
            follow: (1. - (-dt / 0.00036).exp()) as f32,
            curvature: 0.,
            step: if horn { dt / 60. } else { -dt / 60. },
        }
    }
    fn advance(&mut self, fast: bool) {
        let (goal, rate) = if fast {
            (self.fast, self.rise)
        } else {
            (self.slow, self.fall)
        };
        let previous = self.rpm;
        self.rpm += (goal - previous) * rate;
        // Average acceleration over part of the flight time. A speed
        // switch cannot change the heading of sound already in flight.
        let half = (0.5 * (self.rpm - previous) * self.step) as f32;
        self.curvature = if half == 0. {
            0.
        } else {
            self.curvature + self.follow * (half - self.curvature)
        };
        self.angle += 0.5 * self.step * (previous + self.rpm);
        if self.angle < 0. {
            self.angle += 1.;
        } else if self.angle >= 1. {
            self.angle -= 1.;
        }
    }
    fn emitted(&self, delay: f32) -> f32 {
        // Trace the path back by a fraction of a turn. Include the
        // quadratic term while the motor is accelerating or coasting.
        let speed = (self.step * self.rpm) as f32;
        self.angle as f32 - delay * (speed - self.curvature * delay)
    }
    fn position(&self) -> (f32, f32) {
        (self.angle as f32, self.rpm as f32)
    }
}

// The 122 splits a mono signal at 800 Hz. The two second-order branches
// have opposite electrical polarities around the crossover. Reverse the
// horn here so that equal acoustic paths reinforce at the split.
struct Crossover {
    network: Resonator,
    cone: Resonator,
    diaphragm: Resonator,
    top: Resonator,
    feed: f32,
}
impl Crossover {
    fn new(rate: f32) -> Self {
        let (top, feed) = Resonator::matched_lowpass(rate, 5150., 0.82);
        Self {
            network: Resonator::new(rate, 800., std::f32::consts::SQRT_2),
            cone: Resonator::new(rate, 38., 1. / 0.80),
            diaphragm: Resonator::new(rate, 1540., 1.98),
            top,
            feed,
        }
    }
    fn clear(&mut self) {
        self.network.clear();
        self.cone.clear();
        self.diaphragm.clear();
        self.top.clear();
    }
    fn split(&mut self, x: f32) -> [f32; 2] {
        let [bass, _, treble] = self.network.split(x);
        // Model the low-frequency limit of the 15-inch woofer.
        let cone = self.cone.split(bass)[2];
        // Approximate the compression driver and flared mouth together.
        // A shelf accounts for the horn's falling radiation efficiency near
        // the split while retaining a small upper-midrange peak.
        let [low, mid, high] = self.diaphragm.split(-treble);
        let [pass, _, stop] = self.top.split(0.58 * low + 2.10 * mid + high);
        let horn = pass + self.feed * stop;
        [horn, cone]
    }
}

// Metres measured from the spindle. The horn radiates at its open bell.
// The drum has a much wider opening. Its effective source is the sloping
// reflector inside the rim. Mic positions and polar responses are estimates.
#[derive(Clone, Copy)]
struct Placement {
    radius: f32,
    distance: f32,
    angle: f32,
    level: f32,
    shelf: f32,
    broad: f32,
    focused: f32,
    lobes: f32,
    proximity: f32,
    echo: f32,
}
const HORN: Placement = Placement {
    radius: 0.184,
    distance: 0.5,
    angle: 85.,
    level: 0.935,
    shelf: 2100.,
    broad: 0.25,
    focused: 0.36,
    lobes: 0.085,
    proximity: 0.62,
    echo: 0.055,
};
const DRUM: Placement = Placement {
    radius: 0.09,
    distance: 0.525,
    angle: 4.,
    level: 0.86,
    shelf: 265.,
    broad: 0.047,
    focused: 0.13,
    lobes: 0.,
    proximity: 0.074,
    echo: 0.05,
};

// A little pressure escapes at the stationary throat and reaches the
// microphones ahead of the bell. Estimate this difference at 44 mm.
// Drop the common flight time, retaining four samples for interpolation.
const FIRST_PATH: f32 = HORN.distance - HORN.radius - 0.044;
const LATENCY: f32 = 4.;

// One orbit sampled at equal angles. Each entry describes the flight
// time in samples and the gains either side of the directivity shelf.
const SECTORS: usize = 2048;
#[derive(Clone, Copy)]
struct Response {
    time: f32,
    gain: Pressure,
}
impl Response {
    fn between(self, next: Self, t: f32) -> Self {
        Self {
            time: self.time + t * (next.time - self.time),
            gain: std::array::from_fn(|i| self.gain[i] + t * (next.gain[i] - self.gain[i])),
        }
    }
}

// Both microphones share the same path at different angular offsets.
// Mirroring them across the back panel gives a moving, damped echo.
struct Path {
    offset: [f32; 2],
    previous: [f32; 2],
    slope: [f32; 2],
    field: Box<[Response; SECTORS + 1]>,
}
impl Path {
    fn new(rate: f32, p: Placement, reflection: bool) -> Self {
        let (s, c) = p.angle.to_radians().sin_cos();
        let x = p.distance * s;
        let mut y = p.distance * c;
        if reflection {
            // The back panel's inside face is 222 mm behind the spindle.
            y = -y - 0.444;
        }
        let distance = x.hypot(y);
        let angle = x.atan2(y) / std::f32::consts::TAU;
        let field = Box::new(std::array::from_fn(|i| {
            let direction = (std::f32::consts::TAU * i as f32 / SECTORS as f32).cos();
            let r = p.radius;
            let path = (distance * distance + r * r - 2. * distance * r * direction).sqrt();
            let near = distance / path;
            let facing = (distance * direction - r) / path;
            let gain = if reflection {
                let echo = p.echo * near * (1. + 0.67 * facing);
                [echo, 0.33 * echo]
            } else {
                let spread = 1. + p.proximity * (near - 1.);
                let wide = 1. + p.broad * facing;
                let narrow = 1. + p.focused * facing + p.lobes * (2. * facing * facing - 1.);
                [spread * wide, spread * narrow]
            };
            let time = LATENCY + (path - FIRST_PATH) * rate / 343.;
            debug_assert!(time >= 3. && time < (CAPACITY - 3) as f32);
            Response {
                time,
                gain: gain.map(|g| g * p.level),
            }
        }));
        Self {
            offset: [1. + angle, 1. - angle],
            previous: [0.; 2],
            slope: [0.; 2],
            field,
        }
    }
    fn response(&self, i: usize, emitted: f32) -> Response {
        let coordinate = (emitted + self.offset[i]) * SECTORS as f32;
        let whole = coordinate as usize;
        let index = whole & (SECTORS - 1);
        self.field[index].between(self.field[index + 1], coordinate - whole as f32)
    }
    fn prime(&mut self, motor: &Rotation) {
        // On leaving bypass, start from the current motor position.
        for i in 0..2 {
            let mut delay = self.response(i, motor.angle as f32).time;
            for _ in 0..2 {
                delay = self.response(i, motor.emitted(delay)).time;
            }
            self.previous[i] = delay;
            self.slope[i] = 0.;
        }
    }
    fn pressure(&mut self, i: usize, motor: &Rotation, history: &History, n: usize) -> f32 {
        // Retard the azimuth to the instant of emission. Flight time
        // changes by at most 0.023 samples per frame at full horn speed.
        let emitted = motor.emitted(self.previous[i] + self.slope[i]);
        let r = self.response(i, emitted);
        self.slope[i] = r.time - self.previous[i];
        self.previous[i] = r.time;
        let [a, b] = history.read(n, r.time);
        r.gain[0] * a + r.gain[1] * b
    }
}

struct Rotor {
    motor: Rotation,
    filter: Pole,
    direct: Path,
    reflected: Path,
    history: History,
}
impl Rotor {
    fn new(rate: f32, horn: bool) -> Self {
        let p = if horn { HORN } else { DRUM };
        Self {
            motor: Rotation::new(rate, horn),
            filter: Pole::new(rate, p.shelf),
            direct: Path::new(rate, p, false),
            reflected: Path::new(rate, p, true),
            history: History::new(),
        }
    }
    fn clear(&mut self) {
        self.filter.clear();
        self.history.clear();
    }
    fn feed(&mut self, clock: usize, x: f32) {
        let body = self.filter.low(x);
        self.history.push(clock, [body, x - body]);
    }
    fn radiate(&mut self, clock: usize, prime: bool) -> [f32; 2] {
        if prime {
            self.direct.prime(&self.motor);
            self.reflected.prime(&self.motor);
        }
        std::array::from_fn(|i| {
            self.direct.pressure(i, &self.motor, &self.history, clock)
                + self
                    .reflected
                    .pressure(i, &self.motor, &self.history, clock)
        })
    }
}

pub(super) struct Leslie {
    horn: Rotor,
    drum: Rotor,
    clock: usize,
    rate: f32,
    crossover: Crossover,
    tail: usize,
    drain: usize,
    direct: f32,
}
impl Leslie {
    pub fn new(rate: f32) -> Self {
        Self {
            horn: Rotor::new(rate, true),
            drum: Rotor::new(rate, false),
            clock: 0,
            rate,
            crossover: Crossover::new(rate),
            direct: 0.,
            tail: 0,
            drain: (0.24 * rate) as usize,
        }
    }
    pub fn clear(&mut self) {
        self.clock = 0;
        self.tail = 0;
        self.horn.clear();
        self.drum.clear();
        self.crossover.clear();
    }
    pub fn position(&self) -> [(f32, f32); 2] {
        [self.horn.motor.position(), self.drum.motor.position()]
    }
    /// Match the Rhodes at the output, after saturation and room. The
    /// direct path follows Rhodes Dry, the miked cabinet follows Lush.
    /// Follow the actual crossfade, including during rapid speed changes.
    pub fn output_trim(&self) -> f32 {
        const DIRECT_TRIM: f32 = 0.1517; // −16.4 dB
        const ROTARY_TRIM: f32 = 0.221; // −13.1 dB
        ROTARY_TRIM + self.direct * (DIRECT_TRIM - ROTARY_TRIM)
    }
    pub fn sample(&mut self, [line, driven]: [f32; 2], panel: &Panel) -> [f32; 2] {
        let fast = panel[FAST] != 0;

        // The cabinet keeps turning on the direct feed. Crossfade the two
        // outputs without resetting either rotor or delaying new notes.
        let prime = self.direct == 1. || self.tail == 0;
        let target = panel[DIRECT] as f32;
        let step = 1. / (self.rate * 0.024);
        self.direct = if self.clock == 0 {
            target
        } else {
            target.clamp(self.direct - step, self.direct + step)
        };
        self.horn.motor.advance(fast);
        self.drum.motor.advance(fast);
        let clock = self.clock;
        self.clock = self.clock.wrapping_add(1);
        // Run the network through its decay. Neither the silent nor
        // the direct path needs microphone lookups, but keep feeding
        // the cabinet during bypass so a held note can fade back in.
        if driven != 0. {
            self.tail = self.drain;
        } else if self.tail == 0 {
            return [line * self.direct; 2];
        } else {
            self.tail -= 1;
        }
        let [treble, bass] = self.crossover.split(driven);
        self.horn.feed(clock, treble);
        self.drum.feed(clock, bass);
        if self.direct == 1. {
            return [line; 2];
        }
        // The fixed slot at the base of the horn is quieter and darker
        // than the moving mouth. It reaches both sides without Doppler.
        let [body, treble] = self.horn.history.read(clock, LATENCY);
        let leak = 0.125 * (body + 0.68 * treble);
        let h = self.horn.radiate(clock, prime).map(|y| y + leak);
        let l = self.drum.radiate(clock, prime);
        let mut rotary = std::array::from_fn(|i| h[i] + l[i]);
        if driven == 0. && rotary.iter().all(|v| v.abs() < 2e-7) {
            rotary = [0.; 2];
        }
        if self.direct == 0. {
            return rotary;
        }
        rotary.map(|v| v + self.direct * (line - v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotor_angles_follow_the_integrated_speed_even_at_high_rates() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            for horn in [true, false] {
                let mut m = Rotation::new(rate as f32, horn);
                let (slow, top, up, down, direction) = if horn {
                    (40., 400., 0.39, 0.64, 1.)
                } else {
                    (36., 342., 1.75, 2.4, -1.)
                };
                let mut rpm = slow;
                let mut angle = if horn { 0. } else { 0.3 };
                for (fast, seconds) in [(false, 1), (true, 2), (true, 10), (false, 4)] {
                    let (goal, tau) = if fast { (top, up) } else { (slow, down) };
                    let t = f64::from(seconds);
                    let decay = (-t / tau).exp();
                    let turns = (goal * t + (rpm - goal) * tau * (1. - decay)) / 60.;
                    angle += direction * turns;
                    rpm = goal + (rpm - goal) * decay;
                    for _ in 0..rate * seconds {
                        m.advance(fast);
                    }
                    let (actual, speed) = m.position();
                    let error = (f64::from(actual) - angle + 0.5).rem_euclid(1.) - 0.5;
                    assert!(error.abs() < 1e-6, "{rate} Hz: {error} turns");
                    assert!((f64::from(speed) - rpm).abs() < 0.0001);
                }
            }
        }
    }

    #[test]
    fn crossover_hands_off_in_phase_at_800_hz() {
        for rate in [32000, 48000, 192000] {
            for f in [200, 800, 3200] {
                let mut split = Crossover::new(rate as f32);
                let step = std::f64::consts::TAU * f as f64 / rate as f64;
                let mut hh = 0.;
                let mut ll = 0.;
                let mut hl = 0.;
                for n in 0..rate / 10 {
                    let [h, l] = split.split((step * n as f64).sin() as f32);
                    if n >= rate / 20 {
                        hh += h * h;
                        ll += l * l;
                        hl += h * l;
                    }
                }
                let ratio = 10. * (hh / ll).log10();
                match f {
                    200 => assert!(ratio < -23.),
                    800 => {
                        // The network itself is balanced. The horn loses
                        // just under 1 dB relative to the woofer here.
                        assert!((-1.0..-0.8).contains(&ratio));
                        assert!(hl / (hh * ll).sqrt() > 0.99);
                    }
                    _ => assert!(ratio > 23.),
                }
            }
        }
    }

    #[test]
    fn compression_driver_keeps_its_level_across_device_rates() {
        // Sweep independent steady tones through the top two octaves,
        // including the point where uncorrected rate warping peaks.
        for hz in [1480., 2960., 4400., 5100., 5920.] {
            let mut levels = [0.; 5];
            for (i, rate) in [32000, 44100, 48000, 96000, 192000].into_iter().enumerate() {
                let mut split = Crossover::new(rate as f32);
                let step = std::f64::consts::TAU * hz / f64::from(rate);
                let mut energy = 0.;
                for n in 0..rate / 10 {
                    let x = (step * f64::from(n)).sin() as f32;
                    let [y, _] = split.split(x);
                    if n >= rate / 20 {
                        energy += f64::from(y * y);
                    }
                }
                levels[i] = 10. * (40. * energy / f64::from(rate)).log10();
            }
            let high = levels.into_iter().fold(f64::NEG_INFINITY, f64::max);
            let low = levels.into_iter().fold(f64::INFINITY, f64::min);
            assert!(high - low < 0.06, "{hz} Hz {levels:?}");
        }
    }
    #[test]
    fn microphone_paths_track_the_time_of_emission_through_a_full_turn() {
        // At the minimum distance a capsule is 316 mm from the horn.
        // Solve for arrival time independently, using the physical geometry.
        for fs in [32000., 48000., 192000.] {
            let step = (400. / 60.) / fs;
            let mut path = Path::new(fs as f32, HORN, false);
            let mut motor = Rotation::new(fs as f32, true);
            motor.rpm = 400.;
            let mut history = History::new();
            for n in 0..(fs * 0.16) as usize {
                let angle = (n as f64 * step).fract();
                motor.angle = angle;
                history.push(n, [1.; 2]);
                for mic in 0..2 {
                    let level = path.pressure(mic, &motor, &history, n);
                    if n < 256 {
                        continue;
                    }
                    let offset = if mic == 0 { 85. } else { -85. };
                    let mut time = 0.;
                    for _ in 0..6 {
                        let az = std::f64::consts::TAU * (angle + offset / 360. - step * time);
                        let distance = (0.5 - 0.184 * az.cos()).hypot(0.184 * az.sin());
                        time = 4. + (distance - 0.272) * fs / 343.;
                    }
                    let error = (f64::from(path.previous[mic]) - time).abs();
                    assert!(
                        error < fs * 4e-9,
                        "arrival error {error} samples at {fs} Hz"
                    );
                    let az = std::f64::consts::TAU * (angle + offset / 360. - step * time);
                    let distance = 0.272 + (time - 4.) * 343. / fs;
                    let facing = (0.5 * az.cos() - 0.184) / distance;
                    let range = 1. + 0.62 * (0.5 / distance - 1.);
                    let expected = 0.935 * range * (1.915 + facing * (0.61 + 0.17 * facing));
                    assert!((f64::from(level) - expected).abs() < 2e-5);
                }
            }
        }
    }

    #[test]
    fn changing_speed_preserves_the_heading_at_emission() {
        for rate in [32000, 48000, 192000] {
            let mut motor = Rotation::new(rate as f32, true);
            let mut history = [0.; CAPACITY];
            let delay = (rate * 12 / 10000) as usize;
            for n in 0..rate as usize {
                motor.advance((n * 8 / rate as usize).is_multiple_of(2));
                history[n % CAPACITY] = motor.angle;
                if n >= delay {
                    let az = history[(n - delay) % CAPACITY];
                    let err =
                        (f64::from(motor.emitted(delay as f32)) - az + 0.5).rem_euclid(1.) - 0.5;
                    assert!(err.abs() < 0.000003, "heading error {err} turns");
                }
            }
        }
    }
    #[test]
    fn leaving_bypass_keeps_the_cabinet_history_and_motor_positions() {
        let mut switched = Leslie::new(48000.);
        let mut continuous = Leslie::new(48000.);
        let mut panel = Panel::lush();
        let mut reference = panel;
        for n in 0..18000 {
            let fast = u8::from(n > 3000);
            panel.set(FAST, fast);
            reference.set(FAST, fast);
            panel.set(DIRECT, u8::from((1000..14000).contains(&n)));
            let x = (std::f32::consts::TAU * n as f32 / 23.).cos();
            let clean = x * 0.6;
            let y = switched.sample([clean, x], &panel);
            let rotating = continuous.sample([clean, x], &reference);
            let direct = switched.direct;
            for (m, r) in y.into_iter().zip(rotating) {
                assert!((m - (r + direct * (clean - r))).abs() < 0.00001);
            }
            assert_eq!(switched.position(), continuous.position());
        }
        assert_eq!(switched.direct, 0.);
    }
}
