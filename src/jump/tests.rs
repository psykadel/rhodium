use super::*;

fn on(n: u8) -> Event {
    Event::Note(n, 0.68, 0.)
}
fn off(n: u8) -> Event {
    Event::Note(n, 0., 0.)
}

#[test]
fn velocity_is_a_gate_and_the_cards_keep_turning() {
    let mut hard = Synth::new(48000.);
    let mut soft = Synth::new(48000.);
    let phases = soft.cards[0].phase;
    for _ in 0..693 {
        assert_eq!(soft.sample(), [0.; 2]);
        hard.sample();
    }
    assert_ne!(soft.cards[0].phase, phases);
    let phases = soft.cards[0].phase;
    hard.event(0, Event::Note(64, 1., 0.));
    soft.event(0, Event::Note(64, 1. / 127., 0.));
    assert_eq!(soft.cards[0].phase, phases);
    for _ in 0..12000 {
        assert_eq!(soft.sample(), hard.sample());
    }
}

#[test]
fn both_pairs_speak_on_a_tap_shorter_than_the_layer_spacing() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut s = Synth::new(rate as f64);
        for (phase, first) in [(0., 0), (0.5, 1)] {
            s.clear();
            s.motion.phase = phase;
            for key in 62..66 {
                s.event(0, on(key));
            }
            // All four keys in this chord agree on which layer leads.
            // Even the lagging pair contributes to a quarter-ms tap.
            for _ in 0..rate / 4000 {
                s.sample();
            }
            for c in &s.cards[..4] {
                assert!(c.amp[first] > 0.);
                assert_eq!(c.amp[1 - first], 0.);
                let v = c.levels(0.);
                assert!(v[1 - first] > 0.3 * v[first]);
            }
            s.event(0, Event::Control(123, 0));
            // A pending second attack must never fire after key-up.
            for _ in 0..rate / 80 {
                let before = s.cards.each_ref().map(|c| c.levels(0.));
                s.sample();
                for (c, last) in s.cards.iter().zip(before).take(4) {
                    let v = c.levels(0.);
                    assert!(v[0] <= last[0] && v[1] <= last[1]);
                }
            }
        }
    }
}

#[test]
fn a_returning_bass_voice_keeps_its_own_four_oscillator_phases() {
    let mut synth = Synth::new(48000.);
    synth.event(0, on(36));
    let start = synth.cards[0].phase;
    let steps = synth.cards[0].step;
    // One rotation, with intervening keys in other octaves. The
    // bass oscillators should keep turning at their last frequency
    // through both the release and the silent part of the gap.
    const PERIOD: u32 = 3000;
    for i in 0..CARDS - 1 {
        let key = if i == 0 { 36 } else { 60 + i as u8 };
        if i != 0 {
            synth.event(0, on(key));
        }
        for t in 0..PERIOD {
            if t == 960 {
                synth.event(0, off(key));
            }
            synth.sample();
        }
    }
    synth.event(0, on(36));
    let voice = synth.cards.iter().find(|c| c.held).unwrap();
    let elapsed = PERIOD * (CARDS as u32 - 1);
    for i in 0..4 {
        let advance = (steps[i] as u32).wrapping_mul(elapsed);
        assert_eq!(voice.phase[i], start[i].wrapping_add(advance));
    }
}

#[test]
fn sustain_and_overlapping_sources_release_independently() {
    let mut s = Synth::new(44100.);
    s.event(0, on(60));
    s.event(17, on(60));
    s.event(0, Event::Control(64, 127));
    s.event(0, off(60));
    assert!(s.cards[0].gated && !s.cards[0].held);
    s.event(0, Event::Control(64, 0));
    assert!(!s.cards[0].gated && s.cards[1].held);
    s.event(17, off(60));
    for i in 0..8 {
        s.event(0, on(43 + i));
    }
    s.event(0, on(89));
    assert!(!s.cards.iter().any(|c| c.key == usize::from(43 - LOW)));
    s.event(0, off(43)); // late release of the stolen note
    assert!(s.cards.iter().all(|c| c.held));
    s.event(0, off(48));
    s.event(0, on(90));
    assert_eq!(s.cards.iter().filter(|c| c.held).count(), 8);
    s.event(0, Event::Control(123, 0));
    assert!(s.cards.iter().all(|c| !c.gated));
}

