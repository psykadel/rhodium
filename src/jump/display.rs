//! Neon waterfall. The leading edge is the newest spectrum, with
//! frequency left to right. Older spectra recede towards the horizon.
use super::spectrum::{Feed, Spectrum, BANDS, ROWS};

pub const WIDTH: usize = 1600;
pub const HEIGHT: usize = 880;
const X: f32 = WIDTH as f32 * 0.5;
const HORIZON: f32 = 426.;
const NEAR: f32 = 723.;
type Color = [f32; 3];

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}
fn pack([r, g, b]: Color) -> u32 {
    0xff000000 | (r as u8 as u32) << 16 | (g as u8 as u32) << 8 | b as u8 as u32
}

// A segmented peak meter. Compute both illumination levels once, then
// select scanlines at display time. Its bottom edge is the vanishing line.
fn dusk() -> [Vec<u32>; 2] {
    let mut sky = [
        vec![0xff000000; WIDTH * HORIZON as usize],
        vec![0xff000000; WIDTH * HORIZON as usize],
    ];
    let radius = 212.;
    for y in 0..HORIZON as usize {
        let v = y as f32 - HORIZON;
        let r = ((v + 282.) / 282.).clamp(0., 1.);
        let stripe = (v / 20.).rem_euclid(1.);
        let slit = ((v + 184.) * 0.081 - stripe * 20.).max(-1.);
        let disc = mix([255., 218., 119.], [250., 6., 129.], r);
        // Fade to true black before the edge of a letterboxed window.
        let fade = (y as f32 / 144.).min(1.);
        for x in 0..WIDTH / 2 {
            let u = x as f32 + 0.5 - X;
            let d = ((v + 61.).powi(2) + u * u).sqrt() - radius;
            let haze = fade * (-d.max(0.) * 0.018).exp();
            let light = (-u * u / 94000. - v * v / 420.).exp();
            let glow = [
                haze * 50. + light * 133.,
                haze * 3. + light * 9.,
                haze * 41. + light * 108.,
            ];
            let alpha = (0.5 - d).clamp(0., 1.) * (0.5 - slit).clamp(0., 1.);
            let p = y * WIDTH + x;
            sky[0][p] = pack(mix(glow, disc, alpha));
            sky[1][p] = pack(mix(glow, mix(disc, [255., 227., 124.], 0.47), alpha));
            for img in &mut sky {
                img[(y + 1) * WIDTH - 1 - x] = img[p];
            }
        }
    }
    sky
}

struct Light {
    ramp: [u32; 512],
    span: f32,
    baseline: f32,
    scale: f32,
}
impl Light {
    fn new(age: usize) -> Self {
        let z = age as f32 / (ROWS - 1) as f32;
        let scale = 1. / (1. + 0.85 * z);
        let far = z * scale * 1.85;
        let tint = if far < 0.5 {
            mix([4., 212., 255.], [106., 31., 255.], 2. * far)
        } else {
            mix([106., 31., 255.], [255., 18., 117.], 2. * far - 1.)
        };
        let ramp = std::array::from_fn(|i| {
            let intensity = i as f32 / 215.;
            let white = (intensity - 0.85).max(0.) * 117.;
            pack(tint.map(|x| x * intensity + white))
        });
        Self {
            ramp,
            span: 724. * scale,
            baseline: NEAR - (NEAR - HORIZON) * far,
            scale,
        }
    }
    #[inline]
    fn color(&self, g: f32) -> u32 {
        self.ramp[(g as usize).min(511)]
    }
}

