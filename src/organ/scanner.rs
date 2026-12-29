//! A capacitive scanner sweeping up a tapped LC line and back down.
//! The Swell and Great switches feed the same delay network. Chorus
//! adds a fixed path around it, and percussion bypasses both.
pub const SCANNER_HZ: f32 = 412. / 60.;
const PLATES: usize = 16;
// Spatial discretization of the wire and coils, independent of the
// number of plates. 33 limits ripple between adjacent treble notes.
const CELLS: usize = 33;

// Stagger the series currents and shunt voltages by half a time step.
// Impedances are normalized to sqrt(L/C), with matched terminations.
// The winding loss is an estimate. The corrections at the ends and
// between cells keep the high notes close to the continuous LC model.
struct Line {
    current: [f32; CELLS],
    voltage: [f32; CELLS + 1],
    step: f32,
    spread: f32,
    coil: [f32; 2],
    source: [f32; 3],
    load: [f32; 3],
    source_prev: f32,
    load_prev: f32,
}

impl Line {
    fn new(rate: f32) -> Self {
        // A sweep through the whole line in half a revolution gives a
        // nominal 1.5% pitch shift. The low-frequency delay per section
        // is sqrt(LC). The time step must be shorter for stability.
        let delay = 0.015 / (2. * SCANNER_HZ);
        let step = (CELLS as f32 / (delay * rate)).min(0.98);
        let loss = 0.2 / CELLS as f32;
        let d = step * loss * 0.5;
        // Estimate the value halfway back from the new sample at
        // each termination with (3 new + 6 current - previous) / 8.
        // Solve for the new value including the resistive feedback.
        let end = |r: f32| {
            let gain = 1. / (1. + 0.375 * step * r);
            [
                (1. - 0.75 * step * r) * gain,
                step * gain,
                0.125 * step * r * gain,
            ]
        };
        Self {
            current: [0.; CELLS],
            voltage: [0.; CELLS + 1],
            step,
            spread: step * step * step / 12.,
            coil: [(1. - d) / (1. + d), step / (1. + d)],
            source: end(1. + loss),
            source_prev: 0.,
            load: end(1.),
            load_prev: 0.,
        }
    }
    fn clear(&mut self) {
        self.current.fill(0.);
        self.voltage.fill(0.);
        self.source_prev = 0.;
        self.load_prev = 0.;
    }
    fn excite(&mut self, x: f32) {
        let i = &mut self.current;
        let v = &mut self.voltage;
        let previous = i[0];
        i[0] = self.source[0] * i[0]
            + self.source[1] * (2. * x - v[1])
            + self.source[2] * self.source_prev;
        // Read the sending end after the source resistance.
        v[0] = 2. * x - (0.375 * i[0] + 0.75 * previous - 0.125 * self.source_prev);
        self.source_prev = previous;
        for j in 1..CELLS {
            i[j] = self.coil[0] * i[j] + self.coil[1] * (v[j] - v[j + 1]);
        }
    }
    fn advance(&mut self) {
        let i = &self.current;
        let v = &mut self.voltage;
        // In a staggered update sin(w/2) replaces w/2. Add a small
        // second difference of neighbouring charging currents to
        // cancel the leading error in the squared frequency. The
        // outer two cells have only one interior neighbour each.
        let t = self.spread;
        let center = self.step - 2. * t;
        v[1] += center * (i[0] - i[1]) + t * (i[1] - i[2]);
        let a = self.step - 3. * t;
        for j in 2..CELLS - 1 {
            v[j] += a * (i[j - 1] - i[j]) + t * (i[j - 2] - i[j + 1]);
        }
        let k = CELLS - 1;
        v[k] += center * (i[k - 1] - i[k]) + t * (i[k - 2] - i[k - 1]);
        let old = v[CELLS];
        v[CELLS] = self.load[0] * old + self.load[1] * i[CELLS - 1] + self.load[2] * self.load_prev;
        self.load_prev = old;
    }
    fn tap(&self, plate: usize, depth: usize) -> f32 {
        let step = PLATES / 2 - (PLATES / 2).abs_diff(plate % PLATES);
        // V1 and V2 use about a third and half the V3 line respectively.
        const DENOM: usize = 6 * (PLATES / 2);
        let fraction = step * CELLS * [2, 3, 6][depth];
        let section = fraction / DENOM;
        let t = (fraction % DENOM) as f32 / DENOM as f32;
        let a = self.voltage[section];
        a + t * (self.voltage[(section + 1).min(CELLS)] - a)
    }
    fn read(&self, turns: f32, mix: Mix, dry: f32) -> f32 {
        let plate = PLATES as f32 * turns;
        let center = (plate + 0.5) as usize;
        let offset = plate - center as f32;
        // Area of overlap with the nearest three stators. Round the
        // edges of a linear sweep over a fraction of a plate. The
        // weights always sum to one, even at the two reversals.
        const WIDTH: f32 = 0.5;
        let edge = (0.5 * WIDTH - offset.abs()).max(0.);
        let shared = edge * edge / (2. * WIDTH);
        let left = shared + (-offset).max(0.);
        let right = shared + offset.max(0.);
        let mut out = mix[3] * dry;
        for (depth, weight) in mix[..3].iter().copied().enumerate() {
            if weight != 0. {
                let a = self.tap(center + PLATES - 1, depth);
                let b = self.tap(center, depth);
                let c = self.tap(center + 1, depth);
                out += weight * (b + left * (a - b) + right * (c - b));
            }
        }
        out
    }
}

