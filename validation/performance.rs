//! Original, unaccompanied MIDI performance for comparing Rhodium builds.
//! Writes the mono jack output as little-endian floats, without processing.
use rhodium::{
    midi::{Decoder, Queue},
    Instrument, Quality,
};
use std::{
    env,
    io::{self, Write},
    time::Instant,
};

#[derive(Default)]
struct Score(Vec<(f64, [u8; 3])>);

impl Score {
    fn seconds(beat: f64) -> f64 {
        // Ease into the last chord.
        0.09 + beat * (60. / 82.) + 0.018 * (beat - 26.).clamp(0., 3.).powi(2)
    }
    fn note(&mut self, beat: f64, key: u8, velocity: u8, length: f64) {
        let release = if length < 0.3 {
            95
        } else if length > 1. {
            43
        } else {
            64
        };
        self.0.push((Self::seconds(beat), [144, key, velocity]));
        self.0
            .push((Self::seconds(beat + length), [128, key, release]));
    }
    fn chord(&mut self, t: f64, notes: &[(u8, u8)], len: f64, roll: f64) {
        for (i, &(n, v)) in notes.iter().enumerate() {
            self.note(t + i as f64 * roll, n, v, len);
        }
    }
    fn pedal(&mut self, beat: f64, depth: u8) {
        self.0.push((Self::seconds(beat), [176, 64, depth]));
    }
    fn render(mut self, end: f64) -> io::Result<()> {
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        if env::args().any(|arg| arg == "--timing") {
            println!("rate,frames,blocks,budget_us,median_us,p99_us,max_us,over_budget");
            for rate in [44100., 48000., 96000., 192000.] {
                self.play(end, rate, true)?;
            }
            Ok(())
        } else {
            self.play(end, 44100., false)
        }
    }
    fn play(&self, end: f64, rate: f64, timing: bool) -> io::Result<()> {
        let frame = |t: f64| (t * rate).round() as u64;
        let mut piano = Instrument::new(rate, Quality::Live);
        let mut decoder = Decoder::default();
        let queue = Queue::new();
        let mut held = [false; 128];
        for &(t, msg) in &self.0 {
            assert!(t < Self::seconds(end));
            if msg[0] != 176 {
                let key = msg[1] as usize;
                assert_ne!(held[key], msg[0] == 144, "overlap on {key} at {t}");
                held[key] = msg[0] == 144;
            }
            queue.push(frame(t), &msg);
        }
        assert!(!held.into_iter().any(|x| x));
        let mut out = io::BufWriter::new(io::stdout().lock());
        const BLOCK: usize = 64;
        let frames = frame(Self::seconds(end)) as usize;
        let mut times = Vec::with_capacity(frames / BLOCK);
        for start in (0..frames).step_by(BLOCK) {
            let mut buf = [0f32; BLOCK];
            let samples = &mut buf[..(frames - start).min(BLOCK)];
            let clock = Instant::now();
            for (i, x) in samples.iter_mut().enumerate() {
                queue.dispatch((start + i) as u64, &mut decoder, &mut piano);
                *x = piano.sample();
            }
            if timing && samples.len() == BLOCK {
                times.push(clock.elapsed().as_secs_f64() * 1e6);
            }
            for &x in samples.iter() {
                assert!(x.is_finite() && x.abs() < 0.86);
                if !timing {
                    out.write_all(&x.to_le_bytes())?;
                }
            }
        }
        if timing {
            times.sort_by(f64::total_cmp);
            let n = times.len();
            let budget = BLOCK as f64 * 1e6 / rate;
            let late = times.iter().filter(|&&t| t > budget).count();
            writeln!(
                out,
                "{rate},{BLOCK},{n},{budget:.1},{:.1},{:.1},{:.1},{late}",
                times[n / 2],
                times[n * 99 / 100],
                times[n - 1]
            )?;
        }
        out.flush()
    }
}

