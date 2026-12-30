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

// VCO2 sweeps briefly above VCO1 at the attack. Both remain in the
// same register and move together once the short pitch envelope falls.
#[test]
fn oscillators_share_the_wobble_but_only_one_scoops() {
    for rate in [32000, 44100, 48000, 96000, 192000] {
        let mut synth = Synth::new(rate as f64);
        synth.event(0, on(69));
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        let mut crossings = 0;
        let mut rising = false;
        for i in 0..rate * 2 {
            let before = synth.cards[0].phase;
            synth.sample();
            let after = synth.cards[0].phase;
            let hz = |j: usize| (after[j] - before[j]).rem_euclid(1.) * rate as f32;
            let spread = 1200. * (hz(1) / hz(0)).log2();
            if i == rate / 100 {
                assert!((100.0..115.).contains(&spread));
            }
            if i == rate / 20 {
                assert!((21.0..32.).contains(&spread));
            }
            if i > rate / 4 {
                assert!((6.8..7.5).contains(&spread));
            }
            let first = hz(0);
            low = low.min(first);
            high = high.max(first);
            if first > 440. && !rising {
                crossings += 1;
                rising = true;
            } else if first < 439.5 {
                rising = false;
            }
        }
        assert_eq!(crossings, 4);
        assert!((437.5..438.2).contains(&low) && (441.7..442.4).contains(&high));
        synth.event(0, off(69));
        for _ in 0..rate / 48 {
            synth.sample();
        }
        assert!((0.34..0.41).contains(&synth.cards[0].amp.level));
        for _ in 0..rate * 2 {
            synth.sample();
        }
        assert!(synth.sample().iter().all(|v| v.abs() < 0.0001));
    }
}

// Relative power in the top end of held OB-Xd notes. Sum Hann-windowed
// frames of the actual output so oscillator beating is averaged out.
#[test]
fn sustained_brass_keeps_the_measured_high_harmonics() {
    const N: usize = 8192;
    let transform = Transform::new(N, false);
    let mut frame = vec![[0.; 2]; N];
    let mut synth = Synth::new(48000.);
    for (note, target_db) in [(55, -17.42), (64, -14.56), (79, -10.86)] {
        synth.event(0, on(note));
        for _ in 0..14400 {
            synth.sample();
        }
        let mut total = 0.;
        let mut top = 0.;
        for _ in 0..10 {
            for i in 0..N {
                let [l, r] = synth.sample();
                let window = 1. - (TAU * i as f32 / N as f32).cos();
                frame[transform.index(i)] = [(l + r) * window, 0.];
            }
            transform.run(&mut frame);
            for (i, [re, im]) in frame[..N / 2].iter().enumerate() {
                let power = re * re + im * im;
                total += power;
                if i * 48000 > N * 4000 {
                    top += power;
                }
            }
        }
        let db = 10. * (top / total).log10();
        assert!((db - target_db).abs() < 2.5, "MIDI {note}: {db} dB");
        synth.clear();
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