type Mix = [f32; 4];
fn balance(mode: u8) -> Mix {
    let mut mix = [0.; 4];
    let chorus = mode >= 3;
    mix[mode as usize % 3] = if chorus { 0.63 } else { 1. };
    if chorus {
        mix[3] = 0.63;
    }
    mix
}

pub(super) struct Scanner {
    line: Line,
    history: [f32; 4],
    extra: usize,
    weights: [[f32; 5]; 2],
    turns: f64,
    increment: f64,
    tail: usize,
    drain: usize,
    mix: Mix,
    from: Mix,
    target: Mix,
    left: usize,
    travel: usize,
}
impl Scanner {
    pub fn new(rate: f32, mode: u8) -> Self {
        let mix = balance(mode);
        // Advance the LC line at least 88.2 kHz. This keeps the highest
        // pickup in tune with the dry path even on a 32 kHz device.
        let steps = (88_200. / rate).ceil().clamp(1., 3.) as usize;
        Self {
            line: Line::new(rate * steps as f32),
            extra: steps - 1,
            // Causal fractional delays for the intermediate steps.
            // Least squares over the wheel band with DC fixed at unity.
            // Limit out-of-band gain to keep the contact click in check.
            weights: match steps {
                2 => [
                    [0.3261834, 0.9354234, -0.3600333, 0.1150267, -0.0166002],
                    [0.; 5],
                ],
                3 => [
                    [0.1799825, 1.0599953, -0.3436409, 0.1306477, -0.0269846],
                    [0.5039285, 0.773349, -0.4183946, 0.1822627, -0.0411456],
                ],
                _ => [[0.; 5]; 2],
            },
            history: [0.; 4],
            turns: 0.,
            increment: f64::from(SCANNER_HZ) / f64::from(rate),
            tail: 0,
            drain: (0.08 * rate) as usize,
            mix,
            from: mix,
            target: mix,
            left: 0,
            travel: (0.014 * rate) as usize,
        }
    }
    pub fn position(&self) -> f32 {
        self.turns as f32
    }
    pub fn clear(&mut self) {
        self.line.clear();
        self.history.fill(0.);
        self.tail = 0;
        self.mix = self.target;
        self.left = 0;
    }
    pub fn select(&mut self, mode: u8) {
        let target = balance(mode);
        if self.target == target {
            return;
        }
        self.from = self.mix;
        self.target = target;
        if self.tail == 0 {
            self.mix = target;
            self.left = 0;
        } else {
            self.left = self.travel;
        }
    }
    pub fn sample(&mut self, input: f32, speed: f32) -> f32 {
        self.turns += self.increment * f64::from(speed);
        if self.turns >= 1. {
            self.turns -= 1.;
        }
        // Let the damped network ring down before suspending it. Only
        // the spindle keeps turning when both keyboards bypass the line.
        if input != 0. {
            self.tail = self.drain;
        } else if self.tail == 0 {
            return 0.;
        } else {
            self.tail -= 1;
            if self.tail == 0 {
                self.clear();
                return 0.;
            }
        }
        // Keep the stored energy when switching taps under a held note.
        // Reversing mid-switch starts from the current mix.
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.mix = self.target;
            } else {
                let t = 1. - self.left as f32 / self.travel as f32;
                let s = t * t * (3. - 2. * t);
                self.mix =
                    std::array::from_fn(|k| self.from[k] + s * (self.target[k] - self.from[k]));
            }
        }
        // Fill only the internal steps. The last step always receives
        // the original sample, with no lookahead or added latency.
        for weights in &self.weights[..self.extra] {
            let mut mid = weights[0] * input;
            for (w, x) in weights[1..].iter().zip(self.history) {
                mid += w * x;
            }
            self.line.excite(mid);
            self.line.advance();
        }
        self.history.rotate_right(1);
        self.history[0] = input;
        self.line.excite(input);
        let out = self.line.read(self.position(), self.mix, input);
        self.line.advance();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn tone(i: usize, rate: usize, hz: f64) -> f32 {
        (TAU * i as f64 * hz / rate as f64).sin() as f32
    }

    #[test]
    fn high_notes_follow_the_ladder_in_level_and_phase() {
        // Continuous-time references at the far turnaround, one per
        // depth. Start with 1 V and 1 A at the matched load. Walk 33
        // sections backwards, adding jwC V to the current and
        // (R + jwL) I to the voltage, then normalize by (V + I)/2
        // at the source. The centre plate has 7/8 of the overlap.
        let checks = [
            (0, 5593., (0.83554, -0.83714)),
            (1, 2793., (-0.75086, 0.07795)),
            (2, 5925., (0.86578, 0.08912)),
        ];
        for rate in [32000, 44100, 48000, 88200, 96000, 192000] {
            for (mode, hz, (real, imag)) in checks {
                let mut scan = Scanner::new(rate as f32, mode);
                scan.turns = 0.5;
                let (mut x, mut y) = (0., 0.);
                for i in 0..rate / 12 {
                    let r = scan.sample(if i == 0 { 1. } else { 0. }, 0.);
                    let (s, c) = (TAU * hz * i as f64 / rate as f64).sin_cos();
                    x += f64::from(r) * c;
                    y -= f64::from(r) * s;
                }
                let error = (x - real).hypot(y - imag);
                assert!(error < 0.023, "V{} at {rate} Hz: {error}", mode + 1);
            }
        }
    }

    #[test]
    fn the_three_vibrato_depths_raise_and_lower_a_held_pitch() {
        // Measure the actual audio period away from both turnarounds.
        for rate in [32000, 44100, 48000, 96000, 192000] {
            for (mode, depth) in [0.005, 0.0075, 0.015].into_iter().enumerate() {
                let mut scan = Scanner::new(rate as f32, mode as u8);
                let mut prev = 0.;
                let mut last = 0.;
                let mut excursions = [vec![], vec![]];
                for i in 0..rate / 2 {
                    let y = scan.sample(tone(i, rate, 440.), 1.);
                    if prev < 0. && y >= 0. {
                        let t = (i as f64 - f64::from(y / (y - prev))) / rate as f64;
                        let position = scan.position();
                        if (0.10..0.40).contains(&position) || (0.60..0.90).contains(&position) {
                            let pitch = 1. / (t - last);
                            excursions[usize::from(position > 0.5)].push(pitch / 440. - 1.);
                        }
                        last = t;
                    }
                    prev = y;
                }
                for (values, goal) in excursions.iter_mut().zip([-depth, depth]) {
                    values.sort_by(f64::total_cmp);
                    let median = values[values.len() / 2];
                    assert!(
                        (median - goal).abs() < 0.0006,
                        "V{} at {rate}: {median}",
                        mode + 1
                    );
                }
                assert!((scan.position() - (412f32 / 120.).fract()).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_moving_chorus_path_does_not_null_the_middle_octaves() {
        // A fixed 0.48 ms offset used to put a deep notch near B5 in C1.
        for mode in 3..6 {
            for hz in [130.77, 261.54, 440., 987.43, 1046.15, 1760., 2092.31] {
                let mut scan = Scanner::new(48000., mode);
                let mut energy = 0.;
                for i in 0..21000 {
                    let y = scan.sample(tone(i, 48000, hz), 1.);
                    energy += f64::from(y).powi(2);
                }
                let gain = 10. * (energy / 10500.).log10();
                assert!(
                    (-3.5..3.).contains(&gain),
                    "mode {mode} at {hz} Hz: {gain} dB"
                );
            }
        }
    }

    #[test]
    fn changing_the_switch_during_another_change_keeps_the_line_live() {
        let mut scan = Scanner::new(48000., 2);
        let mut prev = 0.;
        for i in 0..24000 {
            if i % 521 == 0 {
                scan.select(((i / 521) * 5 % 6) as u8);
            }
            let y = scan.sample(tone(i, 48000, 110.), 1.);
            assert!((y - prev).abs() < 0.035);
            prev = y;
        }
        for _ in 0..4800 {
            scan.sample(0., 1.);
        }
        assert_eq!(scan.sample(0., 1.), 0.);
        assert_eq!(scan.line.current, [0.; CELLS]);
        let stopped = scan.position();
        scan.clear();
        scan.sample(0., 0.);
        assert_eq!(scan.position(), stopped);
    }
}
