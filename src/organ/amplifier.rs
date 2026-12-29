//! The console voltage amplifier, swell network, balanced line driver
//! and output transformer, followed by the Leslie power stage. As the
//! pedal closes, the bass falls less than the upper harmonics.
use super::{
    filter::{DoubleRate, Pole, Resonator},
    Panel, EXPRESSION, QUIET,
};

fn balance(panel: Panel) -> [f64; 2] {
    let pedal = f64::from(panel[EXPRESSION]) / 127.;
    // Approximate the changing capacitance and its fixed load. Heel down
    // leaves a finite signal and the Soft tablet cuts about 6 dB.
    let area = pedal * (0.03 + 0.97 * pedal);
    let divided = 1.16 * area / (1. + 0.16 * area);
    let level = (0.029 + 0.971 * divided) * if panel[QUIET] != 0 { 0.5 } else { 1. };
    // Share the same vane position between the treble and bass paths.
    // A linear bass trim alone could drop the first few pedal steps.
    let compensation = 0.97 * (1. - area) / (1. + 3. * area);
    [level, level * compensation]
}

struct Swell {
    bass: Pole,
    target: [f64; 2],
    linkage: [f64; 2],
    position: [f64; 2],
    follow: f64,
}

impl Swell {
    fn new(rate: f32, panel: Panel) -> Self {
        let target = balance(panel);
        Self {
            bass: Pole::new(rate, 260.),
            target,
            linkage: target,
            position: target,
            follow: 1. - (-1. / (f64::from(rate) * 0.0024)).exp(),
        }
    }
    fn clear(&mut self) {
        self.bass.clear();
        self.linkage = self.target;
        self.position = self.target;
    }
    fn settled(&self) -> bool {
        self.position == self.target && self.linkage == self.target
    }
    fn sample(&mut self, x: f32) -> f32 {
        // Two real poles. New CC11 values can arrive mid-travel without
        // restarting a ramp or stepping the tone network.
        if !self.settled() {
            for i in 0..2 {
                let goal = self.target[i];
                self.linkage[i] += self.follow * (goal - self.linkage[i]);
                self.position[i] += self.follow * (self.linkage[i] - self.position[i]);
                if (self.position[i] - goal).abs() < 1e-8 && (self.linkage[i] - goal).abs() < 1e-8 {
                    self.position[i] = goal;
                    self.linkage[i] = goal;
                }
            }
        }
        let [level, boost] = self.position;
        (level as f32) * x + (boost as f32) * self.bass.low(x)
    }
}

// The treble network combines a gentle roll-off through the tonewheel range
// with a transmission zero just above Nyquist when decimating.
struct Treble {
    shunt: Pole,
    section: Resonator,
    feed: f32,
}
impl Treble {
    fn new(rate: f32) -> Self {
        let warp = |hz: f32| (std::f32::consts::PI * hz / rate).tan();
        // Match the 8.7 kHz roll-off at the highest generator frequency,
        // compensating the resonance for the internal sample rate.
        const CORNER: f32 = 9150.;
        const WHEEL: f32 = 5925.;
        // At double rate the playback limit is one quarter of this rate.
        let zero = (rate * 0.252).min(24000.);
        let feed = (warp(CORNER) / warp(zero)).powi(2);
        let t = (warp(WHEEL) / warp(CORNER)).powi(2);
        let target = (1. + (WHEEL / 8700.).powi(2)) / (1. + t);
        let damping = ((target * (1. - t * feed).powi(2) - (1. - t).powi(2)) / t).sqrt();
        Self {
            shunt: Pole::new(rate, CORNER),
            section: Resonator::new(rate, CORNER, damping),
            feed,
        }
    }
    fn clear(&mut self) {
        self.section.clear();
        self.shunt.clear();
    }
    fn low(&mut self, x: f32) -> f32 {
        let [lo, _, hi] = self.section.split(x);
        self.shunt.low(lo + hi * self.feed)
    }
}

