//! Stereo processing for the Stage output jack and grand piano.

/// Preamp, modulation, delay and reverb in thousandths of dial travel.
pub type Levels = [u16; 4];

pub const DRY: Levels = [0; 4];
pub const LUSH: Levels = [560, 680, 360, 480];

mod preamp;
mod space;
mod vibe;
use preamp::Preamp;
pub(crate) use space::BrassRoom;
pub use space::{Ambience, Room};
use space::{Echo, Reverb};
use vibe::Vibe;

/// Host-rate stereo return. All storage is acquired before the first callback.
pub struct Studio {
    amp: Preamp,
    vibe: Vibe,
    echo: Echo,
    reverb: Reverb,
    power: f64,
    follow: f64,
    frame: u64,
    levels: Levels,
    actual: [f64; 4],
    target: [f64; 4],
    delta: [f64; 4],
    wet: f64,
    wet_step: f64,
    ramp: usize,
    position: usize,
    idle: bool,
    silent: usize,
    tail: usize,
}

impl Studio {
    pub fn new(rate: f64, levels: Levels) -> Self {
        assert!((32000.0..=192000.0).contains(&rate));
        let levels = levels.map(|v| v.min(1000));
        let target = levels.map(|v| f64::from(v) * 0.001);
        Self {
            amp: Preamp::new(rate),
            vibe: Vibe::new(rate),
            echo: Echo::new(rate),
            reverb: Reverb::new(rate),
            power: 0.,
            follow: 1. - (-1. / (rate * 0.032)).exp(),
            frame: 0,
            levels,
            actual: target,
            target,
            delta: [0.; 4],
            wet: f64::from(levels != DRY),
            wet_step: 0.,
            ramp: (rate * 0.024).round() as usize,
            position: 0,
            idle: true,
            silent: 0,
            tail: (rate * 12.) as usize,
        }
    }

    /// Change all four controls together at the next audio sample.
    pub fn set(&mut self, values: Levels) {
        let next = values.map(|v| v.min(1000));
        if next == self.levels {
            return;
        }
        // Crossfade at the jack when enabling or bypassing the rack.
        // Sweeping four controls to zero would bend a sustained chord
        // and change the delay feedback on the way out.
        self.levels = next;
        self.target = if next == DRY {
            self.actual
        } else {
            next.map(|v| f64::from(v) * 0.001)
        };
        if self.wet == 0. {
            self.actual = self.target;
        }
        self.delta = std::array::from_fn(|i| (self.target[i] - self.actual[i]) / self.ramp as f64);
        self.wet_step = (f64::from(next != DRY) - self.wet) / self.ramp as f64;
        self.position = self.ramp;
    }
    /// Invalidate all stored audio immediately on a MIDI reset or device change.
    pub fn reset(&mut self) {
        self.amp.reset();
        self.vibe.reset();
        self.echo.clear();
        self.reverb.clear();
        self.power = 0.;
        self.actual = self.target;
        self.wet = f64::from(self.levels != DRY);
        self.position = 0;
        self.idle = true;
        self.silent = 0;
    }

