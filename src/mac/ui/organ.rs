//! Shared geometry for drawing and hit testing. The stop rail and the
//! expanded settings sheet address the same physical controls.
use super::*;
use rhodium::organ::{SOFT, *};

#[derive(Clone, Copy)]
pub(super) enum Action {
    Note(usize, u8),
    Set(usize, u8),
    Toggle(usize),
    Slide(usize, Rect),
    Grip(usize),
    Start,
    Xray,
    Route(Input),
    Close,
    Open,
    Sound(Preset),
}
pub(super) fn contains(r: Rect, p: Point) -> bool {
    (r.p.x..r.p.x + r.s.w).contains(&p.x) && (r.p.y..r.p.y + r.s.h).contains(&p.y)
}
pub(super) fn centered(x: f64, y: f64, w: f64, h: f64) -> Rect {
    rect(x - w / 2., y - h / 2., w, h)
}
pub(super) fn fit(b: Rect) -> (Point, f64) {
    let z = (b.s.w / W).min(b.s.h / H);
    (pt((b.s.w - W * z) / 2., (b.s.h - H * z) / 2.), z)
}
pub(super) fn footer() -> [(Rect, Action, &'static str); 2] {
    [
        (
            centered(912., 661., 154., 32.),
            Action::Open,
            "Organ settings",
        ),
        (centered(1045., 661., 96., 32.), Action::Xray, "X-ray"),
    ]
}
pub(super) fn sliders(mut emit: impl FnMut(Rect, usize)) {
    for i in 0..38 {
        let group = match i {
            0..9 => 0,
            9..18 => 1,
            18..20 => 2,
            20..29 => 3,
            _ => 4,
        };
        emit(
            rect(125. + i as f64 * 22. + 8.5 * group as f64, 246., 22., 101.),
            i,
        )
    }
}
pub(super) fn sheet(mut emit: impl FnMut(Rect, Action, &str)) {
    emit(centered(989., 90., 30., 30.), Action::Close, "×");
    emit(centered(888., 90., 95., 30.), Action::Xray, "X-ray");
    emit(
        centered(516., 90., 88., 36.),
        Action::Sound(Preset::Lush),
        "Lush",
    );
    emit(
        centered(604., 90., 88., 36.),
        Action::Sound(Preset::Dry),
        "Dry",
    );
    for m in 0..2 {
        for (k, name) in PRESETS.iter().enumerate() {
            emit(
                centered(321. + k as f64 * 56., 141. + m as f64 * 38., 52., 32.),
                Action::Set(UPPER + m, k as u8),
                name,
            );
        }
    }
    for (j, mode) in MODES.iter().enumerate() {
        emit(
            centered(299. + j as f64 * 45., 406., 42., 32.),
            Action::Set(SCANNER, j as u8),
            mode,
        )
    }
    for (x, y, w, i, name) in [
        (603., 406., 90., SWELL_VIB, "Swell"),
        (697., 406., 90., GREAT_VIB, "Great"),
        (355., 449., 155., PERC, "Percussion"),
        (811., 406., 115., QUIET, "Soft volume"),
    ] {
        emit(centered(x, y, w, 32.), Action::Toggle(i), name)
    }
    for (x, y, w, i, l, r) in [
        (486., 449., 88., SOFT, "Normal", "Soft"),
        (669., 449., 76., FAST_DECAY, "Slow", "Fast"),
        (847., 449., 78., THIRD, "2nd", "3rd"),
        (414., 495., 85., FAST, "Chorale", "Tremolo"),
    ] {
        for (j, name) in [l, r].into_iter().enumerate() {
            emit(
                centered(x + (w + 4.) * j as f64, y, w, 32.),
                Action::Set(i, j as u8),
                name,
            );
        }
    }
    emit(
        centered(325., 495., 85., 32.),
        Action::Set(DIRECT, 1),
        "Direct",
    );
    emit(centered(914., 406., 71., 32.), Action::Start, "Start");
    emit(centered(978., 406., 50., 32.), Action::Toggle(RUN), "Run");
    for (i, y) in [(CABINET, 495.), (EXPRESSION, 539.), (ROOM, 592.)] {
        emit(
            rect(752., y - 16., 231., 32.),
            Action::Slide(i, rect(752., y - 16., 231., 32.)),
            "",
        )
    }
    for (j, name) in ["Upper", "Lower", "Pedals"].into_iter().enumerate() {
        emit(
            centered(317. + j as f64 * 88., 539., 84., 32.),
            Action::Set(FOCUS, j as u8),
            name,
        )
    }
    emit(
        centered(320., 592., 84., 32.),
        Action::Route(Input::Midi),
        "MIDI",
    );
    emit(
        centered(427., 592., 120., 32.),
        Action::Route(Input::Keyboard),
        "Keyboard",
    );
}
pub(super) fn hit(p: Point) -> Option<Action> {
    let mut hit = None;
    if !contains(rect(100., 55., 920., 590.), p) {
        return Some(Action::Close);
    }
    sheet(|r, a, _| {
        if contains(r, p) {
            hit = Some(a)
        }
    });
    sliders(|r, i| {
        if contains(r, p) {
            hit = Some(Action::Slide(i, r))
        }
    });
    hit
}
pub(super) fn value(p: Point, i: usize, r: Rect) -> u8 {
    let t = if i < 38 {
        (p.y - r.p.y - 6.) / (r.s.h - 12.)
    } else {
        (p.x - r.p.x) / r.s.w
    };
    (t.clamp(0., 1.) * limit(i) as f64).round() as u8
}
impl State {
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
        let action = if self.settings {
            hit(point)
        } else if let Some((_, a, _)) = footer()
            .into_iter()
            .find(|(r, _, _)| self.alpha > 0.02 && contains(*r, point))
        {
            Some(a)
        } else {
            match self.console_rig.as_ref().and_then(|rig| rig.pick(point)) {
                Some(stage::Hit::Key(m, n)) if n < 36 => Some(Action::Set(UPPER + m, n - 24)),
                Some(stage::Hit::Key(m, n)) => Some(Action::Note(m, n)),
                Some(stage::Hit::Control(i @ (0..38 | EXPRESSION))) => Some(Action::Grip(i)),
                Some(stage::Hit::Control(START)) => Some(Action::Start),
                Some(stage::Hit::Control(SCANNER)) => Some(Action::Set(
                    SCANNER,
                    (self.panel.controls.console.get(SCANNER) + 1) % 6,
                )),
                Some(stage::Hit::Control(i)) => Some(Action::Toggle(i)),
                None => None,
            }
        };
        if let Some(Action::Note(m, n)) = action {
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
        match action {
            Some(Action::Open) => self.settings = true,
            Some(Action::Close) => {
                self.settings = false;
                self.panel.checkpoint();
            }
            Some(Action::Set(FAST, v)) => c.speed(v),
            Some(Action::Toggle(FAST)) => c.speed(1 - c.get(FAST)),
            Some(Action::Toggle(i)) => c.set(i, 1 - c.get(i)),
            Some(Action::Set(i, v)) => c.set(i, v),
            Some(Action::Start) => {
                c.set(START, 1);
                self.drag = Some(Drag::Start)
            }
            None if !self.settings && !self.panel.organ_xray => self.drag = Some(Drag::Orbit(p)),
            Some(Action::Grip(i)) => self.drag = Some(Drag::Console(i, p.y, c.get(i))),
            Some(Action::Slide(i, r)) => {
                c.set(i, value(point, i, r));
                self.drag = Some(Drag::Organ(i, r))
            }
            Some(Action::Route(input)) => {
                if self.requested != Some(input) {
                    self.requested = Some(input);
                    self.input = input;
                    self.untype();
                    self.scan();
                }
            }
            Some(Action::Sound(preset)) => self.panel.select_organ(preset),
            Some(Action::Xray) => {
                self.panel.toggle_organ_xray();
                self.settings = false;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_stop_range_and_unique_button_targets() {
        sliders(|r, i| {
            for v in 0..=8 {
                let point = pt(
                    r.p.x + r.s.w / 2.,
                    r.p.y + 6. + (r.s.h - 12.) * v as f64 / 8.,
                );
                assert!(matches!(hit(point),Some(Action::Slide(j,_)) if i==j));
                assert_eq!(value(point, i, r), v)
            }
        });
        sheet(|r, a, _| {
            let point = pt(r.p.x + r.s.w / 2., r.p.y + r.s.h / 2.);
            let found = hit(point).unwrap();
            match (a, found) {
                (Action::Set(i, v), Action::Set(j, w)) => assert_eq!((i, v), (j, w)),
                (Action::Slide(i, _), Action::Slide(j, _))
                | (Action::Toggle(i), Action::Toggle(j)) => assert_eq!(i, j),
                (Action::Sound(x), Action::Sound(y)) => assert_eq!(x, y),
                (Action::Route(x), Action::Route(y)) => assert!(x == y),
                _ => assert_eq!(std::mem::discriminant(&a), std::mem::discriminant(&found)),
            }
        })
    }
}