// The first voltage stage sees the full bus before the swell pedal. A
// small bias gives its positive and negative excursions different slopes.
// The balanced line driver compresses both halves together.
struct Console {
    swell: Swell,
    bias: f32,
    coupling: f32,
    flux: f32,
    top: Treble,
}

const INPUT: f32 = 0.0934;
const BIAS: f32 = -0.055;
const DRIVE: f32 = 0.36;
const OUTPUT: f32 = 0.68;

fn tube(x: f32) -> f32 {
    x / (1. + x * x).sqrt()
}

impl Console {
    fn new(rate: f32, panel: Panel) -> Self {
        Self {
            swell: Swell::new(rate, panel),
            bias: tube(BIAS),
            coupling: (std::f32::consts::PI * 23. / rate).tan(),
            flux: 0.,
            top: Treble::new(rate),
        }
    }
    // Solve the transformer's magnetizing branch in flux coordinates.
    // One Newton correction from the linear solution is enough at this
    // bandwidth and the bounded voltage from the push-pull driver.
    fn transformer(&mut self, x: f32) -> f32 {
        const CORE: f32 = 0.9;
        let g = self.coupling;
        let target = self.flux + g * x;
        let b = target / (1. + g);
        let k = g * CORE * b * b;
        let b = (target + 2. * k * b) / (1. + g + 3. * k);
        self.flux = 2. * b - self.flux;
        if self.flux.abs() < 1e-7 && x.abs() < 1e-7 {
            self.flux = 0.;
        }
        x - b * (1. + CORE * b * b)
    }
    fn process(&mut self, bus: f32) -> f32 {
        let v = (tube(INPUT * DRIVE * bus + BIAS) - self.bias) / DRIVE;
        let x = self.swell.sample(v);
        let driver = tube(OUTPUT * x) / OUTPUT;
        let y = self.transformer(driver);
        self.top.low(y)
    }
}

// The balanced Leslie feed goes to a push-pull pair of 6550s.
// Approximate the pair with an odd transfer. Local feedback keeps the
// small-signal gain nearly constant and the supply limits the large signal.
// The reservoir follows delivered power, so sustained chords compress
// a little more than the attack. Headroom and recovery are estimates.
struct Power {
    drop: f32,
    follow: f32,
    winding: Treble,
}
impl Power {
    fn new(rate: f32) -> Self {
        Self {
            drop: 0.,
            follow: 1. - (-1. / (rate * 0.055)).exp(),
            winding: Treble::new(rate),
        }
    }
    fn clear(&mut self) {
        self.drop = 0.;
        self.winding.clear();
    }
    fn load(&mut self, voltage: f32) {
        self.drop += self.follow * (0.325 * voltage * voltage - self.drop);
        if self.drop < 1e-10 {
            self.drop = 0.;
        }
    }
    fn process(&mut self, line: f32) -> f32 {
        let input = 1.35 * line;
        let drive = (1. + self.drop) * input / 1.25;
        let s = drive * drive;
        let output = input * ((1. + s) / (1. + s * (1.4 + s))).sqrt();
        let voltage = (1. - 0.55 * self.drop) * output;
        self.load(voltage);
        self.winding.low(voltage)
    }
}

