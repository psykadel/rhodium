//! Score-driven camera. Decaying attacks define a moving region of interest.
//! Damped tracking and a hold after release keep the lens off the beat.
use super::*;

#[derive(Default)]
pub(super) struct Axis {
    pub(super) value: f32,
    speed: f32,
}
impl Axis {
    pub(super) fn track(&mut self, goal: f32, omega: f32, distance: f32, dt: f32) {
        let offset = distance * ((goal - self.value) / distance).tanh();
        self.aim(self.value + offset, omega, dt);
    }

    // Exact critically damped spring for a target held over this interval.
    pub(super) fn aim(&mut self, target: f32, omega: f32, dt: f32) {
        let error = self.value - target;
        let v = self.speed + omega * error;
        let falloff = (-omega * dt).exp();
        self.value = target + (error + dt * v) * falloff;
        self.speed = (self.speed - omega * dt * v) * falloff;
    }
}

struct Director {
    energy: [f32; GRAND_KEYS],
    focus: Axis,
    push: Axis,
    target_x: f32,
    target_zoom: f32,
    phrase: Axis,
    lens: Axis,
    quiet: f32,
    time: f32,
    pinned: bool,
}
impl Director {
    fn new() -> Self {
        Self {
            energy: [0.; GRAND_KEYS],
            focus: Axis::default(),
            push: Axis::default(),
            target_x: 0.,
            target_zoom: 0.,
            phrase: Axis::default(),
            lens: Axis::default(),
            quiet: 10.,
            time: 0.,
            pinned: false,
        }
    }
    fn update(&mut self, dt: f32, stage: &Stage) {
        self.time = (self.time + dt) % 720.;
        let fade = (-dt / 0.84).exp();
        let (stamp, held) = motion(stage.grand);
        let mut playing = false;
        let (mut total, mut moment, mut second) = (0., 0., 0.);
        for i in 0..stage.count {
            let hit = stamp[i].load(Acquire);
            let e = &mut self.energy[i];
            if hit != 0 && hit != stage.hit[i] {
                *e = 0.72 + 0.28 * (hit & 127) as f32 / 127.;
                playing = true;
            } else {
                *e *= fade;
            }
            if held[i].load(Relaxed) {
                *e = e.max(0.68);
                playing = true;
            }
            // Continuously weight the actual key centres. A fading bass note
            // must not snap the frame back to a treble chord all at once.
            let x = stage.parts[i].centre;
            total += *e;
            moment += *e * x;
            second += *e * x * x;
        }
        self.quiet = if playing { 0. } else { self.quiet + dt };
        let active = self.quiet < 3.8;
        if playing && total > 0. {
            let half = if stage.grand { 0.61048 } else { 0.6136 };
            let mean = moment / total;
            let rms = (second / total).sqrt();
            let spread = (second / total - mean * mean).max(0.).sqrt();
            let reach = half * 0.49;
            // A gentle pullback toward either end, plus space for two hands.
            let wide = ease((spread / half - 0.29) / 0.64);
            self.target_zoom = 0.80 - 0.28 * ease(rms / (0.82 * half)) - 0.44 * wide;
            self.target_x = reach * (mean * 0.94 / reach).tanh() * (1. - 0.84 * wide);
        } else if !active {
            self.target_x = 0.;
            self.target_zoom = 0.;
        }
        // Limit the distance the spring can chase at once. Even a leap
        // across all 88 keys cannot whip the camera across the piano.
        self.focus.track(self.target_x, 1.90, 0.104, dt);
        self.push.track(self.target_zoom, 1.55, 0.48, dt);
        self.phrase.aim(if active { 1. } else { 0. }, 1.52, dt);
        self.lens
            .aim(if self.pinned || active { 1. } else { 0. }, 1.52, dt);
    }
    fn mix(&self) -> f32 {
        ease((self.lens.value - 0.42) / 0.38)
    }
    fn frame(&self, stage: &Stage) -> Camera {
        let close = stage.camera == 1;
        let t = self.time * std::f32::consts::TAU;
        let phase = ease(self.phrase.value);
        // Low-amplitude arcs around the instrument, independent of MIDI tempo.
        let arc = (t / 48.).sin();
        let lift = (t / 36.).sin();
        let yaw = if close {
            1.35 * (t / 40.).sin()
        } else if stage.grand {
            3.3 * arc
        } else {
            4.8 * arc
        };
        let mut cam = stage.cam.turn(yaw.to_radians());
        let a = &mut cam.0;
        let pivot = if stage.grand && !close { 0.40 } else { 0. };
        for i in [0, 4, 8] {
            a[i + 3] += (stage.cam.0[i + 1] - a[i + 1]) * pivot;
        }
        // A small tilt about the level of the music rail. Keep the camera
        // orthonormal so touch rays and specular surfaces stay registered.
        let (sin, cos) = (0.012 * lift).sin_cos();
        let depth = a[11] + a[10] * 0.78 + a[9] * pivot;
        a[11] -= depth;
        for j in 4..8 {
            let (y, z) = (a[j], a[j + 4]);
            a[j] = y * cos - z * sin;
            a[j + 4] = y * sin + z * cos;
        }
        a[11] += depth;
        let drift = 0.009 * (t / 48.).sin();
        let x = self.focus.value + drift * phase;
        let (zoom, follow) = if close {
            (1. + self.push.value * phase, phase)
        } else {
            // Leave room above the raised lid, and below the front legs,
            // over the entire idle arc. The push-in starts before the cut.
            let base = if stage.grand { 0.914 } else { 0.904 };
            (base + 0.018 * (t / 60.).sin() + 0.25 * phase, 0.51 * phase)
        };
        a[12] *= zoom;
        if stage.grand && !close {
            a[7] -= 0.038;
        }
        for i in [0, 4] {
            let target = a[i] * x - a[i + 1] * 0.158 + a[i + 2] * 0.773 + a[i + 3];
            a[i + 3] -= target * follow;
        }
        cam
    }
}
pub(super) fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(in crate::mac::ui) struct Rig {
    pub(super) wide: Stage,
    pub(super) close: Stage,
    director: Director,
    last: Instant,
    presentation: Option<f64>,
}
impl Rig {
    pub fn new(grand: bool) -> Self {
        let load = |camera| {
            let mut stage = Stage::load(camera, grand);
            stage.synchronize();
            stage.renderer = orbit::Orbit::new(&stage);
            stage
        };
        Self {
            wide: load(0),
            close: load(1),
            director: Director::new(),
            last: Instant::now(),
            presentation: None,
        }
    }
    pub fn grand(&self) -> bool {
        self.wide.grand
    }
    pub fn set_xray(&mut self, enabled: bool) {
        if enabled && !self.grand() {
            if self.close.xray.is_none() {
                self.close.xray = Some(Box::new(xray::Xray::new(
                    &self.close.hit,
                    &self.close.travel,
                )));
            }
        } else {
            self.close.xray = None;
        }
    }
    fn mix(&self) -> f32 {
        if self.close.xray.is_some() {
            1.
        } else {
            self.director.mix()
        }
    }
    pub fn toggle(&mut self) {
        self.director.pinned = !self.director.pinned;
    }
    pub fn idle(&mut self) {
        self.director.pinned = false;
        self.director.quiet = 5.;
        self.director.energy.fill(0.);
    }
    pub fn pinned(&self) -> bool {
        self.director.pinned
    }
    pub fn advance(&mut self, presentation: Option<f64>) {
        // Prefer scheduled presentation times over CPU callback arrival jitter.
        let elapsed = match (presentation, self.presentation) {
            (Some(t), Some(last)) if t > last => (t - last) as f32,
            _ => self.last.elapsed().as_secs_f32(),
        };
        self.presentation = presentation;
        self.last = Instant::now();
        self.step(elapsed.min(1. / 24.));
    }
    pub(super) fn step(&mut self, dt: f32) {
        self.director.update(dt, &self.wide);
        self.wide.step(dt);
        self.close.step(dt);
        self.frame();
    }
    fn frame(&mut self) {
        for stage in [&mut self.wide, &mut self.close] {
            if stage.renderer.is_some() {
                stage.view = match &stage.xray {
                    Some(xray) => xray.camera(stage.cam),
                    None => self.director.frame(stage),
                };
            }
        }
    }
    pub fn pick(&self, p: Point, bounds: Rect) -> Option<usize> {
        let stage = if self.mix() >= 0.5 {
            &self.close
        } else {
            &self.wide
        };
        stage.pick(p, bounds)
    }
    pub unsafe fn draw(&mut self, g: Id, bounds: Rect) {
        let mix = self.mix();
        if mix < 1. {
            self.wide.draw(g, bounds, 1.);
        }
        if mix > 0. {
            self.close.draw(g, bounds, mix.into());
        }
    }
    pub fn preview(&mut self, arg: &str) {
        if arg == "--xray" {
            self.set_xray(true);
            let stage = &mut self.close;
            let xray = stage.xray.as_mut().unwrap();
            // Catch the hammer rebounding from middle C with the outer
            // octaves ringing under the pedal. Show both lights at once.
            stage.travel[TREADLE] = 1.;
            stage.travel[PUSHROD] = 1.;
            for note in [28, 40, 88, 100] {
                let i = note - LOW as usize;
                stage.travel[i] = 1.;
                stage.hit[i] = 128 + 96;
            }
            xray.step(0.105, &stage.hit, &stage.travel);
            stage.travel[..KEYS].fill(0.);
            xray.step(0.21, &stage.hit, &stage.travel);
            for (note, velocity) in [(60, 122), (64, 91), (67, 98)] {
                let i = note - LOW as usize;
                stage.travel[i] = 1.;
                stage.hit[i] = 256 + velocity;
            }
            xray.step(0.105, &stage.hit, &stage.travel);
            stage.compose();
        }
        self.director.pinned = arg.starts_with("--keys");
        if self.director.pinned {
            self.director.lens.value = 1.;
        }
        if arg.ends_with("playing") || arg == "--tracking" {
            let grand = self.grand();
            for stage in [&mut self.wide, &mut self.close] {
                for k in [40, 52, 56, 59, 63, 66] {
                    stage.travel[k - LOW as usize] = 1.;
                }
                if grand {
                    stage.travel[90] = 1.;
                } else {
                    stage.travel[TREADLE] = 1.;
                    stage.travel[PUSHROD] = 1.;
                }
                stage.compose();
            }
            if matches!(arg, "--tracking" | "--grand-playing") {
                self.director.phrase.value = 1.;
                self.director.lens.value = 1.;
                self.director.focus.value = -0.132;
                self.director.push.value = 0.73;
                self.director.time = 6.;
            }
        }
        if arg == "--left" || arg == "--right" {
            self.director.time = if arg == "--left" { 12. } else { 36. };
        }
        self.frame();
    }
    #[cfg(test)]
    pub fn walkthrough_frame(&mut self, ms: usize) {
        assert!(self.grand());
        self.step(0.025);
        if ms == 250 {
            // The first chord is sounding with the damper pedal down.
            assert_eq!(self.wide.travel[38 - 21], 1.);
            assert_eq!(self.close.travel[76 - 21], 1.);
            assert_eq!(self.wide.travel[90], 1.);
        } else if ms == 3000 {
            assert_eq!(self.director.mix(), 1.);
            assert!(self.director.push.value > 0.15);
        } else if ms == 13600 {
            assert!(self.wide.travel[..GRAND_KEYS].iter().all(|&v| v == 0.));
            assert_eq!(self.wide.travel[90], 0.);
        }
    }
    #[cfg(test)]
    pub(super) fn pixels(&mut self) -> &[u32] {
        let mix = self.mix();
        if mix == 1. {
            return self.close.frame();
        }
        let frame = self.wide.frame();
        if mix > 0. {
            for (a, b) in frame.iter_mut().zip(self.close.frame()) {
                *a = blend(*a, *b, mix);
            }
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_framing_contains_the_complete_mesh() {
        for grand in [false, true] {
            let s = Stage::geometry(0, grand);
            let bytes = if grand { C5 } else { SCENE };
            let mut r = Reader(&bytes[4 + 2 * 13 * 4..]);
            let mut points = Vec::new();
            for _ in 0..r.int() {
                points.extend(Part::read(&mut r, &s.cam).xyz);
            }
            let mut d = Director::new();
            let mut margin = 1.0f32;
            for t in (0..720).step_by(3) {
                d.time = t as f32;
                let view = d.frame(&s);
                for &p in &points {
                    let [x, y, _] = view.screen(p);
                    let x = x / X as f32;
                    let y = y / Y as f32;
                    margin = margin.min(x.min(1. - x)).min(y.min(1. - y));
                }
            }
            println!("Grand {grand}, minimum idle framing margin {margin:.4}");
            assert!(margin > 0.026);
        }
    }
    #[test]
    fn registration_changes_are_gentle_at_different_frame_rates() {
        for fps in [30., 60., 120.] {
            let mut pan = Axis::default();
            let mut zoom = Axis::default();
            let mut max_pan = 0f32;
            let mut max_zoom = 0f32;
            let mut max_accel = 0f32;
            for frame in 0..(fps * 14.) as usize {
                let previous = pan.speed;
                let target = if (frame as f32 / fps) % 8. < 4. {
                    -0.30
                } else {
                    0.30
                };
                pan.track(target, 1.90, 0.104, 1. / fps);
                zoom.track(if target < 0. { 0.80 } else { 0.08 }, 1.55, 0.48, 1. / fps);
                max_pan = max_pan.max(pan.speed.abs());
                max_zoom = max_zoom.max(zoom.speed.abs());
                max_accel = max_accel.max((pan.speed - previous).abs() * fps);
            }
            assert!(max_pan < 0.100 && max_zoom < 0.375 && max_accel < 0.78);
            println!("{fps} fps: max pan {max_pan:.4} m/s, max acceleration {max_accel:.4} m/s², max zoom {max_zoom:.4}/s");
        }
    }
    #[test]
    fn tracking_follows_phrases_then_returns_to_idle() {
        grand_motion(Event::Reset);
        let mut stage = Stage::load(1, true);
        let mut d = Director::new();
        let step = |d: &mut Director, s: &mut Stage, n| {
            for _ in 0..n {
                d.update(1. / 30., s);
                s.step(1. / 30.);
            }
        };
        grand_motion(Event::Control(66, 127));
        grand_motion(Event::Control(67, 64));
        grand_motion(Event::Note(21, 0.7, 0.));
        step(&mut d, &mut stage, 12);
        assert_eq!(d.mix(), 0.);
        assert_eq!(stage.travel[0], 1.);
        assert_eq!(stage.travel[89], 1.);
        assert!((stage.travel[88] - 0.504).abs() < 0.01);
        step(&mut d, &mut stage, 138);
        assert_eq!(d.mix(), 1.);
        assert!(d.focus.value < -0.245 && (0.48..0.54).contains(&d.push.value));
        grand_motion(Event::Note(108, 0.8, 0.));
        step(&mut d, &mut stage, 165);
        assert!(d.focus.value.abs() < 0.02 && d.push.value < 0.13);
        for i in [0, 87] {
            let p = [stage.parts[i].centre, -0.23, 0.743];
            let [x, y, _] = d.frame(&stage).screen(p);
            assert!((0.0..X as f32).contains(&x) && (0.0..Y as f32).contains(&y));
        }
        grand_motion(Event::Note(21, 0., 0.));
        step(&mut d, &mut stage, 165);
        assert!(d.focus.value > 0.245);
        grand_motion(Event::Reset);
        step(&mut d, &mut stage, 60);
        assert_eq!(d.mix(), 1.);
        assert_eq!(stage.travel[87], 0.);
        assert_eq!(stage.travel[88], 0.);
        assert_eq!(stage.travel[89], 0.);
        step(&mut d, &mut stage, 246);
        assert!(d.phrase.value < 0.001);
        assert_eq!(d.mix(), 0.);
    }
}

#[cfg(test)]
#[path = "../../../../validation/lid.rs"]
mod lid_views;
