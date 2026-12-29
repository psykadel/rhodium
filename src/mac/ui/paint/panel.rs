//! A single faceplate. The engraved scale, pointer and hit zones share
//! coordinates. The machined knob is shaded once at four samples per point.
use super::*;
use std::f64::consts::PI;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGBitmapContextCreate(
        p: Id,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        space: Id,
        info: u32,
    ) -> Id;
    fn CGBitmapContextGetData(g: Id) -> Id;
    fn CGBitmapContextCreateImage(g: Id) -> Id;
    fn CGContextDrawImage(g: Id, r: Rect, img: Id);
    fn CGContextRelease(g: Id);
    fn CGImageRelease(i: Id);
}

pub(super) unsafe fn line(g: Id, from: Point, to: Point, width: f64, color: u32) {
    let [r, j, b] = rgb(color);
    CGContextSetRGBStrokeColor(g, r, j, b, 1.);
    CGContextSetLineWidth(g, width);
    CGContextMoveToPoint(g, from.x, from.y);
    CGContextAddLineToPoint(g, to.x, to.y);
    CGContextStrokePath(g);
}

struct Knob(Id);
impl Drop for Knob {
    fn drop(&mut self) {
        unsafe {
            CGImageRelease(self.0);
        }
    }
}

impl Knob {
    unsafe fn new() -> Self {
        const N: usize = 320;
        let space = CGColorSpaceCreateDeviceRGB();
        let ctx = CGBitmapContextCreate(null_mut(), N, N, 8, 4 * N, space, 0x2002);
        CGColorSpaceRelease(space);
        assert!(!ctx.is_null());
        let buffer =
            std::slice::from_raw_parts_mut(CGBitmapContextGetData(ctx).cast::<u32>(), N * N);
        for (i, p) in buffer.iter_mut().enumerate() {
            let x = ((i % N) as f64 + 0.5) / 4. - 40.;
            let y = ((i / N) as f64 + 0.5) / 4. - 40.;
            let radius = x.hypot(y);
            let angle = y.atan2(x);
            let light = (angle + 2.1).cos();
            let flute = (angle * 56.).cos();
            let rim = radius - 0.32 * flute;
            let nickel = ((angle + 0.41) * 2.).cos();
            let highlight = (0.5 + 0.5 * nickel).powi(7);
            let grain = 3. * (radius * 9.4).cos() + 1.8 * (radius * 4.8).sin();
            let metal = 150. + 37. * nickel + 46. * highlight + 14. * light + grain;
            let luma = if radius < 16.3 {
                metal
            } else if radius < 17. {
                225. - light * 29.
            } else if radius < 18.3 {
                109. + light * 94. + 25. * nickel
            } else if radius < 19.2 {
                8.
            } else if radius < 20. {
                62. - light * 34.
            } else if radius < 23.5 {
                25. + 11. * light + 2. * grain
            } else if radius < 24.5 {
                49. + light * 37.
            } else if rim < 28.9 {
                18. + (7. + 8. * light) * (1. + flute)
                    + 37. * flute.max(0.).powi(3) * (0.65 + 0.35 * light)
            } else if rim < 29.6 {
                32. + 26. * light + 14. * flute
            } else if radius < 31.2 {
                6.
            } else {
                let d = (x - 0.9).hypot(y - 3.);
                *p = ((161. * ((38. - d) / 7.).clamp(0., 1.).powi(2)) as u32) << 24;
                continue;
            };
            let r = (luma * 1.022).clamp(0., 255.) as u32;
            let g = luma.clamp(0., 255.) as u32;
            let b = (luma * 0.951 + 1.5).clamp(0., 255.) as u32;
            *p = 0xff000000 | (r << 16) | (g << 8) | b;
        }
        let image = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        Self(image)
    }
}
thread_local! {
    static KNOB: Knob = unsafe { Knob::new() };
}
const GOLD: u32 = 0xe7c68d;
unsafe fn level_dial(g: Id, x: f64, amount: u16, label: &str, adjusting: bool) {
    let value = adjusting.then(|| format!("{:.0}%", f64::from(amount) / 10.));
    dial(g, x, amount, label, value);
}

