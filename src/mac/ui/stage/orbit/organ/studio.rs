//! GPU materials in the same offscreen context as the Rhodes. The fallback
//! shades the posed mesh and uses the same depth convention and camera.
use super::*;
use std::mem::size_of;
extern "C" {
    fn glUniform1i(location: i32, x: i32);
    fn glActiveTexture(t: u32);
    fn glCopyTexSubImage2D(t: u32, level: i32, x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32);
    fn glNormalPointer(t: u32, stride: i32, ptr: *const c_void);
    fn glColorPointer(n: i32, t: u32, stride: i32, ptr: *const c_void);
    fn glCreateShader(kind: u32) -> u32;
    fn glShaderSource(id: u32, count: i32, src: *const *const u8, len: *const i32);
    fn glCompileShader(id: u32);
    fn glGetShaderiv(id: u32, pname: u32, value: *mut i32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(id: u32);
    fn glGetProgramiv(id: u32, pname: u32, value: *mut i32);
    fn glUseProgram(id: u32);
    fn glGetUniformLocation(id: u32, name: *const c_char) -> i32;
    fn glUniform3f(location: i32, x: f32, y: f32, z: f32);
}
unsafe fn lighting() -> Option<u32> {
    let program = glCreateProgram();
    let mut ok = 0;
    let vertex = r#"#version 120
    varying vec3 position;
    varying vec3 normal;
    varying vec4 color;
    varying vec4 finish;
    void main(){
        gl_Position=gl_ModelViewMatrix*gl_Vertex;
        position=gl_Vertex.xyz;
        normal=gl_Normal;
        color=gl_Color;
        finish=gl_MultiTexCoord0;
    }"#;
    for (kind, src) in [(0x8b31, vertex), (0x8b30, include_str!("studio.frag"))] {
        let shader = glCreateShader(kind);
        glShaderSource(shader, 1, &src.as_ptr(), &(src.len() as i32));
        glCompileShader(shader);
        glGetShaderiv(shader, 0x8b81, &mut ok);
        if ok == 0 {
            return None;
        }
        glAttachShader(program, shader);
    }
    glLinkProgram(program);
    glGetProgramiv(program, 0x8b82, &mut ok);
    if ok == 0 {
        return None;
    }
    glUseProgram(program);
    glUniform1i(glGetUniformLocation(program, c"shadowMap".as_ptr()), 1);
    Some(program)
}
pub(super) struct Studio {
    ctx: Context,
    eye: i32,
    program: u32,
    shadows: i32,
    opened: Option<bool>,
}
impl Studio {
    pub(super) fn new(model: &Model) -> Option<Self> {
        unsafe {
            let ctx = Context::target(WIDTH, HEIGHT)?;
            let _prev = ctx.enter()?;
            let program = lighting()?;
            let eye = glGetUniformLocation(program, c"eye".as_ptr());
            let shadows = glGetUniformLocation(program, c"shadows".as_ptr());
            glActiveTexture(0x84c1);
            let mut map = 0;
            glGenTextures(1, &mut map);
            glBindTexture(TEX, map);
            for k in [0x2800, 0x2801] {
                glTexParameteri(TEX, k, 0x2600)
            }
            glTexImage2D(
                TEX,
                0,
                0x81a6,
                WIDTH as i32,
                HEIGHT as i32,
                0,
                0x1902,
                0x1405,
                null(),
            );
            glActiveTexture(0x84c0);
            glEnable(0x0b71);
            glViewport(0, 0, WIDTH as i32, HEIGHT as i32);
            let mut tex = 0;
            glGenTextures(1, &mut tex);
            glBindTexture(TEX, tex);
            for k in [0x2800, 0x2801] {
                glTexParameteri(TEX, k, 0x2601)
            }
            let mut state = 317u32;
            let noise: Vec<u32> = (0..256 * 256)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state
                })
                .collect();
            glTexImage2D(TEX, 0, 0x8058, 256, 256, 0, BGRA, REV, noise.as_ptr());
            let mut buffers = [0; 2];
            glGenBuffers(2, buffers.as_mut_ptr());
            glBindBuffer(ARRAY, buffers[0]);
            glBufferData(
                ARRAY,
                std::mem::size_of_val(&model.posed[..]) as isize,
                model.posed.as_ptr().cast(),
                0x88e8,
            );
            glBindBuffer(INDEX, buffers[1]);
            glBufferData(
                INDEX,
                std::mem::size_of_val(&model.indices[..]) as isize,
                model.indices.as_ptr().cast(),
                0x88e4,
            );
            for s in [0x8074, 0x8075, 0x8076, 0x8078] {
                glEnableClientState(s)
            }
            let stride = size_of::<Surface>() as i32;
            glVertexPointer(3, 0x1406, stride, null());
            glNormalPointer(
                0x1406,
                stride,
                std::mem::offset_of!(Surface, normal) as *const c_void,
            );
            glColorPointer(
                4,
                0x1406,
                stride,
                std::mem::offset_of!(Surface, color) as *const c_void,
            );
            glTexCoordPointer(
                4,
                0x1406,
                stride,
                std::mem::offset_of!(Surface, finish) as *const c_void,
            );
            (glGetError() == 0).then_some(Self {
                ctx,
                eye,
                program,
                shadows,
                opened: None,
            })
        }
    }
    pub(super) fn draw(
        &mut self,
        model: &mut Model,
        views: &[(Lens, Range<usize>)],
        pixels: &mut [u32],
    ) -> bool {
        unsafe {
            let Some(_prev) = self.ctx.enter() else {
                return false;
            };
            let dirty = !model.dirty.is_empty();
            if dirty {
                let slice = &model.posed[model.dirty.clone()];
                glBufferSubData(
                    ARRAY,
                    (model.dirty.start * size_of::<Surface>()) as isize,
                    std::mem::size_of_val(slice) as isize,
                    slice.as_ptr().cast(),
                );
                model.dirty = Range {
                    start: model.posed.len(),
                    end: 0,
                };
            }
            // Parallel studio key light. Reuse the target depth attachment
            // for the shadow pass, and keep the map during camera-only moves.
            let opened = !views[1].1.is_empty();
            if dirty || self.opened != Some(opened) {
                self.opened = Some(opened);
                glUseProgram(0);
                glClear(0x4100);
                let shadow = [
                    0.68, 0., 0., 0., 0., 1.05, 0., 0., 0.2584, 0.546, -1.65, 0., -0.36, -0.29,
                    0.86, 1.,
                ];
                glLoadMatrixf(shadow.as_ptr());
                for (_, indices) in &views[..2] {
                    glDrawElements(
                        4,
                        indices.len() as i32,
                        0x1405,
                        (indices.start * 4) as *const c_void,
                    );
                }
                glActiveTexture(0x84c1);
                glCopyTexSubImage2D(TEX, 0, 0, 0, 0, 0, WIDTH as i32, HEIGHT as i32);
                glActiveTexture(0x84c0);
                glUseProgram(self.program);
            }
            glClear(0x4100);
            for (i, (lens, indices)) in views.iter().enumerate() {
                glUniform1i(self.shadows, i32::from(i < 2));
                if indices.is_empty() {
                    continue;
                }
                let [x, y, z] = lens.eye;
                glUniform3f(self.eye, x, y, z);
                glLoadMatrixf(lens.camera.matrix(1.).as_ptr());
                glDrawElements(
                    4,
                    indices.len() as i32,
                    0x1405,
                    (indices.start * 4) as *const c_void,
                );
            }
            glReadPixels(
                0,
                0,
                WIDTH as i32,
                HEIGHT as i32,
                BGRA,
                REV,
                pixels.as_mut_ptr(),
            );
            glGetError() == 0
        }
    }
}