fn performance() -> io::Result<()> {
    let mut s = Score::default();
    // Em9, A13
    s.note(0., 40, 65, 1.74);
    s.chord(
        0.083,
        &[(55, 46), (59, 54), (62, 60), (66, 68)],
        1.16,
        0.027,
    );
    s.pedal(0.22, 117);
    s.note(0.61, 71, 74, 0.35);
    s.note(1.07, 74, 85, 0.68);
    s.note(1.82, 78, 62, 0.17);
    s.pedal(1.97, 0);
    s.note(2.02, 76, 79, 0.91);
    s.chord(2.58, &[(47, 56), (55, 47), (62, 59), (66, 63)], 0.25, 0.012);
    s.note(3.10, 74, 76, 0.49);
    s.note(3.57, 44, 53, 0.23);
    s.chord(3.96, &[(45, 85), (52, 53)], 1.38, 0.025);
    s.chord(4.035, &[(55, 53), (61, 61), (66, 68), (71, 77)], 0.8, 0.012);
    s.pedal(4.18, 112);
    s.note(5.07, 69, 64, 0.38);
    s.pedal(5.44, 0);
    s.note(5.57, 66, 76, 0.27);
    s.chord(6.03, &[(55, 58), (59, 55), (61, 74), (64, 81)], 0.37, 0.007);
    s.note(6.58, 33, 83, 0.4);
    s.note(7.06, 74, 59, 0.083);
    s.note(7.13, 73, 91, 0.26);
    s.note(7.60, 69, 66, 0.29);
    // Dmaj9, Gmaj9(#11)
    s.note(7.98, 38, 73, 1.48);
    s.chord(8.08, &[(54, 47), (57, 49), (61, 55), (64, 68)], 1.24, 0.021);
    s.pedal(8.17, 127);
    s.note(8.58, 69, 62, 0.31);
    s.note(9.05, 73, 74, 0.85);
    s.note(9.63, 76, 87, 0.95);
    s.pedal(9.94, 59);
    s.chord(10.04, &[(45, 59), (54, 47), (61, 53)], 0.66, 0.019);
    s.pedal(10.45, 0);
    s.note(10.68, 81, 93, 0.50);
    s.note(11.22, 78, 65, 0.22);
    s.note(11.58, 76, 74, 0.34);
    s.note(11.98, 43, 84, 1.58);
    s.chord(
        12.05,
        &[(54, 61), (59, 60), (61, 48), (66, 72)],
        1.45,
        0.019,
    );
    s.pedal(12.20, 108);
    s.note(12.64, 74, 81, 1.02);
    s.note(13.65, 83, 68, 0.64);
    s.note(13.94, 90, 61, 0.64);
    s.pedal(14.23, 75);
    s.note(14.54, 86, 70, 0.38);
    s.pedal(14.96, 0);
    s.note(15.04, 81, 76, 0.31);
    s.note(15.55, 78, 57, 0.19);
    s.note(15.78, 74, 65, 0.16);
    // C#m7b5, F#7 altered
    s.note(16.01, 37, 101, 0.48);
    s.chord(
        16.08,
        &[(52, 72), (55, 80), (59, 74), (66, 94)],
        0.35,
        0.009,
    );
    s.note(16.61, 64, 53, 0.12);
    s.note(16.84, 64, 85, 0.17);
    s.note(17.06, 43, 58, 0.29);
    s.chord(17.59, &[(52, 54), (59, 67), (67, 79)], 0.44, 0.012);
    s.note(18.05, 37, 93, 0.63);
    s.note(18.11, 71, 91, 0.51);
    s.note(18.72, 76, 103, 0.72);
    s.chord(19.07, &[(55, 68), (59, 78), (64, 82)], 0.26, 0.013);
    s.note(19.62, 41, 68, 0.24);
    s.note(19.98, 42, 96, 0.96);
    s.chord(
        20.036,
        &[(52, 78), (58, 72), (62, 84), (67, 96)],
        0.55,
        0.009,
    );
    s.pedal(20.17, 96);
    s.note(20.62, 70, 105, 0.46);
    s.note(21.08, 76, 93, 0.43);
    s.pedal(21.46, 0);
    s.note(21.62, 74, 73, 0.26);
    s.chord(
        22.01,
        &[(42, 85), (52, 58), (58, 72), (67, 86)],
        0.31,
        0.007,
    );
    s.note(22.61, 73, 64, 0.21);
    s.note(23.04, 72, 96, 0.28);
    s.note(23.59, 70, 78, 0.23);
    // Bm9, E13, Bmaj9
    s.note(23.97, 35, 111, 0.48);
    s.chord(
        24.05,
        &[(50, 66), (57, 62), (61, 65), (66, 80)],
        0.80,
        0.016,
    );
    s.pedal(24.14, 120);
    s.note(24.58, 71, 94, 0.66);
    s.note(24.61, 35, 57, 0.39);
    s.note(25.22, 78, 81, 0.36);
    s.note(25.61, 74, 73, 0.34);
    s.pedal(25.95, 0);
    s.note(26., 40, 75, 0.91);
    s.chord(
        26.09,
        &[(50, 53), (56, 59), (62, 67), (66, 74)],
        0.69,
        0.011,
    );
    s.note(26.63, 73, 69, 0.64);
    s.note(27.55, 66, 46, 0.29);
    s.note(28., 35, 60, 2.03);
    s.note(28.11, 42, 42, 1.74);
    s.pedal(28.17, 127);
    s.chord(
        28.26,
        &[(51, 41), (58, 45), (61, 48), (66, 59)],
        1.42,
        0.051,
    );
    s.note(29.03, 73, 61, 0.79);
    s.note(29.64, 78, 65, 1.36);
    s.note(30.07, 83, 55, 1.20);
    s.pedal(33.67, 65);
    s.pedal(33.94, 0);
    s.render(34.82)
}

fn touch() -> io::Result<()> {
    let mut s = Score::default();
    for (t, k, v, len) in [
        (0., 40, 36, 1.35),
        (1.67, 40, 80, 1.34),
        (3.34, 40, 120, 1.70),
        (5.40, 59, 50, 0.56),
        (6.21, 59, 97, 0.45),
        (6.90, 59, 114, 0.12),
        (7.13, 59, 48, 0.36),
        (7.72, 59, 100, 0.79),
        (9., 76, 43, 0.92),
        (10.33, 76, 111, 1.56),
        (12.42, 91, 88, 1.02),
    ] {
        s.note(t, k, v, len);
    }
    s.pedal(6.83, 124);
    s.pedal(8.56, 0);
    s.chord(
        14.0,
        &[(35, 72), (54, 53), (58, 62), (61, 60), (66, 79), (73, 64)],
        0.78,
        0.038,
    );
    s.pedal(14.57, 116);
    s.pedal(17.82, 45);
    s.pedal(18.06, 0);
    s.render(18.86)
}
fn main() -> io::Result<()> {
    if env::args().any(|a| a == "--touch") {
        touch()
    } else {
        performance()
    }
}
