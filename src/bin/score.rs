//! Compare the CSV measurements produced by compare. Do not score absolute
//! gain across differently mastered files or tails at the measurement floor.
use std::{env, fs};
fn read(path: &str) -> Vec<Vec<f64>> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .skip(1)
        .map(|r| r.split(',').map(|v| v.parse().unwrap()).collect())
        .collect()
}
fn main() {
    let paths: Vec<_> = env::args().skip(1).collect();
    assert_eq!(paths.len(), 2, "score reference.csv model.csv");
    let a = read(&paths[0]);
    let b = read(&paths[1]);
    assert_eq!(a.len(), b.len());
    assert!(!a.is_empty());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x[..2], y[..2]);
    }
    println!("measure,n,median_absolute_error,mean_absolute_error,maximum_absolute_error");
    for (col, label) in [
        (2, "pitch_cents"),
        (4, "first_loss_db"),
        (5, "second_loss_db"),
        (6, "H2_db"),
        (7, "H3_db"),
        (8, "crest_db"),
    ] {
        let mut diff: Vec<f64> = a
            .iter()
            .zip(&b)
            .filter(|(x, _)| col != 5 || x[5] < 70.)
            .map(|(x, y)| (x[col] - y[col]).abs())
            .collect();
        diff.sort_by(f64::total_cmp);
        let n = diff.len();
        let med = (diff[n / 2] + diff[(n - 1) / 2]) / 2.;
        println!(
            "{label},{n},{med:.3},{:.3},{:.3}",
            diff.iter().sum::<f64>() / n as f64,
            diff[n - 1]
        );
    }
}
