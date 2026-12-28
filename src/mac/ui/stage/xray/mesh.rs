//! Lit geometry for the two views, authored in art/xray{,_harp}.py.
//! Each assembly has an isolated Cycles projection. Vertex colours add
//! key and sustain light without changing any texture pixels.
use super::*;
use std::{ops::Range, sync::LazyLock};

const ASSEMBLIES: usize = 6;
type Parts = [Range<usize>; ASSEMBLIES];

// One contiguous draw per register. The common parts are flanked by the
// rubber tip on the left and the tone bar and wrapped tip on the right.
struct Registers {
    key: Range<usize>,
    tips: [Range<usize>; 2],
    bass: Range<usize>,
    middle: Range<usize>,
    treble: Range<usize>,
}

// OpenGL T2F_C4UB_V3F. Positions in the asset are in millimetres.
#[repr(C)]
#[derive(Clone, Copy)]
pub(in crate::mac::ui::stage) struct Surface {
    uv: [f32; 2],
    light: [u8; 4],
    pub pos: Vertex,
}

struct Art {
    rest: Vec<Surface>,
    groups: Vec<Parts>,
    indices: Vec<u16>,
    registers: Option<Registers>,
    moving: usize,
    pixels: Vec<u32>,
    width: usize,
    height: usize,
}
impl Art {
    fn load(geometry: &'static [u8], image: &[u8], harp: bool) -> Self {
        let mut r = Reader(geometry);
        assert_eq!(r.int(), u32::from_le_bytes(*b"ACT1") as usize);
        let (width, height) = (r.int(), r.int());
        let mut rest = Vec::new();
        let mut indices = Vec::new();
        let mut bar = Vec::new();
        let mut read = |faces: &mut Vec<u16>| {
            let (nv, ni) = (r.int(), r.int());
            let base = rest.len();
            for _ in 0..nv {
                let pos = r.xyz();
                rest.push(Surface {
                    pos,
                    uv: [r.f(), r.f()],
                    light: [0, 0, 0, 255],
                });
            }
            for pair in r.0[..2 * ni].as_chunks::<2>().0 {
                let idx = u16::from_le_bytes(*pair) as usize;
                assert!(idx < nv);
                faces.push(u16::try_from(base + idx).unwrap());
            }
            r.0 = &r.0[ni * 2..];
            base..rest.len()
        };
        // Draw the case after its foreground parts. Most of its pixels
        // are occluded and can skip texture sampling on both renderers.
        let mut frame = Vec::new();
        let mut stationary = Vec::new();
        if harp {
            read(&mut frame);
        }
        let notes = if harp { KEYS } else { 1 };
        let groups = (0..notes)
            .map(|_| {
                std::array::from_fn(|part| {
                    // The lowest seven notes omit the resonating bar. In
                    // the shared close-up make its triangles optional.
                    match (harp, part) {
                        (false, 1) => read(&mut bar),
                        (true, 0 | 5) => read(&mut stationary), // generator and pickup
                        _ => read(&mut indices),
                    }
                })
            })
            .collect();
        let moving = indices.len();
        indices.extend(stationary);
        indices.extend(frame);
        let registers = (!harp).then(|| {
            let key = read(&mut indices);
            let mut all = Vec::new();
            let rubber = read(&mut all);
            let common = all.len();
            all.append(&mut indices);
            let bass = 0..all.len();
            all.extend(bar);
            let middle = 0..all.len();
            let wrapped = read(&mut all);
            indices = all;
            Registers {
                key,
                tips: [rubber, wrapped],
                bass,
                middle,
                treble: common..indices.len(),
            }
        });
        assert!(r.0.is_empty());
        Self {
            rest,
            groups,
            registers,
            moving: if harp { moving } else { indices.len() },
            indices,
            width,
            height,
            pixels: decode_at(image, width, height),
        }
    }
}

pub(super) fn world([x, y, z]: Vertex) -> Vertex {
    [x * 0.001, 0.020 + y * 0.001, 0.782 + z * 0.001]
}

pub(in crate::mac::ui::stage) struct Mesh {
    art: &'static Art,
    pub points: Vec<Surface>,
    pub draw: Range<usize>,
    changed: Range<usize>,
}

static HARP: LazyLock<Art> = LazyLock::new(|| {
    Art::load(
        include_bytes!("../../../../../assets/harp.r3d"),
        include_bytes!("../../../../../assets/harp.png"),
        true,
    )
});
static DETAIL: LazyLock<Art> = LazyLock::new(|| {
    Art::load(
        include_bytes!("../../../../../assets/action.r3d"),
        include_bytes!("../../../../../assets/action.png"),
        false,
    )
});

impl Mesh {
    pub fn prepare() {
        LazyLock::force(&HARP);
        LazyLock::force(&DETAIL);
    }
    pub(super) fn harp() -> Self {
        Self::new(&HARP)
    }

    pub(super) fn detail() -> Self {
        Self::new(&DETAIL)
    }

