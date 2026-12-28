//! One action per key, plus a magnified side view of the lead voice.
//! All motion is display-side. Slow the escapement and bending down enough
//! to see them without sampling (and aliasing) audio-rate displacements.
use super::*;
mod mesh;
use director::{ease, Axis};
pub(super) use mesh::Mesh;

// The harp is evenly spaced behind the staggered naturals and sharps.
fn lane(i: usize) -> f32 {
    (i as f32 - (KEYS - 1) as f32 * 0.5) * 0.01395
}

fn tine_end(i: usize) -> f32 {
    79. + 64. * (-(i as f32) / 36.).exp()
}

const MIDDLE_C: usize = (60 - LOW) as usize;
// The final change of hammer grade in the voice model (fork::TIPS).
const WRAPPED: usize = (85 - LOW) as usize;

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
    key: f32,
    velocity: f32,
    sustained: f32,
}
impl Action {
    fn step(&mut self, dt: f32, stamp: u32, key: f32, pedal: f32) -> bool {
        let strike = stamp != 0 && stamp != self.stamp;
        self.stamp = stamp;
        if strike {
            self.velocity = (stamp & 127) as f32 / 127.;
            self.age = 0.;
            self.energy = 0.4 + 0.6 * self.velocity;
            self.sustained = 0.;
        }
        if stamp == 0 {
            self.energy = 0.;
            self.velocity = 0.;
            self.sustained = 0.;
        }
        self.age = (self.age + dt).min(60.);
        // Let even a tap between display frames complete its throw.
        let escaping = self.velocity > 0. && self.age < 0.135;
        let press = if escaping { 1. } else { key };
        self.key += (press - self.key).clamp(-14. * dt, 30. * dt);
        let target = if escaping { 1. } else { key.max(pedal) };
        self.lift += (target - self.lift).clamp(-14. * dt, 30. * dt);
        // Crossfade from brass to the pickup's blue as the player
        // releases a key into the pedal. Keep that colour as it dies
        // away. Only another attack should light it gold again.
        if !escaping && self.energy > 0. {
            let tail = pedal * (1. - key);
            self.sustained += (tail - self.sustained).clamp(0., 6. * dt);
        }
        self.energy *= (-dt * (0.67 + 18. * (1. - self.lift))).exp();
        if self.energy < 0.0001 {
            self.energy = 0.;
        }
        strike
    }

    fn strike_time(self) -> f32 {
        0.095 - 0.04 * self.velocity
    }
    fn rate(i: usize) -> f32 {
        3. + 4. * i as f32 / KEYS as f32
    }
    fn hammer(self) -> f32 {
        if self.velocity == 0. {
            return 0.;
        }
        let strike = self.strike_time();
        let rise = ease(self.age / strike);
        let drop = ease((self.age - strike - 0.018) / 0.145);
        rise * (1. - drop)
    }
    fn bend(self, i: usize) -> f32 {
        let elapsed = (self.age - self.strike_time()).max(0.);
        // Let the vibration die against the returning felt. Even a quick
        // release at the bottom of a swing mustn't pass through the pad.
        let free = ease(self.lift * 2.);
        6.5 * self.energy * free * (std::f32::consts::TAU * Self::rate(i) * elapsed).sin()
    }
}

// Both views use the same pivot, fork and leaf spring. Local dimensions
// are in mm. The display exaggerates flex and slows the vibration down.
#[derive(Clone, Copy, PartialEq)]
struct Pose {
    end: f32,
    bend: f32,
    rotation: (f32, f32),
    pedestal: f32,
    lift: f32,
}
impl Pose {
    fn new(i: usize, a: Action) -> Self {
        // The key propels the hammer for the first part of its throw.
        // After striking it falls back onto the raised pedestal. The
        // sustain pedal acts only on the damper, never on the key.
        let free = a.hammer();
        let raised = a.key * (0.42 + 0.22 * i as f32 / (KEYS - 1) as f32);
        let (drive, throw) = if a.age < a.strike_time() {
            (raised.min(free), free)
        } else {
            (raised, raised + (1. - raised) * free)
        };
        let (s, c) = (0.219 * drive).sin_cos();
        Self {
            end: tine_end(i),
            bend: a.bend(i),
            rotation: (0.219 * throw).sin_cos(),
            pedestal: 20. * s + 4.75 * (1. - c),
            lift: a.lift,
        }
    }