#[test]
fn bass_body_arrives_after_the_edge_and_lingers_on_release() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut bass = BassContour::new(rate as f32);
        bass.start(1., rate as f32);
        // A step and a high frequency probe on separate outputs.
        for i in 0..rate / 40 {
            let high = if i % 2 == 0 { 1. } else { -1. };
            let [body, edge] = bass.process([1., high], true, 1.);
            assert!(edge.abs() > 0.95);
            if i == rate / 250 {
                assert!((0.32..0.43).contains(&body));
            }
            if i > rate / 50 + 1 {
                assert_eq!([body, edge], [1., high]);
            }
        }
        for i in 0..rate / 25 {
            let high = if i % 2 == 0 { 0.3 } else { -0.3 };
            let [body, edge] = bass.process([0.3, high], false, 0.3);
            assert!((edge - high).abs() < 0.01);
            if i == rate / 25 - 1 {
                assert!((0.40..0.43).contains(&body));
            }
        }
        assert_eq!(bass.process([0.; 2], false, 0.), [0.; 2]);
        bass.start(0., rate as f32);
        assert_eq!(bass.process([0.2, 0.7], true, 1.), [0.2, 0.7]);
    }
}

#[test]
fn stealing_a_sounding_voice_fades_the_old_voltage_then_returns_to_silence() {
    let mut s = Synth::new(48000.);
    for key in 45..53 {
        s.event(0, on(key));
    }
    for _ in 0..5000 {
        s.sample();
    }
    for key in 65..81 {
        let i = (key - 65) as usize % CARDS;
        let old = s.cards[i].last;
        s.event(0, on(key));
        assert_eq!(s.cards[i].residual, old);
        s.sample();
        for (a, b) in s.cards[i].last.into_iter().zip(old) {
            assert!((a - b).abs() < 0.15);
        }
        for _ in 0..576 {
            s.sample();
        }
        assert_eq!(s.cards[i].residual, [0.; 2]);
    }
    s.event(0, Event::Control(123, 0));
    for _ in 0..48000 * 6 {
        assert!(s.sample().iter().all(|x| x.is_finite() && x.abs() < 1.));
    }
    assert_eq!(s.sample(), [0.; 2]);
}

#[test]
fn every_key_sounds_at_device_rates_and_panic_clears_the_returns() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut s = Synth::new(rate as f64);
        for k in LOW..=HIGH {
            s.event(0, on(k));
            let mut peak = 0.0f32;
            for _ in 0..rate / 40 {
                for x in s.sample() {
                    assert!(x.is_finite() && x.abs() < 1.);
                    peak = peak.max(x.abs());
                }
            }
            assert!(peak > 0.002, "{rate}, MIDI {k}, peak {peak}");
            s.event(0, Event::Control(120, 0));
            assert_eq!(s.sample(), [0.; 2]);
        }
        for k in 53..61 {
            s.event(0, on(k));
        }
        for i in 0..rate / 3 {
            if i == rate / 6 {
                s.event(0, Event::Bend(8191));
            }
            assert!(s.sample().iter().all(|x| x.is_finite() && x.abs() < 0.85));
        }
        assert!((s.pitch_scale - 2.0f32.powf(2. / 12.)).abs() < 0.0002);
        s.event(0, Event::Reset);
        for _ in 0..rate / 12 {
            assert_eq!(s.sample(), [0.; 2]);
        }
    }
}