    fn new(art: &'static Art) -> Self {
        let mut points = art.rest.clone();
        for v in &mut points {
            v.pos = world(v.pos);
        }
        Self {
            art,
            points,
            draw: 0..art.indices.len(),
            changed: 0..art.rest.len(),
        }
    }
    pub fn texture(&self) -> (&[u32], usize, usize) {
        (&self.art.pixels, self.art.width, self.art.height)
    }
    pub fn indices(&self) -> &[u16] {
        &self.art.indices
    }
    pub fn take_changed(&mut self) -> Range<usize> {
        std::mem::take(&mut self.changed)
    }
    fn dirty(&mut self, section: Range<usize>) {
        if self.changed.is_empty() {
            self.changed = section;
        } else {
            self.changed.start = self.changed.start.min(section.start);
            self.changed.end = self.changed.end.max(section.end);
        }
    }

    fn pose(&mut self, part: Range<usize>, transform: impl Fn(Vertex) -> Vertex) {
        for (v, rest) in self.points[part.clone()]
            .iter_mut()
            .zip(&self.art.rest[part])
        {
            v.pos = world(transform(rest.pos));
        }
    }

    pub(super) fn key(&mut self, i: usize, pose: &Pose, light: [u8; 2]) {
        let parts = &self.art.groups[i];
        let [clamp, bar, tine, hammer, damper, coil] = parts;
        self.dirty(clamp.start..coil.end);
        self.pose(bar.clone(), |p| pose.bar(p));
        self.pose(tine.clone(), |p| pose.tine(p));
        self.pose(hammer.clone(), |p| pose.hammer(p));
        self.pose(damper.clone(), |p| pose.damper(p));
        let [strike, ring] = light.map(|v| v as f32 / 255.);
        for (part, (warm, cool)) in parts.iter().zip([
            ([120, 76, 21], [19, 76, 116]),
            ([156, 96, 22], [24, 109, 157]),
            ([147, 106, 39], [38, 117, 160]),
            ([77, 43, 13], [10, 45, 65]),
            ([75, 48, 14], [12, 49, 73]),
            ([147, 83, 21], [26, 99, 157]),
        ]) {
            let level = |k: usize| (warm[k] as f32 * strike + cool[k] as f32 * ring) as u8;
            let light = [level(0), level(1), level(2), 255];
            for p in &mut self.points[part.clone()] {
                p.light = light;
            }
        }
    }

    // The detail is a single instrument action with a 100 mm endpoint.
    // Only straight sections change length. Keep the pickup air gap,
    // winding, felt, spring and twist of the bar at their authored sizes.
    pub(super) fn action(&mut self, i: usize, pose: &Pose) -> [Vertex; 9] {
        let shift = pose.end - 100.;
        let registers = self.art.registers.as_ref().unwrap();
        self.draw = if i < 7 {
            registers.bass.clone()
        } else if i >= WRAPPED {
            registers.treble.clone()
        } else {
            registers.middle.clone()
        };
        let [_, bar, steel, hammer, damper, coil] = self.art.groups[0].clone();
        let crown = registers.tips[usize::from(i >= WRAPPED)].clone();
        self.dirty(bar.start..crown.end);
        self.pose(bar, |[x, y, z]| {
            pose.bar([x, y + shift * ((y - 17.) / 55.).clamp(0., 1.), z])
        });
        let tine = |[x, y, z]: Vertex| {
            let y = y + shift * ((y + 10.) / 85.).clamp(0., 1.);
            pose.tine([x, y, z])
        };
        let pickup = |[x, y, z]: Vertex| [x, y + shift, z];
        self.pose(steel, tine);
        self.pose(hammer, |p| pose.hammer(p));
        self.pose(registers.key.clone(), |p| pose.key(p));
        self.pose(crown, |p| pose.hammer(p));
        self.pose(damper, |p| pose.damper(pickup(p)));
        self.pose(coil, pickup);
        [
            pose.hammer([5., 5.6, 36.8]),
            pose.tine([0., (pose.end - 20.) * 0.5, 62.]),
            pickup([12., 141., 62.]),
            pose.damper(pickup([5., 64., 55.])),
            if i < 7 {
                [7., -36., 68.]
            } else {
                pose.bar([2., 27., 83.45])
            },
            pose.tine([1., 3., 60.7]),
            pose.tine([0., pose.end, 62.]),
            pickup([0., 104., 62.]),
            pose.key([6., -57., 15.]),
        ]
        .map(world)
    }

