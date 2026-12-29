use super::*;
mod b3;
mod panel;
pub(super) use b3::draw_organ;
mod xray;
pub(super) use xray::Cutaway;
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub(super) fn CGContextSetAlpha(g: Id, a: f64);
    fn CGContextBeginTransparencyLayer(g: Id, aux: Id);
    fn CGContextEndTransparencyLayer(g: Id);
    fn CGContextSetRGBStrokeColor(g: Id, r: f64, green: f64, b: f64, a: f64);
    fn CGContextSetLineWidth(g: Id, width: f64);
    fn CGContextSetLineCap(g: Id, cap: i32);
    fn CGContextMoveToPoint(g: Id, x: f64, y: f64);
    fn CGContextAddLineToPoint(g: Id, x: f64, y: f64);
    fn CGContextStrokePath(g: Id);
    fn CGContextAddCurveToPoint(g: Id, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    fn CGContextAddQuadCurveToPoint(g: Id, x1: f64, y1: f64, x: f64, y: f64);
    fn CGContextStrokeEllipseInRect(g: Id, r: Rect);
    fn CGContextDrawRadialGradient(
        g: Id,
        grad: Id,
        centre: Point,
        inner: f64,
        end: Point,
        outer: f64,
        opts: u32,
    );
    fn CGContextSetRGBFillColor(g: Id, r: f64, b: f64, c: f64, a: f64);
    fn CGContextFillRect(g: Id, r: Rect);
    fn CGContextFillEllipseInRect(g: Id, r: Rect);
    fn CGContextSaveGState(g: Id);
    fn CGContextRestoreGState(g: Id);
    pub(super) fn CGContextScaleCTM(g: Id, x: f64, y: f64);
    pub(super) fn CGContextTranslateCTM(g: Id, x: f64, y: f64);
    fn CGContextClipToRect(g: Id, r: Rect);
    fn CGContextAddPath(g: Id, p: Id);
    fn CGContextClip(g: Id);
    fn CGPathCreateWithRoundedRect(r: Rect, rx: f64, ry: f64, t: Id) -> Id;
    fn CGPathRelease(p: Id);
    fn CGColorSpaceCreateDeviceRGB() -> Id;
    fn CGColorSpaceRelease(s: Id);
    fn CGGradientCreateWithColorComponents(
        space: Id,
        c: *const f64,
        loc: *const f64,
        n: usize,
    ) -> Id;
    fn CGGradientRelease(gr: Id);
    fn CGContextDrawLinearGradient(g: Id, grad: Id, start: Point, end: Point, opts: u32);
}
fn rgb(c: u32) -> [f64; 3] {
    [
        (c >> 16) as f64 / 255.,
        ((c >> 8) & 255) as f64 / 255.,
        (c & 255) as f64 / 255.,
    ]
}
unsafe fn ink(g: Id, c: u32, a: f64) {
    let [r, b, d] = rgb(c);
    CGContextSetRGBFillColor(g, r, b, d, a);
}
pub(super) unsafe fn fill(g: Id, r: Rect, c: u32) {
    ink(g, c, 1.);
    CGContextFillRect(g, r);
}
unsafe fn dot(g: Id, x: f64, y: f64, r: f64, c: u32) {
    ink(g, c, 1.);
    CGContextFillEllipseInRect(g, rect(x - r, y - r, r * 2., r * 2.));
}
unsafe fn clip(g: Id, r: Rect, round: f64) {
    if round == 0. {
        CGContextClipToRect(g, r);
    } else {
        let path = CGPathCreateWithRoundedRect(r, round, round, null_mut());
        CGContextAddPath(g, path);
        CGContextClip(g);
        CGPathRelease(path);
    }
}
unsafe fn gradient(g: Id, r: Rect, radius: f64, colors: &[u32]) {
    let mut components = [0.; 48];
    for (i, &c) in colors.iter().enumerate() {
        let [a, b, d] = rgb(c);
        components[i * 4..i * 4 + 4].copy_from_slice(&[a, b, d, 1.]);
    }
    let space = CGColorSpaceCreateDeviceRGB();
    let gr = CGGradientCreateWithColorComponents(space, components.as_ptr(), null(), colors.len());
    CGContextSaveGState(g);
    clip(g, r, radius);
    CGContextDrawLinearGradient(g, gr, r.p, pt(r.p.x, r.p.y + r.s.h), 3);
    CGContextRestoreGState(g);
    CGGradientRelease(gr);
    CGColorSpaceRelease(space);
}
unsafe fn text(g: Id, x: f64, y: f64, s: &str, size: f64, color: u32, font: &str) {
    let string = ns(s);
    let mut f = obj!(class!("NSFont"),"fontWithName:size:",Id=>ns(font),f64=>size);
    if f.is_null() {
        f = obj!(class!("NSFont"),"systemFontOfSize:",f64=>size);
    }
    let [r, b, d] = rgb(color);
    let col =
        obj!(class!("NSColor"),"colorWithSRGBRed:green:blue:alpha:",f64=>r,f64=>b,f64=>d,f64=>1.);
    let attrs = obj!(class!("NSMutableDictionary"), "dictionary");
    send!(attrs,"setObject:forKey:",Id=>col,Id=>NSForegroundColorAttributeName);
    send!(attrs,"setObject:forKey:",Id=>f,Id=>NSFontAttributeName);
    let dim = msg!(Size,string,"sizeWithAttributes:",Id=>attrs);
    CGContextSaveGState(g);
    send!(string,"drawAtPoint:withAttributes:",Point=>pt(x-dim.w*0.5,y-dim.h*0.5),Id=>attrs);
    CGContextRestoreGState(g);
}
const UI: &str = "HelveticaNeue-Medium";
const LOGO: &str = "HelveticaNeue-BoldItalic";
const IVORY: u32 = 0xf1eee4;

