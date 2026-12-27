//! Attack onset and mono compatibility, independent of USB and buffering.
//! Compile against the same library as validation/studio.rs.
use rhodium::{
    midi::{touch, Decoder, Event, Queue},
    studio::{Studio, LUSH},
    Instrument, Quality, HIGH, LOW,
};

fn measure(rate: usize) {
    let q = Queue::new();
    let mut decoder = Decoder::default();
    let mut piano = Instrument::new(rate as f64, Quality::Live);
    let mut studio = Studio::new(rate as f64, LUSH);
    let mut onset = [Vec::new(), Vec::new()];
    let mut block = vec![[0.; 2]; rate / 10];
    for key in LOW..=HIGH {
        for v in [1, 36, 59, 80, 92, 110, 127] {
            piano.panic();
            studio.reset();
            // Send at different offsets inside a 64-frame block. Keep
            // modulation phase running so we exercise both channels.
            let at = (17 * key as usize + 5 * v as usize) % 64;
            q.push(at as u64, &[0x90, key, v]);
            for (i, sample) in block.iter_mut().enumerate() {
                q.events(i as u64, &mut decoder, |event| {
                    if let Event::Note(k, value, a) = event {
                        piano.strike(k, touch(value, 3), a);
                    }
                });
                let x = piano.sample();
                let [l, r] = studio.process(x);
                *sample = [x.abs(), l.abs().max(r.abs())];
                assert!(sample.iter().all(|x| x.is_finite()));
                if i < at {
                    assert_eq!(*sample, [0.; 2]);
                }
            }
            for (channel, values) in onset.iter_mut().enumerate() {
                let peak = block.iter().map(|x| x[channel]).fold(0f32, f32::max);
                assert!(peak > 0., "silent note {key} at velocity {v}");
                let first = block
                    .iter()
                    .position(|x| x[channel] >= 0.01 * peak)
                    .unwrap();
                // Guard the event-to-signal path only. The original engine
                // reached 1% of peak within 1.5 ms at 44.1–192 kHz.
                assert!(
                    first - at <= rate / 500,
                    "onset later than 2 ms at {rate} Hz, key {key}, velocity {v}, channel {channel}"
                );
                values.push(first - at);
            }
        }
    }
    for (name, mut frames) in ["Dry", "Lush"].into_iter().zip(onset) {
        frames.sort_unstable();
        let n = frames.len();
        let ms = |i: usize| 1000. * frames[i] as f64 / rate as f64;
        println!(
            "{rate},{name},{n},{:.3},{:.3},{:.3}",
            ms(n / 2),
            ms(n * 99 / 100),
            ms(n - 1)
        );
    }
}

// Check Lush with real strikes through every register. Reset the returns
// between strikes but keep the modulation clock running. Over a cycle,
// offset consecutive attacks by about one sixteenth of a turn.
fn mono_check() {
    let rate = 44100.;
    let period = (rate / 0.895_f64).round() as usize;
    let mut attack = vec![0.; 9162];
    let mut losses = Vec::new();
    let mut span = 0_f64;
    let db = |ratio: f64| 10. * ratio.log10();
    for v in [36, 68, 92, 112] {
        let mut piano = Instrument::new(rate, Quality::Live);
        let mut fx = Studio::new(rate, LUSH);
        for key in LOW..=HIGH {
            piano.panic();
            piano.controls(0.8, 1.);
            piano.strike(key, touch(f64::from(v) / 127., 3), 0.);
            for x in &mut attack {
                *x = piano.sample();
            }
            let mut low = f64::INFINITY;
            let mut high = 0_f64;
            for _ in 0..16 {
                let mut stereo = 0.;
                let mut mono = 0.;
                for &x in &attack {
                    let [l, r] = fx.process(x).map(f64::from);
                    stereo += (l * l + r * r) * 0.5;
                    mono += ((l + r) * 0.5).powi(2);
                }
                let loss = db(stereo / mono);
                assert!(
                    loss.is_finite() && loss < 4.,
                    "key {key}, velocity {v}, loss {loss} dB"
                );
                losses.push(loss);
                low = low.min(stereo);
                high = high.max(stereo);
                fx.reset();
                for _ in attack.len()..period + period / 16 {
                    fx.process(0.);
                }
            }
            span = span.max(db(high / low));
        }
    }
    losses.sort_unstable_by(f64::total_cmp);
    let n = losses.len();
    let median = (losses[(n - 1) / 2] + losses[n / 2]) * 0.5;
    println!("hz,strikes,median_mono_loss_db,max_mono_loss_db,max_stereo_span_db");
    println!("{rate},{n},{median:.2},{:.2},{span:.2}", losses[n - 1]);
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--mono") => return mono_check(),
        Some(_) => panic!("usage: response [--mono]"),
        None => {}
    }
    println!("hz,preset,strikes,p50_ms,p99_ms,max_ms");
    for rate in [32000, 44100, 48000, 88200, 96000, 176400, 192000] {
        measure(rate);
    }
}
