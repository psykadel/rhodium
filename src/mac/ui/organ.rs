//! The compact panel uses the Rhodes coordinates. Only the 3D model uses
//! stage coordinates. The console editor shares geometry with hit testing.
use super::*;
use console::Console;
use rhodium::organ::{SOFT, *};

pub(super) fn fit(b: Rect) -> (Point, f64) {
    let z = (b.s.w / W).min(b.s.h / H);
    (pt((b.s.w - W * z) / 2., (b.s.h - H * z) / 2.), z)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dial {
    Scanner,
    Percussion,
    Leslie,
    Room,
}
impl Dial {
    pub const ALL: [Self; 4] = [Self::Scanner, Self::Percussion, Self::Leslie, Self::Room];
    pub fn name(self) -> &'static str {
        match self {
            Self::Scanner => "Scanner",
            Self::Percussion => "Percussion",
            Self::Leslie => "Leslie",
            Self::Room => "Room",
        }
    }
    // Map the physical switch positions to the shared 0–1000 dial travel.
    fn steps(self) -> u32 {
        match self {
            Self::Scanner => 6,
            Self::Percussion | Self::Leslie => 2,
            Self::Room => 127,
        }
    }
    fn position(self, p: Panel) -> u8 {
        match self {
            Self::Scanner => p[SWELL_VIB] * (1 + p[SCANNER]),
            Self::Percussion => u8::from(p.percussion()) * (1 + p[THIRD]),
            Self::Leslie => (1 - p[DIRECT]) * (1 + p[FAST]),
            Self::Room => p[ROOM],
        }
    }
    pub fn amount(self, p: Panel) -> u16 {
        ((u32::from(self.position(p)) * 1000 + self.steps() / 2) / self.steps()) as u16
    }
    pub fn label(self, p: Panel) -> String {
        let i = self.position(p) as usize;
        match self {
            Self::Scanner if i > 0 => MODES[i - 1].into(),
            Self::Scanner => "Off".into(),
            Self::Percussion => ["Off", "2nd", "3rd"][i].into(),
            Self::Leslie => ["Direct", "Chorale", "Tremolo"][i].into(),
            Self::Room => format!("{}%", (i * 100 + 63) / 127),
        }
    }
    pub fn turn(self, c: &Console, amount: u16) {
        let v = ((u32::from(amount) * self.steps() + 500) / 1000) as u8;
        match self {
            Self::Scanner => {
                if v > 0 {
                    c.set(SCANNER, v - 1)
                }
                c.set(SWELL_VIB, u8::from(v > 0));
            }
            Self::Percussion => {
                if v > 0 {
                    // Percussion is physically connected only on upper B.
                    c.set(UPPER, 11);
                    c.set(THIRD, v - 1);
                }
                c.set(PERC, u8::from(v > 0));
            }
            Self::Leslie if v == 0 => c.set(DIRECT, 1),
            Self::Leslie => c.speed(v - 1),
            Self::Room => c.set(ROOM, v),
        }
    }
    pub fn reset(self, c: &Console, p: Panel) {
        let indices: &[usize] = match self {
            Self::Scanner => &[SCANNER, SWELL_VIB],
            Self::Percussion if p.percussion() => &[UPPER, THIRD, PERC],
            Self::Percussion => &[THIRD, PERC],
            Self::Leslie => &[FAST, DIRECT],
            Self::Room => &[ROOM],
        };
        for &i in indices {
            c.set(i, p[i]);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Detail {
    Upper,
    Lower,
    Switches,
}
impl Detail {
    pub const ALL: [Self; 3] = [Self::Upper, Self::Lower, Self::Switches];
}
pub(super) const PARTS: [&str; 3] = ["Upper", "Lower", "Pedals"];
pub(super) const PART_X: f64 = 120.5;
pub(super) const PART_WIDTH: f64 = 68.;
pub(super) const MORE_Y: f64 = FEEL_Y;

pub(super) fn centered(x: f64, y: f64, w: f64, h: f64) -> Rect {
    rect(x - w / 2., y - h / 2., w, h)
}
pub(super) fn contains(r: Rect, p: Point) -> bool {
    (r.p.x..r.p.x + r.s.w).contains(&p.x) && (r.p.y..r.p.y + r.s.h).contains(&p.y)
}
pub(super) fn more() -> Rect {
    centered(0., MORE_Y, 224., 36.)
}
pub(super) fn back() -> Rect {
    centered(-188., XRAY_Y, 82., 34.)
}

// Panel-local positions for the tabs, preset keys and hardware switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Tabs,
    Set(usize),
    Start,
}
pub(super) fn controls(detail: Detail, mut emit: impl FnMut(Rect, Target, &[&str])) {
    emit(
        centered(0., -91., 336., 30.),
        Target::Tabs,
        &["Upper", "Lower", "Switches"],
    );
    let mut strip = |x: f64, y: f64, w: f64, id: usize, labels: &[&str]| {
        emit(
            centered(x, y, w * labels.len() as f64, 30.),
            Target::Set(id),
            labels,
        )
    };
    if detail != Detail::Switches {
        strip(0., -40., 37., UPPER + detail as usize, &PRESETS);
        return;
    }
    strip(72., -38., 49., SCANNER, &MODES);
    strip(-75., 8., 56., SWELL_VIB, &["Off", "On"]);
    strip(159., 8., 56., GREAT_VIB, &["Off", "On"]);
    strip(-75., 62., 56., PERC, &["Off", "On"]);
    strip(159., 62., 56., THIRD, &["2nd", "3rd"]);
    strip(-75., 108., 62., SOFT, &["Normal", "Soft"]);
    strip(159., 108., 56., FAST_DECAY, &["Slow", "Fast"]);
    strip(21., 177., 60., RUN, &["Off", "Run"]);
    emit(
        centered(159., 177., 112., 30.),
        Target::Start,
        &["Hold Start"],
    );
}
pub(super) fn bars(detail: Detail, p: Panel, mut emit: impl FnMut(Rect, usize, u8, bool)) {
    if detail == Detail::Switches {
        return;
    }
    let m = detail as usize;
    let key = p[UPPER + m];
    let start = bank(m, key == 11);
    let sounding = p.bars(m);
    for (j, &value) in sounding.iter().enumerate() {
        let i = start + j;
        emit(
            centered(-200. + 39. * j as f64, 87., 32., 128.),
            i,
            if key < 10 { value } else { p[i] },
            key >= 10,
        )
    }
    for (i, x) in [(18, 163.), (19, 202.)] {
        emit(centered(x, 87., 32., 128.), i, p[i], true)
    }
}
pub(super) fn bar_value(p: Point, r: Rect) -> u8 {
    (((p.y - r.p.y - 6.) / (r.s.h - 12.)).clamp(0., 1.) * 8.).round() as u8
}

impl State {
    pub(super) fn organ_panel_press(&mut self, p: Point, y: f64) {
        let c = &self.panel.controls.console;
        if contains(more(), p) {
            self.organ_detail = Some(if c.get(FOCUS) == 1 {
                Detail::Lower
            } else {
                Detail::Upper
            });
        } else if (p.y - INPUT_Y).abs() <= 18. && (p.x - PART_X).abs() < 1.5 * PART_WIDTH {
            c.set(FOCUS, ((p.x - PART_X) / PART_WIDTH + 1.5) as u8);
        } else if let Some(i) = DIALS
            .iter()
            .position(|(x, _)| (p.x - x).hypot(p.y - DIAL_Y) < 44.)
        {
            let d = Dial::ALL[i];
            self.drag = Some(Drag::OrganDial(d, y, d.amount(c.panel())));
        }
    }
    pub(super) fn detail_press(&mut self, p: Point) {
        if contains(back(), p) {
            self.organ_detail = None;
            return;
        }
        let Some(detail) = self.organ_detail else {
            return;
        };
        let c = &self.panel.controls.console;
        controls(detail, |r, t, labels| {
            if contains(r, p) {
                let index = ((p.x - r.p.x) / (r.s.w / labels.len() as f64)) as usize;
                let index = index.min(labels.len() - 1);
                match t {
                    Target::Tabs => self.organ_detail = Some(Detail::ALL[index]),
                    Target::Set(i) => c.set(i, index as u8),
                    Target::Start => {
                        c.set(START, 1);
                        self.drag = Some(Drag::Start);
                    }
                }
            }
        });
        bars(detail, c.panel(), |r, i, _, enabled| {
            if enabled && contains(r, p) {
                c.set(i, bar_value(p, r));
                self.drag = Some(Drag::Drawbar(i, r))
            }
        });
    }
    pub(super) fn select_organ(&mut self) {
        self.release_input();
        self.page = Page::Organ;
        let rig = self.console_rig.get_or_insert_with(stage::ConsoleRig::new);
        let c = &self.panel.controls.console;
        rig.advance(None, c.panel(), c.motion(), self.panel.organ_xray, false);
        console::SELECTED.store(true, Release);
        grand::SELECTED.store(false, Release);
        if self.session.is_none() && self.client.is_some() {
            self.scan()
        }
    }
    pub(super) fn organ_point(&self, p: Point, b: Rect) -> Point {
        let (o, z) = fit(b);
        pt((p.x - o.x) / z, (p.y - o.y) / z)
    }
    pub(super) fn organ_press(&mut self, p: Point, b: Rect, down: bool) {
        let point = self.organ_point(p, b);
        let hit = self.console_rig.as_ref().and_then(|rig| rig.pick(point));
        if let Some(stage::Hit::Key(m, n @ 36..)) = hit {
            if down || self.key.is_some() {
                self.press_on(m as u8, n)
            }
            return;
        }
        self.lift();
        if !down {
            return;
        }
        let c = &self.panel.controls.console;
        match hit {
            Some(stage::Hit::Key(m, n)) => c.set(UPPER + m, n - 24),
            Some(stage::Hit::Control(i @ (0..38 | EXPRESSION))) => {
                self.drag = Some(Drag::Console(i, p.y, c.get(i)))
            }
            Some(stage::Hit::Control(START)) => {
                c.set(START, 1);
                self.drag = Some(Drag::Start);
            }
            Some(stage::Hit::Control(SCANNER)) => c.set(SCANNER, (c.get(SCANNER) + 1) % 6),
            Some(stage::Hit::Control(FAST)) => c.speed(1 - c.get(FAST)),
            Some(stage::Hit::Control(i)) => c.set(i, 1 - c.get(i)),
            None if !self.panel.organ_xray => self.drag = Some(Drag::Orbit(p)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bank_is_reachable_and_fixed_stops_are_read_only() {
        let mut seen = [false; 38];
        for detail in Detail::ALL {
            let mut buttons = Vec::new();
            controls(detail, |r, _, _| buttons.push(r));
            for &r in &buttons {
                let centre = pt(r.p.x + r.s.w / 2., r.p.y + r.s.h / 2.);
                assert_eq!(buttons.iter().filter(|&&r| contains(r, centre)).count(), 1);
            }
            for key in 0..12 {
                let mut p = Panel::lush();
                p.set(UPPER, key);
                p.set(LOWER, key);
                bars(detail, p, |r, i, _, enabled| {
                    assert_eq!(enabled, key >= 10 || matches!(i, 18 | 19));
                    seen[i] |= enabled;
                    for v in 0..=8 {
                        let point = pt(r.p.x + 16., r.p.y + 6. + (r.s.h - 12.) * v as f64 / 8.);
                        assert!(contains(r, point));
                        assert!(!buttons.iter().any(|&b| contains(b, point)));
                        assert_eq!(bar_value(point, r), v);
                    }
                });
            }
        }
        assert!(seen.into_iter().all(|v| v));
    }

    #[test]
    fn dial_detents_round_trip_and_control_the_console() {
        let c = Console::default();
        c.set(UPPER, 10);
        for d in Dial::ALL {
            for step in 0..=d.steps() {
                d.turn(&c, (step * 1000 / d.steps()) as u16);
                assert_eq!(u32::from(d.position(c.panel())), step);
                d.turn(&c, d.amount(c.panel()));
                assert_eq!(u32::from(d.position(c.panel())), step);
            }
        }
        assert_eq!(c.get(UPPER), 11);
        assert_eq!(c.get(FAST), 1);
        assert_eq!(c.get(DIRECT), 0);
        c.speed(0);
        assert_eq!(Dial::Leslie.label(c.panel()), "Chorale");
    }
}