const CHROME: &[u32] = &[
    0x54504e, 0xe9e6db, 0xffffff, 0x7c7874, 0x272625, 0x77716d, 0x161513,
];
unsafe fn grain(g: Id, r: Rect, count: usize) {
    let mut h = 77u32;
    for _ in 0..count {
        h = h.wrapping_mul(1664525).wrapping_add(1013904223);
        let x = r.p.x + ((h ^ (h >> 15)) & 65535) as f64 / 65536. * r.s.w;
        let y = r.p.y + (h >> 16) as f64 / 65536. * r.s.h;
        ink(
            g,
            if (h.wrapping_mul(0x958127a3)) & 0x80000000 != 0 {
                0xffffff
            } else {
                0
            },
            if h & 0x80000 != 0 { 0.055 } else { 0.13 },
        );
        CGContextFillRect(g, rect(x, y, 1.4, 0.72));
    }
}
unsafe fn round(g: Id, r: Rect, radius: f64, colour: u32) {
    CGContextSaveGState(g);
    clip(g, r, radius);
    fill(g, r, colour);
    CGContextRestoreGState(g);
}
const WARM: u32 = 0xeee9de;
const MUTED: u32 = 0xa8a7a3;
const SERIF: &str = "Baskerville";
unsafe fn signature(g: Id, x: f64, y: f64) {
    text(
        g,
        x,
        y,
        "A C C U R A T E    S A L A M A N D E R",
        10.,
        0xc4aa7f,
        UI,
    );
    text(
        g,
        x,
        y + 24.,
        "Chisato Yamauchi   ·   Original recordings by Alexander Holm",
        12.,
        MUTED,
        "HelveticaNeue",
    );
}
pub(super) unsafe fn overlay(g: Id, b: Rect, s: &State) {
    let x = b.s.w / 2.;
    let y = b.s.h / 2.;
    if s.page == Page::Library {
        let base = y - 76.;
        text(g, x, base, "Grand Piano", 52., WARM, SERIF);
        signature(g, x, base + 54.);
        if let Some((msg, f)) = s.progress {
            text(
                g,
                x,
                y + 44.,
                &format!("{msg}    {:.0}%", f * 100.),
                14.,
                WARM,
                UI,
            );
            round(g, rect(x - 123., y + 70., 246., 3.), 1.5, 0x242426);
            round(
                g,
                rect(x - 123., y + 70., (246. * f).max(3.), 3.),
                1.5,
                0xe6d0ac,
            );
        } else {
            let hot = (s.cursor.x - x).abs() < 125. && (31. ..81.).contains(&(s.cursor.y - y));
            round(
                g,
                rect(x - 125., y + 31., 250., 49.),
                24.5,
                if hot { 0xffffff } else { WARM },
            );
            let title = if s.error.is_some() {
                "Retry download"
            } else {
                "Download sounds"
            };
            text(g, x, y + 55., title, 15., 0x171718, UI);
            text(
                g,
                x,
                y + 104.,
                s.error
                    .as_deref()
                    .unwrap_or("790 MB    ·    One-time download"),
                12.,
                if s.error.is_some() { 0xf6b99a } else { MUTED },
                UI,
            );
        }
    }
    if s.settings {
        ink(g, 0, 0.54);
        CGContextFillRect(g, b);
        if s.page == Page::Organ {
            b3::settings(g, b, s)
        } else {
            panel::draw(g, b, s)
        }
        return;
    }
    let alpha = s.alpha;
    if alpha <= 0. {
        return;
    }
    CGContextSaveGState(g);
    CGContextSetAlpha(g, alpha);
    CGContextBeginTransparencyLayer(g, null_mut());
    let t = 35. - 6. * (1. - alpha);
    round(
        g,
        rect(x - SELECTOR_EDGE, t - 20., SELECTOR_EDGE * 2., 40.),
        20.,
        0x39393a,
    );
    round(
        g,
        rect(
            x - SELECTOR_EDGE + 1.,
            t - 19.,
            SELECTOR_EDGE * 2. - 2.,
            38.,
        ),
        19.,
        0x111113,
    );
    for (dx, w, name, page) in BUTTONS {
        let on = s.page == page || (page == Page::Grand && s.page == Page::Library);
        let hot = (s.cursor.x - x - dx).abs() < w / 2. && (s.cursor.y - t).abs() < 20.;
        if on || hot {
            round(
                g,
                rect(x + dx - w / 2., t - 15., w, 30.),
                15.,
                if on { WARM } else { 0x2c2c2e },
            );
        }
        text(
            g,
            x + dx,
            t,
            name,
            13.,
            if on {
                0x161616
            } else if hot {
                WARM
            } else {
                0xbcbab5
            },
            UI,
        );
    }
    if s.page == Page::Grand {
        text(
            g,
            x,
            b.s.h - 23.,
            "Accurate Salamander    ·    Chisato Yamauchi   /   Alexander Holm",
            11.,
            MUTED,
            "HelveticaNeue",
        );
    }
    fill(g, rect(x + SETTINGS_X, t - 7., 1., 14.), 0x373739);
    // Three miniature faders open the routing sheet.
    for (i, pos) in [-3., 3., -1.].into_iter().enumerate() {
        let cy = t - 5. + i as f64 * 5.;
        fill(g, rect(x + SETTINGS_X + 14., cy - 0.5, 15., 1.), MUTED);
        dot(g, x + SETTINGS_X + 21.5 + pos, cy, 1.7, WARM);
    }
    CGContextEndTransparencyLayer(g);
    CGContextRestoreGState(g);
}
pub(super) unsafe fn snapshot(view: Id, arg: &str) {
    let icon = arg == "--icon";
    let (w, h) = if icon {
        (1024isize, 1024isize)
    } else {
        (2240, 1400)
    };
    let image = obj!(obj!(class!("NSBitmapImageRep"),"alloc"),"initWithBitmapDataPlanes:pixelsWide:pixelsHigh:bitsPerSample:samplesPerPixel:hasAlpha:isPlanar:colorSpaceName:bytesPerRow:bitsPerPixel:",Id=>null_mut(),isize=>w,isize=>h,isize=>8,isize=>4,bool=>true,bool=>false,Id=>ns("NSDeviceRGBColorSpace"),isize=>0,isize=>0);
    assert!(!image.is_null());
    let gc = obj!(class!("NSGraphicsContext"),"graphicsContextWithBitmapImageRep:",Id=>image);
    let g = obj!(gc, "CGContext");
    let flipped =
        obj!(class!("NSGraphicsContext"),"graphicsContextWithCGContext:flipped:",Id=>g,bool=>true);
    send!(class!("NSGraphicsContext"),"setCurrentContext:",Id=>flipped);
    CGContextTranslateCTM(g, 0., h as f64);
    CGContextScaleCTM(g, 1., -1.);
    if icon {
        gradient(
            g,
            rect(100., 100., 824., 824.),
            184.,
            &[0x575552, 0x191816, 0x252421],
        );
        gradient(
            g,
            rect(111., 111., 802., 802.),
            175.,
            &[0x343330, 0x161514, 0x242322],
        );
        grain(g, rect(170., 170., 684., 660.), 80000);
        gradient(g, rect(111., 602., 802., 34.), 0., CHROME);
        text(g, 500., 358., "R", 410., IVORY, LOGO);
        for x in 0..7 {
            gradient(
                g,
                rect(173. + x as f64 * 98., 648., 92., 171.),
                9.,
                &[0xb5ac9c, 0xeae2d3, 0xf8f2df],
            );
        }
        for x in [1, 2, 4, 5, 6] {
            gradient(
                g,
                rect(239. + (x - 1) as f64 * 98., 648., 58., 106.),
                6.,
                &[0x191716, 0x423f3a, 0x0b0b0b],
            );
        }
    } else {
        CGContextScaleCTM(g, 2., 2.);
        STATE.with_borrow_mut(|s| {
            s.settings = arg.starts_with("--settings")
                || matches!(arg, "--grand-settings" | "--organ-settings");
            if s.settings {
                s.usb = matches!(arg, "--settings-usb" | "--grand-settings");
                s.input = if s.usb { Input::Midi } else { Input::Keyboard };
                s.status = s.connected_status().into();
                if s.usb {
                    s.panel.connect(Some((1, 3)));
                    s.panel
                        .controls
                        .touch
                        .map(Event::Note(60, 92. / 127., 0.), s.page == Page::Grand);
                }
            }
        });
        draw(view, null_mut(), rect(0., 0., W, H));
    }
    let data = obj!(image,"representationUsingType:properties:",usize=>4,Id=>obj!(class!("NSDictionary"),"dictionary"));
    assert!(
        msg!(bool,data,"writeToFile:atomically:",Id=>ns(&format!("target/{}.png",&arg[2..])),bool=>true)
    );
    send!(class!("NSGraphicsContext"),"setCurrentContext:",Id=>null_mut());
}