    pub(super) fn software(&self, soft: &mut Software, lens: Camera, offset: [f32; 2]) {
        // The software camera pans the whole instrument in integer pixels.
        // Cache visible fragments from the rails, blocks and pickups at the
        // unshifted X coordinate. Their illumination can still change.
        let moving = self.art.moving.min(self.draw.end);
        if moving < self.draw.end {
            if soft.fixed.is_empty() {
                self.project(soft, lens, [0., offset[1]]);
                self.shade(soft, moving..self.draw.end, true);
                // A later triangle can cover a previously visible pixel.
                // Keep only the nearest surface for each subsequent pan.
                soft.fixed
                    .retain(|p| p.depth == soft.depth[p.index as usize]);
                soft.fixed.shrink_to_fit();
                soft.depth.fill(0.);
            }
            for p in &soft.fixed {
                let i = p.index as usize;
                if (i % X).wrapping_add_signed(soft.dx) < X {
                    let j = i.wrapping_add_signed(soft.dx);
                    soft.depth[j] = p.depth;
                    soft.image[j] = illuminate(p.color, self.points[p.vertex as usize].light);
                }
            }
        }
        self.project(soft, lens, offset);
        self.shade(soft, self.draw.start..moving, false);
    }

    fn project(&self, soft: &mut Software, lens: Camera, offset: [f32; 2]) {
        soft.projected.clear();
        soft.projected.extend(self.points.iter().map(|p| {
            let [x, y, z] = lens.screen(p.pos);
            [x + offset[0], y + offset[1], z]
        }));
    }

    fn shade(&self, soft: &mut Software, section: Range<usize>, fixed: bool) {
        let (pixels, width, height) = self.texture();
        for face in self.indices()[section].as_chunks::<3>().0 {
            let tri = face.map(|i| i as usize);
            let uv = tri.map(|i| self.points[i].uv);
            let light = self.points[tri[0]].light;
            raster_rows(&soft.projected, &[tri], visible_row, |j, z, _, w| {
                if z <= soft.depth[j] {
                    return;
                }
                let d = z.recip();
                let at = |k: usize, size: usize| {
                    (w[0] * uv[0][k] + w[1] * uv[1][k] + w[2] * uv[2][k]) * d * size as f32 - 0.5
                };
                let u = at(0, width);
                let v = at(1, height);
                let x = (u as usize).min(width - 2);
                let y = (v as usize).min(height - 2);
                let dx = ((u - x as f32) * 256. + 0.5) as u32;
                let dy = ((v - y as f32) * 256. + 0.5) as u32;
                let row = |start: usize| mix(pixels[start], pixels[start + 1], dx);
                let first = y * width + x;
                let rgb = mix(row(first), row(first + width), dy);
                if fixed {
                    soft.fixed.push(Fragment {
                        index: j as u32,
                        depth: z,
                        vertex: face[0],
                        color: rgb,
                    });
                } else {
                    soft.image[j] = illuminate(rgb, light);
                }
                soft.depth[j] = z;
            });
        }
    }
}

pub(super) struct Fragment {
    index: u32,
    depth: f32,
    vertex: u16,
    color: u32,
}

// The sloping rails run almost the full width of the instrument. Most
// of their bounding boxes are empty. Intersect the three edge half-planes
// with this scanline before doing perspective and depth work per pixel.
fn visible_row([a, b, c]: [Vertex; 3], area: f32, y: usize, mut row: Range<usize>) -> Range<usize> {
    if row.len() <= 64 {
        return row;
    }
    for ([x0, y0, _], [x1, y1, _]) in [(a, b), (b, c), (c, a)] {
        let dy = y1 - y0;
        // Keep a guard pixel beyond the rasterizer's edge tolerance.
        let dx = (y as f32 + 0.5 - y0) * (x1 - x0) + area * 0.00002;
        if dy > 0. {
            row.start = row.start.max((x0 + dx / dy - 1.) as usize);
        } else if dy < 0. {
            row.end = row.end.min((x0 + dx / dy + 1.).ceil() as usize);
        }
    }
    row
}

fn illuminate(rgb: u32, [red, green, blue, _]: [u8; 4]) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    u32::from_be_bytes([
        255,
        r.saturating_add(red),
        g.saturating_add(green),
        b.saturating_add(blue),
    ])
}

// Fixed-point bilinear filtering. An 8-bit weight fits in the space
// between red and blue, so both channels can be interpolated together.
fn mix(a: u32, b: u32, t: u32) -> u32 {
    const RB: u32 = 0xff00ff;
    let t = t.min(256);
    let rb = ((a & RB) * (256 - t) + (b & RB) * t + 0x800080) >> 8;
    let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t + 0x8000) >> 8;
    (rb & RB) | (g & 0xff00)
}

#[test]
fn tight_rows_keep_every_harp_sample() {
    let camera = Stage::geometry(1, false).cam;
    let harp = Mesh::harp();
    let mut soft = Software::default();
    harp.project(&mut soft, camera, [0., SHIFT as f32]);
    let faces: Vec<_> = harp
        .indices()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| tri.map(usize::from))
        .collect();
    // Row trimming can only remove samples. Equal counts guarantee that
    // even the narrowest rail edges and their subpixel seams survive.
    let mut full = 0;
    let mut trimmed = 0;
    raster(&soft.projected, &faces, |_, _, _, _| full += 1);
    raster_rows(&soft.projected, &faces, visible_row, |_, _, _, _| {
        trimmed += 1
    });
    assert!(full > 0);
    assert_eq!(trimmed, full);
}
