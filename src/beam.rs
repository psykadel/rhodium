//! Rayleigh–Ritz reduction of a tapered, spring-loaded cantilever.
//! Basis functions are exact clamped/free solutions of the uniform beam.
//! Dimensionless axial coordinate, SI throughout after solving for length.
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;
const STEEL_E: f64 = 2.0e11;
const RHO: f64 = 7850.;
const DIA: f64 = 0.00159;
const N: usize = 10;
type Matrix = [[f64; N]; N];
type Basis = [(f64, f64); N];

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

fn samples(x: f64) -> Basis {
    std::array::from_fn(|j| shape(j, x))
}

// All 88 tines use the same dimensionless basis at the integration
// points. Only the taper, tuning spring and strike patch depend on the
// key. Prepare the grid once at instrument setup, outside the audio loop.
fn sections(detailed: bool) -> &'static [(f64, Basis)] {
    fn grid(steps: usize) -> Vec<(f64, Basis)> {
        (0..steps)
            .map(|p| {
                let x = (p as f64 + 0.5) / steps as f64;
                (x, samples(x))
            })
            .collect()
    }
    static FULL: LazyLock<Vec<(f64, Basis)>> = LazyLock::new(|| grid(256));
    static COARSE: LazyLock<Vec<(f64, Basis)>> = LazyLock::new(|| grid(96));
    if detailed {
        &FULL
    } else {
        &COARSE
    }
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

// Moving the tuning spring changes the bending ratios even when the
// fundamental stays fixed. Estimated from the cutting chart and resolved
// inharmonic modes. Columns are key, fraction of plain shaft mass and
// centre of the spring as a fraction of the free length.
fn loading(r: f64) -> (f64, f64) {
    const SPRINGS: &[(u8, f64, f64)] = &[
        (21, 0.116, 0.892),
        (28, 0.134, 0.871),
        (40, 0.163, 0.866),
        (45, 0.155, 0.865),
        (50, 0.169, 0.856),
        (53, 0.191, 0.855),
        (55, 0.195, 0.824),
        (59, 0.206, 0.795),
        (62, 0.208, 0.792),
        (65, 0.209, 0.806),
        (71, 0.166, 0.810),
        (76, 0.197, 0.829),
        (81, 0.157, 0.800),
        (82, 0.152, 0.788),
        // Lighter upper-register spring. Its position is particularly
        // audible in the first inharmonic ring above the fundamental.
        (83, 0.140, 0.756),
        (86, 0.132, 0.725),
        (91, 0.131, 0.696),
        (96, 0.130, 0.701),
        (108, 0.142, 0.703),
    ];
    let key = (28. + 72. * r).clamp(21., 108.);
    let i = SPRINGS.partition_point(|s| (s.0 as f64) < key).max(1);
    let (a, mass, centre) = SPRINGS[i - 1];
    let (b, m, x) = SPRINGS[i];
    let t = (key - a as f64) / (b - a) as f64;
    (mass + t * (m - mass), centre + t * (x - centre))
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
    let grid = sections(detailed);
    let steps = grid.len() as f64;
    let (mass_ratio, centre) = loading(r);
    // Two-point Gauss rule over the winding. A roughly 4 mm spring
    // occupies a much larger fraction of the shortest tines.
    let half_node = 0.025 * 7f64.powf(r) / 12f64.sqrt();
    let left = samples(centre - half_node);
    let right = samples(centre + half_node);
    let taper = 0.105 + 0.125 * r;
    for &(x, ref values) in grid {
        let d = 1. + (0.67 + 0.18 * r) * (1. - x / taper).max(0.).powi(2);
        for i in 0..n {
            for j in 0..n {
                m[i][j] += values[i].0 * values[j].0 * d * d / steps;
                k[i][j] += values[i].1 * values[j].1 * d.powi(4) / steps;
            }
        }
    }
    for i in 0..n {
        for j in 0..n {
            m[i][j] += 0.5 * mass_ratio * (left[i].0 * left[j].0 + right[i].0 * right[j].0);
        }
    }
    let (a, v) = solve(m, k, n);
    let mut order: [usize; N] = std::array::from_fn(|i| i);
    order[..n].sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    let l0 = a[order[0]][order[0]];
    let area = PI * DIA * DIA / 4.;
    let len = (STEEL_E * DIA * DIA * l0 / (16. * RHO * (TAU * hz).powi(2))).powf(0.25);
    let tip = samples(1.);
    // The service dimensions locate the leading edge of the hammer.
    // Average the mode shape over a finite contact strip starting there.
    let edge = 0.05715 * (0.003175f64 / 0.05715).powf(r.clamp(0., 1.)) / len;
    let width = 0.00154 / len;
    let hit_left = samples(edge + width * (0.5 - 1. / 12f64.sqrt()));
    let hit_right = samples(edge + width * (0.5 + 1. / 12f64.sqrt()));
    let mut modes = [Mode::default(); N];
    for (j, &i) in order[..n].iter().enumerate() {
        let eval = |s: &[(f64, f64); N]| (0..n).map(|p| s[p].0 * v[p][i]).sum::<f64>();
        let b = eval(&tip);
        let mass = RHO * area * len;
        modes[j] = Mode {
            hz: hz * (a[i][i] / l0).sqrt(),
            mass,
            strike: 0.5 * (eval(&hit_left) + eval(&hit_right)),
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
