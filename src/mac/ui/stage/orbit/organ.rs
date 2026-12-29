//! The two manuals, stop rail, pedal clavier and cabinet share a perspective
//! camera. The generator and scanner are magnified in separate X-ray views.
use super::*;
use director::{ease, Axis};
use rhodium::organ::{
    pickup, wheel, Motion, Panel, EXPRESSION, FAST, FAST_DECAY, GREAT_VIB, PERC, QUIET, RUN,
    SCANNER, SOFT, START, SWELL_VIB, TEETH, THIRD, UPPER, WHEELS,
};
use std::ops::Range;
mod legends;
mod software;
mod studio;
const DATA: &[u8] = include_bytes!("../../../../../assets/organ.r3d");
const WIDTH: usize = 2240;
const HEIGHT: usize = 1400;
// Same articulation order as art/organ.py. The twelve reverse keys
// precede each set of 88 musical keys and have independent hit targets.
const PRESETS: usize = rhodium::organ::PRESETS.len();
const MANUAL: usize = PRESETS + KEYS;
const PEDALS: usize = 1 + 2 * MANUAL;
const STOPS: usize = PEDALS + 25;
const TABS: usize = STOPS + 38;
const COVER: usize = TABS + SWITCHES.len();
const SHAFT: usize = COVER + 4;
const PICKUPS: usize = SHAFT + 1;
const GENERATOR: usize = PICKUPS + WHEELS;
const HUB: usize = GENERATOR + 8;
const COIL: usize = HUB + 1;
const SCAN: usize = COIL + 1;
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
// The exporter keeps each object's triangles together. Bound short runs
// in the rest mesh once so a glissando skips most of the case and hardware.
const PICK_BATCH: usize = 96 * 3;
struct Bounds {
    lo: Vertex,
    hi: Vertex,
}
impl Bounds {
    fn of(points: &[Surface], indices: &[u32]) -> Self {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for &index in indices {
            let p = points[index as usize].xyz;
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        // Allow a little roundoff between posing a vertex and unposing a ray.
        Self {
            lo: lo.map(|x| x - 1e-5),
            hi: hi.map(|x| x + 1e-5),
        }
    }
    fn intersects(&self, eye: Vertex, dir: Vertex, mut far: f32) -> bool {
        let mut near = 0f32;
        for i in 0..3 {
            if dir[i] == 0. {
                if eye[i] < self.lo[i] || eye[i] > self.hi[i] {
                    return false;
                }
                continue;
            }
            let a = (self.lo[i] - eye[i]) / dir[i];
            let b = (self.hi[i] - eye[i]) / dir[i];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return false;
            }
        }
        true
    }
}

