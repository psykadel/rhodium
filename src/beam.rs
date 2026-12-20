//! Rayleigh–Ritz reduction of a tapered, spring-loaded cantilever.
//! Basis functions are exact clamped/free solutions of the uniform beam.
//! Dimensionless axial coordinate, SI throughout after solving for length.
use std::f64::consts::{PI, TAU};
const STEEL_E: f64 = 2.0e11;
const RHO: f64 = 7850.;
const DIA: f64 = 0.00159;
const N: usize = 10;
type Matrix = [[f64; N]; N];

#[derive(Default, Clone, Copy)]
pub struct Mode {
    pub hz: f64,
    pub mass: f64,
    pub strike: f64,
    pub tip: f64,
}

fn shape(j: usize, x: f64) -> (f64, f64) {
    let mut b = PI * (j as f64 + 0.5);
    for _ in 0..6 {
        b -= (b.cos() + 1. / b.cosh()) / (-b.sin() - b.tanh() / b.cosh());
    }
    let u = b * x;
    let a = (b.cosh() + b.cos()) / (b.sinh() + b.sin());
    // Stable at the free end even for the highest expansion terms.
    let plus = (-(-b).exp() + b.sin() - b.cos()) * ((u - b).exp())
        / (1. - (-2. * b).exp() + 2. * b.sin() * (-b).exp());
    let hyp = plus + 0.5 * (1. + a) * (-u).exp();
    let trig = u.cos() - a * u.sin();
    (hyp - trig, b * b * (hyp + trig))
}
fn mult(a: &Matrix, b: &Matrix, n: usize) -> Matrix {
    let mut c = [[0.; N]; N];
    for i in 0..n {
        for j in 0..n {
            c[i][j] = (0..n).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    c
}
fn tr(a: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}

// Generalized symmetric eigenproblem Kx=lambda Mx. Orthonormalize
// against M with a Cholesky factor, then diagonalize by plane rotations.
fn solve(m: Matrix, k: Matrix, n: usize) -> (Matrix, Matrix) {
    let mut l = [[0.; N]; N];
    let mut inv = l;
    for i in 0..n {
        for j in 0..=i {
            let r = m[i][j] - (0..j).map(|p| l[i][p] * l[j][p]).sum::<f64>();
            l[i][j] = if i == j { r.sqrt() } else { r / l[j][j] };
        }
        for j in 0..=i {
            inv[i][j] =
                (f64::from(i == j) - (j..i).map(|p| l[i][p] * inv[p][j]).sum::<f64>()) / l[i][i];
        }
    }
    let mut a = mult(&mult(&inv, &k, n), &tr(&inv), n);
    let mut v = tr(&inv);
    for _ in 0..24 {
        let mut done = true;
        for i in 0..n {
            for j in i + 1..n {
                if a[i][j].abs() < 1e-13 * (a[i][i] * a[j][j]).sqrt() {
                    continue;
                }
                done = false;
                let (s, c) = (0.5 * (2. * a[i][j]).atan2(a[j][j] - a[i][i])).sin_cos();
                for row in a.iter_mut().chain(v.iter_mut()) {
                    (row[i], row[j]) = (c * row[i] - s * row[j], s * row[i] + c * row[j]);
                }
                for p in 0..n {
                    (a[i][p], a[j][p]) = (c * a[i][p] - s * a[j][p], s * a[i][p] + c * a[j][p]);
                }
            }
        }
        if done {
            break;
        }
    }
    (a, v)
}

pub fn modes(hz: f64, r: f64, detailed: bool) -> (f64, [Mode; N]) {
    let n = if detailed { 10 } else { 8 };
    let mut m = [[0.; N]; N];
    let mut k = m;
    let steps = if detailed { 256 } else { 96 };
    let samples = |x: f64| -> [(f64, f64); N] { std::array::from_fn(|j| shape(j, x)) };
    let spring = samples(0.88 - 0.09 * r);
    for p in 0..steps {
        let x = (p as f64 + 0.5) / steps as f64;
        let d = 1. + 0.7 * (1. - x / 0.16).max(0.).powi(2);
        let values = samples(x);
        for i in 0..n {
            for j in 0..n {
                m[i][j] += values[i].0 * values[j].0 * d * d / steps as f64;
                k[i][j] += values[i].1 * values[j].1 * d.powi(4) / steps as f64;
            }
        }
    }
    for i in 0..n {
        for j in 0..n {
            m[i][j] += (0.115 + 0.08 * r) * spring[i].0 * spring[j].0;
        }
    }
    let (a, v) = solve(m, k, n);
    let mut order: [usize; N] = std::array::from_fn(|i| i);
    order[..n].sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    let l0 = a[order[0]][order[0]];
    let area = PI * DIA * DIA / 4.;
    let len = (STEEL_E * DIA * DIA * l0 / (16. * RHO * (TAU * hz).powi(2))).powf(0.25);
    let tip = samples(1.);
    let pos = (0.05715 * (0.003175f64 / 0.05715).powf(r) / len).clamp(0.14, 0.55);
    let hit = samples(pos);
    let mut modes = [Mode::default(); N];
    for (j, &i) in order[..n].iter().enumerate() {
        let eval = |s: &[(f64, f64); N]| (0..n).map(|p| s[p].0 * v[p][i]).sum::<f64>();
        let b = eval(&tip);
        let mass = RHO * area * len;
        // Finite width rubber contact averages fine spatial detail.
        let width = 0.003 / len * (j as f64 + 0.5) * PI;
        modes[j] = Mode {
            hz: hz * (a[i][i] / l0).sqrt(),
            mass,
            strike: eval(&hit) * (-width * width / 8.).exp(),
            tip: b,
        };
    }
    (len, modes)
}
#[test]
fn converges() {
    for f in [41.2, 174.61, 440., 2637.] {
        let (l, m) = modes(f, 0.5, false);
        let (lr, mr) = modes(f, 0.5, true);
        eprintln!(
            "len {l} {lr} {} {} {} {} {}",
            m[0].mass, m[0].strike, m[0].tip, m[1].hz, mr[1].hz
        );
        assert!((l / lr - 1.).abs() < 0.005);
        assert!((m[1].hz / mr[1].hz - 1.).abs() < 0.03);
        assert!((m[0].hz - f).abs() < 1e-6);
        assert!(m[0].strike * m[0].tip > 0.);
    }
}
