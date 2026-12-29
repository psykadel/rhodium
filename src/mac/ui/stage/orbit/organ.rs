//! The two manuals, stop rail, pedal clavier and cabinet share a perspective
//! camera. The generator and scanner are magnified in separate X-ray views.
use super::*;
use director::{ease, Axis};
use rhodium::organ::{
    Motion, Panel, EXPRESSION, FAST, FAST_DECAY, GREAT_VIB, PERC, QUIET, RUN, SCANNER, SOFT, START,
    SWELL_VIB, THIRD, UPPER,
};
use std::ops::Range;
mod studio;
const DATA: &[u8] = include_bytes!("../../../../../assets/organ.r3d");
const WIDTH: usize = 2240;
const HEIGHT: usize = 1400;
const MANUAL: usize = 73;
const PEDALS: usize = 147;
const STOPS: usize = 172;
const TABS: usize = 210;
const COVER: usize = 222;
const GENERATOR: usize = 226;
const SCAN: usize = 228;
const SWITCHES: [usize; 12] = [
    SWELL_VIB, GREAT_VIB, QUIET, PERC, SOFT, FAST_DECAY, THIRD, SCANNER, FAST, EXPRESSION, START,
    RUN,
];
fn dot(a: Vertex, b: Vertex) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: Vertex, b: Vertex, k: f32) -> Vertex {
    std::array::from_fn(|i| a[i] + b[i] * k)
}
fn rotate(v: Vertex, axis: Vertex, s: f32, c: f32) -> Vertex {
    let axial = dot(v, axis) * (1. - c);
    std::array::from_fn(|i| {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        c * v[i] + s * (axis[j] * v[k] - axis[k] * v[j]) + axis[i] * axial
    })
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Surface {
    xyz: Vertex,
    normal: Vertex,
    color: [f32; 4],
    finish: [f32; 4],
}
struct Joint {
    points: Range<usize>,
    indices: Range<usize>,
    pivot: Vertex,
    axis: Vertex,
    angle: f32,
    slide: Vertex,
    value: f32,
    lit: f32,
}
struct Model {
    parts: Vec<Joint>,
    indices: Vec<u32>,
    rest: Vec<Surface>,
    posed: Vec<Surface>,
    dirty: Range<usize>,
}
impl Model {
    fn read() -> Self {
        let mut r = Reader(DATA);
        assert_eq!(r.int(), u32::from_le_bytes(*b"B3D1") as usize);
        let colors = r.int();
        let count = r.int();
        let palette: Vec<_> = (0..colors)
            .map(|_| {
                let [a, b, c, grain] = (r.int() as u32).to_le_bytes();
                Surface {
                    color: [a as f32 / 255., b as f32 / 255., c as f32 / 255., 1.],
                    finish: [r.f(), r.f(), grain as f32, 0.],
                    ..Surface::default()
                }
            })
            .collect();
        let mut rest = Vec::new();
        let mut indices = Vec::new();
        let mut parts = Vec::new();
        for id in 0..count {
            assert_eq!(r.int(), id);
            let (nv, nf) = (r.int(), r.int());
            let base = rest.len();
            let start = indices.len();
            let pivot = r.xyz().map(|v| v * 0.001);
            let axis = r.xyz();
            let angle = r.f();
            let slide = r.xyz().map(|v| v * 0.001);
            let (bytes, tail) = r.0.split_at(nv * 12);
            r.0 = tail;
            rest.extend(bytes.as_chunks::<12>().0.iter().map(|v| {
                let mut point = palette[v[9] as usize];
                point.xyz = std::array::from_fn(|i| {
                    i16::from_le_bytes([v[2 * i], v[2 * i + 1]]) as f32 / 16000.
                });
                point.normal = std::array::from_fn(|i| v[6 + i] as i8 as f32 / 127.);
                point.color[3] = v[10] as f32 / 255.;
                point
            }));
            indices.extend((0..nf * 3).map(|_| (base + r.int()) as u32));
            parts.push(Joint {
                points: base..rest.len(),
                indices: start..indices.len(),
                pivot,
                axis,
                angle,
                slide,
                value: 0.,
                lit: 0.,
            });
        }
        assert!(r.0.is_empty() && parts.len() == 230);
        Self {
            parts,
            indices,
            posed: rest.clone(),
            dirty: 0..rest.len(),
            rest,
        }
    }
    fn pose(&mut self, id: usize, value: f32, lit: f32) {
        let joint = &mut self.parts[id];
        if joint.value == value && joint.lit == lit {
            return;
        }
        joint.value = value;
        joint.lit = lit;
        self.dirty.start = self.dirty.start.min(joint.points.start);
        self.dirty.end = self.dirty.end.max(joint.points.end);
        let (s, c) = (value * joint.angle).sin_cos();
        let base = add(joint.pivot, joint.slide, value);
        for k in joint.points.clone() {
            let rest = self.rest[k];
            let p = &mut self.posed[k];
            p.xyz = add(
                base,
                rotate(add(rest.xyz, joint.pivot, -1.), joint.axis, s, c),
                1.,
            );
            p.normal = rotate(rest.normal, joint.axis, s, c);
            p.finish[3] = lit;
        }
    }
    fn indices(&self, parts: Range<usize>) -> Range<usize> {
        self.parts[parts.start].indices.start..self.parts[parts.end - 1].indices.end
    }
}

#[derive(Clone, Copy)]
struct Lens {
    camera: Camera,
    eye: Vertex,
}
impl Lens {
    fn new(
        target: Vertex,
        yaw: f32,
        pitch: f32,
        distance: f32,
        width: f32,
        center: [f32; 2],
    ) -> Self {
        let (s, c) = yaw.sin_cos();
        let (t, u) = pitch.sin_cos();
        let axes = [[c, s, 0.], [-s * t, c * t, u], [s * u, -c * u, t]];
        let eye = add(target, axes[2], distance);
        let mut a = [0.; 13];
        for (i, axis) in axes.into_iter().enumerate() {
            a[4 * i..4 * i + 3].copy_from_slice(&axis);
            a[4 * i + 3] = -dot(axis, eye);
        }
        a[3] += (center[0] - 560.) * width / 1120.;
        a[7] -= (center[1] - 350.) * width / 1120.;
        a[12] = distance / width;
        Self {
            camera: Camera(a),
            eye,
        }
    }
    fn project(self, p: Vertex) -> Point {
        let [x, y, _] = self.camera.screen(p);
        pt(x as f64 * W / X as f64, y as f64 * H / Y as f64)
    }
}
#[derive(Default)]
struct Tracking {
    close: Axis,
    focus: Axis,
    spread: Axis,
    bass: Axis,
    last_played: f32,
    hands_idle: f32,
    yaw: f32,
    pitch: f32,
    time: f32,
    pinned: bool,
    manual: bool,
}
impl Tracking {
    fn step(&mut self, dt: f32, m: Motion, model: &Model) {
        self.time = (self.time + dt) % 120.;
        // Keep the manual close-up through brief gaps in the melody. A
        // walking pedal line should not pump the zoom on every beat.
        self.hands_idle = if m.held[0] | m.held[1] != 0 {
            0.
        } else {
            self.hands_idle + dt
        };
        let pedals = self.hands_idle > 0.72 && m.held[2] != 0;
        let mut min = 1f32;
        let mut max = -1f32;
        for (manual, mut notes) in m.held.into_iter().enumerate() {
            if manual == 2 && !pedals {
                continue;
            }
            while notes != 0 {
                let n = 36 + notes.trailing_zeros() as u8;
                let id = key_id(manual, n);
                let x = model.parts[id].pivot[0];
                min = min.min(x);
                max = max.max(x);
                notes &= notes - 1;
            }
        }
        let active = max >= min;
        self.last_played = if active || m.held[2] != 0 {
            0.
        } else {
            self.last_played + dt
        };
        let follow = self.last_played < 2.8 && !self.manual;
        if (active || !follow) && !self.manual {
            self.focus
                .track(if active { (min + max) * 0.5 } else { 0. }, 3.5, 0.19, dt);
            self.spread.aim((max - min).max(0.), 2.8, dt);
            self.bass.aim(f32::from(pedals), 2.9, dt);
        }
        self.close.aim(f32::from(self.pinned || follow), 2.3, dt);
    }
    fn lens(&self, xray: bool) -> Lens {
        let arc = (self.time * std::f32::consts::TAU / 40.).sin();
        let close = ease(self.close.value);
        let focus = self.focus.value;
        if xray {
            return Lens::new(
                [0.38 + focus * 0.06, 0.07, 0.51],
                -0.17 + 0.052 * arc + 0.09 * focus,
                0.205,
                4.68,
                3.56,
                [536., 443.],
            );
        }
        let bass = self.bass.value * close;
        let yaw = if self.manual {
            self.yaw
        } else {
            0.375 + 0.11 * arc - 0.272 * close + focus * 0.28
        };
        let tilt = if self.manual {
            self.pitch
        } else {
            0.36 + 0.27 * close - 0.13 * bass
        };
        let aim = [
            0.433 * (1. - close) + focus * close * 0.69,
            0.03 - close * 0.065,
            0.495 + 0.265 * close - 0.356 * bass,
        ];
        let mut lens = Lens::new(
            aim,
            yaw,
            tilt,
            4.15 - 2.15 * close,
            2.75 - (1.82 - self.spread.value * 0.54) * close + 1.40 * bass,
            [542., 353.],
        );
        // Fit all three envelopes during manual inspection. The automatic
        // close-up intentionally lets the case extend beyond the frame.
        if self.manual && !self.pinned {
            let mut zoom = 1f32;
            for (lo, hi) in [
                ([-0.61, -0.26, 0.], [0.61, 0.42, 0.96]),
                ([-0.49, -0.5, 0.], [0.49, 0.30, 0.3]),
                ([0.67, 0.05, 0.], [1.41, 0.58, 1.05]),
            ] {
                for i in 0..8 {
                    let p = std::array::from_fn(|j| if i & (1 << j) == 0 { lo[j] } else { hi[j] });
                    let q = lens.project(p);
                    zoom =
                        zoom.max(((q.x - 560.).abs() / 535.).max((q.y - 350.).abs() / 325.) as f32);
                }
            }
            lens.camera.0[12] /= zoom;
        }
        lens
    }
}
fn key_id(m: usize, n: u8) -> usize {
    if m == 2 {
        PEDALS + (n - 36) as usize
    } else {
        1 + MANUAL * m + (n - 24) as usize
    }
}
fn key(id: usize) -> (usize, u8) {
    if id >= PEDALS {
        (2, 36 + (id - PEDALS) as u8)
    } else {
        ((id - 1) / MANUAL, 24 + ((id - 1) % MANUAL) as u8)
    }
}

pub(in crate::mac::ui) struct ConsoleRig {
    model: Model,
    gpu: Option<studio::Studio>,
    pixels: Vec<u32>,
    last_frame: Option<(Camera, bool)>,
    depth: Vec<f32>,
    tracking: Tracking,
    last: Instant,
    presentation: Option<f64>,
    xray: bool,
    lens: Lens,
}
impl ConsoleRig {
    pub fn new() -> Self {
        let model = Model::read();
        let tracking = Tracking {
            last_played: 10.,
            hands_idle: 10.,
            ..Tracking::default()
        };
        Self {
            gpu: studio::Studio::new(&model),
            pixels: vec![0; WIDTH * HEIGHT],
            last_frame: None,
            depth: Vec::new(),
            lens: tracking.lens(false),
            model,
            tracking,
            last: Instant::now(),
            presentation: None,
            xray: false,
        }
    }
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        let t = &mut self.tracking;
        if !t.manual {
            t.yaw = self.lens.camera.0[1].asin();
            t.pitch = self.lens.camera.0[10].asin();
            t.manual = true;
            t.pinned = t.close.value > 0.5;
        }
        t.yaw = (t.yaw + dx as f32 * 0.005).clamp(-1.12, 1.12);
        t.pitch = (t.pitch + dy as f32 * 0.004).clamp(0.12, 1.08);
        self.lens = t.lens(self.xray);
    }
    pub fn toggle(&mut self) {
        let t = &mut self.tracking;
        t.pinned = !t.manual && !t.pinned;
        t.manual = false;
    }
    pub fn advance(&mut self, time: Option<f64>, p: Panel, m: Motion, xray: bool, frozen: bool) {
        let dt = match (time, self.presentation) {
            (Some(now), Some(prev)) if now > prev => (now - prev) as f32,
            _ => self.last.elapsed().as_secs_f32(),
        };
        self.last = Instant::now();
        self.presentation = time;
        self.step(dt.min(0.05), p, m, xray, frozen)
    }
    fn step(&mut self, dt: f32, p: Panel, m: Motion, xray: bool, frozen: bool) {
        self.xray = xray;
        if !frozen {
            self.tracking.step(dt, m, &self.model)
        }
        self.lens = self.tracking.lens(xray);
        for i in 1..STOPS {
            let (manual, n) = key(i);
            let down = if n < 36 {
                p[UPPER + manual] == n - 24
            } else {
                m.held[manual] & (1 << (n - 36)) != 0
            };
            let prev = self.model.parts[i].value;
            let goal = f32::from(down);
            let delta = (if down { 47. } else { 22. }) * dt;
            let value = goal.clamp(prev - delta, prev + delta);
            let lit = if xray && n >= 36 {
                if manual == 1 {
                    -value
                } else {
                    value
                }
            } else {
                0.
            };
            self.model.pose(i, value, lit);
        }
        for i in 0..38 {
            self.model.pose(STOPS + i, p[i] as f32 / 8., 0.)
        }
        for (index, control) in SWITCHES.iter().copied().enumerate() {
            self.model.pose(
                TABS + index,
                p[control] as f32 / rhodium::organ::limit(control) as f32,
                0.,
            );
        }
        if xray {
            self.model.pose(223, m.rotors[0].0, 0.);
            self.model.pose(224, m.rotors[1].0, 0.);
            self.model.pose(GENERATOR, m.shaft, 0.);
            self.model.pose(SCAN + 1, m.scanner, 0.);
        }
    }
    fn views(&self) -> [(Lens, Range<usize>); 4] {
        let indices = |r| self.model.indices(r);
        let empty = (self.lens, 0..0);
        if !self.xray {
            return [
                (self.lens, indices(0..COVER + 1)),
                empty.clone(),
                empty.clone(),
                empty,
            ];
        }
        [
            (self.lens, indices(0..COVER)),
            (self.lens, indices(COVER + 1..GENERATOR)),
            (
                Lens::new([0., 0., 0.], 0.32, 0.14, 1.68, 2.31, [120., 138.]),
                indices(GENERATOR..SCAN),
            ),
            (
                Lens::new([0., 0., 0.], -0.32, 0.19, 1.70, 2.32, [891., 138.]),
                indices(SCAN..230),
            ),
        ]
    }
    pub fn speaker(&self, upper: bool) -> Point {
        self.lens.project([
            if upper { 1.065 } else { 1.18 },
            0.19,
            if upper { 0.853 } else { 0.275 },
        ])
    }
    pub fn key_front(&self, m: usize, n: u8) -> Point {
        let joint = &self.model.parts[key_id(m, n)];
        let sharp = black(n);
        let mut point = joint.pivot;
        point[1] -= match (m, sharp) {
            (2, true) => 0.363,
            (2, false) => 0.604,
            (_, true) => 0.105,
            _ => 0.15,
        };
        point[2] += if m == 2 {
            // The pedal fan spreads towards the player.
            point[0] *= 1. + if sharp { 0.019 } else { 0.04 };
            if sharp {
                0.020
            } else {
                0.016
            }
        } else if sharp {
            0.014
        } else {
            0.008
        };
        let (s, c) = (joint.angle * joint.value).sin_cos();
        self.lens.project(add(
            joint.pivot,
            rotate(add(point, joint.pivot, -1.), joint.axis, s, c),
            1.,
        ))
    }
    fn frame(&mut self) -> &mut [u32] {
        let pose = (self.lens.camera, self.xray);
        if self.model.dirty.is_empty() && self.last_frame == Some(pose) {
            return &mut self.pixels;
        }
        self.last_frame = Some(pose);
        let views = self.views();
        if !self
            .gpu
            .as_mut()
            .is_some_and(|g| g.draw(&mut self.model, &views, &mut self.pixels))
        {
            self.gpu = None;
            self.depth.resize(WIDTH * HEIGHT, 0.);
            studio::software(&self.model, &views, &mut self.pixels, &mut self.depth);
            self.model.dirty = Range {
                start: self.model.posed.len(),
                end: 0,
            };
        }
        &mut self.pixels
    }
}

