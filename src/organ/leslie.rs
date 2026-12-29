//! Two independently accelerating radiators. Read each microphone's
//! retarded pressure from a fractional delay line, not a pitch LFO.
use super::{sine, Panel, DIRECT, FAST};

struct Rotor {
    angle: f32,
    rpm: f32,
    slow: f32,
    fast: f32,
    rise: f32,
    fall: f32,
    radius: f32,
    directivity: f32,
    direction: f32,
    path: [f32; 2048],
}
impl Rotor {
    fn new(rate: f32, horn: bool) -> Self {
        let (slow, fast, up, down, radius, directivity) = if horn {
            (40., 400., 0.39, 0.64, 0.184, 0.55)
        } else {
            (36., 342., 1.75, 2.4, 0.15, 0.29)
        };
        Self {
            angle: if horn { 0. } else { 0.3 },
            rpm: slow,
            slow,
            fast,
            rise: 1. / (up * rate),
            fall: 1. / (down * rate),
            radius: radius * rate / 343.,
            directivity,
            direction: if horn { 1. } else { -1. },
            path: [0.; 2048],
        }
    }
    fn radiate(&mut self, fast: bool, rate: f32, n: usize, x: f32, table: &[f32]) -> [f32; 2] {
        let goal = if fast { self.fast } else { self.slow };
        self.rpm += (goal - self.rpm) * if fast { self.rise } else { self.fall };
        self.angle = (self.angle + self.direction * self.rpm / (60. * rate)).rem_euclid(1.);
        self.path[n & 2047] = x;
        std::array::from_fn(|ch| {
            let d = sine(table, self.angle + if ch == 0 { 0.125 } else { 0.375 });
            let delay = 2. + self.radius * (1. - d);
            let a = n.wrapping_sub(delay as usize);
            let sample = self.path[a & 2047] * (1. - delay.fract())
                + self.path[a.wrapping_sub(1) & 2047] * delay.fract();
            let reflection = self.path[n.wrapping_sub((rate * 0.0027) as usize) & 2047];
            sample * (0.87 + self.directivity * d) + reflection * 0.15 * (1. - d)
        })
    }
}

pub(super) struct Leslie {
    horn: Rotor,
    drum: Rotor,
    clock: usize,
    rate: f32,
    low: f32,
    pole: f32,
    top: f32,
    roll: f32,
    gain: f32,
    direct: f32,
}
impl Leslie {
    pub fn new(rate: f32) -> Self {
        let pole = |f: f32| 1. - (-std::f32::consts::TAU * f / rate).exp();
        Self {
            horn: Rotor::new(rate, true),
            drum: Rotor::new(rate, false),
            clock: 0,
            rate,
            low: 0.,
            pole: pole(800.),
            top: 0.,
            roll: pole(5700.),
            gain: 0.,
            direct: 0.,
        }
    }
    pub fn clear(&mut self) {
        self.clock = 0;
        self.low = 0.;
        self.top = 0.;
        self.horn.path.fill(0.);
        self.drum.path.fill(0.);
    }
    pub fn position(&self) -> [(f32, f32); 2] {
        [
            (self.horn.angle, self.horn.rpm),
            (self.drum.angle, self.drum.rpm),
        ]
    }
    /// Match the Rhodes at the output, after saturation and room. The
    /// direct path follows Rhodes Dry, the miked cabinet follows Lush.
    /// Follow the actual crossfade, including during rapid speed changes.
    pub fn output_trim(&self) -> f32 {
        const DIRECT_TRIM: f32 = 0.162; // −15.8 dB
        const ROTARY_TRIM: f32 = 0.27; // −11.4 dB
        ROTARY_TRIM + self.direct * (DIRECT_TRIM - ROTARY_TRIM)
    }
    pub fn sample(&mut self, x: f32, panel: &Panel, table: &[f32]) -> [f32; 2] {
        let fast = panel[FAST] != 0;

        // The cabinet keeps turning on the direct feed. Crossfade the two
        // outputs without resetting either rotor or delaying new notes.
        let target = panel[DIRECT] as f32;
        let step = 1. / (self.rate * 0.024);
        self.direct = if self.clock == 0 {
            target
        } else {
            target.clamp(self.direct - step, self.direct + step)
        };
        // Fixed preamp drive preserves the voicing of each original path.
        let gain = f32::from(panel.drive()) / 127.;
        self.gain += (gain - self.gain) * (90. / self.rate);
        let drive = x * self.gain * 1.48;
        // Soft saturation before the passive crossover, shared by both rotors.
        let x = drive / (1. + drive * drive).sqrt();
        self.top += (x - self.top) * self.roll;
        self.low += (self.top - self.low) * self.pole;
        // Avoid subnormal filter states in the tail of a released chord.
        if self.top.abs() < 1e-16 {
            self.top = 0.;
        }
        if self.low.abs() < 1e-16 {
            self.low = 0.;
        }
        let h = self
            .horn
            .radiate(fast, self.rate, self.clock, self.top - self.low, table);
        let l = self
            .drum
            .radiate(fast, self.rate, self.clock, self.low, table);
        self.clock = self.clock.wrapping_add(1);
        if self.direct == 1. {
            return [(drive * 0.86).tanh(); 2];
        }
        let rotary = std::array::from_fn(|i| 0.88 * (h[i] + l[i]).tanh());
        if self.direct == 0. {
            return rotary;
        }
        let line = (drive * 0.86).tanh();
        rotary.map(|v| v + self.direct * (line - v))
    }
}
