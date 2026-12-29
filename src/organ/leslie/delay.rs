//! Fractional delays for a moving radiator. All paths use the same
//! emission history, including the two back-panel reflections.
//! The longest one needs about 440 samples at 192 kHz.
pub(super) const CAPACITY: usize = 512;
pub(super) type Pressure = [f32; 2]; // broad and directional bands

// The emitted pressure passes each microphone at a different time. Build
// the interpolation polynomial once per interval and reuse it for all paths.
#[derive(Clone, Copy, Default)]
struct Span {
    base: Pressure,
    slope: Pressure,
    correction: [Pressure; 4],
}
impl Span {
    fn at(&self, t: f32) -> Pressure {
        let u = t - 0.5;
        let correction = t * (t - 1.);
        std::array::from_fn(|i| {
            let [a, b, c, d] = self.correction;
            self.base[i]
                + t * self.slope[i]
                + correction * (a[i] + u * (b[i] + u * (c[i] + u * d[i])))
        })
    }
}

pub(super) struct History {
    recent: [Pressure; 8],
    spans: Box<[Span]>,
}
impl History {
    pub(super) fn new() -> Self {
        Self {
            recent: [[0.; 2]; 8],
            spans: vec![Span::default(); CAPACITY].into_boxed_slice(),
        }
    }
    pub(super) fn clear(&mut self) {
        self.recent.fill([0.; 2]);
        self.spans.fill(Span::default());
    }
    pub(super) fn push(&mut self, n: usize, x: Pressure) {
        self.recent[n & 7] = x;
        let [a, b, c, l, r, f, g, h] =
            std::array::from_fn(|i| self.recent[(n.wrapping_sub(i)) & 7]);
        // Interpolate backwards from l = x[n-3] to r = x[n-4]. Use an
        // eight-tap Farrow filter. Fit the complex delay by least squares
        // over 0..6.3 kHz at 32 kHz. The constant and linear terms are
        // exact. Factor t(t-1) out of the remaining fifth-order polynomial
        // to hit the endpoints and pair mirrored taps about the midpoint.
        let mut span = Span {
            base: l,
            ..Span::default()
        };
        for i in 0..2 {
            let dc = l[i] + r[i];
            let slope = r[i] - l[i];
            span.slope[i] = slope;
            let x = a[i] + h[i] - dc;
            let y = b[i] + g[i] - dc;
            let z = c[i] + f[i] - dc;
            span.correction[0][i] = 0.018049592 * x - 0.13021703 * y + 0.533858 * z;
            span.correction[2][i] = -0.011540396 * x + 0.07371906 * y - 0.15296812 * z;
            let x = a[i] - h[i] + 7. * slope;
            let y = b[i] - g[i] + 5. * slope;
            let z = c[i] - f[i] + 3. * slope;
            span.correction[1][i] = -0.0046690935 * x + 0.04968965 * y - 0.35020393 * z;
            span.correction[3][i] = 0.0029302337 * x - 0.027647588 * y + 0.09752905 * z;
        }
        self.spans[n.wrapping_sub(3) & (CAPACITY - 1)] = span;
    }
    pub(super) fn read(&self, clock: usize, delay: f32) -> Pressure {
        debug_assert!((3.0..(CAPACITY - 3) as f32).contains(&delay));
        let whole = delay as usize;
        self.spans[clock.wrapping_sub(whole) & (CAPACITY - 1)].at(delay - whole as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_delays_and_linear_ramps_survive_ring_and_clock_wrap() {
        let mut h = History::new();
        for n in 0..4 * CAPACITY {
            let clock = n.wrapping_sub(2 * CAPACITY);
            h.push(clock, [n as f32, 1.]);
            if n < CAPACITY {
                continue;
            }
            for delay in [3., 4.75, 27.5, 198., 442.25] {
                assert_eq!(h.read(clock, delay), [n as f32 - delay, 1.]);
            }
        }
        h.clear();
        assert_eq!(h.read(12, 70.5), [0.; 2]);
    }

    #[test]
    fn moving_delay_preserves_the_top_octave_at_the_lowest_device_rate() {
        let mut h = History::new();
        // Use sine and cosine together to check phase as well as amplitude.
        for hz in [3000., 4200., 5600., 5925.] {
            let phase = std::f64::consts::TAU * hz / 32000.;
            let signal = |i: f64| [(phase * i).sin() as f32, (phase * i).cos() as f32];
            for n in 0..32 {
                h.push(n, signal(n as f64));
            }
            for step in 0..=128 {
                let delay = 14. + step as f32 / 128.;
                let [s, c] = h.read(31, delay);
                let [a, b] = signal(31. - f64::from(delay));
                assert!((s - a).hypot(c - b) < 0.00008);
            }
        }
    }
}
