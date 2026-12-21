//! Original MIDI score shared by the audio and video previews.
pub const RATE: f64 = 44100.;

#[derive(Default)]
pub struct Take(pub Vec<(u64, [u8; 3])>);

pub fn frame(beat: f64) -> u64 {
    let tempo = 60. / 72.;
    let rubato = 0.021 * (beat * 1.55).sin() + 0.038 * (beat - 27.).clamp(0., 4.).powi(2);
    ((0.11 + tempo * beat + rubato) * RATE).round() as u64
}

impl Take {
    fn note(&mut self, beat: f64, length: f64, key: u8, velocity: u8) {
        let release = if length < 0.27 {
            96
        } else if length > 0.9 {
            41
        } else {
            63
        };
        self.0.push((frame(beat), [144, key, velocity]));
        self.0.push((frame(beat + length), [128, key, release]));
    }

    fn roll(&mut self, beat: f64, length: f64, spread: f64, notes: &[(u8, u8)]) {
        for (index, &(key, velocity)) in notes.iter().enumerate() {
            let offset = spread * index as f64 / (notes.len() - 1) as f64;
            self.note(beat + offset, length, key, velocity);
        }
    }
}

pub fn performance() -> Take {
    let mut t = Take::default();
    // Gbmaj9/Db, F half-diminished to Bb7(b9).
    t.roll(0., 1.31, 0.08, &[(49, 48), (54, 52), (58, 57)]);
    t.roll(0.12, 0.88, 0.061, &[(63, 58), (65, 53), (68, 72)]);
    t.note(0.82, 0.32, 70, 65);
    t.note(1.34, 0.076, 72, 45);
    t.note(1.43, 0.93, 73, 81);
    t.roll(2.47, 0.36, 0.035, &[(58, 46), (65, 49), (68, 60)]);
    t.note(2.54, 0.34, 75, 76);
    t.note(3.07, 0.29, 73, 67);
    t.note(3.57, 0.24, 70, 54);
    t.roll(
        3.98,
        1.26,
        0.074,
        &[(53, 51), (56, 48), (59, 58), (63, 57), (68, 79)],
    );
    t.note(4.86, 0.34, 66, 69);
    t.note(5.32, 0.20, 63, 57);
    t.note(5.79, 1.28, 46, 64);
    t.roll(5.99, 0.92, 0.056, &[(56, 52), (59, 55), (62, 67), (66, 70)]);
    t.note(6.57, 0.16, 70, 63);
    t.note(6.83, 0.61, 71, 79);
    t.note(7.57, 0.18, 68, 64);

    // Ebm9. Answer with a little descending line over Dbm9 and Gb13.
    t.roll(
        7.92,
        1.75,
        0.116,
        &[(51, 56), (54, 49), (58, 53), (61, 66), (65, 63), (70, 84)],
    );
    t.note(9.88, 0.24, 68, 60);
    t.note(10.28, 0.40, 66, 75);
    t.note(10.74, 0.15, 65, 65);
    t.note(11.02, 0.16, 61, 55);
    t.note(11.33, 0.18, 58, 50);
    t.roll(
        11.79,
        1.29,
        0.071,
        &[(49, 69), (56, 60), (59, 58), (63, 67), (64, 66), (68, 75)],
    );
    t.note(12.61, 0.51, 71, 78);
    t.note(13.45, 0.18, 73, 71);
    t.note(13.76, 0.97, 75, 90);
    t.note(13.99, 1.26, 42, 74);
    t.roll(14.08, 0.66, 0.031, &[(58, 66), (64, 62), (68, 66)]);
    t.note(15.04, 0.16, 73, 61);
    t.note(15.25, 0.15, 72, 57);

    // Cbmaj9(#11), Bbm9, Eb7alt. Let the loudest notes speak briefly.
    t.roll(
        15.67,
        1.68,
        0.132,
        &[(47, 59), (54, 55), (58, 59), (63, 64), (65, 66), (73, 88)],
    );
    t.note(17.61, 0.30, 75, 79);
    t.note(18.06, 0.22, 77, 92);
    t.note(18.31, 0.52, 78, 101);
    t.note(19.03, 0.17, 77, 65);
    t.note(19.31, 0.25, 73, 71);
    t.roll(
        19.87,
        0.98,
        0.057,
        &[(46, 62), (56, 66), (61, 59), (65, 65), (72, 74)],
    );
    t.note(21.02, 0.15, 75, 83);
    t.note(21.30, 0.21, 73, 73);
    t.note(21.61, 0.18, 72, 65);
    t.roll(
        21.96,
        0.48,
        0.027,
        &[(51, 94), (55, 71), (61, 75), (64, 84), (71, 92)],
    );
    t.note(22.87, 0.13, 61, 59);
    t.note(23.07, 0.14, 64, 60);
    t.note(23.34, 0.19, 67, 72);

    // Abm9, Db13, back to Gb. Catch the chord, release in two stages.
    t.roll(
        23.67,
        1.25,
        0.114,
        &[(44, 56), (51, 44), (54, 52), (59, 60), (63, 62), (70, 73)],
    );
    t.note(25.13, 0.23, 68, 62);
    t.roll(
        25.62,
        1.12,
        0.083,
        &[(49, 58), (53, 48), (59, 56), (63, 55), (70, 68)],
    );
    t.note(26.92, 0.29, 73, 65);
    t.note(27.35, 0.22, 70, 51);
    t.note(27.88, 2.46, 42, 47);
    t.note(28.07, 1.92, 49, 36);
    t.roll(
        28.28,
        1.97,
        0.214,
        &[(58, 43), (61, 42), (65, 51), (68, 62)],
    );
    t.note(29.39, 0.42, 73, 52);
    t.note(30.11, 1.16, 75, 58);

    for (at, depth) in [
        (0.20, 122),
        (2.39, 0),
        (2.59, 116),
        (3.81, 0),
        (4.14, 126),
        (5.58, 0),
        (6.16, 121),
        (7.43, 0),
        (8.14, 127),
        (9.87, 74),
        (10.13, 0),
        (12.04, 112),
        (13.31, 0),
        (14.18, 119),
        (14.92, 0),
        (15.90, 127),
        (18.02, 42),
        (18.23, 0),
        (20.05, 113),
        (21., 0),
        (23.87, 120),
        (25.06, 0),
        (25.84, 110),
        (27.05, 0),
        (28.16, 127),
        (32.34, 65),
        (32.62, 0),
    ] {
        t.0.push((frame(at), [176, 64, depth]));
    }
    t.0.sort_by_key(|e| e.0);
    t
}