pub(super) fn software(
    model: &Model,
    views: &[(Lens, Range<usize>)],
    pixels: &mut [u32],
    depth: &mut [f32],
) {
    pixels.fill(0xff000000);
    depth.fill(0.);
    for (lens, range) in views {
        for tri in model.indices[range.clone()].as_chunks::<3>().0 {
            let corners = [tri[0], tri[1], tri[2]].map(|k| model.posed[k as usize]);
            let screen = corners.map(|p| {
                let [x, y, z] = lens.camera.screen(p.xyz);
                [x * WIDTH as f32 / X as f32, y * HEIGHT as f32 / Y as f32, z]
            });
            if screen.iter().any(|p| p[2] <= 0.) {
                continue;
            }
            let colors = corners.map(|p| {
                let strength =
                    p.color[3] * (0.58 + 0.53 * dot(p.normal, [-0.36, -0.65, 0.67]).max(0.));
                let accent = if p.finish[3] < 0. {
                    [0., 0.36, 0.45]
                } else {
                    [0.53, 0.26, 0.]
                };
                std::array::from_fn::<_, 3, _>(|i| {
                    255. * (p.color[i] * strength + accent[i] * p.finish[3].abs())
                })
            });
            raster(&screen, &[[0, 1, 2]], |index, z, _, w| {
                let (x, y) = (index % X, index / X);
                if x >= WIDTH || y >= HEIGHT {
                    return;
                }
                let j = y * WIDTH + x;
                if z <= depth[j] {
                    return;
                }
                depth[j] = z;
                let c = |k: usize| (dot(colors.map(|p| p[k]), w) / z).clamp(0., 255.) as u32;
                pixels[j] = 0xff000000 | c(0) << 16 | c(1) << 8 | c(2);
            });
        }
    }
}
