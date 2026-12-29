//! Offscreen OpenGL context shared by the piano and organ renderers.
//! The pianos use fixed-function projective UVs. The organ shades its mesh in GLSL.
use super::*;
const ARRAY: u32 = 0x8892;
const INDEX: u32 = 0x8893;
const TEX: u32 = 0x0de1;
const FB: u32 = 0x8d40;
const RB: u32 = 0x8d41;
const BGRA: u32 = 0x80e1;
const REV: u32 = 0x8367;
#[link(name = "OpenGL", kind = "framework")]
extern "C" {
    fn CGLChoosePixelFormat(attr: *const i32, p: *mut Id, n: *mut i32) -> i32;
    fn CGLCreateContext(p: Id, share: Id, ctx: *mut Id) -> i32;
    fn CGLReleasePixelFormat(p: Id);
    fn CGLSetCurrentContext(ctx: Id) -> i32;
    fn CGLGetCurrentContext() -> Id;
    fn CGLReleaseContext(ctx: Id);
    fn glEnable(e: u32);
    fn glClear(bits: u32);
    fn glDisable(cap: u32);
    fn glFrontFace(mode: u32);
    fn glDisableClientState(t: u32);
    fn glInterleavedArrays(format: u32, stride: i32, p: *const c_void);
    fn glTexEnvi(target: u32, name: u32, value: i32);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glGetError() -> u32;
    fn glGenFramebuffersEXT(n: i32, p: *mut u32);
    fn glBindFramebufferEXT(t: u32, i: u32);
    fn glCheckFramebufferStatusEXT(t: u32) -> u32;
    fn glGenRenderbuffersEXT(n: i32, p: *mut u32);
    fn glBindRenderbufferEXT(t: u32, i: u32);
    fn glRenderbufferStorageEXT(t: u32, f: u32, x: i32, y: i32);
    fn glFramebufferRenderbufferEXT(t: u32, attachment: u32, b: u32, i: u32);
    fn glGenTextures(n: i32, p: *mut u32);
    fn glBindTexture(t: u32, i: u32);
    fn glTexParameteri(t: u32, p: u32, value: i32);
    fn glTexImage2D(
        t: u32,
        level: i32,
        fmt: i32,
        w: i32,
        h: i32,
        b: i32,
        f: u32,
        kind: u32,
        src: *const u32,
    );
    fn glTexSubImage2D(
        t: u32,
        level: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        f: u32,
        kind: u32,
        src: *const u32,
    );
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glEnableClientState(t: u32);
    fn glVertexPointer(n: i32, t: u32, stride: i32, p: *const c_void);
    fn glTexCoordPointer(n: i32, t: u32, stride: i32, p: *const c_void);
    fn glGenBuffers(n: i32, p: *mut u32);
    fn glBindBuffer(t: u32, i: u32);
    fn glBufferData(t: u32, n: isize, data: *const c_void, usage: u32);
    fn glBufferSubData(t: u32, offset: isize, n: isize, data: *const c_void);
    fn glDrawElements(t: u32, n: i32, f: u32, p: *const c_void);
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, f: u32, kind: u32, p: *mut u32);
    fn glLoadMatrixf(data: *const f32);
}
struct Context(Id);
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            CGLReleaseContext(self.0);
        }
    }
}
struct Restore(Id);
impl Drop for Restore {
    fn drop(&mut self) {
        unsafe {
            CGLSetCurrentContext(self.0);
        }
    }
}
pub(super) mod organ;
impl Context {
    unsafe fn target(width: usize, height: usize) -> Option<Self> {
        let mut fmt = null_mut();
        let mut n = 0;
        if CGLChoosePixelFormat([73, 96, 8, 24, 0].as_ptr(), &mut fmt, &mut n) != 0 || fmt.is_null()
        {
            return None;
        }
        let mut context = null_mut();
        let status = CGLCreateContext(fmt, null_mut(), &mut context);
        CGLReleasePixelFormat(fmt);
        if status != 0 || context.is_null() {
            return None;
        }
        let ctx = Context(context);
        let _prev = ctx.enter()?;
        let mut fb = 0;
        glGenFramebuffersEXT(1, &mut fb);
        glBindFramebufferEXT(FB, fb);
        for (channel, format) in [(0x8ce0, 0x8058), (0x8d00, 0x81a6)] {
            let mut rb = 0;
            glGenRenderbuffersEXT(1, &mut rb);
            glBindRenderbufferEXT(RB, rb);
            glRenderbufferStorageEXT(RB, format, width as i32, height as i32);
            glFramebufferRenderbufferEXT(FB, channel, RB, rb);
        }
        if glCheckFramebufferStatusEXT(FB) != 0x8cd5 {
            return None;
        }
        Some(ctx)
    }
    unsafe fn enter(&self) -> Option<Restore> {
        let prev = CGLGetCurrentContext();
        (CGLSetCurrentContext(self.0) == 0).then_some(Restore(prev))
    }
}
type GpuVertex = [f32; 7];
fn vertex([x, y, z]: Vertex, [u, v, recip]: Vertex) -> GpuVertex {
    let d = 1. / recip;
    [
        x,
        y,
        z,
        d * u / X as f32,
        d * v / ATLAS_HEIGHT as f32,
        0.,
        d,
    ]
}
impl Camera {
    pub(super) fn world(&self, [x, y, q]: Vertex) -> Vertex {
        let m = &self.0;
        let d = q.recip();
        let u = (x - 0.5 * X as f32) * d / (X as f32 * m[12]) - m[3];
        let v = -(y - 0.5 * Y as f32) * d / (X as f32 * m[12]) - m[7];
        let w = -d - m[11];
        std::array::from_fn(|i| m[i] * u + m[4 + i] * v + m[8 + i] * w)
    }
    pub(super) fn turn(&self, angle: f32) -> Self {
        let mut a = self.0;
        let (s, c) = angle.sin_cos();
        for i in [0, 4, 8] {
            let (x, y) = (a[i], a[i + 1]);
            a[i] = x * c + y * s;
            a[i + 1] = y * c - x * s;
        }
        Camera(a)
    }
    fn matrix(&self, span: f32) -> [f32; 16] {
        let a = &self.0;
        let mut m = [0.; 16];
        for i in 0..4 {
            m[i * 4] = 2. * a[12] * a[i] / span;
            m[i * 4 + 1] = -2. * a[12] * X as f32 / Y as f32 * a[i + 4];
            m[i * 4 + 2] = -a[8 + i];
            m[i * 4 + 3] = -a[8 + i];
        }
        m[14] -= 1.2;
        m
    }
    pub(super) fn at_keybed(&self, x: f32, y: f32, z: f32) -> Vertex {
        let a = self.world([x, y, 1.]);
        let b = self.world([x, y, 0.25]);
        let t = (z - a[2]) / (b[2] - a[2]);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
}
// The narrow sides of a key project to less than a pixel at some angles.
// Re-projecting that line across an exposed face produces bands. Use a
// continuous reflection and shadow profile, indexed by height above the
// adjacent white key. Keep the bevels and keytops in their Cycles material.
struct Side {
    point: usize,
    neighbour: usize,
    row: f32,
}

const SIDE_ROWS: usize = 2;
const ATLAS_HEIGHT: usize = ebony::HEIGHT + SIDE_ROWS;
fn profiles() -> [[u32; 64]; SIDE_ROWS] {
    std::array::from_fn(|row| {
        std::array::from_fn(|x| {
            let above = x as f32 - 36.;
            let light = 1. - (-above.max(0.) * 0.32).exp();
            if row == 0 {
                blend(0xff403831, 0xffc9c0b2, light)
            } else {
                // A soft reflection of the adjacent pale key.
                let band = (-(above - 4.).powi(2) / 28.).exp();
                blend(0xff11100f, 0xff39342e, (0.40 + 0.60 * band) * light)
            }
        })
    })
}
impl Side {
    fn adjacent(stage: &Stage, i: usize, tri: Face) -> Option<usize> {
        let part = stage.parts.get(i).filter(|_| i < KEYS)?;
        let positions = tri.map(|k| part.xyz[k]);
        let span = |axis: usize| {
            let [a, b, c] = positions.map(|v| v[axis]);
            a.max(b).max(c) - a.min(b).min(c)
        };
        if span(2) < 0.02 || span(1) < 0.012 || span(0) > 0.002 {
            return None;
        }
        let direction = if positions[0][0] < part.centre { -1 } else { 1 };
        let mut j = i.checked_add_signed(direction)?;
        if j < KEYS && stage.parts[j].ebony.is_some() {
            j = j.checked_add_signed(direction)?;
        }
        (j < KEYS).then_some(j)
    }
}

unsafe fn upload(patch: &lid::Patch) {
    let [x, y] = patch.at;
    let [w, h] = patch.size;
    glTexSubImage2D(
        TEX,
        0,
        x as i32,
        y as i32,
        w as i32,
        h as i32,
        BGRA,
        REV,
        patch.pixels.as_ptr(),
    );
}

// One set of GPU resources per X-ray view. The indices and studio
// lighting never change. Stream only the vertices of moving assemblies.
struct CutawayBuffers {
    texture: u32,
    buffers: [u32; 2],
}
impl CutawayBuffers {
    unsafe fn new(mesh: &xray::Mesh) -> Self {
        let mut texture = 0;
        glGenTextures(1, &mut texture);
        glBindTexture(TEX, texture);
        glTexParameteri(TEX, 0x2800, 0x2601);
        glTexParameteri(TEX, 0x2801, 0x2601);
        let (pixels, w, h) = mesh.texture();
        glTexImage2D(
            TEX,
            0,
            0x8058,
            w as i32,
            h as i32,
            0,
            BGRA,
            REV,
            pixels.as_ptr(),
        );
        let mut buffers = [0; 2];
        glGenBuffers(2, buffers.as_mut_ptr());
        glBindBuffer(ARRAY, buffers[0]);
        glBufferData(
            ARRAY,
            std::mem::size_of_val(&mesh.points[..]) as isize,
            null(),
            0x88e8,
        );
        glBindBuffer(INDEX, buffers[1]);
        let indices = mesh.indices();
        glBufferData(
            INDEX,
            std::mem::size_of_val(indices) as isize,
            indices.as_ptr().cast(),
            0x88e4,
        );
        Self { texture, buffers }
    }