#[test]
fn tunings_rotate_around_held_notes_and_keep_the_eighth_voice_available() {
    let mut synth = Synth::new(48000.);
    for n in [38, 50] {
        synth.event(0, on(n));
    }
    let key = 69;
    let mut pattern = [0; 10];
    for p in &mut pattern {
        synth.event(0, on(key));
        *p = synth
            .cards
            .iter()
            .find(|c| c.held && c.key == usize::from(key - LOW))
            .unwrap()
            .profile;
        for _ in 0..1920 {
            synth.sample();
        }
        synth.event(0, off(key));
    }
    assert_eq!(pattern, [2, 3, 4, 5, 6, 2, 3, 4, 5, 6]);
    for n in 70..76 {
        synth.event(0, on(n));
    }
    let mut ids = synth.cards.each_ref().map(|c| c.profile);
    ids.sort_unstable();
    assert_eq!(ids, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(synth.cards.iter().all(|c| c.held));
}

#[test]
fn a_fast_repeat_uses_the_spare_before_cutting_a_loud_tail() {
    let mut synth = Synth::new(48000.);
    for key in 52..59 {
        synth.event(0, on(key));
    }
    for _ in 0..480 {
        synth.sample();
    }
    synth.event(0, off(52));
    synth.event(0, on(52));
    assert!(synth.cards[CARDS - 1].held);
    assert!(!synth.cards[0].gated);
    assert!(synth.cards[0].level() > 0.95);
}

#[test]
fn rotating_levels_follow_the_tuning_without_changing_overall_loudness() {
    let mut synth = Synth::new(48000.);
    for owner in 0..CARDS {
        synth.event(owner as u8, on(69));
    }
    let gains = synth.cards.each_ref().map(|card| card.gain);
    for i in 0..CARDS - 1 {
        assert_eq!(gains[i][0], gains[(i + 1) % (CARDS - 1)][1]);
    }
    for side in 0..2 {
        let power = gains.map(|v| (2. * v[side]).powi(2));
        assert!((0.97..1.03).contains(&(power.iter().sum::<f32>() / CARDS as f32)));
        assert!(power.iter().all(|&p| (0.78..1.27).contains(&p)));
        assert!(power.iter().any(|&p| p < 0.9));
        assert!(power.iter().any(|&p| p > 1.1));
    }
}

#[test]
fn upper_attack_has_a_short_midrange_peak_before_the_top_opens() {
    const N: usize = wave::PERIOD;
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let synth = Synth::new(rate as f64);
        let wave = &synth.waves[usize::from(69 - LOW)];
        // Read one partial of A4 directly from the interpolated waveform.
        let partial = |h: usize, shade| {
            let mut result = [0f32; 2];
            for i in 0..N {
                let phase = (i as u32) << (u32::BITS - N.ilog2());
                let x = wave.saw(phase, shade);
                let (s, c) = (TAU * ((i * h) % N) as f32 / N as f32).sin_cos();
                result[0] += x * c;
                result[1] -= x * s;
            }
            result
        };
        let relative = |h, shade| {
            let [a, b] = partial(h, 0.);
            let [x, y] = partial(h, shade);
            (
                x.hypot(y) / a.hypot(b),
                (a * y - b * x).atan2(a * x + b * y),
            )
        };
        let mut filter = wave.start;
        let start = wave.filter(&mut filter);
        let (edge, lag) = relative(4, start); // 1760 Hz
        assert!((1.20..1.45).contains(&edge));
        assert!((-0.25..-0.10).contains(&lag));
        assert!(relative(16, start).0 < 0.50);
        for _ in 1..rate / 125 {
            wave.filter(&mut filter);
        }
        // The top opens briefly past the resting position at 8 ms.
        let bite = wave.filter(&mut filter);
        assert!((1.03..1.12).contains(&relative(16, bite).0));
        for _ in rate / 125 + 1..rate / 50 {
            wave.filter(&mut filter);
        }
        let held = wave.filter(&mut filter);
        assert!(relative(4, held).0 < 1.04);
        assert!(relative(16, held).0 > 0.94);
    }
}