    #[inline]
    pub fn process(&mut self, sample: f32) -> [f32; 2] {
        self.frame = self.frame.wrapping_add(1);
        if !sample.is_finite() {
            self.reset();
            return [0.; 2];
        }
        if self.position != 0 {
            self.position -= 1;
            if self.position == 0 {
                if self.actual[1] > 0. && self.target[1] == 0. {
                    self.vibe.reset();
                }
                if self.actual[2] > 0. && self.target[2] == 0. {
                    self.echo.clear();
                }
                if self.actual[3] > 0. && self.target[3] == 0. {
                    self.reverb.clear();
                }
                self.actual = self.target;
                self.wet = f64::from(self.levels != DRY);
            } else {
                self.wet += self.wet_step;
                for i in 0..4 {
                    self.actual[i] += self.delta[i];
                }
            }
        }
        if self.position == 0 && self.levels == DRY {
            if !self.idle {
                self.reset();
            }
            return [sample, sample];
        }
        if sample == 0. {
            self.silent = self.silent.saturating_add(1);
            if self.idle {
                return [0.; 2];
            }
            if self.silent > self.tail {
                self.reset();
                return [0.; 2];
            }
        } else {
            self.silent = 0;
            self.idle = false;
        }

        let [amp, modulation, delay, room] = self.actual;
        let mono = self.amp.process(sample as f64, amp);
        let mut y = if modulation > 0. {
            self.vibe.process(mono, modulation, self.frame)
        } else {
            [mono; 2]
        };
        // Also open the sends smoothly. A step entering an empty delay
        // line would click on its first return, long after the crossfade.
        let wet = self.wet * self.wet * (3. - 2. * self.wet);
        // Ease the stereo returns back under a strong chord. Link both ears
        // to the pre-delay power so the stereo image stays put. The jack,
        // the attack and the feedback decay never pass through this gain.
        let power = 0.5 * (y[0] * y[0] + y[1] * y[1]);
        self.power += self.follow * (power - self.power);
        let source = y;
        if delay > 0. {
            y = self.echo.process(y, delay, wet * (delay * 12.).min(1.));
        }
        let echoes = y;
        if room > 0. {
            y = self.reverb.process(y, room, wet * (room * 12.).min(1.));
        }
        if room > 0. || delay > 0. {
            let bloom = 0.62 + 0.82 / (1. + 420. * self.power);
            let repeat = 0.23 + 0.77 * bloom;
            for i in 0..2 {
                y[i] = source[i] + repeat * (echoes[i] - source[i]) + bloom * (y[i] - echoes[i]);
            }
        }
        let direct = f64::from(sample);
        y.map(|v| {
            let safe = if v.abs() < 0.86 {
                v
            } else {
                v.signum() * (0.86 + 0.14 * ((v.abs() - 0.86) / 0.14).tanh())
            };
            ((1. - wet) * direct + wet * safe) as f32
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn bypass_and_modulation_fade_without_edges_or_delayed_clicks() {
        // A low sustained tone makes clicks stand out as sharp curvature.
        // Repeated transitions exercise fractional control-block positions.
        for rate in [44_100, 48_000] {
            for muted in [DRY, [LUSH[0], 0, LUSH[2], LUSH[3]]] {
                let mut fx = Studio::new(rate as f64, LUSH);
                let mut history = [[0.; 2]; 2];
                let mut worst = 0.0_f32;
                let period = rate * 51 / 1000;
                for i in 0..rate * 2 {
                    if i % period == 0 {
                        fx.set(if i / period % 2 == 0 { LUSH } else { muted });
                    }
                    let sample = (0.29
                        * (std::f64::consts::TAU * 91. * i as f64 / rate as f64).sin())
                        as f32;
                    let y = fx.process(sample);
                    if i > rate / 100 {
                        for ch in 0..2 {
                            let bend = y[ch] + history[0][ch] - 2. * history[1][ch];
                            worst = worst.max(bend.abs());
                        }
                    }
                    history = [history[1], y];
                }
                assert!(worst < 0.001, "edge at {rate} Hz: {worst}");
            }
        }
    }

    #[test]
    fn dry_is_exact_and_silent_resets_discard_every_tap() {
        for rate in [32_000, 44_100, 48_000, 96_000, 192_000] {
            let mut fx = Studio::new(rate as f64, DRY);
            let wave = |i| 0.91 * (TAU * 313. * i as f32 / rate as f32).sin();
            for i in 0..1000 {
                assert_eq!(fx.process(wave(i)), [wave(i); 2]);
            }
            fx.set(LUSH);
            let mut side = 0.;
            for i in 0..(rate / 2) {
                let [l, r] = fx.process(wave(i) * 0.18);
                side += (l - r).abs();
            }
            assert!(side > 1.);
            fx.set(DRY);
            for _ in 0..rate / 25 {
                fx.process(0.08);
            }
            assert_eq!(fx.process(-0.6), [-0.6; 2]);
            fx.set(LUSH);
            for _ in 0..rate / 2 {
                assert_eq!(fx.process(0.), [0.; 2]);
            }
            fx.process(0.33);
            fx.reset();
            for _ in 0..rate / 2 {
                assert_eq!(fx.process(0.), [0.; 2]);
            }
        }
    }

    #[test]
    fn sends_are_independent_and_leave_the_direct_attack_in_place() {
        let rate = 48000;
        for (knob, first_ms, last_ms) in [(2, 280, 440), (3, 12, 30)] {
            let mut levels = DRY;
            levels[knob] = 1000;
            let mut fx = Studio::new(rate as f64, levels);
            assert_eq!(fx.process(0.4), [0.4; 2]);
            let mut onset = None;
            let mut energy = [0f64; 8];
            for i in 1..rate * energy.len() {
                let [l, r] = fx.process(0.);
                let e = f64::from(l * l + r * r);
                if e > 1e-14 && onset.is_none() {
                    onset = Some(i * 1000 / rate);
                }
                energy[i / rate] += e;
            }
            assert!((first_ms..last_ms).contains(&onset.unwrap()));
            assert!(energy[0] > 0.0001 && energy[1] > 1e-10);
            assert!(energy[7] < 1e-6 * energy[0], "{energy:?}");
        }
    }

    #[test]
    fn stereo_modulation_has_no_delayed_direct_path_and_folds_down() {
        let rate = 48000.;
        let mut fx = Studio::new(rate, LUSH);
        let first = fx.process(0.12);
        assert!(first.iter().all(|v| v.abs() > 1e-8));
        for hz in [55., 110., 330., 440., 880., 1760., 4186.] {
            let mut ms = [0f64; 2];
            fx.reset();
            for i in 0..(rate * 2.5) as usize {
                let [l, r] = fx.process(0.04 * (i as f32 * TAU * hz / rate as f32).sin());
                ms[0] += f64::from((l + r).powi(2));
                ms[1] += f64::from((l - r).powi(2));
            }
            let width = 10. * (ms[1] / ms[0]).log10();
            assert!(
                (-25. ..-2.).contains(&width),
                "{hz} Hz, width {width:.2} dB"
            );
        }
    }

    #[test]
    fn full_drive_and_moving_controls_remain_bounded_at_all_rates() {
        for rate in [32000., 44100., 48000., 96000., 192000.] {
            let mut fx = Studio::new(rate, [1000; 4]);
            for i in 0..(rate * 1.7) as usize {
                if i > rate as usize && i % 991 == 0 {
                    fx.set(std::array::from_fn(|n| ((i * (n + 13)) % 1001) as u16));
                }
                let y = fx.process((TAU * 197.6 * i as f32 / rate as f32).sin());
                assert!(y.iter().all(|x| x.is_finite() && x.abs() <= 1.));
            }
            assert_eq!(fx.process(f32::NAN), [0.; 2]);
            assert_eq!(fx.process(0.), [0.; 2]);
        }
    }
}