    unsafe fn draw(&self, mesh: &mut xray::Mesh, lens: &Camera, span: f32) {
        glBindTexture(TEX, self.texture);
        glBindBuffer(ARRAY, self.buffers[0]);
        glBindBuffer(INDEX, self.buffers[1]);
        let changed = mesh.take_changed();
        if !changed.is_empty() {
            let offset = std::mem::size_of_val(&mesh.points[..changed.start]);
            let update = &mesh.points[changed];
            glBufferSubData(
                ARRAY,
                offset as isize,
                std::mem::size_of_val(update) as isize,
                update.as_ptr().cast(),
            );
        }
        glLoadMatrixf(lens.matrix(span).as_ptr());
        glInterleavedArrays(0x2a29, 0, null()); // T2F_C4UB_V3F
        let offset = mesh.draw.start * std::mem::size_of::<u16>();
        glDrawElements(4, mesh.draw.len() as i32, 0x1403, offset as *const c_void);
    }
}

pub(super) struct Orbit {
    grand: bool,
    ctx: Context,
    count: i32,
    open_count: i32,
    stage_buffers: [u32; 2],
    scene_tex: u32,
    cutaway: [Option<CutawayBuffers>; 2],
    vertices: Vec<GpuVertex>,
    sides: Vec<Side>,
    background: Option<lid::Patch>,
    pub image: Vec<u32>,
    dirty: bool,
    rows: std::ops::Range<usize>,
}
impl Orbit {
    pub fn new(stage: &Stage) -> Option<Self> {
        let cam = &stage.cam;
        let grand = stage.grand;
        unsafe {
            let ctx = Context::target(X, Y)?;
            let _prev = ctx.enter()?;
            let mut tex = 0;
            glGenTextures(1, &mut tex);
            glBindTexture(TEX, tex);
            for (k, v) in [
                (0x2800, 0x2601),
                (0x2801, 0x2601),
                (0x2802, 0x812f),
                (0x2803, 0x812f),
            ] {
                glTexParameteri(TEX, k, v);
            }
            glTexImage2D(
                TEX,
                0,
                0x8058,
                X as i32,
                ATLAS_HEIGHT as i32,
                0,
                BGRA,
                REV,
                null(),
            );
            for map in stage.parts.iter().filter_map(|p| p.ebony.as_ref()) {
                glTexSubImage2D(
                    TEX,
                    0,
                    map.dest[0] as i32,
                    map.dest[1] as i32,
                    map.size[0] as i32,
                    map.size[1] as i32,
                    BGRA,
                    REV,
                    map.pixels.as_ptr(),
                );
            }
            let lid = grand.then(|| lid::prepare(stage));
            if let Some(maps) = &lid {
                upload(&maps.isolated);
            }
            let colours = profiles();
            glTexSubImage2D(
                TEX,
                0,
                0,
                ebony::HEIGHT as i32,
                64,
                SIDE_ROWS as i32,
                BGRA,
                REV,
                colours.as_ptr().cast(),
            );
            glEnable(TEX);
            glEnable(0xb71);
            glEnableClientState(0x8074);
            glEnableClientState(0x8078);
            glViewport(0, 0, X as i32, Y as i32);
            let mut r = Reader(&(if grand { C5 } else { SCENE })[4 + 2 * 13 * 4..]);
            let mut points = Vec::new();
            let mut faces = Vec::new();
            let mut cover = Vec::new();
            // Side faces use separate texture coordinates at shared
            // vertices. Keep their duplicates at the end of the dynamic
            // vertex block so static geometry stays resident.
            let mobile: usize = stage.parts.iter().map(|p| p.xyz.len()).sum();
            let mut sides = Vec::new();
            for i in 0..r.int() {
                if i == stage.parts.len() {
                    points.resize(mobile + sides.len(), [0.; 7]);
                }
                let p = Part::read(&mut r, cam);
                let base = points.len() as u32;
                // The hood and its raised script are the only Rhodes
                // meshes above the 800 mm name rail. Keep those indices
                // together so taking the lid off needs no second scene.
                let hood = !grand && p.xyz.iter().any(|v| v[2] > 0.800);
                for tri in p.faces {
                    if hood {
                        cover.extend(tri.map(|k| k as u32 + base));
                    } else if let Some(neighbour) = Side::adjacent(stage, i, tri) {
                        let row = if stage.parts[i].ebony.is_some() {
                            1.5
                        } else {
                            0.5
                        };
                        for k in tri {
                            faces.push((mobile + sides.len()) as u32);
                            sides.push(Side {
                                point: base as usize + k,
                                neighbour,
                                row,
                            });
                        }
                    } else {
                        faces.extend(tri.map(|k| k as u32 + base));
                    }
                }
                if let Some(prop) = lid
                    .as_ref()
                    .and_then(|maps| maps.props.iter().find(|prop| prop.origin == p.origin))
                {
                    points.extend(
                        p.xyz
                            .iter()
                            .zip(&p.uv)
                            .map(|(&xyz, &uv)| vertex(xyz, prop.coords(uv))),
                    );
                    continue;
                }
                // In the rest projection the left stay runs behind a front leg.
                // Sample its unobscured chrome along the same cylinder axis so
                // turning the piano cannot paint the foreground leg on the stay.
                if !grand
                    && p.centre < -0.1
                    && p.xyz.len() == 256
                    && p.xyz
                        .iter()
                        .any(|v| v[0] < -0.60 && v[1] > 0.2 && v[2] < 0.1)
                    && p.xyz.iter().any(|v| v[0] > -0.06 && v[2] > 0.6)
                {
                    let axis = [0.5911f32, -0.014, 0.537];
                    for xyz in p.xyz {
                        let u = if xyz[2] < 0.3 { 0. } else { 1. };
                        let offset = 0.10 - 0.86 * u;
                        let mut patch = xyz;
                        for k in 0..3 {
                            patch[k] += axis[k] * offset;
                        }
                        points.push(vertex(xyz, cam.screen(patch)));
                    }
                } else {
                    points.extend(p.xyz.iter().zip(&p.uv).map(|(&xyz, &uv)| vertex(xyz, uv)));
                }
            }
            let open_count = faces.len() as i32;
            faces.append(&mut cover);
            let mut buf = [0; 2];
            glGenBuffers(2, buf.as_mut_ptr());
            glBindBuffer(ARRAY, buf[0]);
            glBufferData(
                ARRAY,
                (points.len() * 28) as isize,
                points.as_ptr().cast(),
                0x88e8,
            );
            glVertexPointer(3, 0x1406, 28, null());
            glTexCoordPointer(4, 0x1406, 28, 12usize as *const c_void);
            glBindBuffer(INDEX, buf[1]);
            glBufferData(
                INDEX,
                (faces.len() * 4) as isize,
                faces.as_ptr().cast(),
                0x88e4,
            );
            if glGetError() != 0 {
                return None;
            }
            Some(Self {
                grand,
                ctx,
                count: faces.len() as i32,
                open_count,
                stage_buffers: buf,
                scene_tex: tex,
                cutaway: [None, None],
                vertices: Vec::new(),
                sides,
                background: lid.map(|maps| maps.background),
                image: vec![0; X * Y],
                dirty: true,
                rows: 0..Y,
            })
        }
    }
    // Include both the old footprint and the new one. Usually only a
    // small strip around the playing keys needs a new texture upload.
    pub fn changed(&mut self, pixels: &[(usize, f32)]) {
        self.dirty = true;
        let (mut lo, mut hi) = (X * Y, 0);
        for &(i, _) in pixels {
            lo = lo.min(i);
            hi = hi.max(i);
        }
        if lo <= hi {
            self.rows.start = self.rows.start.min(lo / X);
            self.rows.end = self.rows.end.max(hi / X + 1);
        }
    }
    pub fn render(
        &mut self,
        cam: &Camera,
        view: &Camera,
        parts: &[Part],
        pixels: &[u32],
        travel: &[f32; PARTS],
        xray: Option<&mut xray::Xray>,
    ) -> bool {
        unsafe {
            let Some(_prev) = self.ctx.enter() else {
                return false;
            };
            if self.dirty {
                self.vertices.clear();
                for (i, p) in parts.iter().enumerate() {
                    let rest = rest(self.grand, i);
                    if let Some(map) = &p.ebony {
                        self.vertices
                            .extend(p.uv.iter().enumerate().map(|(k, &uv)| {
                                let xyz = if travel[i] == rest {
                                    p.xyz[k]
                                } else {
                                    cam.world(p.posed[k])
                                };
                                vertex(xyz, map.coords(uv))
                            }));
                    } else if travel[i] == rest {
                        self.vertices
                            .extend(p.xyz.iter().zip(&p.uv).map(|(&pos, &uv)| vertex(pos, uv)));
                    } else {
                        self.vertices
                            .extend(p.posed.iter().map(|&uv| vertex(cam.world(uv), uv)));
                    }
                }
                let top = if self.grand { 0.743 } else { 0.729 };
                for side in &self.sides {
                    let [x, y, z, ..] = self.vertices[side.point];
                    let i = side.neighbour;
                    let t = travel[i];
                    let angle = parts[i].amount * t * t * (3. - 2. * t);
                    let neighbour_z = top + angle * (y - parts[i].origin[1]);
                    let u = 36.5 + (z - neighbour_z) * 1000.;
                    let uv = [u.clamp(0.5, 63.5), ebony::HEIGHT as f32 + side.row, 1.];
                    self.vertices.push(vertex([x, y, z], uv));
                }
                glBufferSubData(
                    ARRAY,
                    0,
                    (self.vertices.len() * 28) as isize,
                    self.vertices.as_ptr().cast(),
                );
                if !self.rows.is_empty() {
                    let start = self.rows.start;
                    let height = self.rows.len();
                    glTexSubImage2D(
                        TEX,
                        0,
                        0,
                        start as i32,
                        X as i32,
                        height as i32,
                        BGRA,
                        REV,
                        pixels[start * X..].as_ptr(),
                    );
                    // The software fallback keeps its complete fixed image.
                    // Restore the unobstructed projection only on GPU uploads
                    // that touch the support, including the first full frame.
                    if let Some(patch) = &self.background {
                        let y = patch.at[1];
                        if start < y + patch.size[1] && y < self.rows.end {
                            upload(patch);
                        }
                    }
                    self.rows = std::ops::Range { start: Y, end: 0 };
                }
                self.dirty = false;
            }
            let h = xray.as_ref().map_or(Y, |x| x.rows);
            glViewport(0, 0, X as i32, h as i32);
            glClear(0x4100);
            let span = xray.as_ref().map_or(1., |x| x.span);
            glLoadMatrixf(view.matrix(span).as_ptr());
            let count = if xray.is_some() {
                // The projection flips Y for AppKit's top-left origin.
                glFrontFace(0x0900);
                glEnable(0x0b44);
                self.open_count
            } else {
                self.count
            };
            glDrawElements(4, count, 0x1405, null());
            if let Some(xray) = xray {
                glTexEnvi(0x2300, 0x2200, 0x0104); // ADD warm light to sounding notes
                for (slot, (mesh, lens)) in self
                    .cutaway
                    .iter_mut()
                    .zip([(&mut xray.harp, view), (&mut xray.detail, &xray.lens)])
                {
                    let study = slot.get_or_insert_with(|| CutawayBuffers::new(mesh));
                    study.draw(mesh, lens, span);
                }
                glDisable(0x0b44);
                glFrontFace(0x0901);
                glTexEnvi(0x2300, 0x2200, 0x2100); // MODULATE
                glBindTexture(TEX, self.scene_tex);
                // Restore both bindings and pointers. The next frame may
                // update the keyboard's VBO before drawing anything.
                glBindBuffer(ARRAY, self.stage_buffers[0]);
                glBindBuffer(INDEX, self.stage_buffers[1]);
                glDisableClientState(0x8076);
                glEnableClientState(0x8078);
                glVertexPointer(3, 0x1406, 28, null());
                glTexCoordPointer(4, 0x1406, 28, 12usize as *const c_void);
                glColor4f(1., 1., 1., 1.);
            }
            glReadPixels(0, 0, X as i32, h as i32, BGRA, REV, self.image.as_mut_ptr());
            glGetError() == 0
        }
    }
}
