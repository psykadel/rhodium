//! Apple fixed-function GPU pipeline. Rust supplies the geometry, view matrix,
//! four-component projective UVs and a depth buffer. No shader compiler needed.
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
impl Context {
    unsafe fn enter(&self) -> Option<Restore> {
        let prev = CGLGetCurrentContext();
        (CGLSetCurrentContext(self.0) == 0).then_some(Restore(prev))
    }
}
type GpuVertex = [f32; 7];
fn vertex([x, y, z]: Vertex, [u, v, recip]: Vertex) -> GpuVertex {
    let d = 1. / recip;
    [x, y, z, d * u / X as f32, d * v / Y as f32, 0., d]
}
impl Camera {
    fn world(&self, [x, y, q]: Vertex) -> Vertex {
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
    fn matrix(&self) -> [f32; 16] {
        let a = &self.0;
        let mut m = [0.; 16];
        for i in 0..4 {
            m[i * 4] = 2. * a[12] * a[i];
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
pub(super) struct Orbit {
    ctx: Context,
    count: i32,
    vertices: Vec<GpuVertex>,
    pub image: Vec<u32>,
    dirty: bool,
    rows: std::ops::Range<usize>,
}
impl Orbit {
    pub fn new(cam: &Camera, grand: bool) -> Option<Self> {
        unsafe {
            let mut fmt = null_mut();
            let mut n = 0;
            if CGLChoosePixelFormat([73, 96, 8, 24, 0].as_ptr(), &mut fmt, &mut n) != 0
                || fmt.is_null()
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
                glRenderbufferStorageEXT(RB, format, X as i32, Y as i32);
                glFramebufferRenderbufferEXT(FB, channel, RB, rb);
            }
            if glCheckFramebufferStatusEXT(FB) != 0x8cd5 {
                return None;
            }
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
            glTexImage2D(TEX, 0, 0x8058, X as i32, Y as i32, 0, BGRA, REV, null());
            glEnable(TEX);
            glEnable(0xb71);
            glEnableClientState(0x8074);
            glEnableClientState(0x8078);
            glViewport(0, 0, X as i32, Y as i32);
            let mut r = Reader(&(if grand { C5 } else { SCENE })[4 + 2 * 13 * 4..]);
            let mut points = Vec::new();
            let mut faces = Vec::new();
            for id in 0..r.int() {
                let p = Part::read(&mut r, cam);
                let base = points.len() as u32;
                for tri in p.faces {
                    faces.extend(tri.map(|i| i as u32 + base));
                }
                // In the rest projection the left stay runs behind a front leg.
                // Sample its unobscured chrome along the same cylinder axis so
                // turning the piano cannot paint the foreground leg on the stay.
                if !grand && id == 95 && p.xyz.len() == 256 {
                    let axis = [0.4849f32, -0.014, 0.537];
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
                ctx,
                count: faces.len() as i32,
                vertices: Vec::new(),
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
    ) -> bool {
        unsafe {
            let Some(_prev) = self.ctx.enter() else {
                return false;
            };
            if self.dirty {
                self.vertices.clear();
                for (i, p) in parts.iter().enumerate() {
                    let rest = rest(parts.len() == PARTS, i);
                    if travel[i] == rest {
                        self.vertices
                            .extend(p.xyz.iter().zip(&p.uv).map(|(&pos, &uv)| vertex(pos, uv)));
                    } else {
                        self.vertices
                            .extend(p.posed.iter().map(|&uv| vertex(cam.world(uv), uv)));
                    }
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
                    self.rows = std::ops::Range { start: Y, end: 0 };
                }
                self.dirty = false;
            }
            glClear(0x4100);
            glLoadMatrixf(view.matrix().as_ptr());
            glDrawElements(4, self.count, 0x1405, null());
            glReadPixels(0, 0, X as i32, Y as i32, BGRA, REV, self.image.as_mut_ptr());
            glGetError() == 0
        }
    }
}
