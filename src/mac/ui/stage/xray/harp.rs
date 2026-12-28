//! The open harp and its detail use the same local dimensions in mm.
//! Compress the range of tine lengths and exaggerate clearances for legibility.
use super::*;

#[repr(C)]
#[derive(Clone, Copy)]
pub(in crate::mac::ui::stage) struct Point3 {
    pub color: [u8; 4],
    pub pos: Vertex,
}

pub(in crate::mac::ui::stage) struct Mesh {
    pub points: Vec<Point3>,
    x: f32,
    detail: bool,
}

fn tint(a: u32, b: u32, t: f32) -> u32 {
    blend(a, b, t) & 0xffffff
}
fn shade(a: u32, t: f32) -> u32 {
    tint(0, a, t)
}

impl Mesh {
    pub(super) fn new(detail: bool) -> Self {
        Self {
            points: Vec::new(),
            x: 0.,
            detail,
        }
    }

    pub(super) fn clear(&mut self) {
        self.points.clear();
        self.x = 0.;
    }
    fn world(&self, [x, y, z]: Vertex) -> Vertex {
        [self.x + x * 0.001, 0.020 + y * 0.001, 0.782 + z * 0.001]
    }
    fn quad(&mut self, corners: [Vertex; 4], a: u32, b: u32) {
        for (p, col) in corners.into_iter().zip([a, a, b, b]) {
            let [_, r, g, b] = col.to_be_bytes();
            self.points.push(Point3 {
                color: [r, g, b, 255],
                pos: self.world(p),
            });
        }
    }
    // The side elevation looks from +x. The wider view sees both flanks
    // at opposite ends of the keybed. Neither camera sees the underside.
    fn beam(&mut self, start: [f32; 2], end: [f32; 2], w: f32, h: f32, col: u32) {
        let [a, b] = start;
        let [c, d] = end;
        let w = w * 0.5;
        let h = h * 0.5;
        let side = [
            [-w, a, b - h],
            [-w, c, d - h],
            [-w, c, d + h],
            [-w, a, b + h],
        ];
        if !self.detail {
            self.quad(side, shade(col, 0.26), shade(col, 0.68));
        }
        self.quad(
            side.map(|[_, y, z]| [w, y, z]),
            shade(col, 0.32),
            shade(col, 0.90),
        );
        self.quad(
            [[-w, a, b + h], [-w, c, d + h], [w, c, d + h], [w, a, b + h]],
            col,
            shade(col, 0.74),
        );
        self.quad(
            [[-w, a, b - h], [w, a, b - h], [w, a, b + h], [-w, a, b + h]],
            shade(col, 0.19),
            shade(col, 0.55),
        );
    }
    fn block(&mut self, y: f32, z: f32, size: Vertex, col: u32) {
        let [w, l, h] = size;
        self.beam([y - l * 0.5, z], [y + l * 0.5, z], w, h, col);
    }

    // Turned metal, with a dark reflection below the key light and a thin
    // return along the lower rim. Axis 1 runs along the vibrating tine.
    fn cylinder(&mut self, centre: Vertex, axis: usize, len: f32, r: f32, col: u32) {
        let mut ends = [centre; 2];
        ends[0][axis] -= len * 0.5;
        ends[1][axis] += len * 0.5;
        let mut prev = ends;
        let mut last = 0;
        for k in 0..=20 {
            let (s, c) = (k as f32 * std::f32::consts::TAU / 20.).sin_cos();
            let mut edge = ends;
            for p in &mut edge {
                p[(axis + 1) % 3] += c * r;
                p[(axis + 2) % 3] += s * r;
            }
            let light = match axis {
                0 => s,
                1 => c,
                _ => -s,
            };
            let peak = (1. - (light - 0.60).abs() * 5.).max(0.);
            let rim = (1. - (light + 0.79).abs() * 6.).max(0.);
            let color = tint(
                shade(col, 0.39 + 0.35 * light + 0.32 * rim),
                0xfff5db,
                0.80 * peak,
            );
            if k > 0 {
                self.quad([prev[0], prev[1], edge[1], edge[0]], last, color);
                let j = usize::from(axis != 1);
                self.quad(
                    [ends[j], ends[j], edge[j], prev[j]],
                    shade(col, 0.34),
                    shade(col, 0.77),
                );
            }
            prev = edge;
            last = color;
        }
    }

