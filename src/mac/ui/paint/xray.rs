// Anatomy labels stay put. Only the ends of the leaders follow the action.
use super::*;

const BRASS: u32 = 0xe8c38c;

pub(super) unsafe fn pen(g: Id, width: f64, colour: u32, alpha: f64) {
    let [r, j, b] = rgb(colour);
    CGContextSetRGBStrokeColor(g, r, j, b, alpha);
    CGContextSetLineWidth(g, width);
    CGContextSetLineCap(g, 1);
}

// Round a short section on each side of a bend. Clamp both tangents so
// the moving elbow can't fold back on itself as it passes under a label.
pub(super) unsafe fn leader(g: Id, scale: f64, path: &[Point]) {
    let first = path[0];
    pen(g, (scale * 0.85).max(0.65), BRASS, 0.78);
    CGContextMoveToPoint(g, first.x, first.y);
    for section in path.windows(3) {
        let corner = section[1];
        let towards = |q: Point| {
            let (x, y) = (q.x - corner.x, q.y - corner.y);
            let t = (scale * 8. / x.hypot(y)).min(0.46);
            pt(corner.x + x * t, corner.y + y * t)
        };
        let a = towards(section[0]);
        let b = towards(section[2]);
        CGContextAddLineToPoint(g, a.x, a.y);
        CGContextAddQuadCurveToPoint(g, corner.x, corner.y, b.x, b.y);
    }
    let p = path[path.len() - 1];
    CGContextAddLineToPoint(g, p.x, p.y);
    CGContextStrokePath(g);
}

pub(super) unsafe fn glow(g: Id, centre: Point, radius: f64, color: u32, power: f64) {
    if power < 0.01 {
        return;
    }
    let [r, green, b] = rgb(color);
    let stops = [
        r,
        green,
        b,
        power,
        r,
        green,
        b,
        power * 0.35,
        r,
        green,
        b,
        0.,
    ];
    let space = CGColorSpaceCreateDeviceRGB();
    let gradient =
        CGGradientCreateWithColorComponents(space, stops.as_ptr(), [0., 0.38, 1.].as_ptr(), 3);
    CGContextDrawRadialGradient(g, gradient, centre, 0., centre, radius, 0);
    CGGradientRelease(gradient);
    CGColorSpaceRelease(space);
}

pub(super) unsafe fn mark(g: Id, p: Point, scale: f64) {
    let r = 3.7 * scale.max(0.66);
    ink(g, 0x191009, 0.91);
    CGContextFillEllipseInRect(g, rect(p.x - r, p.y - r, r * 2., r * 2.));
    pen(g, (scale * 0.94).max(0.65), BRASS, 0.94);
    CGContextStrokeEllipseInRect(g, rect(p.x - r, p.y - r, r * 2., r * 2.));
    dot(g, p.x, p.y, r * 0.45, 0xffeac2);
}

pub(in crate::mac::ui) struct Cutaway {
    pub key: Point,
    pub hammer: Point,
    pub tine: Point,
    pub pickup: Point,
    pub felt: Point,
    pub bar: Point,
    pub contact: Point,
    pub tip: Point,
    pub pole: Point,
    pub traces: [[Point; 4]; 3],
    pub pin: Point,
    pub note: u8,
    pub wrapped: bool,
    pub sustained: bool,
    pub open: bool,
    pub lights: [f64; 2],
    pub energy: f64,
    pub strike: f64,
    pub ring: f64,
}

