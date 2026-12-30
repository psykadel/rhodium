//! Two-lens mesh renderer. The Cycles pass is a projective colour map.
//! Build the complete visibility buffer once per view. Re-project moving
//! triangles with perspective-correct texture coordinates and depth testing.
use super::*;
mod director;
mod ebony;
mod lid;
mod orbit;
mod xray;
pub(super) use director::Rig;
pub(super) use orbit::organ::{ConsoleRig, Hit};

// Decode only when the pointer reaches the X-ray button. If the user
// clicks straight away (or opens with X-ray saved), LazyLock also handles
// synchronous loading. Only the main thread touches the OpenGL context.
pub(super) fn prepare_xray() {
    static HOVER: std::sync::Once = std::sync::Once::new();
    HOVER.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("X-ray materials".into())
            .spawn(xray::Mesh::prepare);
    });
}

const X: usize = 3200;
const Y: usize = 2000;
// RHO3 writes the keys first. The grand has three pedals, the
// Rhodes has one pedal, two indicators and the sustain pushrod.
const GRAND_PARTS: usize = GRAND_KEYS + 3;
const TREADLE: usize = KEYS;
pub(super) const LEVEL: usize = KEYS + 1;
pub(super) const BOOST: usize = KEYS + 2;
const PUSHROD: usize = KEYS + 3;
const PARTS: usize = KEYS + 4;
const C5: &[u8] = include_bytes!("../../../assets/c5.r3d");
const C5_IMAGES: [&[u8]; 2] = [
    include_bytes!("../../../assets/c5.png"),
    include_bytes!("../../../assets/c5-keys.png"),
];
const C5_CONTACT: &[u8] = include_bytes!("../../../assets/c5-contact.rgb");
fn rest(grand: bool, i: usize) -> f32 {
    match (grand, i) {
        (false, LEVEL) => 0.8,
        (false, BOOST) => 1.,
        _ => 0.,
    }
}
const STATIC: u8 = 255;
type Vertex = [f32; 3];
type Face = [usize; 3];
const SCENE: &[u8] = include_bytes!("../../../assets/stage.r3d");
const IMAGES: [&[u8]; 2] = [
    include_bytes!("../../../assets/stage.png"),
    include_bytes!("../../../assets/keys.png"),
];

#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageSourceCreateWithData(d: Id, options: Id) -> Id;
    fn CGImageSourceCreateImageAtIndex(s: Id, i: usize, options: Id) -> Id;
    fn CFDataCreate(allocator: Id, bytes: *const u8, n: isize) -> Id;
    fn CGColorSpaceCreateDeviceRGB() -> Id;
    fn CGColorSpaceRelease(c: Id);
    fn CGBitmapContextCreate(
        p: Id,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        space: Id,
        info: u32,
    ) -> Id;
    fn CGBitmapContextCreateImage(g: Id) -> Id;
    fn CGContextDrawImage(g: Id, r: Rect, img: Id);
    fn CGContextRelease(g: Id);
    fn CGImageRelease(i: Id);
    fn CGContextSaveGState(g: Id);
    fn CGContextRestoreGState(g: Id);
    fn CGContextTranslateCTM(g: Id, x: f64, y: f64);
    fn CGContextSetRGBFillColor(g: Id, r: f64, b: f64, c: f64, a: f64);
    fn CGContextFillRect(g: Id, r: Rect);
}
unsafe fn canvas(buf: &mut [u32], w: usize, h: usize) -> Id {
    assert_eq!(buf.len(), w * h);
    let space = CGColorSpaceCreateDeviceRGB();
    let ctx = CGBitmapContextCreate(buf.as_mut_ptr().cast(), w, h, 8, w * 4, space, 0x2006);
    CGColorSpaceRelease(space);
    assert!(!ctx.is_null());
    ctx
}
// Use the full window independently of the 3D camera or X-ray viewport.
pub(super) unsafe fn draw_scope(g: Id, bounds: Rect, scope: &mut rhodium::jump::display::Display) {
    use rhodium::jump::display::{HEIGHT, WIDTH};
    let scale = (bounds.s.w / WIDTH as f64).min(bounds.s.h / HEIGHT as f64);
    let (w, h) = (WIDTH as f64 * scale, HEIGHT as f64 * scale);
    let viewport = rect((bounds.s.w - w) * 0.5, (bounds.s.h - h) * 0.5, w, h);
    CGContextSaveGState(g);
    fill(g, bounds, 0);
    let context = canvas(scope.pixels(), WIDTH, HEIGHT);
    let image = CGBitmapContextCreateImage(context);
    CGContextTranslateCTM(g, 0., bounds.s.h);
    CGContextScaleCTM(g, 1., -1.);
    CGContextDrawImage(g, viewport, image);
    CGImageRelease(image);
    CGContextRelease(context);
    CGContextRestoreGState(g);
}
fn decode(src: &[u8]) -> Vec<u32> {
    decode_at(src, X, Y)
}
fn decode_at(src: &[u8], w: usize, h: usize) -> Vec<u32> {
    let mut rgb = vec![0; w * h];
    unsafe {
        let d = CFDataCreate(null_mut(), src.as_ptr(), src.len() as isize);
        let reader = CGImageSourceCreateWithData(d, null_mut());
        assert!(!reader.is_null());
        let img = CGImageSourceCreateImageAtIndex(reader, 0, null_mut());
        assert!(!img.is_null());
        let g = canvas(&mut rgb, w, h);
        CGContextDrawImage(g, rect(0., 0., w as f64, h as f64), img);
        CGContextRelease(g);
        CGImageRelease(img);
        CFRelease(reader);
        CFRelease(d);
    }
    rgb
}