// Both outputs use the same console voltage. Upsample the buses once,
// then low-pass and decimate the line and cabinet feeds independently.
pub(super) struct Amplifier {
    power: Power,
    circuit: Console,
    double: Option<DoubleRate>,
    tail: u32,
    settle: u32,
}
impl Amplifier {
    pub fn new(rate: f32, panel: Panel) -> Self {
        let oversample = rate < 64000.;
        let internal = if oversample { 2. * rate } else { rate };
        Self {
            circuit: Console::new(internal, panel),
            power: Power::new(internal),
            double: oversample.then(DoubleRate::default),
            tail: 0,
            settle: (0.15 * rate) as u32,
        }
    }
    pub fn configure(&mut self, panel: Panel) {
        self.circuit.swell.target = balance(panel);
    }
    pub fn clear(&mut self) {
        self.tail = 0;
        self.power.clear();
        self.circuit.swell.clear();
        self.circuit.top.clear();
        self.circuit.flux = 0.;
        if let Some(d) = &mut self.double {
            *d = DoubleRate::default();
        }
    }
    /// Return the balanced console line and the voltage at the Leslie crossover.
    pub fn sample(&mut self, x: f32, supply: f32) -> [f32; 2] {
        // After 150 ms of exact silence even the 23 Hz transformer has
        // drained. Keep tracking expression during rests between phrases.
        if x != 0. {
            self.tail = self.settle;
        } else if self.tail != 0 {
            self.tail -= 1;
        } else if self.circuit.swell.settled() {
            // Power supply recovery outlasts the audio tail.
            self.power.load(0.);
            if self.double.is_some() {
                self.power.load(0.);
            }
            return [0.; 2];
        }
        let mut stage = |bus| {
            let line = supply * self.circuit.process(bus);
            [line, self.power.process(line)]
        };
        if let Some(d) = &mut self.double {
            d.process(x, stage)
        } else {
            stage(x)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::Organ;

    // Evaluate individual Fourier coefficients on a whole number of cycles.
    // The drive level is in peak voltages of one fully drawn bus.
    fn harmonics(rate: usize, hz: usize, level: f32, pedal: u8) -> [f64; 5] {
        let mut p = Panel::dry();
        p.set(EXPRESSION, pedal);
        let mut amp = Amplifier::new(rate as f32, p);
        let count = rate / 10;
        let mut bins = [[0.; 2]; 5];
        for i in 0..2 * count {
            let phase = std::f64::consts::TAU * (i * hz) as f64 / rate as f64;
            let y = f64::from(amp.sample(level * phase.sin() as f32, 1.)[0]);
            if i >= count {
                for (n, v) in bins.iter_mut().enumerate() {
                    let (s, c) = (phase * (n + 1) as f64).sin_cos();
                    v[0] += y * s;
                    v[1] += y * c;
                }
            }
        }
        bins.map(|[s, c]| 2. * s.hypot(c) / count as f64)
    }

    #[test]
    fn bias_adds_even_harmonics_and_the_line_driver_responds_to_swell() {
        let quiet = harmonics(48000, 1000, 1., 127);
        let full = harmonics(48000, 1000, 7., 127);
        let backed_off = harmonics(48000, 1000, 7., 64);
        assert!(quiet[1] > quiet[2] && quiet[1] < quiet[0] * 0.003);
        assert!(full[0] < 7. * quiet[0] && full[0] > 6. * quiet[0]);
        assert!(full[2] > 2. * full[1]);
        assert!(backed_off[2] / backed_off[0] < 0.5 * full[2] / full[0]);
    }

    #[test]
    fn the_top_octave_survives_without_folding_overdriven_harmonics_into_the_signal() {
        for rate in [32000, 44100, 48000, 64000, 96000, 192000] {
            let top = harmonics(rate, 5920, 1., 127);
            let mid = harmonics(rate, 1000, 1., 127);
            assert!((0.80..0.85).contains(&(top[0] / mid[0])));
        }
        // The third and fifth harmonics cross Nyquist in these cases.
        for (rate, hz, harmonic) in [(32000, 5340, 3), (44100, 4440, 5), (48000, 4830, 5)] {
            let h = harmonics(rate, hz, 15., 127);
            assert!(h[harmonic - 1] < 0.001 * h[0], "{rate} Hz: {h:?}");
        }
    }

    #[test]
    fn the_leslie_supply_recovers_during_a_rest_on_both_render_paths() {
        let mut p = Panel::dry();
        p.set(EXPRESSION, 127);
        for rate in [32000, 44100, 48000, 64000, 96000, 192000] {
            let mut amp = Amplifier::new(rate as f32, p);
            let sine = |i: usize| (std::f32::consts::TAU * 250. * i as f32 / rate as f32).sin();
            for i in 0..rate / 2 {
                amp.sample(14. * sine(i), 1.);
            }
            let loaded = amp.power.drop;
            assert!((0.10..0.19).contains(&loaded));
            for _ in 0..rate / 5 {
                amp.sample(0., 1.);
            }
            // The audio has stopped. The reservoir is still charging.
            assert_eq!(amp.tail, 0);
            let remaining = amp.power.drop / loaded;
            assert!(
                (0.024..0.031).contains(&remaining),
                "{rate} Hz: {remaining}"
            );
            let mut cold = Amplifier::new(rate as f32, p);
            let mut warm_output = 0.;
            let mut cold_output = 0.;
            for i in 0..rate / 100 {
                let [line, driven] = amp.sample(sine(i), 1.);
                let [reference, fresh] = cold.sample(sine(i), 1.);
                assert_eq!(line, reference);
                warm_output += driven * driven;
                cold_output += fresh * fresh;
            }
            assert!(warm_output < cold_output && warm_output > 0.99 * cold_output);
            amp.clear();
            assert_eq!(amp.power.drop, 0.);
            assert_eq!(amp.sample(0., 1.), [0.; 2]);
        }
    }

    #[test]
    fn every_pedal_step_increases_both_bass_and_treble() {
        let mut p = Panel::dry();
        let mut last = [0.; 2];
        for cc in 0..=127 {
            p.set(EXPRESSION, cc);
            let [high, lift] = balance(p);
            let bass = high + lift;
            assert!(high > last[0] && bass > last[1]);
            if cc == 0 {
                assert!((0.025..0.04).contains(&high));
                assert!(bass > 1.7 * high);
            }
            last = [high, bass];
        }
        assert_eq!(last, [1., 1.]);
        p.set(QUIET, 1);
        assert_eq!(balance(p), [0.5, 0.]);
    }

    #[test]
    fn swell_does_not_jump_or_stall_when_pedal_messages_overlap() {
        let mut p = Panel::dry();
        p.set(EXPRESSION, 0);
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut s = Swell::new(rate as f32, p);
            for _ in 0..rate / 50 {
                s.sample(1.);
            }
            let mut last = s.sample(1.);
            for cc in [127, 0, 85, 17, 127] {
                p.set(EXPRESSION, cc);
                s.target = balance(p);
                for _ in 0..rate / 400 {
                    let value = s.sample(1.);
                    assert!((value - last).abs() < 0.006);
                    last = value;
                }
            }
            for _ in 0..rate / 100 {
                s.sample(1.);
            }
            assert!(s.sample(1.) > 0.95);
            p.set(EXPRESSION, 0);
        }
    }

    #[test]
    fn the_pedal_moves_during_a_rest_without_restarting_the_amplifier() {
        let mut panel = Panel::dry();
        panel.set(EXPRESSION, 0);
        let mut resting = Amplifier::new(48000., panel);
        for _ in 0..4800 {
            resting.sample(13., 1.);
        }
        for _ in 0..9600 {
            resting.sample(0., 1.);
        }
        assert_eq!(resting.tail, 0);
        panel.set(EXPRESSION, 127);
        resting.configure(panel);
        for _ in 0..4800 {
            assert_eq!(resting.sample(0., 1.), [0.; 2]);
        }
        let mut fresh = Amplifier::new(48000., panel);
        for x in [1., -3., 1., 2., 0.] {
            assert_eq!(resting.sample(x, 1.)[0], fresh.sample(x, 1.)[0]);
        }
    }

    #[test]
    fn the_first_key_starts_with_the_selected_gain() {
        let mut p = Panel::dry();
        p.set(9, 0);
        p.set(10, 0);
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut first = Organ::with_panel(rate as f64, p);
            let mut later = Organ::with_panel(rate as f64, p);
            // A3 and both its neighbouring leads run on the 27.5 Hz
            // shaft. Eleven turns restore all three phases together.
            for _ in 0..rate * 2 / 5 {
                later.sample();
            }
            for o in [&mut first, &mut later] {
                o.note(0, 57, true);
            }
            for _ in 0..rate / 40 {
                let delta = first.sample()[0] - later.sample()[0];
                assert!(delta.abs() < 1e-5, "{rate} Hz: {delta}");
            }
        }
    }
}