// Measure actual phase increments. Each card has its own detuning and
// only the lower saw in each pair moves during a long key hold.
#[test]
fn delayed_triangle_moves_only_the_first_saw_of_each_pair() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut synth = Synth::new(rate as f64);
        for ch in 0..8 {
            synth.event(ch, on(69));
        }
        let mut spreads = [[0.; 2]; CARDS];
        let mut minima = [[0f32; 2]; CARDS];
        let mut maxima = minima;
        for i in 0..rate {
            let before = synth.cards.each_ref().map(|card| card.phase);
            synth.sample();
            if i % (rate / 500) != 0 {
                continue;
            }
            for (j, card) in synth.cards.iter().enumerate() {
                let hz = |k: usize| {
                    card.phase[k].wrapping_sub(before[j][k]) as f32 * rate as f32 / CYCLE
                };
                for (pair, spread) in spreads[j].iter_mut().enumerate() {
                    let root = hz(2 * pair);
                    let fixed = hz(2 * pair + 1);
                    let cents = 1200. * (fixed / root).log2();
                    if i == 0 {
                        assert!((439.4..441.1).contains(&root));
                        assert!((14.0..21.5).contains(&cents));
                        *spread = cents;
                    }
                    let nominal = card.step[2 * pair + 1] * rate as f32 / CYCLE;
                    assert!((fixed - nominal).abs() < 0.001);
                    let motion = cents - *spread;
                    let t = i as f32 / rate as f32;
                    if t < 0.1 {
                        assert!(motion.abs() < 0.01);
                    }
                    if t < 0.32 {
                        assert!(motion.abs() < 2.6);
                    }
                    assert!(motion.abs() < 5.65);
                    minima[j][pair] = minima[j][pair].min(motion);
                    maxima[j][pair] = maxima[j][pair].max(motion);
                }
            }
        }
        for pair in 0..2 {
            assert!(spreads.iter().any(|v| v[pair] < 15.));
            assert!(spreads.iter().any(|v| v[pair] > 20.));
        }
        assert!(minima.iter().flatten().all(|&x| x < -5.35));
        assert!(maxima.iter().flatten().all(|&x| x > 5.35));
        synth.event(0, Event::Control(1, 127));
        let mut peak = 0f32;
        for _ in 0..rate / 4 {
            synth.sample();
            peak = peak.max((synth.pitch_scale - 1.).abs());
        }
        assert!(peak > 0.014);
    }
}

#[test]
fn new_keys_ease_the_pitch_motion_on_a_held_chord() {
    const RATE: usize = 48000;
    let mut s = Synth::new(RATE as f64);
    s.event(0, on(36));
    s.event(0, on(69));
    let mut peaks = [[0f32; 2]; 3];
    for i in 0..3 * RATE {
        if (RATE..2 * RATE).contains(&i) {
            match i % (RATE / 5) {
                0 => s.event(1, on(53)),
                4800 => s.event(1, off(53)),
                _ => {}
            }
        }
        let before = [s.cards[0].phase[0], s.cards[1].phase[0]];
        s.sample();
        if i % RATE < RATE * 3 / 4 {
            continue;
        }
        for (j, start) in before.into_iter().enumerate() {
            let card = &s.cards[j];
            let step = card.phase[0].wrapping_sub(start) as f32;
            let motion = 1200. * (step / card.step[0]).log2();
            peaks[i / RATE][j] = peaks[i / RATE][j].max(motion.abs());
        }
    }
    for [low, high] in [peaks[0], peaks[2]] {
        assert!((3.5..4.).contains(&low));
        assert!((5.35..5.65).contains(&high));
    }
    assert!((1.35..1.7).contains(&peaks[1][0]));
    assert!((2.1..2.4).contains(&peaks[1][1]));
}

// Read an exact cycle, so any energy past the last safe harmonic
// belongs to the wavetable rather than leakage from the FFT window.
#[test]
fn saw_harmonics_leave_room_for_bend_and_mod_wheel_together() {
    const N: usize = wave::PERIOD;
    let transform = Transform::new(N, false);
    let mut data = vec![[0.; 2]; N];
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut synth = Synth::new(rate as f64);
        synth.event(0, Event::Bend(8191));
        synth.event(0, Event::Control(1, 127));
        for (key, wave) in synth.waves.iter().enumerate() {
            let mut top = 0f32;
            for card in &mut synth.cards {
                card.strike(key, 0, 1, wave, rate as f32, 0.);
                top = card.step.into_iter().fold(top, f32::max);
            }
            let fastest = top * (synth.bend + synth.wheel + SWING + RELEASE_LIFT) / CYCLE;
            let last = (0.5 / fastest).floor() as usize;
            for shade in [-0.14, 0., 1.] {
                for i in 0..N {
                    let phase = (i as u32) << (u32::BITS - N.ilog2());
                    data[transform.index(i)] = [wave.saw(phase, shade), 0.];
                }
                transform.run(&mut data);
                let power = |[a, b]: &[f32; 2]| a * a + b * b;
                let total: f32 = data.iter().map(power).sum();
                let unsafe_power: f32 = data[..=N / 2].iter().skip(last + 1).map(power).sum();
                assert!(
                    unsafe_power / total < 1e-9,
                    "{rate} Hz, MIDI {}",
                    key + LOW as usize
                );
            }
        }
    }
}