pub(super) unsafe fn dial(g: Id, x: f64, amount: u16, label: &str, value: Option<String>) {
    let zero = -0.75 * PI;
    let pos = |u: f64, r: f64| {
        let a = zero + u * 1.5 * PI;
        pt(x + a.sin() * r, DIAL_Y - a.cos() * r)
    };
    KNOB.with(|knob| {
        CGContextSaveGState(g);
        CGContextTranslateCTM(g, x, DIAL_Y);
        CGContextScaleCTM(g, 1., -1.);
        CGContextDrawImage(g, rect(-40., -40., 80., 80.), knob.0);
        CGContextRestoreGState(g);
    });
    let level = amount as f64 * 0.001;
    for i in 0..=24 {
        let u = i as f64 / 24.;
        let major = i % 4 == 0;
        let rim = if major { 41. } else { 38. };
        let color = if u <= level && amount > 0 {
            GOLD
        } else if major {
            0x97938d
        } else {
            0x575654
        };
        line(
            g,
            pos(u, 36.),
            pos(u, rim),
            if major { 1.65 } else { 1.1 },
            color,
        );
    }
    line(g, pos(level, 19.), pos(level, 29.), 4.2, 0x101011);
    line(g, pos(level, 19.4), pos(level, 28.9), 2.7, IVORY);
    if let Some(value) = value {
        text(g, x, 0., &value, 13., GOLD, UI);
    } else {
        text(g, x, 0., label, 13., WARM, UI);
    }
}

pub(super) unsafe fn segment(
    g: Id,
    x: f64,
    y: f64,
    width: f64,
    label: &str,
    selected: bool,
    modified: bool,
) {
    if selected {
        gradient(
            g,
            rect(x - width / 2., y - 15., width, 30.),
            15.,
            &[0xfbf8f1, 0xded9cd],
        );
    }
    let color = if selected { 0x151516 } else { MUTED };
    text(g, x, y, label, 13., color, UI);
    if selected && modified {
        dot(g, x + 23., y - 4., 2., 0x9e6a32);
    }
}

unsafe fn switch(g: Id, x: f64, y: f64, on: bool) {
    round(
        g,
        rect(x - 16., y - 9., 32., 18.),
        9.,
        if on { 0xb59a6a } else { 0x454546 },
    );
    dot(g, x + if on { 7. } else { -7. }, y, 7., IVORY);
}

