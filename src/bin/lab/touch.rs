//! Compare settings on the same strikes without MIDI playback or audio input.
use rhodium::midi::touch;
use std::{env, ffi::OsString, fs, path::PathBuf};

type Counts = [u64; 128];

fn latest() -> Option<PathBuf> {
    let dir = PathBuf::from(env::var_os("HOME")?).join("Library/Logs/Rhodium/Touch");
    (1..=12)
        .filter_map(|i| {
            let path = dir.join(format!("session-{i:02}.csv"));
            let meta = path.symlink_metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some((meta.modified().ok()?, path))
        })
        .max()
        .map(|(_, p)| p)
}

fn inputs(csv: &str) -> Option<[Counts; 2]> {
    let mut bins = [[0; 128]; 2];
    let mut lines = csv.lines();
    if !lines
        .next()?
        .starts_with("instrument,touch,register,velocity,strikes,")
    {
        return None;
    }
    for line in lines {
        let parts: Vec<_> = line.split(',').collect();
        if parts.len() != 12 {
            return None;
        }
        // Pool the original strikes across settings. Register rows and played
        // velocities describe those same strikes and would count them twice.
        if parts[2] != "all" || parts[3] != "input" {
            continue;
        }
        let instrument = match parts[0] {
            "Rhodes" => 0,
            "Grand" => 1,
            _ => return None,
        };
        let mut remaining = parts[4].parse::<u32>().ok()?;
        for pair in parts[11].split_ascii_whitespace() {
            let (v, n) = pair.split_once(':')?;
            let v = v.parse::<usize>().ok().filter(|v| (1..=127).contains(v))?;
            let n = n.parse::<u32>().ok()?;
            remaining = remaining.checked_sub(n)?;
            bins[instrument][v] += u64::from(n);
        }
        if remaining != 0 {
            return None;
        }
    }
    Some(bins)
}

fn project(raw: &Counts, curve: i8) -> Counts {
    let mut counts = [0; 128];
    for (v, n) in raw.iter().enumerate() {
        let played = (127. * touch(v as f64 / 127., curve)).round() as usize;
        counts[played] += n;
    }
    counts
}

pub fn report(file: Option<OsString>) -> Result<(), &'static str> {
    let path = file
        .map(PathBuf::from)
        .or_else(latest)
        .ok_or("No touch sessions found")?;
    let csv = fs::read_to_string(path).map_err(|_| "Unable to read the touch log")?;
    let raw = inputs(&csv).ok_or("Invalid or incomplete touch log")?;
    println!("Manual Touch estimates from rounded MIDI velocities, without adaptation. Zero is natural, +4 is lightest.");
    for (name, bins) in ["Rhodes", "Grand"].into_iter().zip(raw) {
        let total = bins.iter().sum::<u64>();
        if total == 0 {
            continue;
        }
        println!("\n{name} · {total} strikes");
        println!("Touch   p50   p90   p95   p99   max    ≥110    ≥120     127");
        for curve in -4..=4 {
            let counts = project(&bins, curve);
            let percentile = |q| {
                let mut sum = 0;
                counts
                    .iter()
                    .position(|n| {
                        sum += n;
                        sum * 100 >= total * q
                    })
                    .unwrap()
            };
            let at = |v: usize| counts[v..].iter().sum::<u64>();
            println!(
                "{curve:>+5} {:5} {:5} {:5} {:5} {:5} {:7} {:7} {:7}",
                percentile(50),
                percentile(90),
                percentile(95),
                percentile(99),
                percentile(100),
                at(110),
                at(120),
                at(127)
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSV: &str =
        "instrument,touch,register,velocity,strikes,p50,p90,p95,max,at_least_110,at_127,histogram
Rhodes,3,low,input,2,32,92,92,92,0,0,32:1 92:1
Rhodes,3,all,input,2,32,92,92,92,0,0,32:1 92:1
Rhodes,3,all,played,2,32,110,110,110,1,0,32:1 110:1
Rhodes,0,all,input,3,92,127,127,127,1,1,92:2 127:1
Grand,0,all,input,1,61,61,61,61,0,0,61:1";

    #[test]
    fn each_strike_contributes_once_to_each_projection() {
        let [rhodes, grand] = inputs(CSV).unwrap();
        assert_eq!(grand[61], 1);
        assert_eq!(project(&rhodes, 0), rhodes);
        for curve in -4..=4 {
            let output = project(&rhodes, curve);
            assert_eq!(output.iter().sum::<u64>(), 5);
            assert_eq!(output[32], 1);
            assert_eq!(output[127], 1);
        }
        assert_eq!(project(&rhodes, 3)[110], 3);
        assert!(inputs(&CSV.replace("92:2", "92:1")).is_none());
        assert!(inputs(&CSV.replace("92:2", "128:2")).is_none());
    }
}
