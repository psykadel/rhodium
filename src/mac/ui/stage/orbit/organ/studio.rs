//! GPU materials in the same offscreen context as the Rhodes. The fallback
//! shades the posed mesh and uses the same depth convention and camera.
use super::*;
use std::mem::size_of;
extern "C" {
    fn glScissor(x: i32, y: i32, width: i32, height: i32);
    fn glDepthFunc(func: u32);
    fn glColorMask(r: u8, g: u8, b: u8, a: u8);
    fn glFrontFace(winding: u32);
    fn glUniform1i(location: i32, x: i32);
    fn glUniform1f(location: i32, x: f32);
    fn glClientActiveTexture(t: u32);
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
    varying vec2 ink;
    void main(){
        gl_Position=ftransform();
        position=gl_Vertex.xyz;
        normal=gl_Normal;
        color=gl_Color;
        finish=gl_MultiTexCoord0;
        ink=gl_MultiTexCoord1.xy;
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
    glUniform1i(glGetUniformLocation(program, c"legends".as_ptr()), 2);
    Some(program)
}
pub(super) struct Studio {
    ctx: Context,
    eye: i32,
    program: u32,
    view: i32,
    drum: i32,
    opened: Option<bool>,
}
impl Studio {
    pub(super) fn new(model: &Model) -> Option<Self> {
        unsafe {
            let ctx = Context::target(WIDTH, HEIGHT)?;
            let _prev = ctx.enter()?;
            let program = lighting()?;
            let eye = glGetUniformLocation(program, c"eye".as_ptr());
            let view = glGetUniformLocation(program, c"view".as_ptr());
            let drum = glGetUniformLocation(program, c"azimuth".as_ptr());
            glActiveTexture(0x84c1);
            let mut map = 0;
            glGenTextures(1, &mut map);
            glBindTexture(TEX, map);
            for k in [0x2800, 0x2801] {
                glTexParameteri(TEX, k, 0x2601)
            }
            // LINEAR + COMPARE_R_TO_TEXTURE yields four filtered depth
            // comparisons for each sample taken by shadow2D.
            glTexParameteri(TEX, 0x884c, 0x884e);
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
            // The camera projects into top-down image rows. This reverses
            // winding compared to the light's conventional depth projection.
            glEnable(0x0b44);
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
            let print = legends::rasterize(model);
            glActiveTexture(0x84c2);
            glGenTextures(1, &mut tex);
            glBindTexture(TEX, tex);
            glTexParameteri(TEX, 0x2800, 0x2601);
            glTexParameteri(TEX, 0x2801, 0x2703);
            glTexParameteri(TEX, 0x8191, 1); // GENERATE_MIPMAP in the GL 2.1 context
            glTexImage2D(
                TEX,
                0,
                0x8040,
                legends::WIDTH as i32,
                legends::HEIGHT as i32,
                0,
                0x1909,
                0x1401,
                print.coverage.as_ptr().cast(),
            );
            glActiveTexture(0x84c0);
            let mut buffers = [0; 3];
            glGenBuffers(3, buffers.as_mut_ptr());
            // The printed numbers travel with the rest of the drawbar.
            // Their texture coordinates are immutable.
            glBindBuffer(ARRAY, buffers[2]);
            glBufferData(
                ARRAY,
                std::mem::size_of_val(&print.uv[..]) as isize,
                print.uv.as_ptr().cast(),
                0x88e4,
            );
            glClientActiveTexture(0x84c1);
            glEnableClientState(0x8078);
            glTexCoordPointer(2, 0x1406, 0, null());
            glClientActiveTexture(0x84c0);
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
                std::mem::size_of_val(&print.indices[..]) as isize,
                print.indices.as_ptr().cast(),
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
                view,
                drum,
                opened: None,
            })
        }
    }
    pub(super) fn draw(
        &mut self,
        model: &Model,
        views: &[(Lens, Range<usize>)],
        pixels: &mut [u32],
        rows: Range<usize>,
    ) -> bool {
        unsafe {
            let Some(_prev) = self.ctx.enter() else {
                return false;
            };
            model.changes(|points| {
                let slice = &model.posed[points.clone()];
                glBufferSubData(
                    ARRAY,
                    (points.start * size_of::<Surface>()) as isize,
                    std::mem::size_of_val(slice) as isize,
                    slice.as_ptr().cast(),
                );
            });
            // The key light falls on the exterior. The rotors and shaft
            // turn under solid shelves. Leave those out of the light pass
            // so a turning scanner or a new pickup glow can reuse the map.
            let opened = !views[1].1.is_empty();
            if model.dirty[..COVER].contains(&true) || self.opened != Some(opened) {
                self.opened = Some(opened);
                glUseProgram(0);
                glFrontFace(0x0901);
                glColorMask(0, 0, 0, 0);
                glClear(0x0100);
                let shadow = [
                    0.68, 0., 0., 0., 0., 1.05, 0., 0., 0.2584, 0.546, -1.65, 0., -0.36, -0.29,
                    0.86, 1.,
                ];
                glLoadMatrixf(shadow.as_ptr());
                glDrawElements(4, views[0].1.len() as i32, 0x1405, null());
                glColorMask(1, 1, 1, 1);
                glActiveTexture(0x84c1);
                glCopyTexSubImage2D(TEX, 0, 0, 0, 0, 0, WIDTH as i32, HEIGHT as i32);
                glActiveTexture(0x84c0);
                glFrontFace(0x0900);
            }
            // Clip only the camera passes. Offscreen parts can still cast
            // shadows into the visible area.
            let clipped = rows.len() != HEIGHT;
            if clipped {
                glEnable(0x0c11);
                glScissor(0, rows.start as i32, WIDTH as i32, rows.len() as i32);
            }
            glClear(0x4100);
            // Resolve the dense layers behind the keys, drawbars and
            // louvers before running the material shader. ftransform()
            // matches the fixed-function transform used by the depth pass.
            for shade in [false, true] {
                let write = u8::from(shade);
                glColorMask(write, write, write, write);
                glUseProgram(if shade { self.program } else { 0 });
                if shade {
                    glDepthFunc(0x0202);
                }
                for (i, (lens, indices)) in views.iter().enumerate() {
                    if indices.is_empty() {
                        continue;
                    }
                    if shade {
                        glUniform1i(self.view, i as i32);
                        if i == 1 {
                            glUniform1f(self.drum, model.parts[COVER + 2].value);
                        }
                        let [x, y, z] = lens.eye;
                        glUniform3f(self.eye, x, y, z);
                    }
                    glLoadMatrixf(lens.camera.matrix(1.).as_ptr());
                    glDrawElements(
                        4,
                        indices.len() as i32,
                        0x1405,
                        (indices.start * 4) as *const c_void,
                    );
                }
            }
            glDepthFunc(0x0201);
            if clipped {
                glDisable(0x0c11);
            }
            let visible = &mut pixels[rows.start * WIDTH..rows.end * WIDTH];
            glReadPixels(
                0,
                rows.start as i32,
                WIDTH as i32,
                rows.len() as i32,
                BGRA,
                REV,
                visible.as_mut_ptr(),
            );
            glGetError() == 0
        }
    }
}
