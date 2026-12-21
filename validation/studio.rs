//! A short original performance for comparing the two Stage presets.
//! Both signals come from one pass through the live engine and MIDI decoder.
use rhodium::{
    midi::{touch, Decoder, Event, Queue},
    studio::{Studio, DRY, LUSH},
    Instrument, Quality,
};
use std::{
    env,
    fs::File,
    io::{self, BufWriter, Write},
    path::PathBuf,
};

mod score;
use score::{frame, Take, RATE};

impl Take {
    fn render(self, dir: PathBuf, curve: i8) -> io::Result<()> {
        let mut held = [false; 128];
        let queue = Queue::new();
        let mut decoder = Decoder::default();
        for (time, event) in self.0 {
            if event[0] != 176 {
                let key = event[1] as usize;
                assert_ne!(held[key], event[0] == 144, "overlap on key {key} at {time}");
                held[key] = event[0] == 144;
            }
            queue.push(time, &event);
        }
        assert!(!held.contains(&true));
        let mut piano = Instrument::new(RATE, Quality::Live);
        let mut dry = Studio::new(RATE, DRY);
        let mut lush = Studio::new(RATE, LUSH);
        let file = |name| File::create(dir.join(name)).map(BufWriter::new);
        let mut mono = file("jack.f32")?;
        let mut stereo = file("lush-st.f32")?;
        for i in 0..frame(38.) {
            queue.events(i, &mut decoder, |event| {
                match event {
                    Event::Note(key, v, a) if v > 0. => Event::Note(key, touch(v, curve), a),
                    _ => event,
                }
                .apply(&mut piano);
            });
            let sample = piano.sample();
            assert_eq!(dry.process(sample), [sample; 2]);
            mono.write_all(&sample.to_le_bytes())?;
            for x in lush.process(sample) {
                assert!(x.is_finite() && x.abs() < 1.);
                stereo.write_all(&x.to_le_bytes())?;
            }
        }
        mono.flush()?;
        stereo.flush()
    }
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let dir = args.next().expect("output directory");
    let curve = match (args.next(), args.next()) {
        (None, None) => 3,
        (Some(flag), Some(value)) if flag == "--touch" && args.next().is_none() => value
            .to_str()
            .and_then(|s| s.parse::<i8>().ok())
            .filter(|v| (-4..=4).contains(v))
            .expect("touch must be an integer from -4 to 4"),
        _ => panic!("usage: studio DIRECTORY [--touch -4..4]"),
    };
    score::performance().render(dir.into(), curve)
}
