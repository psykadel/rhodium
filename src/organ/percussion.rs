//! The B-3 borrows a harmonic bus and the upper 1′ keying contacts.
//! There is one timing capacitor for the whole manual. A second finger
//! adds its voltage to whatever remains of the first finger's attack.
use super::{
    filter::{Pole, Shunt},
    Panel, FAST_DECAY, SOFT,
};

pub(super) struct Percussion {
    charge: f64,
    decay: [f64; 2],
    recovery: f64,
    inhibited: bool,
    gain: f32,
    attack: f32,
    coupling: Pole,
    transformer: Shunt,
    lag: f32,
    memory: f32,
}
impl Percussion {
    pub fn new(rate: f32) -> Self {
        const CORNER: f32 = 5800.;
        let dt = 1. / f64::from(rate);
        // The percussion signal rejoins the same drawbar, so its phase
        // relative to that wire matters. Restore the fractional delay
        // lost in sampling the shunt. At low frequency the correction
        // is 0.5 - 0.09 - k/12 samples. Fit the quadratic term over
        // the last octave of the generator.
        let k = std::f32::consts::TAU * CORNER / rate;
        let delay = 0.41 - k / 12. - k * k / 72.;
        Self {
            charge: 1.,
            // Model "inaudible" as −60 dB. Fast also increases the
            // initial voltage by half (service manual §5-47 to §5-52).
            decay: [4., 1.].map(|s| (-1000f64.ln() * dt / s).exp()),
            // Short gaps partly restore the accent. The recharge and
            // switching time constants are estimates, as are the gains.
            recovery: 1. - (-dt / 0.022).exp(),
            inhibited: false,
            gain: 0.,
            attack: (1. - (-dt / 0.00068).exp()) as f32,
            // Estimated coupling and transformer bandwidth. The bass
            // contacts give a lighter accent than the middle register.
            coupling: Pole::new(rate, 200.),
            transformer: Shunt::new(rate, CORNER),
            lag: (1. - delay) / (1. + delay),
            memory: 0.,
        }
    }
    pub fn clear(&mut self) {
        self.charge = 1.;
        self.inhibited = false;
        self.gain = 0.;
        self.coupling.clear();
        self.transformer.clear();
        self.memory = 0.;
    }
    /// Engaging upper B or turning percussion on over a held chord
    /// must not fire a fresh attack.
    pub fn inhibit(&mut self) {
        self.inhibited = true;
    }
    pub fn level(&self, active: bool) -> f32 {
        if active && !self.inhibited {
            self.charge as f32
        } else {
            0.
        }
    }
    pub fn sample(&mut self, bus: f32, panel: &Panel, trigger: bool, held: bool) -> f32 {
        let enabled = panel.percussion();
        let rest = !trigger && !held;
        if rest {
            self.inhibited = false;
        }
        let target = if enabled && trigger && !self.inhibited {
            let fast = panel[FAST_DECAY] as usize;
            let gain = [2., 3.][fast] * if panel[SOFT] != 0 { 0.5 } else { 1. };
            let v = self.charge as f32 * gain;
            self.charge *= self.decay[fast];
            if self.charge < 1e-8 {
                self.charge = 0.;
            }
            v
        } else {
            if (!enabled || rest) && self.charge < 1. {
                self.charge += self.recovery * (1. - self.charge);
                if self.charge > 0.99999 {
                    self.charge = 1.;
                }
            }
            0.
        };
        self.gain += self.attack * (target - self.gain);
        if self.gain < 1e-9 {
            self.gain = 0.;
        }
        let x = self.transformer.low(self.gain * self.coupling.high(bus));
        // First-order all-pass. Leave the amplitude and decay alone.
        let out = self.memory + self.lag * x;
        self.memory = x - self.lag * out;
        if self.memory.abs() < 1e-14 {
            self.memory = 0.;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_tracks_the_same_drawbar_through_the_top_octave() {
        let p = Panel::lush();
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut shunt = Shunt::new(rate as f32, 7400.);
            let mut accent = Percussion::new(rate as f32);
            // Hold the envelope at unity to isolate the transformer.
            accent.gain = 1.;
            accent.attack = 0.;
            let mut response = Vec::new();
            for frame in 0..rate / 40 {
                let dry = shunt.low(if frame == 0 { 1. } else { 0. });
                assert!(dry >= 0.);
                let wet = accent.sample(dry, &p, true, true);
                response.push([dry, wet]);
            }
            for hz in [120_f64, 440., 1600., 3150., 4200., 5100., 5925.] {
                let transfer = |bus: usize| {
                    let mut re = 0.;
                    let mut im = 0.;
                    for (i, sample) in response.iter().enumerate() {
                        let angle = std::f64::consts::TAU * i as f64 * hz / rate as f64;
                        re += f64::from(sample[bus]) * angle.cos();
                        im -= f64::from(sample[bus]) * angle.sin();
                    }
                    (re.hypot(im), im.atan2(re))
                };
                let (a, t) = transfer(0);
                let (b, u) = transfer(1);
                let bass = 200. / hz;
                let treble = hz / 5800.;
                let bus_error = a * 1_f64.hypot(hz / 7400.);
                let accent_error = b / a * 1_f64.hypot(bass) * 1_f64.hypot(treble);
                let phase = u - t - (bass.atan() - treble.atan());
                for error in [bus_error, accent_error] {
                    assert!(
                        (20. * error.log10()).abs() < 0.015,
                        "{rate} Hz, {hz} Hz: {error}"
                    );
                }
                assert!(
                    phase.to_degrees().abs() < 0.5,
                    "{rate} Hz, {hz} Hz: {phase}"
                );
            }
        }
    }

    #[test]
    fn fast_raises_the_attack_and_slow_takes_four_times_as_long() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let mut peaks = [0.; 4];
            for (i, gain) in peaks.iter_mut().enumerate() {
                let mut p = Panel::lush();
                p.set(FAST_DECAY, (i / 2) as u8);
                p.set(SOFT, (i % 2) as u8);
                let mut circuit = Percussion::new(rate as f32);
                // Finger travelling, but the 1′ contact is still open.
                for _ in 0..rate / 400 {
                    assert_eq!(circuit.sample(1., &p, false, true), 0.);
                }
                assert_eq!(circuit.level(true), 1.);
                for j in 0..rate * if i < 2 { 4 } else { 1 } {
                    circuit.sample(0., &p, true, true);
                    if j < rate / 100 {
                        *gain = circuit.gain.max(*gain);
                    }
                }
                assert!((circuit.level(true) - 0.001).abs() < 1e-6);
            }
            assert!((peaks[2] / peaks[0] - 1.5).abs() < 0.04);
            for pair in peaks.as_chunks::<2>().0 {
                assert!((pair[1] / pair[0] - 0.5).abs() < 0.001);
            }
        }
    }

    #[test]
    fn a_tiny_gap_replenishes_only_part_of_the_charge() {
        let p = Panel::lush();
        let mut c = Percussion::new(48000.);
        for _ in 0..24000 {
            c.sample(0., &p, true, true);
        }
        // Lifting the last finger has not opened the spring yet.
        let before = c.level(true);
        for _ in 0..48 {
            c.sample(0., &p, true, false);
        }
        assert!(c.level(true) <= before);
        for _ in 0..960 {
            c.sample(0., &p, false, false);
        }
        assert!((0.5..0.75).contains(&c.level(true)));
        for _ in 0..4800 {
            c.sample(0., &p, false, false);
        }
        assert!(c.level(true) > 0.99);
        c.inhibit();
        for _ in 0..480 {
            assert_eq!(c.sample(1., &p, true, true), 0.);
            assert_eq!(c.level(true), 0.);
        }
        c.clear();
        assert_eq!(c.level(true), 1.);
    }
}