unsafe fn input(g: Id, s: &State) {
    round(g, rect(-224.5, INPUT_Y - 18., 208., 36.), 18., 0x09090a);
    for (x, mode, label) in INPUT_SEGMENTS {
        segment(g, x, INPUT_Y, 100., label, mode == s.input, false);
    }
    let connected = s.status == USB_CONNECTED;
    let status_y = INPUT_Y + 46.;
    text(
        g,
        if connected { -114. } else { -120.5 },
        status_y,
        &s.status,
        12.,
        if connected { 0xd3d1c9 } else { MUTED },
        "HelveticaNeue",
    );
    if connected {
        dot(g, -184., status_y, 2.9, 0xa2c8a8);
    }

    line(g, pt(0., 52.), pt(0., 151.), 0.75, 0x383838);
    if s.page == Page::Organ {
        b3::parts(g, s);
        return;
    }
    let grand = s.page == Page::Grand;
    let enabled = s.panel.connected();
    let automatic = s.panel.automatic_touch(grand);
    let value = automatic.unwrap_or_else(|| f64::from(s.panel.touch(grand)));
    let x = TOUCH_CENTRE + TOUCH_STEP * value;
    let last = s.panel.controls.touch.last(grand);
    text(g, 53., 64., "Touch", 14., WARM, UI);
    if let Some((v, u)) = last {
        text(g, 175., 64., &format!("{v}  →  {u}"), 13., GOLD, UI);
    } else {
        text(
            g,
            175.,
            64.,
            if enabled { "Velocity" } else { "MIDI" },
            12.,
            MUTED,
            UI,
        );
    }
    CGContextSaveGState(g);
    if !enabled {
        CGContextSetAlpha(g, 0.4);
    } else if automatic.is_some() {
        CGContextSetAlpha(g, 0.65);
    }
    line(g, pt(33., 105.), pt(209., 105.), 4.2, 0x070707);
    line(g, pt(33., 105.), pt(209., 105.), 2., 0x494948);
    line(g, pt(TOUCH_CENTRE, 105.), pt(x, 105.), 2., 0xb69b70);
    for i in -4..=4 {
        let p = TOUCH_CENTRE + i as f64 * TOUCH_STEP;
        dot(
            g,
            p,
            105.,
            if i == 0 { 3.2 } else { 2.2 },
            if i == 0 { 0xaaa497 } else { 0x88847d },
        );
    }
    if automatic.is_none() {
        dot(g, x, 106., 9.4, 0x080807);
        gradient(
            g,
            rect(x - 8., 97., 16., 16.),
            8.,
            &[0xfffcf7, 0xdbd6c9, 0x999687],
        );
    }
    for (dx, label) in [(43., "Firm"), (TOUCH_CENTRE, "Natural"), (199., "Light")] {
        text(g, dx, 140., label, 12., MUTED, "HelveticaNeue");
    }
    CGContextRestoreGState(g);
    if automatic.is_some() {
        dot(g, x, 105., 7., 0x111110);
        dot(g, x, 105., 5., GOLD);
    }
}

unsafe fn cutaway_button(g: Id, on: bool, hot: bool) {
    let (x, y) = (XRAY_X, XRAY_Y);
    round(g, rect(x - 43., y - 18., 86., 36.), 18., 0x0b0b0b);
    let edge = match (on, hot) {
        (_, true) => 0xffe6b9,
        (true, false) => 0xc49a62,
        (false, false) => 0x4b4a48,
    };
    round(g, rect(x - 41., y - 16., 82., 32.), 16., edge);
    let surface = match (on, hot) {
        (true, false) => [0xffe4b9, 0xe4be80],
        (true, true) => [0xfff2d7, 0xf2cb90],
        (false, true) => [0x4e4236, 0x31281f],
        (false, false) => [0x333334, 0x202021],
    };
    gradient(g, rect(x - 40., y - 15., 80., 30.), 15., &surface);
    let ink = if on { 0x241e16 } else { WARM };
    text(g, x + 11., y, "X-ray", 13., ink, UI);
    // A small oscillation in the viewfinder.
    let cx = x - 19.;
    for dx in [-1., 1.] {
        for dy in [-1., 1.] {
            let corner = pt(cx + dx * 7., y + dy * 6.5);
            line(g, corner, pt(cx + dx * 4., corner.y), 1.35, ink);
            line(g, corner, pt(corner.x, y + dy * 3.5), 1.35, ink);
        }
    }
    let [r, green, b] = rgb(if on { ink } else { GOLD });
    CGContextSetRGBStrokeColor(g, r, green, b, 1.);
    CGContextMoveToPoint(g, cx - 7., y);
    CGContextAddCurveToPoint(g, cx - 2., y, cx - 3., y - 7., cx, y);
    CGContextAddCurveToPoint(g, cx + 3., y + 7., cx + 2., y, cx + 7., y);
    CGContextStrokePath(g);
}

