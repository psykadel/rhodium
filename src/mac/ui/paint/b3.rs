//! Overlay and expanded stop rail for the three-dimensional organ stage.
use super::panel::{line, segment};
use super::*;
use crate::mac::ui::organ::{self as layout, centered, Action};
use rhodium::organ::{SOFT, *};
mod cutaway;
const GOLD: u32 = 0xeac18a;
const ICE: u32 = 0x93dbec;

unsafe fn begin(g: Id, b: Rect) {
    CGContextSaveGState(g);
    let (o, z) = layout::fit(b);
    CGContextTranslateCTM(g, o.x, o.y);
    CGContextScaleCTM(g, z, z);
}
unsafe fn center(g: Id, r: Rect, s: &str, z: f64, c: u32) {
    text(g, r.p.x + r.s.w / 2., r.p.y + r.s.h / 2., s, z, c, UI)
}
unsafe fn button(g: Id, r: Rect, label: &str, on: bool, hot: bool) {
    let colour = if on {
        GOLD
    } else if hot {
        0x43413f
    } else {
        0x302f30
    };
    round(g, r, 7., colour);
    center(
        g,
        r,
        label,
        if label == "×" { 19. } else { 13. },
        if on { 0x231c17 } else { WARM },
    )
}
fn level_label(p: Panel) -> &'static str {
    if p[DIRECT] != 0 {
        "Direct level"
    } else {
        "Cabinet volume"
    }
}
fn hint(action: Option<Action>, p: Panel) -> Option<String> {
    let msg = match action? {
        Action::Slide(i @ 0..38, _) => {
            let (name, j) = match i {
                0..9 => ("Upper A♯", i),
                9..18 => ("Upper B", i - 9),
                18 => ("Pedal", 0),
                19 => ("Pedal", 2),
                20..29 => ("Lower A♯", i - 20),
                _ => ("Lower B", i - 29),
            };
            return Some(format!("{name}    ·    {}    ·    {} / 8", FEET[j], p[i]));
        }
        Action::Slide(i, _) => {
            return Some(format!(
                "{}    ·    {}%",
                match i {
                    CABINET => level_label(p),
                    ROOM => "Room",
                    _ => "Expression",
                },
                (p[i] as u16 * 100 + 63) / 127
            ))
        }
        Action::Set(SCANNER, _) => "Vibrato bends pitch. Chorus adds the direct signal.",
        Action::Toggle(SWELL_VIB) => "Swell routes the upper manual through the scanner.",
        Action::Toggle(GREAT_VIB) => {
            "Great routes the lower manual and pedals through the scanner."
        }
        Action::Toggle(QUIET) => "Soft volume reduces the output of both manuals and pedals.",
        Action::Toggle(PERC) => "Percussion works on upper B. Lift every upper key to retrigger.",
        Action::Toggle(SOFT) | Action::Set(SOFT, _) => "Choose normal or soft percussion.",
        Action::Toggle(FAST_DECAY) | Action::Set(FAST_DECAY, _) => {
            "Set how quickly percussion fades."
        }
        Action::Toggle(THIRD) | Action::Set(THIRD, _) => {
            "Percussion sounds the second or third harmonic."
        }
        Action::Toggle(FAST) | Action::Set(FAST, _) => {
            "The horn changes speed faster than the bass drum."
        }
        Action::Set(UPPER | LOWER, 0) => "Cancel silences this manual.",
        Action::Set(UPPER | LOWER, 10 | 11) => "Select the corresponding bank of nine drawbars.",
        Action::Set(UPPER | LOWER, _) => "Recall a fixed registration for this manual.",
        Action::Set(FOCUS, _) => "Route MIDI channel 1 and the typing keyboard to this part.",
        Action::Start | Action::Toggle(RUN) => {
            "With Run on, hold Start for five seconds to restart a stopped motor."
        }
        Action::Sound(Preset::Lush) => "Recall all stops and levels. C3 chorus, soft percussion, slow Leslie and a warm room.",
        Action::Sound(Preset::Dry) => "Recall all stops and levels. Direct console with no chorus, percussion, Leslie or room.",
        Action::Set(DIRECT, _) => "Take the console signal before the Leslie. Select a speed to reconnect it.",
        _ => return None,
    };
    Some(msg.into())
}

