//! One action per key, plus a magnified side view of the lead voice.
//! All motion is display-side. Slow the escapement and bending down enough
//! to see them without sampling (and aliasing) audio-rate displacements.
use super::*;
mod harp;
use director::{ease, Axis};
use harp::Mesh;

// The harp is evenly spaced behind the staggered naturals and sharps.
fn lane(i: usize) -> f32 {
    (i as f32 - (KEYS - 1) as f32 * 0.5) * 0.01395
}

fn tip(i: usize) -> f32 {
    79. + 64. * (-(i as f32) / 36.).exp()
}

const MIDDLE_C: usize = (60 - LOW) as usize;

// Translate parallel to the image plane, retaining the orthonormal
// camera axes used to cast mouse rays back onto the keyboard.
fn frame_at(mut lens: Camera, anchor: Vertex, height: f32) -> Camera {
    let [u, v, q] = lens.screen(anchor);
    let scale = q * lens.0[12] * X as f32;
    lens.0[3] -= (u - X as f32 * 0.5) / scale;
    lens.0[7] += (v - Y as f32 * height) / scale;
    lens
}

#[derive(Clone, Copy, Default)]
struct Action {
    stamp: u32,
    age: f32,
    energy: f32,
    lift: f32,
    velocity: f32,
}
impl Action {
    fn step(&mut self, dt: f32, stamp: u32, key: f32, pedal: f32) -> bool {
        let strike = stamp != 0 && stamp != self.stamp;
        self.stamp = stamp;
        if strike {
            self.velocity = (stamp & 127) as f32 / 127.;
            self.age = 0.;
            self.energy = 0.4 + 0.6 * self.velocity;
        }
        if stamp == 0 {
            self.energy = 0.;
            self.velocity = 0.;
        }
        self.age = (self.age + dt).min(60.);
        // Let even a tap between display frames complete its throw.
        let escaping = self.velocity > 0. && self.age < 0.135;
        let target = if escaping { 1. } else { key.max(pedal) };
        self.lift += (target - self.lift).clamp(-14. * dt, 30. * dt);
        self.energy *= (-dt * (0.67 + 18. * (1. - self.lift))).exp();
        strike
    }

    fn hammer(self) -> f32 {
        if self.velocity == 0. {
            return 0.;
        }
        let strike = 0.095 - 0.04 * self.velocity;
        let rise = ease(self.age / strike);
        let drop = ease((self.age - strike - 0.018) / 0.145);
        rise * (1. - drop)
    }
    fn bend(self, i: usize) -> f32 {
        let elapsed = (self.age - (0.095 - 0.04 * self.velocity)).max(0.);
        let rate = 3. + 4. * i as f32 / KEYS as f32;
        6.5 * self.energy * (std::f32::consts::TAU * rate * elapsed).sin()
    }
}

pub(super) struct Xray {
    actions: [Action; KEYS],
    lead: usize,
    focus: Axis,
    zoom: Axis,
    quiet: f32,
    sustained: bool,
    pub harp: Mesh,
    pub detail: Mesh,
    pub lens: Camera,
    anchors: [Vertex; 4],
    fallback: Option<Software>,
}
impl Xray {
    pub fn new(hits: &[u32; KEYS], travel: &[f32; PARTS]) -> Self {
        // Start with any keys currently down. A stale serial on a released
        // key must not replay the last strike when reopening the cutaway.
        let actions = std::array::from_fn(|i| Action {
            stamp: if travel[i] == 0. { hits[i] } else { 0 },
            ..Action::default()
        });
        // Side elevation of the same action, looking slightly down the coil.
        let (s, c) = 0.14f32.sin_cos();
        let lens = Camera([1., 0., 0., 0., 0., s, c, 0., 0., -c, s, -4., 7.05]).turn(-1.30);
        Self {
            actions,
            lead: MIDDLE_C,
            focus: Axis::default(),
            zoom: Axis::default(),
            quiet: 10.,
            sustained: false,
            harp: Mesh::new(false),
            detail: Mesh::new(true),
            lens: frame_at(lens, [0., 0.075, 0.837], 0.296),
            anchors: [[0.; 3]; 4],
            fallback: None,
        }
    }

