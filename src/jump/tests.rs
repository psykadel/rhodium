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

// The sustained lines in the recording are two close, stable pitches.
// A shared vibrato should only appear when the player moves the wheel.
#[test]
fn detuning_is_stable_from_attack_and_varies_between_cards() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut synth = Synth::new(rate as f64);
        for ch in 0..8 {
            synth.event(ch, on(69));
        }
        let mut spreads = [0.; 8];
        for i in 0..rate / 2 {
            let before = synth.cards.each_ref().map(|card| card.phase);
            synth.sample();
            if i % (rate / 500) != 0 {
                continue;
            }
            for (j, card) in synth.cards.iter().enumerate() {
                let hz = |k: usize| (card.phase[k] - before[j][k]).rem_euclid(1.) * rate as f32;
                assert!((439.4..441.1).contains(&hz(0)));
                let cents = 1200. * (hz(1) / hz(0)).log2();
                assert!((14.0..21.5).contains(&cents));
                if i == 0 {
                    spreads[j] = cents;
                } else {
                    assert!((cents - spreads[j]).abs() < 0.15);
                }
            }
        }
        assert!(spreads.iter().any(|&v| v < 15.));
        assert!(spreads.iter().any(|&v| v > 20.));
        synth.event(0, Event::Control(1, 127));
        let mut peak = 0f32;
        for _ in 0..rate / 4 {
            synth.sample();
            peak = peak.max((synth.pitch_scale - 1.).abs());
        }
        assert!(peak > 0.014);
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
fn direct_sound_stops_quickly_and_room_decays_after_key_up() {
    let mut synth = Synth::new(48000.);
    let keys = [31, 43, 60, 62, 67];
    let power = |s: &mut Synth, frames: usize| {
        (0..frames)
            .map(|_| {
                let [l, r] = s.sample();
                (l + r).powi(2)
            })
            .sum::<f32>()
            / frames as f32
    };
    for n in keys {
        synth.event(0, on(n));
    }
    power(&mut synth, 480);
    assert_eq!(synth.cards[0].amp, 1.);
    let held = power(&mut synth, 48000);
    for n in keys {
        synth.event(0, off(n));
    }
    let mut db = [0.; 10];
    for level in &mut db {
        *level = 10. * (power(&mut synth, 4800) / held).log10();
        assert!(synth.cards[0].amp < 0.00001);
    }
    assert!((-19. ..-9.).contains(&db[1]), "{db:?}");
    assert!((-30. ..-21.).contains(&db[5]), "{db:?}");
    assert!((-47. ..-33.).contains(&db[9]), "{db:?}");
    synth.clear();
    assert_eq!(synth.sample(), [0.; 2]);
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