fn bar_colour(i: usize) -> (u32, u32, u32) {
    if i == 18 || i == 19 || (if i >= 20 { i - 20 } else { i }) % 9 < 2 {
        (0xc08c60, 0x744326, 0x432614)
    } else if matches!((if i >= 20 { i - 20 } else { i }) % 9, 4 | 6 | 7) {
        (0x625d56, 0x232220, 0x0c0b0b)
    } else {
        (0xfff8e7, 0xe8ddc8, 0x998d78)
    }
}
unsafe fn bar(g: Id, r: Rect, i: usize, v: u8) {
    let x = r.p.x + r.s.w / 2.;
    let y = r.p.y + 6. + (r.s.h - 12.) * (v as f64 / 8.);
    let w = r.s.w - 1.3;
    let h = 18.;
    round(
        g,
        centered(x, r.p.y + r.s.h / 2., w - 1., r.s.h + 4.),
        2.,
        0x090909,
    );
    let (a, b, c) = bar_colour(i);
    if v != 0 {
        fill(g, rect(x - w * 0.29, r.p.y, w * 0.58, y - r.p.y), 0x979083);
        for j in 0..v {
            fill(
                g,
                rect(
                    x - w * 0.25,
                    r.p.y + 1. + j as f64 * (r.s.h - 12.) / 8.,
                    w * 0.5,
                    1.,
                ),
                0x393632,
            )
        }
    }
    round(g, centered(x, y + 2., w, h + 1.), 2., c);
    gradient(g, centered(x, y, w, h), 2., &[a, b, b, c]);
    {
        let j = if i < 20 { i } else { i - 20 };
        let f = if i == 18 {
            FEET[0]
        } else if i == 19 {
            FEET[2]
        } else {
            FEET[j % 9]
        };
        text(g, x, 230., f, 10.5, WARM, UI);
        text(
            g,
            x,
            y,
            &v.to_string(),
            11.,
            if b == 0xe8ddc8 { 0x2c241d } else { IVORY },
            UI,
        )
    }
}
pub(in crate::mac::ui) unsafe fn draw_organ(g: Id, b: Rect, s: &mut State) {
    fill(g, b, 0);
    let cursor = s.organ_point(s.cursor, b);
    let Some(rig) = s.console_rig.as_mut() else {
        return;
    };
    rig.draw(g, b);
    begin(g, b);
    let p = s.panel.controls.console.panel();
    let motion = s.panel.controls.console.motion();
    let xray = s.panel.organ_xray;
    if xray {
        cutaway::draw(g, p, motion, rig)
    }
    if s.alpha > 0.02 && !s.settings {
        CGContextSetAlpha(g, s.alpha);
        for (r, a, name) in layout::footer() {
            button(
                g,
                r,
                name,
                xray && matches!(a, Action::Xray),
                layout::contains(r, cursor),
            );
        }
        if !xray {
            round(g, rect(28., 642., 281., 37.), 17., 0x161516);
            text(
                g,
                168.,
                660.,
                "Hammond B-3   +   Leslie 122",
                17.,
                WARM,
                SERIF,
            );
        }
        if let Some(Drag::Console(i, ..)) = s.drag {
            if let Some(label) = hint(Some(Action::Slide(i, b)), p) {
                round(g, centered(560., 614., 252., 32.), 15., 0x181718);
                text(g, 560., 614., &label, 14., GOLD, UI)
            }
        }
        CGContextSetAlpha(g, 1.);
    }
    if p[RUN] == 0 || motion.speed < 0.82 && s.session.is_some() {
        let msg = if p[RUN] == 0 {
            "Run is off"
        } else if p[START] != 0 {
            "Starting…"
        } else {
            "Hold Start in settings"
        };
        round(g, centered(382., 367., 216., 28.), 12., 0x231b16);
        text(g, 382., 367., msg, 13., GOLD, UI)
    }
    CGContextRestoreGState(g);
}