struct Joint {
    batches: Vec<Bounds>,
    points: Range<usize>,
    indices: Range<usize>,
    pivot: Vertex,
    axis: Vertex,
    angle: f32,
    slide: Vertex,
    value: f32,
    lit: f32,
}
impl Joint {
    fn rest_ray(&self, eye: Vertex, dir: Vertex) -> (Vertex, Vertex) {
        if self.value == 0. {
            return (eye, dir);
        }
        let base = add(self.pivot, self.slide, self.value);
        let (s, c) = (-self.angle * self.value).sin_cos();
        let undo = |v| rotate(v, self.axis, s, c);
        (add(self.pivot, undo(add(eye, base, -1.)), 1.), undo(dir))
    }
}
struct Model {
    parts: Vec<Joint>,
    indices: Vec<u32>,
    rest: Vec<Surface>,
    posed: Vec<Surface>,
    dirty: [bool; SCAN + 2],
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
                batches: indices[start..]
                    .chunks(PICK_BATCH)
                    .map(|batch| Bounds::of(&rest, batch))
                    .collect(),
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
        assert!(r.0.is_empty() && parts.len() == SCAN + 2);
        Self {
            parts,
            indices,
            posed: rest.clone(),
            dirty: [false; SCAN + 2],
            rest,
        }
    }
    fn pose(&mut self, id: usize, value: f32, lit: f32) {
        let joint = &mut self.parts[id];
        if joint.value == value && joint.lit == lit {
            return;
        }
        joint.lit = lit;
        self.dirty[id] = true;
        if joint.value == value {
            for p in &mut self.posed[joint.points.clone()] {
                p.finish[3] = lit;
            }
            return;
        }
        joint.value = value;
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
    // A key at one end and the scanner at the other must not upload the
    // intervening cabinet. Keep short gaps in a single transfer.
    fn changes(&self, mut upload: impl FnMut(Range<usize>)) {
        let mut span = 0..0;
        for (part, &changed) in self.parts.iter().zip(&self.dirty) {
            if !changed {
                continue;
            }
            if span.is_empty() || part.points.start > span.end + 256 {
                if !span.is_empty() {
                    upload(span);
                }
                span = part.points.clone();
            } else {
                span.end = part.points.end;
            }
        }
        if !span.is_empty() {
            upload(span);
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
    overscan: f32,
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
                let n = LOW + notes.trailing_zeros() as u8;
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
    fn lens(&self, xray: bool, columns: bool) -> Lens {
        let arc = (self.time * std::f32::consts::TAU / 40.).sin();
        let close = ease(self.close.value);
        let focus = self.focus.value;
        if xray {
            let (width, center) = if columns {
                (4.97, [552., 382.])
            } else {
                (3.46, [545., 435.])
            };
            return Lens::new(
                [0.38 + focus * 0.108, 0.07, 0.51],
                -0.17 + 0.052 * arc + 0.118 * focus,
                0.205,
                4.68,
                width,
                center,
            );
        }
        let bass = self.bass.value * close;
        let yaw = if self.manual {
            self.yaw
        } else {
            // Keep the end cheek clear of C8 and the depressed preset B
            // clear of A0 at the furthest point of the idle orbit.
            0.31 + 0.092 * arc - 0.207 * close + focus * 0.28
        };
        let tilt = if self.manual {
            self.pitch
        } else {
            0.38 + 0.25 * close - 0.13 * bass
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
        lens.camera.0[12] /= 1. + self.overscan;
        lens
    }
}
// There are still 25 physical pedals. Show outlying MIDI notes on the
// closest matching pedal by octave, keeping the original pitch in audio.
fn pedal_key(n: u8) -> u8 {
    match n {
        ..36 => 36 + n % 12,
        36..=60 => n,
        _ => 49 + (n - 49) % 12,
    }
}
// Preset indices 0..12 sit outside the musical range LOW..=HIGH.
fn key_id(m: usize, n: u8) -> usize {
    if m == 2 {
        PEDALS + (pedal_key(n) - 36) as usize
    } else {
        let offset = if n < LOW {
            n as usize
        } else {
            PRESETS + (n - LOW) as usize
        };
        1 + MANUAL * m + offset
    }
}
fn key(id: usize) -> (usize, u8) {
    if id >= PEDALS {
        (2, 36 + (id - PEDALS) as u8)
    } else {
        let offset = (id - 1) % MANUAL;
        let n = if offset < PRESETS {
            offset as u8
        } else {
            LOW + (offset - PRESETS) as u8
        };
        ((id - 1) / MANUAL, n)
    }
}

pub(in crate::mac::ui) struct ConsoleRig {
    model: Model,
    gpu: Option<studio::Studio>,
    pixels: Vec<u32>,
    rows: Range<usize>,
    last_frame: Option<(Camera, bool)>,
    software: software::Renderer,
    tracking: Tracking,
    last: Instant,
    presentation: Option<f64>,
    xray: bool,
    profile: usize,
    columns: bool,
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
            rows: 0..HEIGHT,
            last_frame: None,
            software: software::Renderer::default(),
            lens: tracking.lens(false, false),
            model,
            tracking,
            last: Instant::now(),
            presentation: None,
            xray: false,
            profile: GENERATOR,
            columns: false,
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
        self.lens = t.lens(self.xray, self.columns);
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
    fn step(&mut self, dt: f32, p: Panel, mut m: Motion, xray: bool, frozen: bool) {
        // Resolve sound sources before folding the 88-note pedal input onto
        // the 25 physical pedals. Several keys can light the same pickup.
        if xray {
            self.light_pickups(p, &m);
        }
        let mut pedals = m.held[2];
        m.held[2] = 0;
        while pedals != 0 {
            let n = LOW + pedals.trailing_zeros() as u8;
            m.held[2] |= 1 << (pedal_key(n) - LOW);
            pedals &= pedals - 1;
        }
        self.xray = xray;
        if !frozen {
            self.tracking.step(dt, m, &self.model)
        }
        self.lens = self.tracking.lens(xray, self.columns);
        for i in 1..STOPS {
            let (manual, n) = key(i);
            let down = if n < LOW {
                p[UPPER + manual] == n
            } else {
                m.held[manual] & (1 << (n - LOW)) != 0
            };
            let prev = self.model.parts[i].value;
            let goal = f32::from(down);
            let delta = (if down { 47. } else { 22. }) * dt;
            let value = goal.clamp(prev - delta, prev + delta);
            let lit = if xray && n >= LOW {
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
            self.model.pose(COVER + 1, m.rotors[0].0, 0.);
            self.model.pose(COVER + 2, m.rotors[1].0, 0.);
            self.model.pose(SHAFT, m.shaft, 0.);
            let (manual, n) = m.last;
            let family = pickup(wheel(manual, n.clamp(LOW, HIGH), 2)) / 12;
            if self.profile != GENERATOR + family {
                self.profile = GENERATOR + family;
                self.last_frame = None;
            }
            self.model.pose(self.profile, m.shaft, 0.);
            self.model.pose(HUB, m.shaft, 0.);
            self.model.pose(SCAN + 1, m.scanner, 0.);
        }
    }
    fn light_pickups(&mut self, p: Panel, m: &Motion) {
        let mut light = [0f32; WHEELS];
        for (manual, mut held) in m.held.into_iter().enumerate() {
            let bars = p.bars(manual);
            let color = if manual == 1 { -1. } else { 1. };
            while held != 0 {
                let n = LOW + held.trailing_zeros() as u8;
                held &= held - 1;
                let mut tap = |bar, level: f32| {
                    let i = pickup(wheel(manual, n, bar));
                    if level > light[i].abs() {
                        light[i] = color * level;
                    }
                };
                for (bar, amount) in bars.into_iter().enumerate() {
                    if amount > 0 {
                        tap(bar, 0.25 + 0.75 * f32::from(amount) / 8.);
                    }
                }
                if manual == 0 && p.percussion() {
                    tap(3 + p[THIRD] as usize, m.percussion);
                }
            }
        }
        for (i, value) in light.into_iter().enumerate() {
            self.model.pose(PICKUPS + i, 0., value * m.speed);
        }
    }
    pub fn columns(&self) -> bool {
        self.columns
    }
    pub fn layout(&mut self, b: Rect, xray: bool, p: Panel, m: Motion) {
        // The settings button can toggle a cutaway between display ticks.
        // Change both the rendered view and the captions on that frame.
        if self.xray != xray {
            self.step(0., p, m, xray, true);
        }
        let columns = xray && (b.s.h < 474. || b.s.w > 2.14 * b.s.h);
        let (_, _, margin) = self.framing(b);
        if self.columns != columns || self.tracking.overscan != margin {
            self.tracking.overscan = margin;
            self.columns = columns;
            self.lens = self.tracking.lens(xray, columns);
        }
        // In a short window the top and bottom of the 3D image can be
        // well outside the viewport. Leave a border for image filtering.
        let (o, z) = self.fit(b);
        let row = |y: f64| ((y - o.y) * HEIGHT as f64 / (H * z)) as usize;
        let rows = row(0.).saturating_sub(4).min(HEIGHT)..row(b.s.h).saturating_add(5).min(HEIGHT);
        if self.rows.start > rows.start || self.rows.end < rows.end {
            self.last_frame = None;
        }
        self.rows = rows;
    }
    fn framing(&self, b: Rect) -> (f64, f64, f32) {
        let w = b.s.w;
        let h = b.s.h;
        if self.xray && self.columns {
            // Crop empty space above and below the three columns.
            let z = (w / W).min(h / 430.);
            (z, (h - H * z) * 0.5, 0.)
        } else {
            // Widen the manual close-up in landscape windows. Keep the
            // full case for the pedalboard, the idle orbit and X-ray.
            let hands = if self.xray {
                0.
            } else {
                f64::from(ease(self.tracking.close.value) * (1. - self.tracking.bass.value))
            };
            let top = 64. + 36. * hands;
            let span = H - 144. * hands;
            let z = (w / W).min(h / span).min((h - 60.).max(1.) / (span - 64.));
            let y = ((h - H * z) * 0.5).max(60. - top * z);
            // Extend the lens into unused space around the 16:10 raster.
            // The matching enlargement in fit() preserves key size and
            // position. Limit the extra field to keep the image sharp.
            let gap = y.max(h - H * z - y).max(0.);
            let cover = (w / W).max(z + 2. * gap / H);
            let margin = (cover / z.max(0.001) - 1.).clamp(0., 0.8 * hands.max(0.));
            (z, y, margin as f32)
        }
    }
    /// The image, projected captions and pointer rays use the same rectangle.
    pub fn fit(&self, b: Rect) -> (Point, f64) {
        let (z, y, _) = self.framing(b);
        let scale = z * (1. + f64::from(self.tracking.overscan));
        (
            pt((b.s.w - W * scale) * 0.5, y - (scale - z) * H * 0.5),
            scale,
        )
    }
    pub fn to_stage(&self, p: Point, b: Rect) -> Point {
        let (o, z) = self.fit(b);
        pt((p.x - o.x) / z, (p.y - o.y) / z)
    }
    fn wheel_lens(&self) -> Lens {
        let (width, center) = if self.columns {
            (2.29, [115., 294.])
        } else {
            (2.05, [146., 142.])
        };
        Lens::new([0.098, 0., 0.], -0.26, 0.025, 1.8, width, center)
    }
    fn scanner_lens(&self) -> Lens {
        let (width, center) = if self.columns {
            (2.28, [939., 294.])
        } else {
            (2.06, [907., 142.])
        };
        Lens::new([0., -0.022, 0.], 0.17, 0.04, 1.80, width, center)
    }
    fn views(&self) -> [(Lens, Range<usize>); 5] {
        let indices = |r| self.model.indices(r);
        let empty = (self.lens, 0..0);
        if !self.xray {
            return [
                (self.lens, indices(0..COVER + 1)),
                empty.clone(),
                empty.clone(),
                empty.clone(),
                empty,
            ];
        }
        [
            (self.lens, indices(0..COVER)),
            (self.lens, indices(COVER + 1..GENERATOR)),
            (self.wheel_lens(), indices(self.profile..self.profile + 1)),
            (self.wheel_lens(), indices(HUB..SCAN)),
            (self.scanner_lens(), indices(SCAN..SCAN + 2)),
        ]
    }
    /// Air gap between the passing tooth and the pole. This is the same
    /// scalloped profile, in metres, that art/organ.py mills into the rim.
    pub fn air_gap(&self) -> (usize, Point, Point) {
        let teeth = TEETH[self.profile - GENERATOR];
        let turn = self.model.parts[self.profile].value;
        let mut wave = (std::f32::consts::TAU * turn * teeth as f32).cos();
        if teeth >= 8 {
            wave *= 1.21 - 0.21 * wave * wave;
        }
        let depth = (0.236 / teeth as f32).min(0.024);
        let edge = 0.085 - depth * 0.5 * (1. - wave);
        let lens = self.wheel_lens();
        (
            teeth,
            lens.project([edge, 0., 0.]),
            lens.project([0.092, 0., 0.]),
        )
    }
    pub fn scanner_tip(&self, trail: f32) -> Point {
        let turn = self.model.parts[SCAN + 1].value - trail;
        let (s, c) = (std::f32::consts::TAU * turn).sin_cos();
        self.scanner_lens().project([0.055 * s, -0.051, 0.055 * c])
    }
    pub fn pickup_lights(&self) -> impl Iterator<Item = (Point, f32)> + '_ {
        self.model.parts[PICKUPS..GENERATOR]
            .iter()
            .filter(|p| p.lit.abs() > 0.01)
            .map(|p| (self.lens.project(p.pivot), p.lit))
    }
    pub fn generator(&self) -> Point {
        self.lens.project([-0.3575, 0.194, 0.396])
    }
    pub fn cabinet_anchor(&self, i: usize) -> Point {
        self.lens.project(
            [
                [1.04, 0.275, 0.841],
                [1.301, 0.194, 0.603],
                [1.146, 0.139, 0.417],
            ][i],
        )
    }
    /// Follow the open bell and the centre of the drum's mouth. A positive
    /// trail always moves back in time, including on the reverse rotor.
    pub fn speaker(&self, i: usize, trail: f32) -> (Point, f64) {
        let (radius, height, direction) = if i == 0 {
            (0.193, 0.871, 1.)
        } else {
            (0.205, 0.281, -1.)
        };
        let joint = &self.model.parts[COVER + 1 + i];
        let (s, c) = ((joint.value - direction * trail) * std::f32::consts::TAU).sin_cos();
        let tip = add(joint.pivot, [radius * s, -radius * c, height], 1.);
        let facing = s * self.lens.camera.0[1] + c * self.lens.camera.0[0];
        (self.lens.project(tip), f64::from(facing))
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
        if !self.model.dirty.contains(&true) && self.last_frame == Some(pose) {
            return &mut self.pixels;
        }
        self.last_frame = Some(pose);
        let views = self.views();
        if !self
            .gpu
            .as_mut()
            .is_some_and(|g| g.draw(&self.model, &views, &mut self.pixels, self.rows.clone()))
        {
            self.gpu = None;
            self.pixels.truncate(software::W * software::H);
            self.software.draw(&self.model, &views, &mut self.pixels);
        }
        self.model.dirty.fill(false);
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
            let (origin, direction) = part.rest_ray(eye, dir);
            let batches = self.model.indices[part.indices.clone()].chunks(PICK_BATCH);
            for (bounds, batch) in part.batches.iter().zip(batches) {
                if !bounds.intersects(origin, direction, nearest) {
                    continue;
                }
                for face in batch.as_chunks::<3>().0 {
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
        let (o, z) = self.fit(bounds);
        let rows = self.rows.clone();
        let pixels = self.frame();
        // Give Core Graphics only the valid portion of the image. The
        // software renderer always returns its complete, smaller frame.
        let (width, height, rows) = if pixels.len() == WIDTH * HEIGHT {
            (WIDTH, HEIGHT, rows)
        } else {
            (software::W, software::H, 0..software::H)
        };
        if rows.is_empty() {
            return;
        }
        let dy = H * z / height as f64;
        let r = rect(
            o.x,
            bounds.s.h - o.y - rows.end as f64 * dy,
            W * z,
            rows.len() as f64 * dy,
        );
        let ctx = canvas(
            &mut pixels[rows.start * width..rows.end * width],
            width,
            rows.len(),
        );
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