pub(super) unsafe fn draw(g: Id, bounds: Rect, s: &State) {
    let layout = PanelLayout::new(bounds, s.page);
    let top = layout.top;
    CGContextSaveGState(g);
    CGContextTranslateCTM(g, layout.origin.x, layout.origin.y);
    CGContextScaleCTM(g, layout.scale, layout.scale);
    CGContextSetLineCap(g, 1);
    gradient(
        g,
        rect(-256., top, 512., layout.bottom - top),
        24.,
        &[0x646363, 0x424242, 0x383737],
    );
    gradient(
        g,
        rect(-255., top + 1., 510., layout.bottom - 2. - top),
        23.,
        &[0x262627, 0x19191a, 0x151516],
    );
    let detail = if s.page == Page::Organ {
        s.organ_detail
    } else {
        None
    };
    if let Some(tab) = detail {
        b3::detail(g, s, tab, layout.local(s.cursor));
    } else if matches!(s.page, Page::Rhodes | Page::Organ) {
        let organ = s.page == Page::Organ;
        let (title, size, xray, selected, modified) = if organ {
            let preset = s.panel.organ_preset;
            (
                "Hammond B3",
                18.,
                s.panel.organ_xray,
                preset,
                s.panel.controls.console.panel() != preset.organ(),
            )
        } else {
            let preset = s.panel.preset;
            (
                "Rhodes",
                21.,
                s.panel.xray(),
                preset,
                s.panel.controls.levels() != preset.levels(),
            )
        };
        text(g, -178., XRAY_Y, title, size, WARM, LOGO);
        cutaway_button(g, xray, over_xray(layout.local(s.cursor)));
        round(g, rect(-91., XRAY_Y - 18., 182., 36.), 18., 0x0b0b0b);
        for (x, name, preset) in [(-44., "Lush", Preset::Lush), (44., "Dry", Preset::Dry)] {
            segment(g, x, XRAY_Y, 88., name, preset == selected, modified);
        }
        if organ {
            b3::dials(g, s, layout.local(s.cursor));
        } else {
            let levels = s.panel.controls.levels();
            for (i, (x, name)) in DIALS.iter().enumerate() {
                level_dial(
                    g,
                    *x,
                    levels[i],
                    name,
                    matches!(s.drag,Some(Drag::Studio(j,..)) if i==j),
                );
            }
        }
    } else if s.page == Page::Grand {
        text(g, 0., top + 36., "Grand Piano", 18., WARM, UI);
        let (room, amount) = s.panel.controls.ambience();
        let width = 3. * ROOM_WIDTH + 6.;
        round(
            g,
            rect(ROOM_X - width / 2., DIAL_Y - 18., width, 36.),
            18.,
            0x0b0b0b,
        );
        for (x, choice, label) in ROOMS {
            segment(g, x, DIAL_Y, ROOM_WIDTH, label, room == choice, false);
        }
        text(g, ROOM_X, 0., "Room", 13., WARM, UI);
        level_dial(
            g,
            AMBIENCE_X,
            amount,
            "Ambience",
            matches!(s.drag, Some(Drag::Ambience(..))),
        );
    } else {
        text(g, 0., top + 36., "Input", 16., WARM, UI);
    }
    if s.page.playable() && detail.is_none() {
        line(g, pt(-223., 23.), pt(223., 23.), 0.75, 0x393939);
    }
    let cy = top + 36.;
    dot(g, 221., cy, 12., 0x383839);
    line(g, pt(217., cy - 4.), pt(225., cy + 4.), 1.35, 0xc3c1bc);
    line(g, pt(217., cy + 4.), pt(225., cy - 4.), 1.35, 0xc3c1bc);
    if detail.is_none() {
        input(g, s);
    }
    if s.page == Page::Rhodes {
        line(g, pt(-223., 170.), pt(223., 170.), 0.75, 0x393939);
        text(g, -25., FEEL_Y, "Automatically Adjust Feel", 13., WARM, UI);
        switch(g, FEEL_SWITCH_X, FEEL_Y, s.panel.replicating());
    }
    if let Some(message) = s.panel.warning.filter(|_| detail.is_none()) {
        text(g, 0., 162., message, 11., 0xf4ad88, UI);
    }
    CGContextRestoreGState(g);
}
