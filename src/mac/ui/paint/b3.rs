//! Hammond-specific controls inside the shared settings panel.
use super::panel::{dial, line, segment};
use super::*;
use crate::mac::ui::organ::{self as layout, centered, Detail, Target};
use rhodium::organ::*;
mod cutaway;
const GOLD: u32 = 0xe7c68d;
const ICE: u32 = 0x93dbec;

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
        text(g, x, r.p.y - 17., f, 12., WARM, UI);
        text(
            g,
            x,
            y,
            &v.to_string(),
            12.,
            if b == 0xe8ddc8 { 0x2c241d } else { IVORY },
            UI,
        )
    }
}
pub(in crate::mac::ui) unsafe fn draw_organ(g: Id, b: Rect, s: &mut State) {
    fill(g, b, 0);
    let Some(rig) = s.console_rig.as_mut() else {
        return;
    };
    let p = s.panel.controls.console.panel();
    let m = s.panel.controls.console.motion();
    rig.layout(b, s.panel.organ_xray, p, m);
    rig.draw(g, b);
    if s.panel.organ_xray {
        CGContextSaveGState(g);
        let (o, z) = rig.fit(b);
        CGContextTranslateCTM(g, o.x, o.y);
        CGContextScaleCTM(g, z, z);
        cutaway::draw(g, p, m, rig);
        CGContextRestoreGState(g);
    }
    // Feedback belongs to the window. Scaling it with the idle camera
    // makes the motor instructions less than five points high at minimum size.
    let x = b.s.w * 0.5;
    let y = b.s.h - 24.;
    if let Some(Drag::Console(i, ..)) = s.drag {
        let label = if i == EXPRESSION {
            format!("Expression    {}%", (p[i] as u16 * 100 + 63) / 127)
        } else {
            let (bank, j) = match i {
                0..9 => ("Upper A♯", i),
                9..18 => ("Upper B", i - 9),
                18 => ("Pedal", 0),
                19 => ("Pedal", 2),
                20..29 => ("Lower A♯", i - 20),
                _ => ("Lower B", i - 29),
            };
            format!("{bank}    ·    {}    ·    {} / 8", FEET[j], p[i])
        };
        round(g, centered(x, y, 232., 30.), 15., 0x181718);
        text(g, x, y, &label, 14., GOLD, UI);
    } else if !s.settings && (p[RUN] == 0 || m.speed < CAPTURE_SPEED && s.session.is_some()) {
        let (msg, width) = if p[RUN] == 0 {
            ("Run is off", 126.)
        } else if p[START] != 0 {
            ("Starting…", 126.)
        } else {
            ("Hold Start on the console", 212.)
        };
        round(g, centered(x, y, width, 28.), 14., 0x231b16);
        text(g, x, y, msg, 13., GOLD, UI)
    }
}

pub(super) unsafe fn dials(g: Id, s: &State, cursor: Point) {
    let p = s.panel.controls.console.panel();
    for ((x, _), control) in DIALS.into_iter().zip(layout::Dial::ALL) {
        let show = matches!(s.drag,Some(Drag::OrganDial(d,..)) if d==control)
            || s.drag.is_none() && (x - cursor.x).hypot(DIAL_Y - cursor.y) < 44.;
        dial(
            g,
            x,
            control.amount(p),
            control.name(),
            show.then(|| control.label(p)),
        );
    }
    line(g, pt(-223., 170.), pt(223., 170.), 0.75, 0x393939);
    let y = layout::MORE_Y;
    let hot = layout::contains(layout::more(), cursor);
    text(
        g,
        -8.,
        y,
        "Drawbars & switches",
        13.,
        if hot { GOLD } else { WARM },
        UI,
    );
    let ink = if hot { GOLD } else { MUTED };
    line(g, pt(76., y - 4.), pt(80., y), 1.6, ink);
    line(g, pt(80., y), pt(76., y + 4.), 1.6, ink);
}