    pub fn step(&mut self, dt: f32, hits: &[u32; KEYS], travel: &[f32; PARTS]) {
        // Full damper lift starts at CC64 value 96, as in Player::render.
        let pedal = (travel[TREADLE] * 127. / 96.).min(1.);
        let mut strongest = 0;
        for (i, a) in self.actions.iter_mut().enumerate() {
            let stamp = hits[i];
            let strike = a.step(dt, stamp, travel[i], pedal);
            if strike && (stamp & 127) >= strongest {
                self.lead = i;
                strongest = stamp & 127;
            }
        }
        self.sustained = pedal > 0.5 && travel[self.lead] < 0.5;
        if strongest != 0 || travel[self.lead] > 0. || self.actions[self.lead].energy > 0.12 {
            self.quiet = 0.;
        } else {
            self.quiet += dt;
        }
        let playing = self.quiet < 2.;
        let target = if playing { lane(self.lead) * 0.82 } else { 0. };
        self.focus.track(target, 5., 0.34, dt);
        self.zoom.aim(if playing { 1. } else { 0. }, 3., dt);
    }

    pub fn camera(&self, base: Camera) -> Camera {
        let mut view = base.turn(-0.110);
        view.0[12] *= 1. + 0.20 * self.zoom.value;
        // Frame from the back of the harp, leaving clear space above the
        // whole rail at both ends of the keyboard and throughout a pan.
        frame_at(view, [self.focus.value, 0.265, 0.866], 0.442)
    }

    pub fn build(&mut self) {
        self.harp.clear();
        self.harp.frame();
        for (i, &action) in self.actions.iter().enumerate() {
            self.harp.action(i, lane(i), action);
        }
        self.detail.clear();
        self.anchors = self.detail.action(self.lead, 0., self.actions[self.lead]);
    }

    pub unsafe fn annotate(&self, g: Id, bounds: Rect, view: Camera) {
        let viewport = Stage::viewport(bounds);
        let map = |[x, y, _]: Vertex| {
            pt(
                viewport.p.x + x as f64 * viewport.s.w / X as f64,
                viewport.p.y + y as f64 * viewport.s.h / Y as f64,
            )
        };
        let note = self.lead as u8 + LOW;
        let action = self.actions[self.lead];
        let mut pin = view.screen([lane(self.lead), 0.001 * (tip(self.lead) + 60.), 0.852]);
        if let Some(soft) = &self.fallback {
            pin[0] += soft.dx as f32;
            pin[1] += SHIFT as f32;
        }
        let pin = map(pin);
        paint::cutaway(
            g,
            viewport,
            self.anchors.map(|p| map(self.lens.screen(p))),
            pin,
            note,
            if self.sustained {
                "The pedal holds it clear."
            } else if action.lift > 0.5 {
                "Felt drops away to let it ring."
            } else {
                "Felt stops the vibration."
            },
            action.energy,
        );
    }
}

// The fixed photographic fallback has no movable lens. Slide the photograph
// and its pick coordinates together, drawing through the original black hood.
// These buffers are allocated only if the GPU isn't available.
const SHIFT: usize = Y / 5;
#[derive(Default)]
struct Software {
    dx: isize,
    image: Vec<u32>,
    depth: Vec<f32>,
}
impl Xray {
    pub fn gpu_ready(&mut self) {
        self.fallback = None;
    }
    pub fn unproject(&self, x: f32, y: f32) -> (f32, f32) {
        match &self.fallback {
            Some(s) => (x - s.dx as f32, y - SHIFT as f32),
            None => (x, y),
        }
    }

