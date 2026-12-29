//! A scanline renderer for machines without an offscreen OpenGL context.
//! Project each joint once. Small slivers along the manuals and louvers
//! can be hundreds of pixels wide but shade only one or two per row.
use super::*;
// One sample per stage point keeps the live controls responsive.
pub(super) const W: usize = WIDTH / 2;
pub(super) const H: usize = HEIGHT / 2;

#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    // Premultiply by inverse distance, then interpolate in screen space.
    value: [f32; 5],
}

#[derive(Default)]
pub(super) struct Renderer {
    depth: Vec<f32>,
    corners: Vec<Corner>,
    grain: Vec<f32>,
}
impl Renderer {
    pub(super) fn draw(
        &mut self,
        model: &Model,
        views: &[(Lens, Range<usize>)],
        pixels: &mut [u32],
    ) {
        pixels.fill(0xff000000);
        self.depth.resize(W * H, 0.);
        self.depth.fill(0.);
        if self.grain.is_empty() {
            self.grain = (0..4096)
                .map(|i| {
                    let x = i as f32 * std::f32::consts::TAU / 4096.;
                    let ring = 167. * x + 7. * (13. * x).sin() + 3. * (43. * x).sin();
                    0.94 + 0.052 * (33. * x).cos()
                        + 0.065 * ring.sin()
                        + 0.053 * (ring * 2. + x).cos()
                        + 0.051 * (371. * x).sin()
                })
                .collect();
        }
        for (i, (lens, range)) in views.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            // Keys, stops and trim come after the broad panels in the mesh.
            // Traverse front details first to reject the surfaces beneath.
            for part in model
                .parts
                .iter()
                .rev()
                .filter(|p| range.contains(&p.indices.start))
            {
                self.corners.clear();
                self.corners
                    .extend(model.posed[part.points.clone()].iter().map(|p| {
                        let [x, y, q] = lens.camera.screen(p.xyz);
                        let color = shade(p, lens.eye, i == 1);
                        let cut = wood(p);
                        Corner {
                            x: x * W as f32 / X as f32,
                            y: y * H as f32 / Y as f32,
                            value: [q, color[0] * q, color[1] * q, color[2] * q, cut * q],
                        }
                    }));
                let (faces, _) = model.indices[part.indices.clone()].as_chunks::<3>();
                for tri in faces.iter().rev() {
                    let corners = tri.map(|i| self.corners[i as usize - part.points.start]);
                    triangle(pixels, &mut self.depth, corners, &self.grain);
                }
            }
        }
    }
}

// Project the grain along the same cuts as studio.frag. Interpolate the
// coordinate across each face so the rings follow the object in motion.
fn wood(p: &Surface) -> f32 {
    let [x, y, z] = p.xyz;
    let (u, v) = match p.finish[2] as u8 {
        1 => (x, y + z),
        2 => (z, x + y),
        3 => (y, x + z),
        5 => (z, (x - 1.04).abs()),
        6 => (y, x),
        _ => return 0.,
    };
    let curl = 0.0043 * (7. * u + 13. * v).sin() + 0.0012 * (24. * u + 47. * v).sin();
    4096. + 1940. * (v + curl)
}

