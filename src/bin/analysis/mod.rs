//! Shared by the offline audio measurement tools only.
use std::f64::consts::TAU;

/// Squared DFT magnitudes for bins 0 through Nyquist, zero-padded to size.
pub fn spectrum(samples: impl Iterator<Item = f64>, size: usize) -> Vec<f64> {
    assert!(size.is_power_of_two() && size > 1);
    let mut z = vec![(0., 0.); size];
    for (i, v) in samples.enumerate() {
        assert!(i < size);
        let index = i.reverse_bits() >> (usize::BITS - size.trailing_zeros());
        z[index].0 = v;
    }
    let mut step = 2;
    while step <= size {
        let (s, c) = (-TAU / step as f64).sin_cos();
        for pair in z.chunks_exact_mut(step) {
            let (mut sin, mut cos) = (0., 1.);
            for j in 0..step / 2 {
                let (r, i) = pair[j + step / 2];
                let v = (r * cos - i * sin, r * sin + i * cos);
                let (a, b) = pair[j];
                pair[j] = (a + v.0, b + v.1);
                pair[j + step / 2] = (a - v.0, b - v.1);
                (sin, cos) = (sin * c + cos * s, cos * c - sin * s);
            }
        }
        step *= 2;
    }
    z[..=size / 2].iter().map(|&(r, i)| r * r + i * i).collect()
}