struct Reader(&'static [u8]);
impl Reader {
    fn int(&mut self) -> usize {
        let (head, tail) = self.0.split_at(4);
        self.0 = tail;
        u32::from_le_bytes(head.try_into().unwrap()) as usize
    }
    fn f(&mut self) -> f32 {
        f32::from_bits(self.int() as u32)
    }
    fn xyz(&mut self) -> Vertex {
        [self.f(), self.f(), self.f()]
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Camera([f32; 13]);
impl Camera {
    fn screen(&self, [x, y, z]: Vertex) -> Vertex {
        let a = &self.0;
        let axis = |i: usize| a[i] * x + a[i + 1] * y + a[i + 2] * z + a[i + 3];
        let inv = -1. / axis(8);
        let f = inv * a[12] * X as f32;
        [
            X as f32 * 0.5 + axis(0) * f,
            Y as f32 * 0.5 - axis(4) * f,
            inv,
        ]
    }
}
// Each projected key receives an independent Cycles contact-light pass.
// Bounds include both extremes so the uncovered strip at the back is lit too.
const CONTACT: &[u8] = include_bytes!("../../../assets/contact.rgb");
#[derive(Default)]
struct LightMap {
    data: &'static [u8],
    base: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
impl LightMap {
    fn sample(&self, j: usize) -> u32 {
        let x = (j % X).saturating_sub(self.x).min(self.w - 1);
        let y = (j / X).saturating_sub(self.y).min(self.h - 1);
        let k = self.base + 3 * (y * self.w + x);
        u32::from_le_bytes([self.data[k], self.data[k + 1], self.data[k + 2], 255])
    }
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let component = |n: u32| {
        let x = ((a >> n) & 255) as f32;
        let y = ((b >> n) & 255) as f32;
        (x + (y - x) * t + 0.5) as u32
    };
    0xff000000 | component(16) << 16 | component(8) << 8 | component(0)
}
fn project(coords: &[Vertex], tri: Face, weight: Vertex) -> (usize, f32) {
    let (mut u, mut v, mut denom) = (0., 0., 0.);
    for (k, b) in tri.into_iter().zip(weight) {
        let q = coords[k];
        let w = b / q[2];
        denom += w;
        u += q[0] * w;
        v += q[1] * w;
    }
    let x = ((u / denom) as usize).min(X - 1);
    let y = ((v / denom) as usize).min(Y - 1);
    (y * X + x, weight.into_iter().sum::<f32>() / denom)
}
// A single-key light map sees the side of its raised neighbour. When both
// naturals move, sample the shared surface in the same coordinates as the
// key's original contact pass, before projecting the moving mesh.
struct SharedEdge {
    left: usize,
    right: usize,
    y: usize,
    rows: Vec<EdgeRow>,
}
#[derive(Default)]
struct EdgeRow {
    start: usize,
    raised: &'static [u8],
    lowered: &'static [u8],
}
impl SharedEdge {
    fn read(r: &mut Reader) -> Self {
        let (left, right) = (r.int(), r.int());
        let mut rows = Vec::new();
        let mut y = Y;
        for _ in 0..r.int() {
            let start = r.int();
            let bytes = 3 * r.int();
            let (raised, tail) = r.0.split_at(bytes);
            let (lowered, tail) = if right == left + 2 {
                tail.split_at(bytes)
            } else {
                (raised, tail)
            };
            r.0 = tail;
            y = y.min(start / X);
            rows.resize_with(start / X - y, EdgeRow::default);
            rows.push(EdgeRow {
                start,
                raised,
                lowered,
            });
        }
        Self {
            left,
            right,
            y,
            rows,
        }
    }
    fn sample(&self, j: usize, sharp: f32) -> Option<u32> {
        let row = self.rows.get((j / X).checked_sub(self.y)?)?;
        let k = 3 * j.checked_sub(row.start)?;
        if k >= row.raised.len() {
            return None;
        }
        let rgb = |p: &[u8]| u32::from_le_bytes([p[k], p[k + 1], p[k + 2], 255]);
        Some(if sharp == 0. {
            rgb(row.raised)
        } else if sharp == 1. {
            rgb(row.lowered)
        } else {
            blend(rgb(row.raised), rgb(row.lowered), sharp)
        })
    }
}

#[derive(Clone, Copy)]
struct Contact<'a> {
    single: &'a LightMap,
    edges: [Option<ActiveEdge<'a>>; 2],
}
#[derive(Clone, Copy)]
struct ActiveEdge<'a> {
    edge: &'a SharedEdge,
    mix: f32,
    sharp: f32,
}
impl Contact<'_> {
    fn sample(&self, j: usize) -> u32 {
        for active in self.edges.iter().flatten() {
            if let Some(c) = active.edge.sample(j, active.sharp) {
                return if active.mix == 1. {
                    c
                } else {
                    blend(self.single.sample(j), c, active.mix)
                };
            }
        }
        self.single.sample(j)
    }
}

struct Part {
    centre: f32,
    origin: Vertex,
    amount: f32,
    xyz: Vec<Vertex>,
    uv: Vec<Vertex>,
    posed: Vec<Vertex>,
    faces: Vec<Face>,
    mask: Vec<usize>,
    behind: Vec<(usize, f32, usize)>,
    depressed: Vec<Vertex>,
    contact: LightMap,
    ebony: Option<ebony::Ebony>,
    fringe: Vec<(usize, f32)>,
}
impl Part {
    fn read(r: &mut Reader, cam: &Camera) -> Self {
        let origin = r.xyz();
        let amount = r.f();
        let nv = r.int();
        let nf = r.int();
        let xyz: Vec<_> = (0..nv).map(|_| r.xyz()).collect();
        let uv: Vec<_> = xyz.iter().map(|&v| cam.screen(v)).collect();
        let faces = (0..nf).map(|_| [r.int(), r.int(), r.int()]).collect();
        let (low, high) = xyz
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| {
                (l.min(v[0]), h.max(v[0]))
            });
        Self {
            centre: (low + high) * 0.5,
            origin,
            amount,
            xyz,
            posed: uv.clone(),
            uv,
            faces,
            mask: vec![],
            behind: vec![],
            depressed: vec![],
            contact: LightMap::default(),
            ebony: None,
            fringe: vec![],
        }
    }
    fn transform(&mut self, cam: &Camera, id: usize, t: f32) {
        let (s, c) = if matches!(id, LEVEL | BOOST) {
            ((t - 0.5) * 280f32.to_radians() - self.amount).sin_cos()
        } else {
            (t * self.amount).sin_cos()
        };
        let [a, b, d] = self.origin;
        for (v, &[x, y, z]) in self.posed.iter_mut().zip(&self.xyz) {
            *v = cam.screen(match id {
                LEVEL | BOOST => [
                    a + c * (x - a) + s * (z - d),
                    y,
                    d - s * (x - a) + c * (z - d),
                ],
                PUSHROD => [x, y, z + t * self.amount],
                _ => [
                    x,
                    b + c * (y - b) - s * (z - d),
                    d + s * (y - b) + c * (z - d),
                ],
            });
        }
    }
}

fn raster(vertices: &[Vertex], faces: &[Face], paint: impl FnMut(usize, f32, Face, Vertex)) {
    raster_rows(vertices, faces, |_, _, _, row| row, paint);
}
fn raster_rows(
    vertices: &[Vertex],
    faces: &[Face],
    span: impl Fn([Vertex; 3], f32, usize, std::ops::Range<usize>) -> std::ops::Range<usize>,
    mut paint: impl FnMut(usize, f32, Face, Vertex),
) {
    for &tri in faces {
        let corners = tri.map(|i| vertices[i]);
        let [[ax, ay, az], [bx, by, bz], [cx, cy, cz]] = corners;
        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        if area >= -1e-6 {
            continue;
        }
        let ix = (ax.min(bx).min(cx).floor().max(0.)) as usize;
        let iy = (ay.min(by).min(cy).floor().max(0.)) as usize;
        let ex = (ax.max(bx).max(cx).ceil() as usize).min(X);
        let ey = (ay.max(by).max(cy).ceil() as usize).min(Y);
        let inv = area.recip();
        for y in iy..ey {
            let py = y as f32 + 0.5 - ay;
            for x in span(corners, area, y, ix..ex) {
                let px = x as f32 + 0.5 - ax;
                let b = (px * (cy - ay) - py * (cx - ax)) * inv;
                let c = (py * (bx - ax) - px * (by - ay)) * inv;
                let a = 1. - b - c;
                if a.min(b).min(c) < -0.00001 {
                    continue;
                }
                let p = [a * az, b * bz, c * cz];
                paint(y * X + x, p[0] + p[1] + p[2], tri, p);
            }
        }
    }
}
pub(super) struct Stage {
    pub camera: usize,
    renderer: Option<orbit::Orbit>,
    view: Camera,
    xray: Option<Box<xray::Xray>>,
    grand: bool,
    count: usize,
    cam: Camera,
    parts: Vec<Part>,
    edges: Vec<SharedEdge>,
    front: Vec<u8>,
    depth: Vec<f32>,
    original: Vec<u32>,
    pixels: Vec<u32>,
    modified: Vec<(usize, f32)>,
    needs_pose: bool,
    pub travel: [f32; PARTS],
    hit: [u32; GRAND_KEYS],
    latch: [f32; GRAND_KEYS],
}
impl Stage {
    fn load(camera: usize, grand: bool) -> Self {
        let mut model = Self::geometry(camera, grand);
        let data = if grand { C5_CONTACT } else { CONTACT };
        let mut r = Reader(data);
        assert_eq!(r.int(), u32::from_le_bytes(*b"LIT2") as usize);
        for view in 0..=camera {
            for p in &mut model.parts[..model.count] {
                let (x, y, w, h) = (r.int(), r.int(), r.int(), r.int());
                if camera == view {
                    p.contact = LightMap {
                        x,
                        y,
                        w,
                        h,
                        data,
                        base: data.len() - r.0.len(),
                    };
                }
                r.0 = &r.0[w * h * 3..];
            }
            model.edges = (0..r.int()).map(|_| SharedEdge::read(&mut r)).collect();
        }
        ebony::prepare(&mut model);
        // A grazing view can put three or more keys on the same ray.
        // When one moves, restore the depth of the closest stationary
        // surface. Resolve the naturals first to retain their contact
        // lighting wherever they hide a more distant black key.
        let mut behind = vec![Vec::new(); model.count];
        for sharp in [false, true] {
            for (i, p) in model.parts[..model.count].iter().enumerate() {
                if sharp != p.ebony.is_some() {
                    continue;
                }
                raster(&p.uv, &p.faces, |j, z, _, _| {
                    let owner = model.front[j] as usize;
                    if owner < model.count && owner != i {
                        behind[owner].push((j, z, i));
                    }
                });
            }
        }
        for (part, hidden) in model.parts.iter_mut().zip(behind) {
            part.behind = hidden;
        }
        // Carry the change in indirect light a few pixels beyond each key's
        // silhouette. Otherwise a thin line from the rest pose survives.
        let mut margin = vec![0u8; X * Y];
        for (i, p) in model.parts[..model.count].iter_mut().enumerate() {
            let map = &p.contact;
            let mut touched = vec![];
            for &j in &p.mask {
                for dir in [1, -1, X as isize, -(X as isize)] {
                    if model.front[j.wrapping_add_signed(dir)] as usize == i {
                        continue;
                    }
                    for d in 1..=6 {
                        let k = j.wrapping_add_signed(dir * d);
                        if model.front[k] as usize == i {
                            break;
                        }
                        if !(map.x..map.x + map.w).contains(&(k % X))
                            || !(map.y..map.y + map.h).contains(&(k / X))
                        {
                            break;
                        }
                        if margin[k] == 0 {
                            touched.push(k);
                        }
                        margin[k] = margin[k].max(7 - d as u8);
                    }
                }
            }
            for j in touched {
                p.fringe.push((j, (f32::from(margin[j]) / 4.).min(1.)));
                margin[j] = 0;
            }
        }

        model
    }
    fn geometry(camera: usize, grand: bool) -> Self {
        let mut r = Reader(if grand { C5 } else { SCENE });
        let keys = if grand { GRAND_KEYS } else { KEYS };
        let moving = if grand { GRAND_PARTS } else { PARTS };
        assert_eq!(r.int(), u32::from_le_bytes(*b"RHO3") as usize);
        let cams: [Camera; 2] = std::array::from_fn(|_| Camera(std::array::from_fn(|_| r.f())));
        let cam = Camera(cams[camera].0);
        let count = r.int();
        let mut parts = Vec::with_capacity(PARTS);
        let mut front = vec![STATIC; X * Y];
        let mut depth = vec![0f32; X * Y];
        for i in 0..count {
            let p = Part::read(&mut r, &cam);
            raster(&p.uv, &p.faces, |idx, z, _, _| {
                if z > depth[idx] {
                    depth[idx] = z;
                    front[idx] = if i < moving { i as u8 } else { STATIC };
                }
            });
            if i < moving {
                parts.push(p);
            }
        }
        assert!(r.0.is_empty());
        for (ix, &id) in front.iter().enumerate() {
            if id != STATIC {
                parts[id as usize].mask.push(ix);
            }
        }
        for (i, p) in parts[..keys].iter_mut().enumerate() {
            p.transform(&cam, if grand { 0 } else { i }, 1.);
            p.depressed = p.posed.clone();
        }
        let original = decode(if grand {
            C5_IMAGES[camera]
        } else {
            IMAGES[camera]
        });
        let travel = std::array::from_fn(|i| rest(grand, i));
        Self {
            camera,
            renderer: None,
            grand,
            count: keys,
            view: cam,
            xray: None,
            cam,
            parts,
            edges: Vec::new(),
            front,
            depth,
            pixels: original.clone(),
            original,
            modified: Vec::with_capacity(85000),
            needs_pose: false,
            travel,
            hit: [0; GRAND_KEYS],
            latch: [0.; GRAND_KEYS],
        }
    }
    fn accessories(&mut self, dt: f32) {
        let mut pedal = |i: usize, cc: &AtomicU32| {
            let target = cc.load(Relaxed) as f32 / 127.;
            self.travel[i] += (target - self.travel[i]).clamp(-dt * 13., dt * 13.);
        };
        if self.grand {
            pedal(88, &SOFT);
            pedal(89, &SOSTENUTO);
            pedal(90, &PEDAL);
        } else {
            pedal(TREADLE, &PEDAL);
            self.travel[PUSHROD] = self.travel[TREADLE];
            self.travel[LEVEL] = VOLUME.load(Relaxed) as f32 / 1000.;
            self.travel[BOOST] = BASS.load(Relaxed) as f32 / 1000.;
        }
    }
    fn synchronize(&mut self) {
        let (attacks, held) = motion(self.grand);
        for i in 0..self.count {
            self.hit[i] = attacks[i].load(Acquire);
            self.travel[i] = if held[i].load(Relaxed) { 1. } else { 0. };
            self.latch[i] = 0.;
        }
        self.accessories(1.);
        self.compose();
    }
    fn step(&mut self, dt: f32) -> bool {
        let old = self.travel;
        let (attacks, held) = motion(self.grand);
        for i in 0..self.count {
            let stamp = attacks[i].load(Acquire);
            if stamp == 0 {
                self.hit[i] = 0;
                self.latch[i] = 0.;
            } else if stamp != self.hit[i] {
                self.hit[i] = stamp;
                self.latch[i] = 0.064;
                if self.travel[i] > 0.9 {
                    self.travel[i] = 0.46;
                }
            }
            let down = held[i].load(Relaxed) || self.latch[i] > 0.;
            let duration = 0.049 - 0.025 * ((stamp & 127) as f32 / 127.);
            self.travel[i] =
                (self.travel[i] + if down { dt / duration } else { -dt / 0.066 }).clamp(0., 1.);
            self.latch[i] = (self.latch[i] - dt).max(0.);
        }
        self.accessories(dt);
        if let Some(xray) = &mut self.xray {
            xray.step(dt, &self.hit, &self.travel);
        }
        self.needs_pose |= old != self.travel;
        self.needs_pose
    }
    pub fn compose(&mut self) {
        self.needs_pose = false;
        if let Some(xray) = &mut self.xray {
            xray.invalidate();
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.changed(&self.modified);
        }
        let Self {
            modified,
            pixels,
            original,
            depth,
            front,
            parts,
            travel,
            grand,
            count,
            cam,
            ..
        } = self;
        for (i, old) in modified.drain(..).rev() {
            pixels[i] = original[i];
            depth[i] = old;
        }
        let moved = |id: usize| travel[id] != rest(*grand, id);
        // Two keys moving together share lighting throughout the stroke.
        // As one releases,
        // the other key gradually returns to its isolated contact pass.
        let mut shared = [[None; 2]; PARTS];
        for edge in &self.edges {
            let (a, b) = (travel[edge.left], travel[edge.right]);
            if a == 0. || b == 0. {
                continue;
            }
            let sharp = if edge.right == edge.left + 2 {
                travel[edge.left + 1]
            } else {
                0.
            };
            let pair = Some(ActiveEdge {
                edge,
                mix: a.min(b) / a.max(b),
                sharp,
            });
            shared[edge.left][1] = pair;
            shared[edge.right][0] = pair;
            if sharp > 0. {
                shared[edge.left + 1][0] = pair;
            }
        }
        // Clear just the visible footprint of each moving mesh. Adjacent
        // unmoved keys and the cabinet keep their original visibility depths.
        for (i, p) in parts.iter().enumerate() {
            if !moved(i) {
                continue;
            }
            let light = Contact {
                single: &p.contact,
                edges: shared[i],
            };
            for &(j, weight) in &p.fringe {
                let other = front[j] as usize;
                if other < *count && moved(other) {
                    continue;
                }
                modified.push((j, depth[j]));
                let contact = light.sample(j);
                let contrast = ((pixels[j] >> 8) & 255).abs_diff((contact >> 8) & 255);
                // A high-contrast antialiased silhouette clears within the
                // first couple of pixels. Broad indirect light follows travel.
                let mix = if contrast > 24 {
                    (travel[i] * 6.).min(1.)
                } else {
                    travel[i]
                };
                let colour = blend(pixels[j], contact, weight * mix);
                pixels[j] = parts
                    .get(other)
                    .and_then(|p| p.ebony.as_ref())
                    .map_or(colour, |map| map.contact(j, colour));
            }
            for &j in &p.mask {
                modified.push((j, depth[j]));
                depth[j] = 0.;
                pixels[j] = if i < *count {
                    light.sample(j)
                } else if !*grand && matches!(i, LEVEL | BOOST) {
                    0xff343333
                } else {
                    0xff060608
                };
            }
            for &(j, z, k) in &p.behind {
                if !moved(k) && z > depth[j] {
                    depth[j] = z;
                    if let Some(map) = &parts[k].ebony {
                        pixels[j] = map.contact(j, pixels[j]);
                    }
                }
            }
        }
        for (i, p) in parts.iter_mut().enumerate() {
            if !moved(i) {
                continue;
            }
            let t = travel[i];
            let t = if *grand || i < LEVEL {
                t * t * (3. - 2. * t)
            } else {
                t
            };
            p.transform(cam, if *grand { 0 } else { i }, t);
            let light = Contact {
                single: &p.contact,
                edges: shared[i],
            };
            raster(&p.posed, &p.faces, |j, z, tri, weight| {
                if z <= depth[j] {
                    return;
                }
                let colour = if let Some(map) = &p.ebony {
                    map.sample(project(&p.uv, tri, weight).0)
                } else if i < *count {
                    if t >= 1. {
                        light.sample(j)
                    } else {
                        let (a, _) = project(&p.uv, tri, weight);
                        let (down, inv_z) = project(&p.depressed, tri, weight);
                        let b = light.sample(down);
                        // At intermediate travel this point can still be visible
                        // above a case cheek or key slip that hides it at full
                        // depression. Do not project the case onto the key.
                        if front[down] == STATIC && depth[down] > inv_z {
                            if front[a] as usize == i {
                                original[a]
                            } else {
                                light.sample(j)
                            }
                        } else if front[a] as usize == i {
                            blend(original[a], b, t)
                        } else {
                            b
                        }
                    }
                } else {
                    let (a, _) = project(&p.uv, tri, weight);
                    if front[a] as usize == i {
                        original[a]
                    } else {
                        0xffb5b2ac
                    }
                };
                modified.push((j, depth[j]));
                depth[j] = z;
                pixels[j] = colour;
            });
        }

        if let Some(renderer) = &mut self.renderer {
            renderer.changed(&self.modified);
        }
    }
    pub fn viewport(bounds: Rect) -> Rect {
        let scale = (bounds.s.w / X as f64).min(bounds.s.h / Y as f64);
        let w = scale * X as f64;
        let h = scale * Y as f64;
        rect((bounds.s.w - w) / 2., (bounds.s.h - h) / 2., w, h)
    }
    pub fn pick(&self, p: Point, bounds: Rect) -> Option<usize> {
        let r = Self::viewport(bounds);
        let image = self.xray.as_ref().map_or(r, |xray| xray.image_rect(r));
        let x = ((p.x - r.p.x) / r.s.w * X as f64) as f32;
        let y = ((p.y - r.p.y) / r.s.h * Y as f64) as f32;
        if !(image.p.x..image.p.x + image.s.w).contains(&p.x) || !(0.0..Y as f32).contains(&y) {
            return None;
        }
        let (x, y) = match &self.xray {
            Some(xray) => xray.unproject(x, y),
            None => (x, y),
        };
        let cam = self.view;
        if !self.grand {
            for i in [LEVEL, BOOST] {
                let [a, b, _] = cam.screen(self.parts[i].origin);
                if (a - x).hypot(b - y) < if self.camera == 0 { 39. } else { 51. } {
                    return Some(i);
                }
            }
        }
        let part_at = |x: f32, y: f32| {
            if !(0.0..X as f32).contains(&x) || !(0.0..Y as f32).contains(&y) {
                return None;
            }
            let id = self.front[y as usize * X + x as usize];
            (id != STATIC).then_some(id as usize)
        };
        if self.cam == cam {
            return part_at(x, y);
        }
        let hit = |height| {
            let [u, v, _] = self.cam.screen(cam.at_keybed(x, y, height));
            part_at(u, v)
        };
        // The expanded X-ray view exposes keys at a grazing angle. A
        // ray through a raised sharp can reach a neighbouring natural
        // by the time it intersects the lower keybed.
        if self.xray.is_some() {
            if let Some(i) = hit(0.7416).filter(|&i| i < KEYS && black(LOW + i as u8)) {
                return Some(i);
            }
        }
        hit(if self.grand { 0.748 } else { 0.731 })
    }
    fn frame(&mut self) -> &mut [u32] {
        // Advance invisible keys too, but only shade a lens when it is drawn.
        if self.needs_pose {
            self.compose();
        }
        let reuse = self.xray.as_mut().is_some_and(|x| x.reuse(self.view));
        if let Some(render) = &mut self.renderer {
            if reuse
                || render.render(
                    &self.cam,
                    &self.view,
                    &self.parts,
                    &self.pixels,
                    &self.travel,
                    self.xray.as_deref_mut(),
                )
            {
                let rows = self.xray.as_mut().map_or(Y, |xray| {
                    xray.gpu_ready();
                    xray.rows
                });
                return &mut render.image[..X * rows];
            }
            self.view = self.cam;
            if let Some(xray) = &mut self.xray {
                xray.invalidate();
            }
        }
        if let Some(xray) = &mut self.xray {
            return xray.software(self.cam, &self.pixels, reuse);
        }
        &mut self.pixels
    }
    unsafe fn draw(&mut self, g: Id, bounds: Rect, opacity: f64) {
        CGContextSaveGState(g);
        if opacity >= 1. {
            CGContextSetRGBFillColor(g, 0., 0., 0., 1.);
            CGContextFillRect(g, bounds);
        } else {
            CGContextSetAlpha(g, opacity);
        }
        let r = Self::viewport(bounds);
        if let Some(xray) = &mut self.xray {
            xray.fit(r);
        }
        let frame = self.frame();
        let context = canvas(frame, X, frame.len() / X);
        let image_rect = self.xray.as_ref().map_or(r, |xray| xray.image_rect(r));
        let image = CGBitmapContextCreateImage(context);
        CGContextTranslateCTM(g, 0., bounds.s.h);
        CGContextScaleCTM(g, 1., -1.);
        CGContextDrawImage(g, image_rect, image);
        CGImageRelease(image);
        CGContextRelease(context);
        CGContextRestoreGState(g);
        if let Some(xray) = &self.xray {
            xray.annotate(g, bounds, self.view);
        }
    }
}

#[cfg(test)]
#[path = "../../../validation/film.rs"]
mod performance;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_c_has_a_full_width_tail_in_both_instruments() {
        for grand in [false, true] {
            for camera in 0..2 {
                let mut stage = Stage::load(camera, grand);
                let key = KEYS - 1;
                let x = stage.parts[key].centre;
                let angle = stage.parts[key].amount;
                let top = if grand { 0.743 } else { 0.729 };
                // The actual mesh must reach both rear corners even where
                // the side of the case hides them from the overview lens.
                for sign in [-1., 1.] {
                    assert!(stage.parts[key]
                        .xyz
                        .iter()
                        .any(|[u, v, w]| (u - x) * sign > 0.010 && *v > -0.12 && *w > top - 0.002));
                }
                if camera == 1 {
                    // The keyboard lens sees the entire unnotched surface.
                    for (travel, neighbour) in [(0., 0.), (0.5, 0.), (1., 0.), (1., 1.), (0., 1.)] {
                        stage.travel[key] = travel;
                        stage.travel[key - 1] = neighbour;
                        stage.compose();
                        for y in [-0.153, -0.185, -0.232] {
                            let z = top + (y - 0.045) * angle * travel;
                            for side in [-0.0075, 0., 0.0075] {
                                let [u, v, _] = stage.cam.screen([x + side, y, z]);
                                let j = v as usize * X + u as usize;
                                if travel == 0. {
                                    assert_eq!(stage.front[j] as usize, key);
                                }
                                assert!(((stage.pixels[j]>>8)&255)>70,
                                    "grand {grand} travel {travel} neighbour {neighbour} x {side} y {y}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn adjacent_naturals_share_the_depressed_seam() {
        for grand in [false, true] {
            let low = LOW;
            for camera in 0..2 {
                let mut stage = Stage::load(camera, grand);
                let rest = stage.travel;
                let whites: Vec<_> = (0..stage.count)
                    .filter(|&i| !black(low + i as u8))
                    .collect();
                assert_eq!(stage.edges.len(), whites.len() - 1);
                for (k, pair) in whites.windows(2).enumerate() {
                    let (left, right) = (pair[0], pair[1]);
                    stage.travel = rest;
                    stage.travel[left] = 1.;
                    stage.travel[right] = 1.;
                    stage.compose();
                    let edge = &stage.edges[k];
                    assert_eq!((edge.left, edge.right), (left, right));
                    // Sample the split in front of the sharp along the down
                    // keytops. A single-key bake paints the raised neighbour here.
                    let x = (stage.parts[left].centre + stage.parts[right].centre) * 0.5;
                    let mut visible = 0;

                    for mm in 216..251 {
                        let y = -(mm as f32) * 0.001;
                        let z = if grand { 0.743 } else { 0.729 }
                            + (y - 0.045) * stage.parts[left].amount;
                        let [u, v, _] = stage.cam.screen([x, y, z]);
                        let j = v as usize * X + u as usize;
                        // The wide grand camera looks across the keys. A third,
                        // raised natural can hide part of the depressed seam.
                        if let Some(expected) = edge.sample(j, 0.) {
                            visible += 1;
                            assert_eq!(
                                stage.pixels[j],
                                expected,
                                "incorrect gap at MIDI {} in camera {camera}",
                                left + low as usize
                            );
                        }
                    }
                    assert!(
                        visible >= 5,
                        "missing shared edge at MIDI {}",
                        left + low as usize
                    );
                }
                stage.travel = rest;
                stage.compose();
                assert!(stage.original == stage.pixels);
            }
        }
    }

    // Developer asset compiler, run after rendering art/bake.py in both cameras.
    #[test]
    #[ignore = "requires the ten full-resolution Blender contact passes"]
    fn pack_light_maps() {
        pack(false);
    }
    #[test]
    #[ignore = "requires the ten full-resolution Blender C5 contact passes"]
    fn pack_grand_light_maps() {
        pack(true);
    }

    // Follow the projected key edges row by row. For each white key, its
    // left and right halves belong to different pairs. Include the sharp
    // between them and both travel limits, so the newly visible faces and
    // the vacated silhouettes are covered even at the ends of the keyboard.
    fn pack_edges(out: &mut Vec<u8>, model: &Stage, low: u8, layers: &[Vec<u32>]) {
        let naturals: Vec<_> = (0..model.count)
            .filter(|&i| !black(low + i as u8))
            .collect();
        let write = |buf: &mut Vec<u8>, n: usize| buf.extend_from_slice(&(n as u32).to_le_bytes());
        write(out, naturals.len() - 1);
        for pair in naturals.windows(2) {
            let (left, right) = (pair[0], pair[1]);
            let mut rows = vec![(X, 0); Y];
            for i in left..=right {
                let p = &model.parts[i];
                for projection in [&p.uv, &p.depressed] {
                    raster(projection, &p.faces, |j, z, tri, w| {
                        let front = model.front[j] as usize;
                        // Keep fixed foreground surfaces such as the grand's front rail.
                        if front == STATIC as usize && z < model.depth[j] {
                            return;
                        }
                        if front < model.count && !(left..=right).contains(&front) {
                            return;
                        }
                        let x = tri
                            .iter()
                            .zip(w)
                            .map(|(&k, a)| (p.xyz[k][0] - p.centre) * a)
                            .sum::<f32>();
                        if (i == left && x < 0.) || (i == right && x > 0.) {
                            return;
                        }
                        let span = &mut rows[j / X];
                        span.0 = span.0.min(j % X);
                        span.1 = span.1.max(j % X + 1);
                    });
                }
            }
            write(out, left);
            write(out, right);
            write(out, rows.iter().filter(|(a, b)| a < b).count());
            for (y, (a, b)) in rows.into_iter().enumerate() {
                if a >= b {
                    continue;
                }
                let start = y * X + a;
                write(out, start);
                write(out, b - a);
                for layer in &layers[..right - left] {
                    for pixel in &layer[start..y * X + b] {
                        out.extend_from_slice(&pixel.to_le_bytes()[..3]);
                    }
                }
            }
        }
    }

    fn pack(grand: bool) {
        let folder = if grand { "c5-contact" } else { "contact" };
        let low = LOW;
        use std::fs;
        let mut out = b"LIT2".to_vec();
        for camera in 0..2 {
            let model = Stage::geometry(camera, grand);
            let layers = [1, 2, 3, 4, 5].map(|f| {
                decode(
                    &fs::read(format!(
                        "target/studio/{folder}/camera-0{}_frame-{f:06}.png",
                        camera + 1
                    ))
                    .unwrap(),
                )
            });
            let mut white = 0;
            for (i, p) in model.parts[..model.count].iter().enumerate() {
                let layer = if black(low + i as u8) {
                    2
                } else {
                    white += 1;
                    (white - 1) % 2
                };
                let (mut a, mut b, mut c, mut d) = (X, Y, 0, 0);
                for &[x, y, _] in p.uv.iter().chain(&p.depressed) {
                    a = a.min(x as usize - 2);
                    b = b.min(y as usize - 2);
                    c = c.max(x as usize + 3);
                    d = d.max(y as usize + 3);
                }
                assert!(c < X && d < Y);
                for q in [a, b, c - a, d - b] {
                    out.extend_from_slice(&(q as u32).to_le_bytes());
                }
                for y in b..d {
                    for x in a..c {
                        out.extend_from_slice(&layers[layer][y * X + x].to_le_bytes()[..3]);
                    }
                }
            }
            pack_edges(&mut out, &model, low, &layers[3..]);
        }
        fs::write(format!("assets/{folder}.rgb"), out).unwrap();
    }
    #[test]
    fn pose_and_hit_test() {
        for camera in 0..2 {
            let mut stage = Stage::load(camera, false);
            let b = rect(0., 0., 1920., 1080.);
            let v = Stage::viewport(b);
            assert_eq!(stage.pick(pt(1., 500.), b), None);
            for (i, p) in stage.parts[..KEYS].iter().enumerate() {
                assert!(p.mask.len() > 100, "missing key {}", i + LOW as usize);
                let j = p.mask[p.mask.len() / 2];
                let at = pt(
                    v.p.x + (j % X) as f64 * v.s.w / X as f64 + 0.2,
                    v.p.y + (j / X) as f64 * v.s.h / Y as f64 + 0.2,
                );
                assert_eq!(stage.pick(at, b), Some(i));
            }
            for i in [LEVEL, BOOST] {
                let [x, y, _] = stage.cam.screen(stage.parts[i].origin);
                assert_eq!(
                    stage.pick(pt(x as f64, y as f64), rect(0., 0., X as f64, Y as f64)),
                    Some(i)
                );
            }
            // Pick a real keytop centre at each extreme of the arc.
            for sign in [-1., 1.] {
                let angle = sign
                    * if camera == 0 {
                        5f32.to_radians()
                    } else {
                        3f32.to_radians()
                    };
                stage.view = stage.cam.turn(angle);
                let mut white = 0;
                for key in LOW..=HIGH {
                    let dark = black(key);
                    let x = (white as f32 + if dark { 0. } else { 0.5 } - 26.) * 0.0236;
                    if !dark {
                        white += 1;
                    }
                    let [u, v, _] = stage.view.screen([
                        x,
                        if dark { -0.167 } else { -0.237 },
                        if dark { 0.7416 } else { 0.729 },
                    ]);
                    assert_eq!(
                        stage.pick(pt(u as f64, v as f64), rect(0., 0., X as f64, Y as f64)),
                        Some((key - LOW) as usize),
                        "key {key} at {sign}"
                    );
                }
            }
            stage.view = stage.cam;
            let depth = stage.depth.clone();
            let rest = stage.travel;
            stage.travel.fill(1.);
            stage.travel[LEVEL] = 0.2;
            stage.travel[BOOST] = 0.4;
            stage.compose();
            for (i, p) in stage.parts[..KEYS].iter().enumerate() {
                assert!(
                    p.mask
                        .iter()
                        .any(|&j| stage.original[j].abs_diff(stage.pixels[j]) > 0x090000),
                    "key {} didn't change",
                    i + LOW as usize
                );
            }
            for i in [LEVEL, BOOST] {
                let p = &stage.parts[i];
                assert!(!p.mask.is_empty(), "missing control {}", i);
            }
            if camera == 0 {
                assert!(stage.parts[TREADLE].mask.len() > 50);
            }
            stage.travel = rest;
            stage.compose();
            assert!(stage.depth == depth);
            assert!(stage.pixels == stage.original);
        }
    }

    #[test]
    fn grand_keys_pedals_and_picking() {
        for camera in 0..2 {
            let mut model = Stage::load(camera, true);
            let rest = model.travel;
            let depth = model.depth.clone();
            for (i, part) in model.parts[..GRAND_KEYS].iter().enumerate() {
                assert!(part.mask.len() > 50, "missing key {}", i + 21);
            }
            if camera == 0 {
                for part in &model.parts[GRAND_KEYS..] {
                    assert!(part.mask.len() > 45);
                }
            }
            for angle in [-3.3f32, 0., 3.3] {
                model.view = model.cam.turn(angle.to_radians());
                for (i, part) in model.parts[..GRAND_KEYS].iter().enumerate() {
                    let point = if black(21 + i as u8) {
                        [part.centre, -0.164, 0.7557]
                    } else {
                        [part.centre, -0.235, 0.743]
                    };
                    let [x, y, _] = model.view.screen(point);
                    assert_eq!(
                        model.pick(pt(x as f64, y as f64), rect(0., 0., X as f64, Y as f64)),
                        Some(i),
                        "grand key {} camera {} angle {}",
                        i + 21,
                        camera,
                        angle
                    );
                }
            }
            model.travel.fill(1.);
            model.compose();
            for (i, p) in model.parts[..GRAND_KEYS].iter().enumerate() {
                assert!(
                    p.mask
                        .iter()
                        .any(|&j| model.original[j].abs_diff(model.pixels[j]) > 0x040000),
                    "key {} failed to move",
                    i + 21
                );
            }
            model.travel = rest;
            model.compose();
            assert!(model.depth == depth && model.original == model.pixels);
        }
    }
    #[test]
    fn midi_response() {
        let mut player = Player::new(44100.);
        let mut stage = Stage::load(0, false);
        let mut audio = [0.; 128];
        MIDI.push(
            0,
            &[0xb0, 64, 127, 0x90, 60, 124, 64, 27, 67, 80, 0x80, 67, 0],
        );
        player.render(&mut audio);
        let rest = stage.travel;
        stage.step(1. / 60.);
        assert!(
            stage.travel[(60 - LOW) as usize] > stage.travel[(64 - LOW) as usize]
                && stage.travel[(64 - LOW) as usize] > 0.
        );
        assert!(
            stage.travel[(67 - LOW) as usize] > 0.,
            "sub-frame strike lost"
        );
        for _ in 0..10 {
            stage.step(1. / 60.);
        }
        assert_eq!(stage.travel[(60 - LOW) as usize], 1.);
        assert_eq!(stage.travel[(67 - LOW) as usize], 0.);
        assert_eq!(stage.travel[TREADLE], 1.);
        assert_eq!(stage.travel[PUSHROD], 1.);
        stage.frame();
        assert!(stage.pixels != stage.original);
        MIDI.push(0, &[0x80, 60, 64, 64, 64]);
        player.render(&mut audio);
        for _ in 0..6 {
            stage.step(1. / 60.);
        }
        assert_eq!(stage.travel[(60 - LOW) as usize], 0.);
        assert_eq!(stage.travel[(64 - LOW) as usize], 0.);
        assert!(LIGHTS[(60 - LOW) as usize].load(Relaxed));
        MIDI.push(0, &[0xb0, 64, 0]);
        player.render(&mut audio);
        for _ in 0..6 {
            stage.step(1. / 60.);
        }
        assert!(stage.travel == rest);
        stage.frame();
        assert!(stage.pixels == stage.original);
    }

    #[test]
    #[ignore = "offline silent preview for visual inspection, requires FFmpeg"]
    fn film() {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        std::fs::create_dir_all("dist").unwrap();
        let mut encoder = Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "-s",
                "3200x2000",
                "-r",
                "60",
                "-i",
                "-",
                "-vf",
                "scale=1920:1200:flags=lanczos",
                "-an",
                "-pix_fmt",
                "yuv420p",
                "-c:v",
                "libx264",
                "-crf",
                "14",
                "-preset",
                "veryfast",
                "-movflags",
                "+faststart",
                "dist/Performance.mp4",
            ])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut frames = encoder.stdin.take().unwrap();
        let mut times = vec![];
        for grand in [false, true] {
            let mut rig = Rig::new(grand);
            assert!(rig.wide.renderer.is_some() && rig.close.renderer.is_some());
            let mut player = Player::new(44100.);
            let mut audio = [0.; 1470];
            let chords = [
                [40, 47, 56, 59, 63, 66],
                [45, 52, 59, 61, 64, 68],
                [54, 61, 64, 68, 73, 78],
                [64, 71, 76, 78, 83, 87],
                [52, 59, 64, 66, 71, 76],
                [36, 48, 55, 59, 62, 67],
            ];
            for frame in 0..1200 {
                let f = frame / 2;
                let send = |n: u8, v: u8| {
                    if grand {
                        grand_motion(Event::Note(n, v as f64 / 127., 0.));
                    } else {
                        MIDI.push(0, &[144, n, v]);
                    }
                };
                for (i, chord) in chords.iter().enumerate() {
                    let tick = f - 42 - i as i32 * 52;
                    for (j, &n) in chord.iter().enumerate() {
                        let offset = [0, 2, 6, 10, 14, 22][j];
                        if frame % 2 == 0 && tick == offset {
                            send(n, [87, 73, 67, 80, 92, 74][j]);
                        }
                        if frame % 2 == 0 && tick == offset + 28 {
                            send(n, 0);
                        }
                    }
                }
                let damper = if (42..350).contains(&f) && (f - 42) % 52 > 3 {
                    127
                } else {
                    0
                };
                if grand {
                    PEDAL.store(damper, Relaxed);
                } else {
                    MIDI.push(0, &[176, 64, damper as u8]);
                    player.render(&mut audio);
                }
                let start = Instant::now();
                rig.step(1. / 60.);
                let pixels = rig.pixels();
                times.push(start.elapsed().as_micros());
                let data =
                    unsafe { std::slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), X * Y * 4) };
                frames.write_all(data).unwrap();
            }
        }
        drop(frames);
        assert!(encoder.wait().unwrap().success());
        times.sort();
        println!(
            "{} rendered frames, median {} us, 95th percentile {} us, max {} us",
            times.len(),
            times[times.len() / 2],
            times[times.len() * 95 / 100],
            times[times.len() - 1]
        );
    }
}

#[cfg(test)]
#[path = "../../../validation/key_views.rs"]
mod key_views;