    fn hammer(&self, [x, y, z]: Vertex) -> Vertex {
        let (s, c) = self.rotation;
        [
            x,
            -82. + c * (y + 82.) - s * (z - 25.),
            25. + s * (y + 82.) + c * (z - 25.),
        ]
    }

    fn key(&self, [x, y, z]: Vertex) -> Vertex {
        let slope = self.pedestal / 154.;
        [x, y - slope * (z - 11.), z + slope * (y + 216.)]
    }

    fn tine(&self, [x, y, z]: Vertex) -> Vertex {
        // Fixed at the collet. Rotate the spring windings with the slope
        // of the bending tine as its tip moves across the pickup pole.
        let span = self.end + 18.;
        let t = ((y + 18.) / span).clamp(0., 1.);
        let displacement = self.bend * t * t * (1.5 - 0.5 * t);
        let slope = self.bend * 1.5 * t * (2. - t) / span;
        [x, y - slope * (z - 62.), z + displacement]
    }

    fn bar(&self, [x, y, z]: Vertex) -> Vertex {
        // The much heavier half of the fork moves in opposition.
        let t = ((y + 20.) / (self.end + 6.)).clamp(0., 1.);
        [x, y, z - self.bend * 0.17 * t * t]
    }

    fn damper(&self, [x, y, z]: Vertex) -> Vertex {
        let t = ((self.end + 16. - y) / 42.).clamp(0., 1.);
        let flex = 0.65 * t + 0.35 * ease(t);
        [x, y, z - 16. * flex * self.lift]
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Projection {
    view: Camera,
    detail: Camera,
    span: f32,
    rows: usize,
    pan: isize,
}

pub(super) struct Xray {
    actions: [Action; KEYS],
    lead: usize,
    focus: Axis,
    zoom: Axis,
    stretch: Axis,
    fit: f32,
    pub span: f32,
    pub rows: usize,
    quiet: f32,
    sustained: bool,
    pub harp: Mesh,
    pub detail: Mesh,
    drawn: [(Pose, [u8; 2]); KEYS],
    close: Option<(usize, Pose)>,
    cached: Option<Projection>,
    pub lens: Camera,
    anchors: [Vertex; 9],
    fallback: Option<Software>,
}
fn side_lens(end: f32, fit: f32) -> Camera {
    // Keep the key and the pickup equally far from the centre. Across
    // registers only the length of the fork and leaf assembly changes.
    let (s, c) = 0.109f32.sin_cos();
    let lens = Camera([1., 0., 0., 0., 0., s, c, 0., 0., -c, s, -4., 6.94 * fit]).turn(-1.30);
    frame_at(
        lens,
        [0., 0.020 + (end - 20.) * 0.0005, 0.837],
        0.435 - 0.1485 * fit,
    )
}

impl Xray {
    pub fn new(hits: &[u32; KEYS], travel: &[f32; PARTS]) -> Self {
        // Start with any keys currently down. A stale serial on a released
        // key must not replay the last strike when reopening the cutaway.
        let actions = std::array::from_fn(|i| Action {
            stamp: if travel[i] == 0. { hits[i] } else { 0 },
            ..Action::default()
        });
        Self {
            actions,
            lead: MIDDLE_C,
            focus: Axis::default(),
            zoom: Axis::default(),
            stretch: Axis::default(),
            fit: 1.,
            span: 1.,
            rows: Y,
            quiet: 10.,
            sustained: false,
            harp: Mesh::harp(),
            detail: Mesh::detail(),
            drawn: std::array::from_fn(|i| (Pose::new(i, Action::default()), [0; 2])),
            close: None,
            cached: None,
            lens: side_lens(tine_end(MIDDLE_C), 1.),
            anchors: [[0.; 3]; 9],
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
        if strongest != 0 || travel[self.lead] > 0. || self.actions[self.lead].energy > 0.12 {
            self.quiet = 0.;
        } else {
            self.quiet += dt;
        }
        // Once an accent has faded, return to the loudest held key.
        // A short grace period leaves time to watch its damper settle.
        if self.quiet > 0.55 {
            if let Some((i, _)) = self
                .actions
                .iter()
                .enumerate()
                .filter(|(i, a)| travel[*i] > 0. && a.stamp != 0)
                .max_by(|(_, a), (_, b)| a.energy.total_cmp(&b.energy))
            {
                self.lead = i;
                self.quiet = 0.;
            }
        }
        self.sustained = pedal > 0.5 && travel[self.lead] < 0.5;
        let (focus, zoom) = if self.quiet < 2. {
            self.framing(travel)
        } else {
            (0., 0.)
        };
        self.stretch
            .aim(tine_end(self.lead) - tine_end(MIDDLE_C), 35., dt);
        self.focus.track(focus, 5., 0.32, dt);
        self.zoom.aim(zoom, 4., dt);
        // Stop the return pan within a fraction of a pixel. The spring's
        // asymptotic tail would keep invalidating an otherwise still frame.
        if self.quiet >= 2. && self.focus.value.abs() < 0.00003 && self.zoom.value < 0.00025 {
            self.focus = Axis::default();
            self.zoom = Axis::default();
        }
    }

    fn framing(&self, travel: &[f32; PARTS]) -> (f32, f32) {
        let lead = lane(self.lead);
        let (mut low, mut high) = (lead, lead);
        for (i, key) in self.actions.iter().enumerate() {
            // Briefly retain a released hand so alternating intervals
            // don't send the lens back and forth across the harp.
            let recent = if key.velocity > 0. {
                ease((0.85 - key.age) / 0.5)
            } else {
                0.
            };
            let weight = travel[i].max(recent).max(ease(key.energy * 1.6));
            let x = lead + (lane(i) - lead) * weight;
            low = low.min(x);
            high = high.max(x);
        }
        // Favour the accent in a close chord. For a wide reach, centre
        // both hands and ease out to the full width of the keyboard.
        let wide = ease((high - low - 0.33) / 0.79);
        let near = 0.415 * (lead / 0.40).tanh();
        let focus = near + ((low + high) * 0.5 - near) * wide;
        let zoom = (1. - wide) * (1. - 0.18 * ease(lead.abs() / 0.61));
        (focus, zoom)
    }

    pub fn camera(&self, base: Camera) -> Camera {
        let mut view = base.turn(-0.132 - 0.08 * self.focus.value);
        view.0[12] *= 1. + 0.20 * self.zoom.value;
        // Frame from the back of the harp, leaving clear space above the
        // whole rail at both ends of the keyboard and throughout a pan.
        frame_at(view, [self.focus.value, 0.265, 0.866], 0.449)
    }

    pub fn fit(&mut self, viewport: Rect) {
        // Use spare width to reveal more keys at the same scale. Preserve
        // the original camera space for labels and mouse-ray projection.
        self.span = (1. + 2. * viewport.p.x / viewport.s.w).clamp(1., 1.75) as f32;
        // Leave supersampling headroom above Retina resolution in small
        // windows without reading back the entire 3200 × 2000 buffer.
        self.rows = (4. * viewport.s.h).round().clamp(1., Y as f64) as usize;
        // Keep the top of the action below the selector even at 784 × 280.
        // Scale around its lower edge so the pitch readout stays in place.
        let clearance = ((61. - viewport.p.y) / viewport.s.h) as f32;
        self.fit = ((0.435 - clearance) / 0.254).clamp(0.8, 1.);
    }

    pub fn image_rect(&self, viewport: Rect) -> Rect {
        if self.fallback.is_some() {
            return viewport;
        }
        let extra = viewport.s.w * (self.span as f64 - 1.);
        rect(
            viewport.p.x - extra * 0.5,
            viewport.p.y,
            viewport.s.w + extra,
            viewport.s.h,
        )
    }

    pub fn build(&mut self) {
        // Most of the harp is at rest. Only move a group when its
        // geometry or illumination has actually changed.
        for (i, &action) in self.actions.iter().enumerate() {
            let pose = Pose::new(i, action);
            let level = action.energy.sqrt() * 255.;
            let blend = ease(action.sustained);
            let light = [(level * (1. - blend)) as u8, (level * blend) as u8];
            if self.drawn[i] != (pose, light) {
                self.harp.key(i, &pose, light);
                self.drawn[i] = (pose, light);
                self.cached = None;
            }
        }
        let mut close = self.drawn[self.lead].0;
        close.end = tine_end(MIDDLE_C) + self.stretch.value;
        self.lens = side_lens(close.end, self.fit);
        if self.close != Some((self.lead, close)) {
            self.anchors = self.detail.action(self.lead, &close);
            self.close = Some((self.lead, close));
            self.invalidate();
        }
    }
    fn pan(&self) -> isize {
        (-self.focus.value * 0.08 * X as f32).round() as isize
    }
    pub fn invalidate(&mut self) {
        self.cached = None;
    }
    // The selector and annotation layer can repaint without drawing the
    // entire instrument or reading back another 25 MB from the GPU.
    pub fn reuse(&mut self, view: Camera) -> bool {
        self.build();
        let frame = Projection {
            view,
            detail: self.lens,
            span: self.span,
            rows: self.rows,
            pan: self.pan(),
        };
        self.cached.replace(frame) == Some(frame)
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
        let mut pin = view.screen([lane(self.lead), 0.001 * (tine_end(self.lead) + 60.), 0.852]);
        if let Some(soft) = &self.fallback {
            pin[0] += soft.dx as f32;
            pin[1] += SHIFT as f32;
        }
        let [hammer, tine, pickup, felt, bar, contact, tip, pole, key] =
            self.anchors.map(|p| map(self.lens.screen(p)));
        let elapsed = action.age - action.strike_time();
        let strike = ease((elapsed + 0.018) / 0.022) * (1. - ease(elapsed / 0.12));
        let ring = ease(elapsed / 0.035) * ease(action.lift * 2.);
        // Control points of the same cubic cantilever used by Pose::tine,
        // sampled just behind the current strike, even on a slow display.
        let span = tine_end(MIDDLE_C) + self.stretch.value + 18.;
        let traces = std::array::from_fn(|frame| {
            let mut prior = action;
            prior.age -= (frame + 1) as f32 / (12. * Action::rate(self.lead));
            let bend = prior.bend(self.lead);
            std::array::from_fn(|i| {
                let z = 62. + [0., 0., 0.5, 1.][i] * bend;
                let p = [0., -18. + span * i as f32 / 3., z];
                map(self.lens.screen(mesh::world(p)))
            })
        });
        paint::Cutaway {
            key,
            hammer,
            tine,
            pickup,
            felt,
            bar,
            contact,
            tip,
            pole,
            traces,
            pin: map(pin),
            note,
            wrapped: self.lead >= WRAPPED,
            sustained: self.sustained,
            open: action.lift > 0.5,
            lights: std::array::from_fn(|i| {
                let level = self.drawn.iter().map(|(_, light)| light[i]).max().unwrap();
                level as f64 / 255.
            }),
            energy: action.energy as f64,
            strike: (strike * action.energy) as f64,
            ring: (ring * action.energy) as f64,
        }
        .draw(g, viewport, self.image_rect(viewport));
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
    projected: Vec<Vertex>,
    fixed: Vec<mesh::Fragment>,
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

    pub fn software(&mut self, view: Camera, pixels: &[u32], reuse: bool) -> &mut [u32] {
        let dx = self.pan();
        let soft = self.fallback.get_or_insert_with(Software::default);
        if reuse {
            return &mut soft.image;
        }
        soft.dx = dx;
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
        self.harp
            .software(soft, view, [soft.dx as f32, SHIFT as f32]);
        self.detail.software(soft, self.lens, [0.; 2]);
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
            assert_eq!(action.sustained, 1.);
            assert_eq!(Pose::new(MIDDLE_C, action).pedestal, 0.);
            action.step(dt, 225, 0., 0.);
            assert_eq!(action.sustained, 1.);
            assert!(action.step(dt, 353, 1., 0.));
            assert_eq!(action.sustained, 0.);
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
        assert_eq!((xray.focus.value, xray.zoom.value), (0., 0.));
        let base = xray.lens;
        assert!(!xray.reuse(xray.camera(base)));
        xray.step(1. / 60., &hits, &travel);
        assert!(xray.reuse(xray.camera(base)));
    }

    #[test]
    fn stationary_frames_are_reused_until_the_action_or_either_view_changes() {
        let mut hits = [0; KEYS];
        let mut travel = [0.; PARTS];
        let mut x = Xray::new(&hits, &travel);
        let view = x.lens;
        assert!(!x.reuse(view));
        assert!(x.reuse(view));
        x.fit(Stage::viewport(rect(0., 0., 784., 280.)));
        assert!(!x.reuse(view));
        let turned = view.turn(0.1);
        assert!(!x.reuse(turned));
        assert!(x.reuse(turned));
        hits[0] = 199;
        hits[WRAPPED] = 244;
        travel[0] = 1.;
        x.step(1. / 60., &hits, &travel);
        assert!(!x.reuse(turned));
        assert_eq!(x.lead, WRAPPED);
        let treble = x.detail.draw.clone();
        // Give the accent time to die. The camera must come back to
        // the held bass key and its plate without the long tone bar.
        for _ in 0..90 {
            x.step(1. / 60., &hits, &travel);
        }
        assert!(!x.reuse(turned));
        assert_eq!(x.lead, 0);
        assert!(x.detail.draw.start < treble.start && x.detail.draw.end < treble.end);
        assert!(x.reuse(turned));
        x.invalidate();
        assert!(!x.reuse(turned));
    }

    #[test]
    fn hammer_reaches_the_tine_and_returning_felt_stops_it_from_below() {
        for i in 0..KEYS {
            let mut a = Action::default();
            for frame in 0..600 {
                a.step(0.001, 255, if frame < 236 { 1. } else { 0. }, 0.);
                let p = Pose::new(i, a);
                // Crown just inside the bevel. The rubber compresses
                // fractionally at full throw and then rebounds.
                let [_, y, z] = p.hammer([0., 9.25, 41.3]);
                let clearance = p.tine([0., y, 60.66])[2] - z;
                assert!(clearance >= -0.15);
                if frame == 55 {
                    assert!(clearance < 0.1);
                }
                let heel = p.hammer([0., -62., 20.25]);
                let felt = p.key([0., -62., 20.15]);
                assert!(heel[2] >= felt[2]);
                if frame == 235 {
                    assert!(p.pedestal > 1.5 && heel[2] - felt[2] < 0.2);
                }
                let pad = [0., p.end - 31., 60.65];
                assert!(p.damper(pad)[2] <= p.tine([0., pad[1], 60.66])[2]);
            }
        }
    }

    #[test]
    fn magnified_parts_and_playable_keys_stay_in_frame() {
        let mut stage = Stage::geometry(1, false);
        let mut xray = Xray::new(&stage.hit, &stage.travel);
        let bounds = rect(0., 0., W, H);
        let keytop = |i: usize| {
            let x = stage.parts[i].centre;
            if black(i as u8 + LOW) {
                [x, -0.173, 0.7416]
            } else {
                [x, -0.233, 0.729]
            }
        };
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
            let [x, y, _] = stage.view.screen(keytop(i));
            assert!((0.27..0.73).contains(&(x / X as f32)));
            assert!((0.60..0.98).contains(&(y / Y as f32)));
            let hit = pt(x as f64 * W / X as f64, y as f64 * H / Y as f64);
            assert_eq!(stage.pick(hit, bounds), Some(i));

            // For every possible accent, hold a second key anywhere on
            // the board. Check both hands at the settled framing.
            for j in 0..KEYS {
                let mut chord = stage.travel;
                chord[j] = 1.;
                (xray.focus.value, xray.zoom.value) = xray.framing(&chord);
                let lens = xray.camera(stage.cam);
                for k in [i, j] {
                    let [u, v, _] = lens.screen([stage.parts[k].centre, -0.233, 0.729]);
                    assert!((0.06..0.94).contains(&(u / X as f32)));
                    assert!((0.60..0.98).contains(&(v / Y as f32)));
                }
            }
        }

        // A short window exposes keys outside the original 16:10 image.
        // Mouse rays there must still reach both ends of the keybed.
        let small = rect(0., 0., 784., 280.);
        let viewport = Stage::viewport(small);
        xray.fit(viewport);
        stage.xray = Some(Box::new(xray));
        for focus in [0.375, -0.375] {
            let cutaway = stage.xray.as_mut().unwrap();
            cutaway.focus.value = focus;
            cutaway.zoom.value = 0.82;
            stage.view = cutaway.camera(stage.cam);
            let mut outside = 0;
            for i in 0..KEYS {
                // Probe either side of centre, still well within the
                // narrowest (10.7 mm) top. This catches off-axis parallax.
                let [centre, y, z] = keytop(i);
                for dx in [-0.002, 0., 0.002] {
                    let [u, v, _] = stage.view.screen([centre + dx, y, z]);
                    let p = pt(
                        viewport.p.x + u as f64 * viewport.s.w / X as f64,
                        viewport.p.y + v as f64 * viewport.s.h / Y as f64,
                    );
                    assert_eq!(stage.pick(p, small), Some(i));
                    if !(0.0..X as f32).contains(&u) {
                        outside += 1;
                    }
                }
            }
            assert!(outside > 0);
        }
    }
}