// The output models a smooth curve averaged over each sample interval.
// Compare against numerical integration, including identical endpoints.
#[test]
fn output_is_continuous_through_the_knee_and_silent_at_rest() {
    let mut output = Output::new();
    let mut prev = 0.;
    let norm = Output::zero();
    for x in [0., 0.08, 0.08, 0.08000001, -0.17, -0.5, 0.62, 0., 0.] {
        let mut integral = 0.;
        for i in 0..512 {
            let input = prev + (x - prev) * (i as f32 + 0.5) / 512.;
            let v = input * Output::DRIVE - Output::BIAS;
            integral += v / (1. + v * v).sqrt();
        }
        let expected = (integral / 512. + Output::BIAS / norm) * norm.powi(3) / Output::DRIVE;
        assert!((output.process(x, 0.) - expected).abs() < 2e-6);
        prev = x;
    }
    assert_eq!(output.process(0., 0.), 0.);
}

#[test]
fn output_reduces_difference_tones_without_rolling_off_a_played_bass_note() {
    for rate in [32000, 48000, 96000] {
        let coupling = Synth::new(rate as f64).coupling;
        // Compare the 40 Hz component with and without coupling, first
        // as a played tone, then as the difference between two high ones.
        for bass in [true, false] {
            let mut reference = Output::new();
            let mut output = Output::new();
            let mut energy = [[0.; 2]; 2];
            for i in 0..rate / 5 {
                let phase = std::f64::consts::TAU * 40. * i as f64 / rate as f64;
                let (s, c) = phase.sin_cos();
                let x = if bass {
                    s
                } else {
                    (60. * phase).sin() + (61. * phase).sin()
                };
                let x = x as f32 * 0.04;
                let signals = [reference.process(x, 0.), output.process(x, coupling)];
                if i >= rate / 10 {
                    for ([re, im], y) in energy.iter_mut().zip(signals) {
                        *re += f64::from(y) * c;
                        *im += f64::from(y) * s;
                    }
                }
            }
            let [dry, wet] = energy.map(|[x, y]| x.hypot(y));
            let expected = if bass { 0.99..1.01 } else { 0.44..0.55 };
            assert!(expected.contains(&(wet / dry)));
        }
    }
}

// Measure the rendered stereo output in the same bands as the reference.
// Average windows to account for beating and the free-running oscillators.
#[test]
fn sustained_brass_has_a_strong_midrange_and_a_rounded_top() {
    const N: usize = 8192;
    let transform = Transform::new(N, false);
    let mut frame = vec![[0.; 2]; N];
    for rate in [44100, 48000, 96000] {
        let mut synth = Synth::new(rate as f64);
        for key in [24, 36, 67, 71, 74] {
            synth.event(0, on(key));
        }
        let mut total = 0.;
        let mut bands = [0.; 3];
        for _ in 0..(rate / N + 1) {
            for i in 0..N {
                let [l, r] = synth.sample();
                let window = 1. - (TAU * i as f32 / N as f32).cos();
                frame[transform.index(i)] = [(l + r) * window, 0.];
            }
            transform.run(&mut frame);
            for (i, [re, im]) in frame[..N / 2].iter().enumerate() {
                let power = re * re + im * im;
                total += power;
                match i * rate / N {
                    1500..4200 => bands[0] += power,
                    4200..7200 => bands[1] += power,
                    7200..10500 => bands[2] += power,
                    _ => {}
                }
            }
        }
        let measured = bands.map(|power| 10. * (power / total).log10());
        for (db, target) in measured.into_iter().zip([-6.5, -14.9, -23.6]) {
            assert!((db - target).abs() < 2.8, "{rate} Hz: {measured:?}");
        }
    }
}