impl Cutaway {
    // A brief reflection at impact, then a pair of field lines following
    // the changing air gap. The magnet stays fixed as the tine swings.
    unsafe fn motion(&self, g: Id, scale: f64) {
        glow(g, self.contact, 23. * scale, 0xffb25a, 0.74 * self.strike);
        if self.ring < 0.02 {
            return;
        }
        let pole = self.pole;
        let tip = self.tip;
        let gap = pt((pole.x + tip.x) * 0.5, (pole.y + tip.y) * 0.5);
        for (mut path, weight) in self.traces.into_iter().zip([0.64, 0.40, 0.21]) {
            let separation = (tip.y - path[3].y).abs() / scale;
            if separation < 2.8 {
                continue;
            }
            // Trim the curve where it emerges from behind the steel.
            let t = (2.65 / separation).sqrt();
            for i in (0..3).rev() {
                for j in 0..=i {
                    path[j].x += (path[j + 1].x - path[j].x) * t;
                    path[j].y += (path[j + 1].y - path[j].y) * t;
                }
            }
            let [a, b, c, d] = path;
            let alpha = weight * self.ring * (separation / 6.).min(1.);
            pen(g, (1.3 * scale).max(0.65), 0x9fdefa, alpha);
            CGContextMoveToPoint(g, a.x, a.y);
            CGContextAddCurveToPoint(g, b.x, b.y, c.x, c.y, d.x, d.y);
            CGContextStrokePath(g);
        }
        glow(g, gap, 31. * scale, 0x91dfff, 0.41 * self.ring);
        let level = self.ring.sqrt();
        for dir in [-1., 1.] {
            for (d, a) in [(0., 0.86), (7., 0.45), (14., 0.19)] {
                let rise = dir * (11. + d) * scale;
                let offset = d * scale;
                let start = pt(pole.x + 5. * scale + offset, pole.y + dir * 7.3 * scale);
                let end = pt(tip.x - 2. * scale - offset, tip.y + dir * 3.2 * scale);
                pen(g, (0.93 * scale).max(0.65), 0xb6e7f7, a * level);
                CGContextMoveToPoint(g, start.x, start.y);
                CGContextAddCurveToPoint(
                    g,
                    start.x - 2. * scale,
                    start.y + rise,
                    end.x + 2. * scale,
                    end.y + rise,
                    end.x,
                    end.y,
                );
                CGContextStrokePath(g);
            }
        }
    }
    pub(in crate::mac::ui) unsafe fn draw(&self, g: Id, r: Rect, image: Rect) {
        CGContextSaveGState(g);
        let scale = r.s.w / W;
        let at = |x, y| pt(r.p.x + x * scale, r.p.y + y * scale);
        self.motion(g, scale);
        let Self {
            hammer,
            tine,
            pickup,
            felt,
            bar,
            pin,
            note,
            energy,
            ..
        } = *self;
        let damper = if self.sustained {
            "The pedal holds it clear."
        } else if self.open {
            "Felt drops clear of the tine."
        } else {
            "Felt stills the tine."
        };
        let font = (scale * 13.5).clamp(10., 24.);
        let title = (scale * 21.).clamp(13., 36.);
        let mini = scale < 0.6;
        // Allow the upper labels to extend into the letterbox margins when
        // the 348-point instrument selector needs the space above the action.
        let compact = at(0., 81.).y - title * 0.55 < 60.;
        let top = if compact { 272. / scale } else { 190. };
        let side = 428_f64.max(260. / scale);
        let upper = if compact { 66. } else { 80. };
        let description = |x, y, name, caption| {
            let p = at(x, y);
            text(g, p.x, p.y, name, title, WARM, SERIF);
            text(
                g,
                p.x,
                p.y + font * 1.6,
                caption,
                font,
                0xc1bdb5,
                "HelveticaNeue",
            );
            pt(p.x, p.y + font * 2.92)
        };
        let (part, caption) = if note < LOW + 7 {
            ("Tine block", "Clamps the long bass tine.")
        } else if mini {
            ("Tine & tone bar", "The bar helps the tine ring.")
        } else {
            ("Tone bar", "Helps the tine ring longer.")
        };
        let a = description(560. - top, upper, part, caption);
        let b = description(
            560. + top,
            upper,
            "Magnetic pickup",
            "The coil turns motion into voltage.",
        );
        for (start, part) in [(a, bar), (b, pickup)] {
            let start = pt(
                start.x + (part.x - start.x).clamp(-46. * scale, 46. * scale),
                start.y.max(58.),
            );
            leader(g, scale, &[start, pt(part.x, start.y), part]);
            mark(g, part, scale);
        }
        let edge = 181.;
        let impact = if self.wrapped {
            "A wrapped tip strikes the tine."
        } else {
            "Strikes the tine from below."
        };
        let left = description(560. - side, edge, "Hammer", impact);
        let right = description(560. + side, edge, "Damper", damper);
        let y = at(0., 288.).y;
        leader(
            g,
            scale,
            &[
                left,
                pt(
                    hammer.x - 158. * scale,
                    at(0., if mini { 229. } else { 221. }).y,
                ),
                hammer,
            ],
        );
        leader(
            g,
            scale,
            &[
                right,
                pt(pickup.x + 103. * scale, right.y),
                pt(pickup.x + 60. * scale, y),
                pt(felt.x + 49. * scale, y),
                felt,
            ],
        );
        mark(g, hammer, scale);
        mark(g, felt, scale);
        if !mini {
            let key = description(560. - side, 266., "Key pedestal", "Pushes the hammer up.");
            leader(
                g,
                scale,
                &[key, pt(self.key.x - 56. * scale, key.y), self.key],
            );
            mark(g, self.key, scale);

            // Match the two light sources on the harp.
            for (y, label, colour, level) in [
                (263., "Key down", 0xffc377, self.lights[0]),
                (286., "Pedal only", 0x91dfff, self.lights[1]),
            ] {
                let p = at(560. + side - 40., y);
                glow(g, p, 14. * scale, colour, 0.59 * level);
                let radius = 3.6 * scale;
                ink(g, colour, 0.5 + 0.5 * level);
                CGContextFillEllipseInRect(
                    g,
                    rect(p.x - radius, p.y - radius, 2. * radius, 2. * radius),
                );
                text(
                    g,
                    right.x + 9. * scale,
                    p.y,
                    label,
                    font,
                    0xc1bdb5,
                    "HelveticaNeue",
                );
            }
        }

        let name = [
            "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
        ][(note % 12) as usize];
        let hz = 440. * 2_f64.powf((note as f64 - 69.) / 12.);
        let mut readout = at(560., 296.);
        if mini {
            readout.y = y + 0.82 * font;
        }
        leader(g, scale, &[at(560., if mini { 271. } else { 255. }), tine]);
        mark(g, tine, scale);
        if !mini {
            let steel = at(560., 272.);
            text(g, steel.x, steel.y, "Steel tine", title, WARM, SERIF);
        }
        text(
            g,
            readout.x,
            readout.y,
            &format!("{name}{}   ·   {hz:.1} Hz", note / 12 - 1),
            font,
            BRASS,
            UI,
        );
        // A leap can outrun the pan. Point towards the incoming key
        // until its pickup is visible, then land on the actual part.
        let root = pt(readout.x, readout.y + font * 0.91);
        let inset = 12. * scale;
        let edge = pt(
            pin.x
                .clamp(image.p.x + inset, image.p.x + image.s.w - inset),
            pin.y,
        );
        leader(g, scale, &[root, pt(root.x, root.y + 8. * scale), edge]);
        let halo = if self.sustained { 0x91dfff } else { 0xff9630 };
        glow(g, edge, 29. * scale, halo, 0.6 * energy);
        if edge.x == pin.x {
            mark(g, pin, scale * 1.4);
        } else {
            let x = edge.x - 7. * scale * (pin.x - edge.x).signum();
            pen(g, 2.1 * scale, BRASS, 1.);
            CGContextMoveToPoint(g, x, edge.y - 6. * scale);
            CGContextAddLineToPoint(g, edge.x, edge.y);
            CGContextAddLineToPoint(g, x, edge.y + 6. * scale);
            CGContextStrokePath(g);
        }
        CGContextRestoreGState(g);
    }
}
