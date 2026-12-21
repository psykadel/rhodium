//! Estimate the controller's useful range before the manual Touch curve.
//! Only the two fitted anchor positions persist. Never fit played velocities:
//! feeding the result back into the estimator would chase our own changes.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const WINDOW: u32 = 192;
const SCALE: f64 = 256.;

// MIDI speeds in 1/256 units. One atomic load gets both anchors for a strike.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Range(pub u16, pub u16);

impl Range {
    // The same two regions of hammer travel (roughly 80 and 119) enter
    // through different parts of the Natural and Light +3 curves.
    fn reference(default: i8) -> Self {
        if default == 3 {
            Self(67 * 256, 106 * 256)
        } else {
            Self(80 * 256, 119 * 256)
        }
    }

    pub fn initial(default: i8) -> Self {
        let mut anchors = Self::reference(default);
        // A light keyboard benefits from a little extra room in the middle.
        // Keep the upper anchor in place so accents remain within reach.
        if default == 3 {
            anchors.0 += 2 * 256;
        }
        anchors
    }

    pub fn valid(self) -> bool {
        (50 * 256..=91 * 256).contains(&self.0)
            && (82 * 256..=122 * 256).contains(&self.1)
            && self.1 >= self.0 + 18 * 256
    }

    fn pack(self) -> u32 {
        (u32::from(self.0) << 16) | u32::from(self.1)
    }

    fn unpack(word: u32) -> Self {
        Self((word >> 16) as u16, word as u16)
    }

    // A monotone cubic with shared first derivatives at the knots. The
    // internal slopes are at most either adjacent secant. The first slope
    // is one to meet the unmodified low velocities without a kink.
    fn response(self, v: f64, reference: Self) -> f64 {
        if self == reference || v <= 32. / 127. || v >= 1. {
            return v;
        }
        let [a, b] = [self.0, self.1].map(|q| f64::from(q) / SCALE);
        let [m, h] = [reference.0, reference.1].map(|q| f64::from(q) / SCALE);
        let x = v * 127.;
        let first = (m - 32.) / (a - 32.);
        let middle = (h - m) / (b - a);
        let last = (127. - h) / (127. - b);
        let da = first.min(middle);
        let db = last.min(middle);
        let (left, right, y, z, start, end) = if x < a {
            (32., a, 32., m, 1., da)
        } else if x < b {
            (a, b, m, h, da, db)
        } else {
            (b, 127., h, 127., db, last)
        };
        let width = right - left;
        let t = (x - left) / width;
        let s = 1. - t;
        (y + (z - y) * t * t * (1. + 2. * s) + width * t * s * (s * start - t * end)) / 127.
    }

    fn fit(self, counts: &[u32; 128], reference: Self) -> Self {
        let total = counts.iter().sum::<u32>();
        if total < WINDOW || counts.iter().filter(|&&n| n > 0).count() < 12 {
            return self;
        }
        let percentile = |p: u64| {
            let mut sum = 0;
            counts
                .iter()
                .position(|n| {
                    sum += u64::from(*n);
                    sum * 100 >= p * u64::from(total)
                })
                .unwrap() as i32
        };
        let [soft, mid, loud, accent] = [10, 50, 90, 98].map(percentile);
        // A repeated chord, a quiet passage or a string of fortissimos
        // tells us little about the keyboard. Ignore isolated extremes.
        if soft > 76 || accent < 80 || loud - soft < 24 || mid - soft < 7 || accent - mid < 10 {
            return self;
        }
        // The player's chosen dynamic influences the median more than
        // the upper reach. Keep more of the original action in the middle.
        let target = |base: u16, observed: i32, weight: f64| {
            let base = f64::from(base) / SCALE;
            base + (observed as f64 - base) * weight
        };
        let high = target(reference.1, accent, 0.85).clamp(82., 122.);
        let centre = target(reference.0, mid, 0.62)
            .clamp(50., 91.)
            .min(high - 18.);
        // Ease over thousands of strikes, limiting even an extreme window
        // to 3/8 and 1/2 of an input velocity unit respectively.
        let advance = |old: u16, goal: f64, max_step: i32| {
            let diff = (goal * SCALE).round() as i32 - i32::from(old);
            let step = (diff / 12).clamp(-max_step, max_step);
            (i32::from(old) + step) as u16
        };
        let a = advance(self.0, centre, 96);
        let b = advance(self.1, high, 128).max(a + 18 * 256);
        Self(a, b)
    }
}

/// Shared by one audio producer and the AppKit thread. Zero bypasses the
/// response and pauses calibration. Velocity logging stays active.
pub struct Feel {
    reference: Range,
    active: AtomicU32,
    counts: [AtomicU32; 128],
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            reference: Range::reference(0),
            active: AtomicU32::new(0),
            counts: [const { AtomicU32::new(0) }; 128],
        }
    }
}

impl Feel {
    pub(super) fn new(default: i8, anchors: Range, enabled: bool) -> Self {
        let feel = Self {
            reference: Range::reference(default),
            ..Self::default()
        };
        feel.set(enabled.then_some(anchors));
        feel
    }