    pub fn software(&mut self, view: Camera, pixels: &[u32]) -> &mut [u32] {
        let soft = self.fallback.get_or_insert_with(Software::default);
        soft.dx = (-self.focus.value * 0.08 * X as f32).round() as isize;
        soft.image.resize(X * Y, 0);
        soft.image.fill(0);
        let width = X - soft.dx.unsigned_abs();
        for row in 0..Y - SHIFT {
            let from = X * row + (-soft.dx).max(0) as usize;
            let to = X * (row + SHIFT) + soft.dx.max(0) as usize;
            soft.image[to..to + width].copy_from_slice(&pixels[from..from + width]);
        }
        soft.depth.resize(X * Y, 0.);
        soft.depth.fill(0.);
        for (mesh, cam, dx, dy) in [
            (&self.harp, view, soft.dx as f32, SHIFT as f32),
            (&self.detail, self.lens, 0., 0.),
        ] {
            for quad in mesh.points.as_chunks::<4>().0 {
                let coords = quad.map(|p| {
                    let [x, y, z] = cam.screen(p.pos);
                    [x + dx, y + dy, z]
                });
                let colors = quad.map(|p| u32::from_be_bytes(p.color).rotate_right(8));
                // raster culls back faces, but both sides of the sheet metal
                // are visible. Each quad has two colours, one per edge.
                raster(
                    &coords,
                    &[[0, 1, 2], [2, 3, 0], [1, 0, 2], [3, 2, 0]],
                    |j, z, tri, w| {
                        if z > soft.depth[j] {
                            soft.depth[j] = z;
                            let t = if tri[0] < 2 { w[2] / z } else { 1. - w[2] / z };
                            soft.image[j] = blend(colors[0], colors[2], t);
                        }
                    },
                );
            }
        }
        &mut soft.image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_complete_the_throw_and_restrikes_reset_it() {
        for fps in [24., 60., 120.] {
            let dt = 1. / fps;
            let mut action = Action::default();
            let mut peak = 0f32;
            for frame in 0..fps as usize {
                assert_eq!(action.step(dt, 225, 0., 1.), frame == 0);
                peak = peak.max(action.hammer());
            }
            assert!(peak > 0.94 && action.hammer() == 0.);
            assert!(action.energy > 0.25 && action.lift == 1.);
            assert!(action.step(dt, 353, 1., 0.));
            assert!(action.hammer() > 0.);
            for _ in 0..fps as usize {
                action.step(dt, 353, 0., 0.);
            }
            assert!(action.energy < 0.001 && action.lift == 0.);
            assert!(!action.step(dt, 0, 0., 0.));
            assert_eq!(action.bend(0), 0.);
        }
    }

    #[test]
    fn opening_does_not_replay_old_notes_and_a_chord_tracks_its_accent() {
        let mut hits = [128 + 127; KEYS];
        let mut travel = [0.; PARTS];
        let mut xray = Xray::new(&hits, &travel);
        xray.step(0.04, &hits, &travel);
        assert!(xray.actions.iter().all(|a| a.energy == 0.));
        for (i, v) in [(2, 80), (48, 119), (79, 48)] {
            hits[i] = 256 + v;
            travel[i] = 1.;
        }
        xray.step(0.04, &hits, &travel);
        assert_eq!(xray.lead, 48);
        assert_eq!(xray.actions.iter().filter(|a| a.energy > 0.).count(), 3);
        travel.fill(0.);
        travel[TREADLE] = 96. / 127.;
        for _ in 0..30 {
            xray.step(1. / 60., &hits, &travel);
        }
        assert!(xray.sustained && xray.actions[48].lift == 1.);
        assert!(xray.actions[48].energy > xray.actions[79].energy);
        travel[TREADLE] = 0.;
        for _ in 0..360 {
            xray.step(1. / 60., &hits, &travel);
        }
        assert!(xray.focus.value.abs() < 0.001 && xray.zoom.value < 0.001);
    }

    #[test]
    fn magnified_parts_and_playable_keys_stay_in_frame() {
        let mut stage = Stage::geometry(1, false);
        let mut xray = Xray::new(&stage.hit, &stage.travel);
        let bounds = rect(0., 0., W, H);
        for i in 0..KEYS {
            stage.travel.fill(0.);
            stage.travel[i] = 1.;
            stage.hit[i] = 234;
            for frame in 0..100 {
                xray.step(1. / 60., &stage.hit, &stage.travel);
                if frame == 5 {
                    xray.build();
                    for p in &xray.detail.points {
                        let [u, v, _] = xray.lens.screen(p.pos);
                        assert!((0.21..0.81).contains(&(u / X as f32)));
                        assert!((0.18..0.43).contains(&(v / Y as f32)));
                    }
                }
            }
            stage.view = xray.camera(stage.cam);
            let key = &stage.parts[i];
            let (y, z) = if matches!((i as u8 + LOW) % 12, 1 | 3 | 6 | 8 | 10) {
                (-0.173, 0.742)
            } else {
                (-0.233, 0.729)
            };
            let [x, y, _] = stage.view.screen([key.centre, y, z]);
            assert!((0.27..0.73).contains(&(x / X as f32)));
            assert!((0.60..0.98).contains(&(y / Y as f32)));
            let hit = pt(x as f64 * W / X as f64, y as f64 * H / Y as f64);
            assert_eq!(stage.pick(hit, bounds), Some(i));
        }
    }
}