#[test]
fn key_release_fades_the_direct_sound_before_the_room() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut synth = Synth::new(rate as f64);
        for n in 60..68 {
            synth.event(0, on(n));
        }
        let advance = |s: &mut Synth, ms| {
            for _ in 0..(rate * ms / 1000) {
                s.sample();
            }
        };
        advance(&mut synth, 1);
        assert!(synth
            .cards
            .iter()
            .all(|c| (0.68..0.87).contains(&c.level())));
        advance(&mut synth, 1);
        assert!(synth.cards.iter().all(|c| c.level() == 1.));
        advance(&mut synth, 10);
        assert!(synth.cards.iter().all(|c| c.amp == [1.; 2]));
        synth.event(0, Event::Control(123, 0));
        let start = synth.cards[0].phase;
        // Midband releases have lost about 5 dB at 20 ms. Check the
        // slope again before the direct signal reaches cutoff.
        advance(&mut synth, 20);
        // All four saws advance by a few microseconds relative to a
        // held key. The change should not spread the oscillators apart.
        let card = &synth.cards[0];
        for ((now, before), step) in card.phase.into_iter().zip(start).zip(card.step) {
            let held = (step as u32).wrapping_mul((rate / 50) as u32);
            let delta = now.wrapping_sub(before).wrapping_sub(held) as i32;
            let seconds = delta as f32 / (step * rate as f32);
            assert!((2e-6..3.5e-6).contains(&seconds));
        }
        assert!(synth
            .cards
            .iter()
            .all(|c| (0.52..0.60).contains(&c.level())));
        advance(&mut synth, 50);
        assert!(synth
            .cards
            .iter()
            .all(|c| (0.075..0.14).contains(&c.level())));
        advance(&mut synth, 50);
        assert!(synth.cards.iter().all(|c| c.last == [0.; 2]));
    }
}

#[test]
fn room_moves_between_attacks_but_never_delays_the_keys() {
    for rate in [32000, 48000, 96000, 192000] {
        let mut room = BrassRoom::new(rate as f64);
        let mut impulse = || {
            room.reset();
            assert_eq!(room.process([0.5, 0.5]), [0.5, 0.5]);
            let response = (1..rate / 4)
                .map(|_| room.process([0., 0.]))
                .collect::<Vec<_>>();
            // A fresh attack also has to flush a previous tail, including
            // audio already on its way to the output of the moving tap.
            for (ch, ms) in [(0, 11..13), (1, 17..19)] {
                let first = response.iter().position(|x| x[ch].abs() > 1e-5).unwrap() + 1;
                assert!(ms.contains(&(first * 1000 / rate)));
            }
            response
        };
        let a = impulse();
        let b = impulse();
        for ch in 0..2 {
            let power: f32 = a.iter().map(|x| x[ch].powi(2)).sum();
            let delta: f32 = a.iter().zip(&b).map(|(x, y)| (x[ch] - y[ch]).powi(2)).sum();
            assert!(delta > 0.01 * power);
        }
    }
}

#[test]
fn a_held_tone_does_not_leave_a_repeating_ring_in_the_room() {
    const RATE: usize = 48000;
    const WINDOW: usize = RATE / 10;
    for hz in [520., 690.] {
        let mut room = BrassRoom::new(RATE as f64);
        // A periodic input with an exact number of cycles per window.
        for i in 0..RATE {
            let phase = TAU * hz * (i % WINDOW) as f32 / RATE as f32;
            let x: f32 = [1., 2., 3., 5., 7.]
                .iter()
                .map(|h| (h * phase).sin() / h)
                .sum();
            room.process([0.45 * x; 2]);
        }
        let tail: Vec<_> = (0..RATE).map(|_| room.process([0.; 2])).collect();
        // Ignore the early reflections. Normalize each 100 ms block
        // so simple attenuation cannot make a fixed ring pass.
        for ch in 0..2 {
            let mut correlation = 0.;
            for i in 1..9 {
                let x = &tail[i * WINDOW..];
                let (mut a, mut b, mut ab) = (0., 0., 0.);
                for j in 0..WINDOW {
                    let u = f64::from(x[j][ch]);
                    let v = f64::from(x[j + WINDOW][ch]);
                    a += u * u;
                    b += v * v;
                    ab += u * v;
                }
                correlation += ab.abs() / (a * b).sqrt();
            }
            assert!(correlation / 8. < 0.42, "{hz} Hz, channel {ch}");
        }
    }
}