    pub(super) fn set(&self, range: Option<Range>) {
        self.active.store(range.map_or(0, Range::pack), Relaxed);
        if range.is_none() {
            for bin in &self.counts {
                bin.store(0, Relaxed);
            }
        }
    }

    pub(super) fn strike(&self, v: f64, bin: usize) -> f64 {
        let word = self.active.load(Relaxed);
        if word == 0 {
            return v;
        }
        self.counts[bin].fetch_add(1, Relaxed);
        Range::unpack(word).response(v, self.reference)
    }

    /// Locate a medium strike on the manual scale without counting a note.
    /// Interpolate between detents so small changes remain visible.
    pub(super) fn position(&self, setting: i8) -> Option<f64> {
        use rhodium::midi::touch;
        let word = self.active.load(Relaxed);
        if word == 0 {
            return None;
        }
        let medium = 80. / 127.;
        let fitted = Range::unpack(word).response(medium, self.reference);
        let played = touch(fitted, setting);
        let mut left = touch(medium, -4);
        for step in -3..=4 {
            let right = touch(medium, step);
            if played <= right {
                let fraction = ((played - left) / (right - left)).max(0.);
                return Some(f64::from(step - 1) + fraction);
            }
            left = right;
        }
        Some(4.)
    }

    pub(super) fn collect(&self, window: &mut [u32; 128]) -> Option<Range> {
        let word = self.active.load(Relaxed);
        if word == 0 {
            return None;
        }
        for (sum, bin) in window.iter_mut().zip(&self.counts) {
            *sum += bin.swap(0, Relaxed);
        }
        if window.iter().sum::<u32>() < WINDOW {
            return None;
        }
        let current = Range::unpack(word);
        let next = current.fit(window, self.reference);
        window.fill(0);
        if next == current {
            return None;
        }
        self.set(Some(next));
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rhodium::midi::touch;

    #[test]
    fn indicator_matches_the_manual_scale_without_training_the_curve() {
        let feel = Feel::new(0, Range::initial(0), true);
        for step in -4..=4 {
            assert_eq!(feel.position(step), Some(f64::from(step)));
        }
        feel.set(Some(Range(76 * 256, 114 * 256)));
        let light = feel.position(0).unwrap();
        assert!(light > 0. && light < 1.);
        assert_eq!(feel.position(4), Some(4.));
        feel.set(Some(Range(88 * 256, 121 * 256)));
        assert!(feel.position(0).unwrap() < 0.);
        assert_eq!(feel.position(-4), Some(-4.));
        assert!(feel.counts.iter().all(|count| count.load(Relaxed) == 0));
        feel.set(None);
        assert_eq!(feel.position(3), None);
    }

    #[test]
    fn every_high_resolution_step_remains_distinct_even_at_the_limits() {
        for default in [0, 3] {
            for (a, b) in [
                (50, 82),
                (50, 122),
                (64, 82),
                (91, 109),
                (91, 122),
                (76, 107),
            ] {
                let fitted = Range(a * 256, b * 256);
                assert!(fitted.valid());
                let reference = Range::reference(default);
                for setting in -4..=4 {
                    let mut last = 0.;
                    for i in 1..=16383 {
                        let v = i as f64 / 16383.;
                        let adjusted = fitted.response(v, reference);
                        let played = touch(adjusted, setting);
                        assert!(played > last && played <= 1.);
                        if v <= 32. / 127. || v == 1. {
                            assert_eq!(v, played);
                        }
                        last = played;
                    }
                }
            }
        }
    }

    fn distribution(lo: usize, hi: usize) -> [u32; 128] {
        let mut bins = [0; 128];
        for i in 0..WINDOW as usize {
            bins[lo + (hi - lo) * i / (WINDOW as usize - 1)] += 1;
        }
        bins
    }

    #[test]
    fn narrow_playing_and_isolated_accents_do_not_recalibrate() {
        let init = Range::initial(3);
        for (lo, hi) in [(78, 78), (45, 69), (63, 75), (87, 125)] {
            let mut bins = distribution(lo, hi);
            bins[127] += 1;
            assert_eq!(init.fit(&bins, Range::reference(3)), init);
        }
        let mut under = distribution(36, 111);
        under[36] -= 1;
        assert_eq!(init.fit(&under, Range::reference(3)), init);
    }

    #[test]
    fn gradually_fits_both_compressed_and_wide_keyboards() {
        let thin = distribution(34, 89);
        let wide = distribution(49, 127);
        for default in [0, 3] {
            let base = Range::reference(default);
            let mut fitted = Range::initial(default);
            for data in [thin, wide, thin] {
                for _ in 0..180 {
                    let next = fitted.fit(&data, base);
                    assert!(next.valid());
                    assert!(next.0.abs_diff(fitted.0) <= 96);
                    assert!(next.1.abs_diff(fitted.1) <= 128);
                    fitted = next;
                }
                let v = if data == thin { 88. } else { 118. };
                let baseline = touch(v / 127., default);
                let adjusted = touch(fitted.response(v / 127., base), default);
                if data == thin {
                    assert!(adjusted > baseline && adjusted > 110. / 127.);
                } else {
                    assert!(adjusted < baseline);
                }
                assert_eq!(fitted.fit(&data, base), fitted);
            }
        }
    }
}