pub struct Display {
    pixels: Vec<u32>,
    sky: [Vec<u32>; 2],
    lights: Vec<Light>,
    spectrum: Spectrum,
    level: f32,
    active: bool,
}
impl Default for Display {
    fn default() -> Self {
        let mut d = Self {
            pixels: vec![0xff000000; WIDTH * HEIGHT],
            sky: dusk(),
            lights: (0..ROWS).map(Light::new).collect(),
            spectrum: Spectrum::default(),
            level: 0.,
            active: false,
        };
        d.draw();
        d
    }
}
impl Display {
    pub fn pixels(&mut self) -> &mut [u32] {
        &mut self.pixels
    }
    pub fn update(&mut self, feed: &Feed) -> bool {
        if !self.spectrum.update(feed) {
            return false;
        }
        self.level = self
            .spectrum
            .energy
            .max(self.level * self.spectrum.falloff(0.39));
        // Redraw once as the last ridge reaches the horizon, then rest.
        // This holds at any refresh rate, even after a display stall.
        let active = self.level >= 0.5 / 14. || self.spectrum.has_history();
        if !active && !self.active {
            return false;
        }
        self.active = active;
        self.draw();
        true
    }
    fn draw(&mut self) {
        let sky = self.sky[0].len();
        let level = (self.level.min(1.) * 14.).round() as usize * 20 * WIDTH;
        self.pixels[..sky - level].copy_from_slice(&self.sky[0][..sky - level]);
        self.pixels[sky - level..sky].copy_from_slice(&self.sky[1][sky - level..]);
        self.pixels[sky..].fill(0xff000000);
        // Front to back, keeping the highest visible point in each
        // column. Ridges hide the grid behind them even on a sharp attack.
        let mut limit = [HEIGHT; WIDTH];
        for (age, light) in self.lights.iter().enumerate() {
            let crest = self.spectrum.row(age);
            let span = light.span;
            let first = (X - span).ceil() as usize;
            let mut prev = light.baseline;
            for (offset, bottom) in limit[first..=WIDTH - first].iter_mut().enumerate() {
                let x = offset + first;
                let u = (x as f32 - X) / span;
                let edge = ((1. - u.abs()) * 6.).clamp(0., 1.);
                let key = (u + 1.) * (BANDS - 1) as f32 * 0.5;
                let i = (key as usize).min(BANDS - 2);
                let h = crest[i] + (crest[i + 1] - crest[i]) * (key - i as f32);
                let y = light.baseline - h * edge * light.scale * 317.;
                let slope = (prev - y).abs();
                prev = y;
                let thick = if age == 0 { 1.38 } else { 0.64 };
                let half = thick * (1. + slope * slope).sqrt();
                let top = (y - half) as usize;
                if top >= *bottom {
                    continue;
                }
                let strength = if age == 0 {
                    415. * (edge * 2.).min(1.)
                } else {
                    edge * (98. + 137. * h + 35. * (1. - light.scale))
                };
                let tail = (y + half + 0.5) as usize;
                for j in top..=tail.min(*bottom - 1) {
                    let aa = (half + 0.64 - (j as f32 - y).abs()).clamp(0., 1.);
                    self.pixels[j * WIDTH + x] = light.color(strength * (0.14 + aa));
                }
                let start = tail + 1;
                let end = if age == 0 {
                    (start + 110).min(*bottom)
                } else {
                    *bottom
                };
                if start < end {
                    let mut bloom = if age == 0 { 88. + 36. * h } else { 47. };
                    let fade = if age == 0 { 0.92 } else { 0.69 };
                    let width = (end - start) as f32;
                    let step = if age == 0 {
                        0.
                    } else {
                        u * 24. * (1. - light.scale / self.lights[age - 1].scale) / width
                    };
                    let mut wire = u * 24.;
                    for j in start..end {
                        let grid = if age == 0 {
                            0.
                        } else {
                            (1. - (wire - wire.round()).abs() * span / 24.).max(0.)
                        };
                        let fill = edge * (13. + 17. * h + grid * 72. + bloom);
                        self.pixels[j * WIDTH + x] =
                            light.color(if age == 0 { edge * bloom } else { fill });
                        wire -= step;
                        bloom *= fade;
                    }
                }
                *bottom = top;
            }
        }
    }
}