pub(super) unsafe fn parts(g: Id, s: &State) {
    let x = layout::PART_X;
    let w = layout::PART_WIDTH;
    round(g, centered(x, INPUT_Y, 208., 36.), 18., 0x09090a);
    for (i, name) in layout::PARTS.iter().enumerate() {
        segment(
            g,
            x + (i as f64 - 1.) * w,
            INPUT_Y,
            w,
            name,
            s.panel.controls.console.get(FOCUS) == i as u8,
            false,
        );
    }
    text(g, x, INPUT_Y + 46., "Play on", 12., MUTED, "HelveticaNeue");
}
pub(super) unsafe fn detail(g: Id, s: &State, detail: Detail, cursor: Point) {
    let p = s.panel.controls.console.panel();
    let back = if layout::contains(layout::back(), cursor) {
        GOLD
    } else {
        WARM
    };
    line(g, pt(-215., XRAY_Y - 5.), pt(-220., XRAY_Y), 1.5, back);
    line(g, pt(-220., XRAY_Y), pt(-215., XRAY_Y + 5.), 1.5, back);
    text(g, -186., XRAY_Y, "Back", 13., back, UI);
    text(g, 0., XRAY_Y, "Drawbars & switches", 17., WARM, UI);
    if detail == Detail::Switches {
        for (x, y, label) in [
            (-168., -38., "Scanner"),
            (-174., 8., "Swell"),
            (48., 8., "Great"),
            (-176., 62., "Percussion"),
            (48., 62., "Harmonic"),
            (-176., 108., "Accent"),
            (48., 108., "Decay"),
            (-167., 177., "Generator"),
        ] {
            text(g, x, y, label, 13., WARM, UI)
        }
        for y in [35., 143.] {
            line(g, pt(-223., y), pt(223., y), 0.75, 0x393939)
        }
        let speed = s.panel.controls.console.motion().speed;
        if s.session.is_some() && speed < 0.99 {
            text(
                g,
                0.,
                210.,
                &format!("Generator    {:.0}%", speed * 100.),
                12.,
                GOLD,
                UI,
            );
        }
    } else {
        line(g, pt(137., -3.), pt(137., 154.), 0.75, 0x393939);
        layout::bars(detail, p, |r, i, v, enabled| {
            CGContextSaveGState(g);
            if !enabled {
                CGContextSetAlpha(g, 0.46);
            }
            bar(g, r, i, v);
            CGContextRestoreGState(g);
        });
        text(g, 182., 175., "Pedals", 12., MUTED, UI);
        let voice;
        text(
            g,
            -44.,
            175.,
            if p[UPPER + detail as usize] == 0 {
                "Manual off   ·   Choose a preset to play"
            } else if let Some(name) = p.fixed_voice(detail as usize) {
                voice = format!("{name}   ·   Edit on A♯ or B");
                &voice
            } else if detail == Detail::Upper && p.percussion() {
                "Percussion uses the 1′ contact"
            } else {
                "Drag a drawbar to change its level"
            },
            12.,
            MUTED,
            UI,
        );
    }
    layout::controls(detail, |r, target, labels| {
        let y = r.p.y + r.s.h / 2.;
        let w = r.s.w / labels.len() as f64;
        round(
            g,
            centered(r.p.x + r.s.w / 2., y, r.s.w + 6., 36.),
            18.,
            0x09090a,
        );
        for (i, label) in labels.iter().enumerate() {
            let x = r.p.x + w * (i as f64 + 0.5);
            let on = match target {
                Target::Tabs => i == detail as usize,
                Target::Set(id) => p[id] as usize == i,
                Target::Start => p[START] != 0,
            };
            let button = centered(x, y, w, r.s.h);
            if !on && layout::contains(button, cursor) {
                round(g, button, 15., 0x323233)
            }
            segment(g, x, y, w, label, on, false)
        }
    });
}