    pub(super) fn frame(&mut self) {
        self.block(67., 14., [1340., 356., 6.], 0x121418);
        for (y, z, l, h, c) in [
            (234., 29., 24., 30., 0x38393b),
            (245., 43., 6., 3., 0xada597),
            (198., 24., 48., 9., 0x60514b),
            (156., 28., 5., 4., 0x8b3428),
            (-52., 36., 40., 33., 0x453a33),
            (-61., 54., 4., 3., 0xb9956a),
            (-82., 24., 23., 13., 0x383638),
            (-98., 25., 8., 4., 0x8b3428),
        ] {
            self.block(y, z, [1310., l, h], c);
        }
        for x in [-0.655, 0.655] {
            self.x = x;
            self.block(68., 34., [25., 355., 38.], 0x343332);
            self.block(68., 54., [4., 355., 2.], 0x837d73);
            for y in [-81., 217.] {
                self.cylinder([0., y, 55.], 2, 3., 5., 0xc6b8a8);
            }
        }
    }

    pub(super) fn action(&mut self, i: usize, x: f32, a: Action) -> [Vertex; 4] {
        self.x = x;
        let detail = self.detail;
        let end = tip(i);
        let bend = a.bend(i);
        let hit = a.hammer();
        let hot = a.energy.sqrt();
        let reflection = (0.5 + 0.5 * (x * 14. + 0.7).cos()).powi(3);
        let steel = tint(if detail { 0xe2e7eb } else { 0x889198 }, 0xffdd8b, hot);
        let copper = tint(if detail { 0xdd713b } else { 0x7a4027 }, 0xffbe6c, hot);
        let bar = tint(
            if detail {
                0xe9c389
            } else {
                tint(0x58595a, 0x998876, reflection)
            },
            0xffda78,
            hot,
        );
        let tip = tint(if detail { 0xd46a45 } else { 0x833a29 }, 0xffca77, hot);
        let height = 41. + hit * 20.;
        let felt = 60. - a.lift * 16.;
        let pad = end - 36.;
        // Hammer shank and rubber tip, then the leaf and damper felt.
        self.beam([-83., 25.], [0., height - 14.], 8., 8., 0x8b7970);
        self.block(0., height - 11., [10., 14., 6.], 0xc69a63);
        self.block(0., height - 4., [9., 10., 8.], tip);
        self.beam([pad, felt - 14.], [end + 23., 23.], 8., 3., steel);
        self.block(pad, felt - 7., [10., 14., 14.], 0xf1dbb5);
        self.block(-37., 70., [11., 25., 25.], bar);
        if i >= 7 {
            let mid = (end - 60.) * 0.5;
            self.block(mid, 85., [8., end + 42., 5.], bar);
            // Bevel catches the long studio light.
            self.x += 0.0037;
            self.block(
                mid,
                87.,
                [1., end + 42., 1.],
                tint(bar, 0xfff1c9, if detail { 0.88 } else { 0.22 + hot * 0.65 }),
            );
            self.x = x;
        }
        // A cantilever has a stationary root, zero slope at the clamp and
        // its greatest excursion (and a weighted tuning spring) at the tip.
        let tine = |t: f32| [-25. + (end + 25.) * t, 62. + bend * t * t * (1.5 - 0.5 * t)];
        let n = if detail { 16 } else { 3 };
        for j in 0..n {
            let [u, v] = [j, j + 1].map(|k| tine(k as f32 / n as f32));
            if detail {
                // No internal end caps along the continuous shaft.
                for (lo, hi, a, b) in [
                    (-1.6, 0., 0.22, 0.69),
                    (0., 1.1, 1., 0.94),
                    (1.1, 1.6, 0.80, 0.51),
                ] {
                    self.quad(
                        [
                            [-1., u[0], u[1] + lo],
                            [-1., v[0], v[1] + lo],
                            [-1., v[0], v[1] + hi],
                            [-1., u[0], u[1] + hi],
                        ],
                        shade(steel, a),
                        shade(steel, b),
                    );
                }
            } else {
                self.beam(u, v, 2.8, 2.6, steel);
            }
        }
        if detail {
            self.block(pad, felt - 13., [11., 16., 2.5], 0x9c332c);
            self.block(end + 23., 23., [12., 8., 6.], 0x665945);
            self.cylinder([0., end + 23., 26.], 2, 2., 3., steel);
            self.x = 0.004;
            self.beam([-82., 26.], [0., height - 13.], 1., 1., 0xd2b089);
            self.x = 0.;
            self.cylinder([0., -82., 25.], 0, 13., 7., bar);
            self.cylinder([7., -82., 25.], 0, 2., 3.2, steel);
            self.cylinder([6., -38., 68.], 0, 3., 6., 0x39332e);
            self.cylinder([8., -38., 68.], 0, 2., 4.5, steel);
            self.x = 0.009;
            self.beam([-41., 66.], [-35., 70.], 1., 1.2, 0x2a2523);
            self.x = 0.;
            self.cylinder([0., -38., 86.], 2, 8., 7., steel);
            self.block(-38., 90., [2., 12., 1.], 0x4e463f);
            self.cylinder([0., -25., 62.], 1, 10., 5., steel);
            for k in 0..9 {
                let [y, z] = tine(0.86 + k as f32 * 0.012);
                self.cylinder([0., y, z], 1, 1.28, 3.3, steel);
            }
            // Bobbin, magnetic pole, lacquered winding and end caps.
            for (dy, len, r, col) in [
                (11., 12., 4., steel),
                (20., 6., 14., 0x494752),
                (42., 40., 11., copper),
                (64., 6., 14., 0x494752),
                (73., 12., 5., steel),
            ] {
                self.cylinder([0., end + dy, 62.], 1, len, r, col);
            }
            for j in 0..27 {
                self.cylinder([0., end + 23. + j as f32 * 1.4, 62.], 1, 0.88, 11.6, copper);
            }
        } else {
            let z = if i >= 7 { 88. } else { 83. };
            self.cylinder([0., -37., z], 2, 3., 3.8, steel);
            self.block(-37., z + 1.5, [1., 5., 1.], 0x222327);
            // Longitudinal sheen and a brighter edge on sounding forks.
            if i >= 7 {
                let glint = tint(0x93856f, 0xffebb1, hot);
                self.quad(
                    [
                        [-3., -22., 87.6],
                        [3., -22., 87.6],
                        [3., end - 10., 87.6],
                        [-3., end - 10., 87.6],
                    ],
                    shade(bar, 0.36),
                    glint,
                );
            }
            self.block(end - 13., 62. + bend * 0.85, [5., 12., 5.], steel);
            self.block(end + 12., 62., [5., 16., 6.], steel);
            self.block(end + 40., 62., [11., 43., 13.], 0x484447);
            self.block(end + 40., 64., [10., 34., 12.], copper);
            self.block(end + 40., 70., [3., 34., 1.], tint(0xa96339, 0xffedc4, hot));
            for j in 0..8 {
                self.block(
                    end + 25. + j as f32 * 4.,
                    71.,
                    [10., 1.4, 0.6],
                    shade(copper, 0.68),
                );
            }
            self.block((end + 260.) * 0.5, 37., [9., 194. - end, 5.], 0x5e5955);
            self.block(end + 51., 47., [8., 14., 17.], 0x514539);
            self.block(210., 41., [5., 6., 3.], steel);
        }
        let [y, z] = tine(0.52);
        [
            [0., 0., height - 4.],
            [0., y, z],
            [0., end + 42., 62.],
            [0., pad, felt - 7.],
        ]
        .map(|p| self.world(p))
    }
}
