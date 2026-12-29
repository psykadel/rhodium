//! Listening checks at the native preset levels. Times are milliseconds.
use rhodium::organ::*;

const RATE: usize = 48_000;
const OUT: &str = "target/hammond";

enum Event {
    Key(usize, u8, u8),
    Switch(usize, u8),
}

#[derive(Default)]
struct Take(Vec<(usize, Event)>);

impl Take {
    fn note(&mut self, start: usize, duration: usize, part: usize, key: u8, velocity: u8) {
        self.0.push((start, Event::Key(part, key, velocity)));
        self.0.push((start + duration, Event::Key(part, key, 0)));
    }

    fn switch(&mut self, time: usize, control: usize, value: u8) {
        self.0.push((time, Event::Switch(control, value)));
    }

    fn save(&mut self, name: &str, mut panel: Panel, end: usize) {
        self.0.sort_by_key(|e| e.0);
        let mut organ = Organ::new(RATE as f64);
        organ.configure(panel);
        let mut data = Vec::with_capacity(2 * end * (RATE / 1000));
        let mut events = self.0.iter().peekable();
        for ms in 0..end {
            while let Some((_, e)) = events.next_if(|e| e.0 == ms) {
                match *e {
                    Event::Key(m, n, v) => organ.key(m, n, f32::from(v) / 127., 0.),
                    Event::Switch(i, v) => {
                        panel.set(i, v);
                        organ.configure(panel);
                    }
                }
            }
            for _ in 0..RATE / 1000 {
                data.extend(organ.sample());
            }
        }
        assert!(events.next().is_none());
        assert_eq!(organ.motion().held, [0; 3]);
        assert!(data.iter().all(|x| x.abs() < 1.));
        let path = format!("{OUT}/{name}.wav");
        crate::wave(&path, RATE as u32, 2, &data);
        println!("{path}");
    }
}

pub(super) fn render() {
    std::fs::create_dir_all(OUT).unwrap();

    // The same upper-manual phrase, rolled nine milliseconds per key.
    let mut phrase = Take::default();
    for (t, length, keys) in [
        (150, 763, &[60, 64, 67, 71][..]),
        (1113, 246, &[64]),
        (1460, 210, &[67]),
        (1711, 589, &[71]),
        (2341, 517, &[69, 72, 76]),
        (2944, 353, &[65, 69, 72]),
        (3457, 1000, &[55, 59, 62, 65]),
        (4550, 205, &[72]),
        (4850, 160, &[69]),
        (5099, 400, &[67]),
        (5570, 289, &[64]),
        (5986, 1247, &[60, 64, 67, 71]),
    ] {
        for (i, &key) in keys.iter().enumerate() {
            phrase.note(t + i * 9, length, 0, key, 84);
        }
    }
    phrase.save("dry", Panel::dry(), 8200);
    phrase.save("lush", Panel::lush(), 8200);

    let single = super::isolated(Some(2));
    let mut touch = Take::default();
    for (i, key) in [45, 57, 69, 81].into_iter().enumerate() {
        for (j, velocity) in [16, 56, 84, 122].into_iter().enumerate() {
            touch.note(100 + 1600 * i + 400 * j, 235, 0, key, velocity);
        }
    }
    touch.save("contacts", single, 6500);

    // Only the gap changes between pairs. A negative gap means legato.
    let mut accents = Take::default();
    let mut p = single;
    for control in [PERC, THIRD, FAST_DECAY] {
        p.set(control, 1);
    }
    for (i, length) in [975, 880, 800, 550].into_iter().enumerate() {
        let start = 100 + 1600 * i;
        accents.note(start, length, 0, 60, 84);
        accents.note(start + 900, 340, 0, 69, 84);
    }
    accents.save("percussion", p, 6400);

    let mut scanner = Take::default();
    scanner.note(100, 2300, 0, 83, 84);
    scanner.switch(1200, SCANNER, 3);
    scanner.switch(1200, SWELL_VIB, 1);
    for n in [57, 60, 64, 71] {
        scanner.note(2600, 3950, 0, n, 84);
    }
    scanner.switch(3600, SCANNER, 5);
    scanner.switch(5000, SCANNER, 2);
    scanner.save("scanner", single, 6800);

    let mut rotary = Take::default();
    let mut p = Panel::dry();
    p.set(DIRECT, 0);
    p.set(bank(0, true) + 3, 6);
    for (part, n) in [(2, 41), (1, 57), (1, 63), (0, 67), (0, 72), (0, 81)] {
        rotary.note(100, 8800, part, n, 84);
    }
    rotary.switch(1650, FAST, 1);
    rotary.switch(5550, FAST, 0);
    rotary.save("leslie", p, 9300);

    let mut bass = Take::default();
    let mut p = Panel::dry();
    p.set(18, 8);
    p.set(19, 0);
    for (i, n) in [40, 38, 36, 35, 33, 31, 28, 24, 21, 33, 36]
        .into_iter()
        .enumerate()
    {
        bass.note(120 + i * 520, 420, 2, n, 84);
    }
    bass.save("pedals", p, 6000);

    let mut swell = Take::default();
    for n in [45, 55, 60, 64, 71] {
        swell.note(120, 5980, 0, n, 84);
    }
    for v in 0..=80 {
        swell.switch(250 + 16 * v, EXPRESSION, 104 - v as u8);
        swell.switch(1700 + 20 * v, EXPRESSION, 24 + v as u8);
    }
    swell.switch(4100, RUN, 0);
    swell.switch(4440, RUN, 1);
    swell.save("swell", Panel::dry(), 6400);

    // Hold the same voicing through a change of reverse key. The two
    // preset boards assign different sounds to D♯ and G♯.
    let mut fixed = Take::default();
    for (part, start) in [(0, 0), (1, 3600)] {
        fixed.switch(start, UPPER + part, 3);
        fixed.switch(start + 1800, UPPER + part, 8);
        for n in [55, 59, 62] {
            fixed.note(start + 120, 3260, part, n, 84);
        }
    }
    fixed.save("presets", Panel::dry(), 7200);
}
