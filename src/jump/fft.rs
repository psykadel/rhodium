//! Unscaled radix-2 transform. The spectrum uses the forward transform.
//! At device open the synth uses the inverse to build periodic waves.
use std::f32::consts::TAU;

pub(super) struct Transform {
    shift: u32,
    twiddle: Vec<[f32; 2]>,
}

impl Transform {
    pub fn new(n: usize, inverse: bool) -> Self {
        assert!(n.is_power_of_two() && n > 1);
        let step = if inverse { TAU } else { -TAU } / n as f32;
        let twiddle = (0..n / 2)
            .map(|i| {
                let (s, c) = (i as f32 * step).sin_cos();
                [c, s]
            })
            .collect();
        Self {
            shift: usize::BITS - n.ilog2(),
            twiddle,
        }
    }
    // Write the input in bit-reversed order to avoid a permutation pass.
    pub fn index(&self, i: usize) -> usize {
        i.reverse_bits() >> self.shift
    }
    pub fn run(&self, data: &mut [[f32; 2]]) {
        let n = data.len();
        debug_assert_eq!(n, self.twiddle.len() * 2);
        let mut size = 2;
        while size <= n {
            for block in data.chunks_exact_mut(size) {
                let (lo, hi) = block.split_at_mut(size / 2);
                for (j, (a, b)) in lo.iter_mut().zip(hi).enumerate() {
                    let [c, s] = self.twiddle[j * (n / size)];
                    let [r, i] = [b[0] * c - b[1] * s, b[0] * s + b[1] * c];
                    *b = [a[0] - r, a[1] - i];
                    *a = [a[0] + r, a[1] + i];
                }
            }
            size *= 2;
        }
    }
}