pub(in crate::mac::ui) enum Hit {
    Key(usize, u8),
    Control(usize),
}
impl ConsoleRig {
    /// Cast through the camera actually presented, including its off-centre
    /// projection. Casework can occlude a key, and a raised sharp covers the
    /// neighbouring naturals. Never use a screen-aligned keyboard rectangle.
    fn picked_id(&self, p: Point) -> Option<usize> {
        let pos = |q| {
            self.lens
                .camera
                .world([(p.x * X as f64 / W) as f32, (p.y * Y as f64 / H) as f32, q])
        };
        let a = pos(1.);
        let dir = add(pos(0.5), a, -1.);
        let eye = add(a, dir, -1.);
        let mut nearest = f32::INFINITY;
        let mut found = None;
        let cross = |u: Vertex, v: Vertex| {
            [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]
        };
        for (id, part) in self.model.parts[..GENERATOR].iter().enumerate() {
            if (id == COVER && self.xray) || (id > COVER && !self.xray) {
                continue;
            }
            for face in self.model.indices[part.indices.clone()].as_chunks::<3>().0 {
                let v = |i: usize| self.model.posed[face[i] as usize].xyz;
                let (o, x, y) = (v(0), v(1), v(2));
                let e = add(x, o, -1.);
                let f = add(y, o, -1.);
                let h = cross(dir, f);
                let det = dot(e, h);
                if det.abs() < 1e-10 {
                    continue;
                }
                let d = add(eye, o, -1.);
                let u = dot(d, h) / det;
                if !(0. ..=1.).contains(&u) {
                    continue;
                }
                let q = cross(d, e);
                let v = dot(dir, q) / det;
                if v < 0. || u + v > 1. {
                    continue;
                }
                let t = dot(f, q) / det;
                if t > 0. && t < nearest {
                    nearest = t;
                    found = Some(id);
                }
            }
        }
        found
    }
    pub fn pick(&self, p: Point) -> Option<Hit> {
        let id = self.picked_id(p)?;
        if id == 0 || id >= COVER {
            return None;
        }
        if id < STOPS {
            let (m, n) = key(id);
            Some(Hit::Key(m, n))
        } else {
            Some(Hit::Control(if id < TABS {
                id - STOPS
            } else {
                SWITCHES[id - TABS]
            }))
        }
    }
    pub unsafe fn draw(&mut self, g: Id, bounds: Rect) {
        let (o, z) = crate::mac::ui::organ::fit(bounds);
        let r = rect(o.x, o.y, W * z, H * z);
        let ctx = canvas(self.frame(), WIDTH, HEIGHT);
        let image = CGBitmapContextCreateImage(ctx);
        CGContextSaveGState(g);
        CGContextTranslateCTM(g, 0., bounds.s.h);
        CGContextScaleCTM(g, 1., -1.);
        CGContextDrawImage(g, r, image);
        CGContextRestoreGState(g);
        CGImageRelease(image);
        CGContextRelease(ctx);
    }
}

#[cfg(test)]
mod tests;