#[test]
fn stereo_brass_keeps_a_mono_center_and_a_longer_right_return() {
    fn power(s: &mut Synth, frames: usize) -> [f64; 4] {
        let mut sums = [0.; 4];
        for _ in 0..frames {
            let [l, r] = s.sample().map(f64::from);
            for (sum, x) in sums.iter_mut().zip([l, r, l + r, l - r]) {
                *sum += x * x;
            }
        }
        sums.map(|x| x / frames as f64)
    }
    for rate in [44100, 48000, 96000] {
        let mut synth = Synth::new(rate as f64);
        for n in [31, 43, 60, 62, 67] {
            synth.event(0, on(n));
        }
        power(&mut synth, rate / 100);
        let held = power(&mut synth, rate);
        let width = 10. * (held[3] / held[2]).log10();
        assert!(
            (-6.5..-1.5).contains(&width),
            "{rate} Hz, side/mid {width} dB"
        );
        synth.event(0, Event::Control(123, 0));
        let db: [[f64; 4]; 10] = std::array::from_fn(|_| {
            let p = power(&mut synth, rate / 10);
            std::array::from_fn(|i| 10. * (p[i] / held[i]).log10())
        });
        // 100 ms windows relative to each channel's own held level.
        assert!((-19. ..-9.).contains(&db[1][2]), "{db:?}");
        assert!((-30. ..-21.).contains(&db[5][2]), "{db:?}");
        assert!((-47. ..-33.).contains(&db[9][2]), "{db:?}");
        assert!((-40. ..-28.).contains(&db[5][0]), "{db:?}");
        assert!((-24. ..-14.).contains(&db[5][1]), "{db:?}");
        assert!(db[9][0] + 10. < db[9][1], "{db:?}");
        synth.clear();
        assert_eq!(synth.sample(), [0.; 2]);
    }
}

#[test]
fn log_spectrum_tracks_audio_and_clears_on_device_change() {
    use spectrum::*;
    let feed = Feed::default();
    let mut view = Spectrum::default();
    for rate in [32000, 44100, 48000, 96000, 192000] {
        for hz in [220., 880., 3520.] {
            feed.reset(rate);
            view.update(&feed);
            assert!(view.row(0).iter().all(|&x| x == 0.));
            let stereo: Vec<_> = (0..rate / 8)
                .flat_map(|i| [0.08 * (TAU * hz * i as f32 / rate as f32).sin(), 0.])
                .collect();
            feed.publish(&stereo);
            assert!(view.update(&feed));
            assert!(!view.update(&feed));
            let (at, &level) = view
                .row(0)
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            let bin = (hz / 24.).log2() / (16000f32 / 24.).log2() * (BANDS - 1) as f32;
            assert!(
                level > 0.35 && (at as f32 - bin).abs() < 2.5,
                "{rate} Hz, {hz} Hz, {at} at {level} vs {bin}"
            );
            feed.publish(&vec![0.; (rate / 20) as usize]);
            view.update(&feed);
            assert!(view.row(1)[at] > 0.35);
        }
    }
}

#[test]
fn waterfall_reacts_to_audio_then_returns_to_a_still_black_stage() {
    use display::{Display, HEIGHT, WIDTH};
    let mut display = Display::default();
    let feed = spectrum::Feed::default();
    let idle = display.pixels().to_vec();
    let silence = [0.; 4800];
    feed.publish(&silence);
    assert!(!display.update(&feed));

    let mut synth = Synth::new(48000.);
    synth.event(0, on(64));
    let block: Vec<_> = (0..2400).flat_map(|_| synth.sample()).collect();
    feed.publish(&block);
    assert!(display.update(&feed));
    let pixels = display.pixels();
    assert!(pixels[..WIDTH].iter().all(|&c| c == 0xff000000));
    assert!(pixels[(HEIGHT - 1) * WIDTH..]
        .iter()
        .all(|&c| c == 0xff000000));
    assert!(pixels[HEIGHT / 2 * WIDTH..] != idle[HEIGHT / 2 * WIDTH..]);

    // Even if the display link only wakes occasionally, the last drawn
    // frame must match the idle scene before updates can stop.
    for _ in 0..8 {
        for _ in 0..10 {
            feed.publish(&silence);
        }
        display.update(&feed);
    }
    assert!(display.pixels() == idle);
    feed.publish(&silence);
    assert!(!display.update(&feed));
}