// Approximate the key and the two reflected strips of the studio shader
// at each vertex. Match the warm upper manual and cool Great highlights.
fn shade(p: &Surface, eye: Vertex, inside: bool) -> Vertex {
    let n = p.normal;
    let [spec, gloss, _, light] = p.finish;
    let v = add(eye, p.xyz, -1.);
    let norm = dot(v, v).sqrt().recip();
    let v = v.map(|x| x * norm);
    let cos = dot(n, v).clamp(0., 1.);
    let r = add(v.map(|c| -c), n, 2. * cos);
    let sky = dot(n, [-0.32, -0.44, 0.84]).max(0.);
    let fill = dot(n, [0.73, -0.39, 0.56]).max(0.);
    let rim = dot(n, [-0.6, 0.68, 0.42]).max(0.);
    let brightness = 0.158
        + 0.046 * n[2]
        + 0.91 * sky
        + 0.24 * fill
        + 0.26 * rim
        + if inside {
            0.19 + 0.25 * (-n[1]).max(0.)
        } else {
            0.
        };
    let band = |x: f32| 1. / (1. + gloss * x * x);
    let front = band(r[1] + 0.13) * r[2].max(0.);
    let side = band(r[1] + 0.25) * r[0].abs() + band(r[2] - 0.47) * r[1].max(0.);
    let shine = 0.13 + 3.6 * front + 3. * side;
    let coat = (0.091 + 0.47 * (1. - cos).powi(5)) * spec;
    let metal = ((spec - 0.44) * 2.).clamp(0., 1.);
    let ao = p.color[3];
    let hue = if light < 0. {
        [0.30, 0.79, 0.98]
    } else {
        [1., 0.64, 0.18]
    };
    std::array::from_fn(|i| {
        let base = p.color[i] * p.color[i];
        let reflection = shine * ao * (coat * (1. - metal) + base * metal * 0.93);
        let lit =
            base * brightness * ao * ao * (1. - 0.16 * metal) * [1.03, 0.98, 0.93][i] + reflection;
        let hot = (lit - 0.73).max(0.);
        let rgb = (lit.min(0.73) + 0.27 * hot / (hot + 0.27)).sqrt();
        let accent = if inside {
            1.24 * hue[i] - 0.83 * rgb
        } else {
            0.77 * hue[i] - 0.65 * rgb
        };
        255. * (rgb + light.abs() * accent)
    })
}
fn triangle(
    pixels: &mut [u32],
    depth: &mut [f32],
    [mut a, mut b, mut c]: [Corner; 3],
    grain: &[f32],
) {
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area >= -1e-6
        || a.value[0].min(b.value[0]).min(c.value[0]) <= 0.
        || a.x.max(b.x).max(c.x) < 0.
        || a.x.min(b.x).min(c.x) >= W as f32
    {
        return;
    }
    // Sort by height. Each half then has two straight sides.
    if b.y < a.y {
        std::mem::swap(&mut a, &mut b);
    }
    if c.y < b.y {
        std::mem::swap(&mut b, &mut c);
    }
    if b.y < a.y {
        std::mem::swap(&mut a, &mut b);
    }
    let edge = |v: f32| (v + 0.5) as usize;
    if edge(a.y) >= edge(c.y).min(H) {
        return;
    }
    let dy = (c.y - a.y).recip();
    let slope = (c.x - a.x) * dy;
    let span = (b.x - a.x) - (b.y - a.y) * slope;
    if span.abs() < 1e-6 {
        return;
    }
    let down = std::array::from_fn::<_, 5, _>(|i| (c.value[i] - a.value[i]) * dy);
    let across = std::array::from_fn::<_, 5, _>(|i| {
        (b.value[i] - a.value[i] - down[i] * (b.y - a.y)) / span
    });
    for (p, r) in [(a, b), (b, c)] {
        let rows = edge(p.y)..edge(r.y).min(H);
        if rows.is_empty() {
            continue;
        }
        let short = (r.x - p.x) / (r.y - p.y);
        for y in rows {
            let h = y as f32 + 0.5;
            let l = a.x + slope * (h - a.y);
            let s = p.x + short * (h - p.y);
            let lo = edge(l.min(s));
            let hi = edge(l.max(s)).min(W);
            if lo >= hi {
                continue;
            }
            let row = y * W + lo..y * W + hi;
            let start = std::array::from_fn::<_, 5, _>(|i| {
                a.value[i] + down[i] * (h - a.y) + across[i] * (lo as f32 + 0.5 - l)
            });
            for (x, (pixel, z)) in pixels[row.clone()]
                .iter_mut()
                .zip(&mut depth[row])
                .enumerate()
            {
                let at = |i: usize| start[i] + x as f32 * across[i];
                let q = at(0);
                if q <= *z {
                    continue;
                }
                *z = q;
                let d = q.recip();
                let d = if a.value[4] > 0. {
                    let u = at(4) * d;
                    let j = u as usize;
                    let v = grain[j & 4095];
                    d * (v + (u - j as f32) * (grain[(j + 1) & 4095] - v))
                } else {
                    d
                };
                let rgb = |i| ((at(i) * d) as u32).min(255);
                *pixel = 0xff000000 | rgb(1) << 16 | rgb(2) << 8 | rgb(3);
            }
        }
    }
}

#[test]
fn clipped_spans_share_an_edge_and_keep_the_nearest_surface() {
    let corner = |x, y, q| Corner {
        x,
        y,
        value: [q, 42. * q, 21. * q, 0., 0.],
    };
    let quad = |z| {
        [
            corner(-40., -1., z),
            corner(-40., 8., z),
            corner(16., 8., z),
            corner(16., -1., z),
        ]
    };
    let mut pixels = vec![0; W * 8];
    let mut depth = vec![0.; W * 8];
    for q in [1., 0.75, 1.5, 0.5] {
        let [a, b, c, d] = quad(q);
        triangle(&mut pixels, &mut depth, [a, b, c], &[]);
        triangle(&mut pixels, &mut depth, [a, c, d], &[]);
    }
    for (i, (pixel, z)) in pixels.into_iter().zip(depth).enumerate() {
        if i % W < 16 {
            assert_eq!(z, 1.5);
            assert_eq!(pixel, 0xff2a1500);
        } else {
            assert_eq!(pixel, 0);
        }
    }
}