pub(super) unsafe fn settings(g: Id, b: Rect, s: &State) {
    begin(g, b);
    let p = s.panel.controls.console.panel();
    let point = s.organ_point(s.cursor, b);
    round(g, rect(99., 54., 922., 592.), 24., 0x64584a);
    gradient(
        g,
        rect(100., 55., 920., 590.),
        23.,
        &[0x282625, 0x1a1919, 0x171719],
    );
    text(g, 222., 90., "Hammond B-3", 25., WARM, SERIF);
    text(g, 372., 90., "+   Leslie 122", 18., GOLD, SERIF);
    round(g, rect(469., 72., 182., 36.), 18., 0x0b0b0b);
    for y in [115., 200., 374., 566.] {
        line(g, pt(126., y), pt(994., y), 1., 0x46403a)
    }
    for (y, label) in [
        (141., "Upper preset"),
        (179., "Lower preset"),
        (406., "Vibrato / chorus"),
        (449., "Upper · B only"),
        (495., "Leslie 122"),
        (539., "Play on"),
        (592., "Input"),
    ] {
        text(g, 193., y, label, 14., WARM, UI)
    }
    for (x, name, active) in [
        (224., "Upper   A♯", p[UPPER] == 10),
        (430.5, "Upper   B", p[UPPER] == 11),
        (560., "Pedal", true),
        (689.5, "Lower   A♯", p[LOWER] == 10),
        (896., "Lower   B", p[LOWER] == 11),
    ] {
        text(g, x, 213., name, 12., if active { GOLD } else { MUTED }, UI)
    }
    layout::sliders(|r, i| bar(g, r, i, p[i]));
    let help = hint(layout::hit(point), p);
    text(
        g,
        560.,
        364.,
        if let Some(hint) = help.as_deref() {
            hint
        } else if p.percussion() {
            "Percussion uses the upper B 1′ contact. Release all upper keys to retrigger."
        } else {
            "C cancels the manual. C♯ through A recall presets. A♯ and B select the drawbars."
        },
        12.,
        MUTED,
        UI,
    );
    text(g, 654., 495., level_label(p), 13., WARM, UI);
    text(g, 654., 539., "Expression", 13., WARM, UI);
    text(g, 654., 592., "Room", 13., WARM, UI);
    let m = s.panel.controls.console.motion();
    let msg = if p[START] != 0 {
        format!("Generator   {:.0}%", m.speed * 100.)
    } else if m.speed < 0.83 && s.session.is_some() {
        "Switch Run on and hold Start for five seconds".into()
    } else {
        let action = if p[DIRECT] != 0 {
            "Space connects the Leslie"
        } else {
            "Space switches Leslie speed"
        };
        format!("{}    ·    {action}", s.status)
    };
    text(g, 560., 625., &msg, 12., MUTED, UI);
    layout::sheet(|r, a, label| {
        let on = match a {
            Action::Xray => s.panel.organ_xray,
            Action::Start => p[START] != 0,
            Action::Sound(preset) => {
                segment(
                    g,
                    r.p.x + r.s.w / 2.,
                    90.,
                    r.s.w,
                    label,
                    preset == s.panel.organ_preset,
                    p != preset.organ(),
                );
                return;
            }
            Action::Set(FAST, v) => p[DIRECT] == 0 && p[FAST] == v,
            Action::Set(i, v) => p[i] == v,
            Action::Toggle(i) => p[i] != 0,
            Action::Route(input) => s.input == input,
            Action::Slide(i, r) => {
                let y = r.p.y + r.s.h / 2.;
                let x = r.p.x + r.s.w * p[i] as f64 / 127.;
                round(g, rect(r.p.x, y - 2., r.s.w, 4.), 2., 0x514d46);
                if x > r.p.x {
                    fill(g, rect(r.p.x, y - 2., x - r.p.x, 4.), GOLD)
                }
                dot(g, x, y, 8., WARM);
                return;
            }
            _ => false,
        };
        button(g, r, label, on, layout::contains(r, point))
    });
    CGContextRestoreGState(g);
}
