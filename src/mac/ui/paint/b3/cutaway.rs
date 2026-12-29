//! A section through the signal path. Keep captions stationary and project
//! the endpoints from the same posed joints as the instrument.
use super::super::xray::{glow, leader, mark, pen};
use super::*;

unsafe fn caption(g: Id, x: f64, status: &str, explanation: &str, color: u32) {
    text(g, x, 202., status, 14., color, UI);
    text(g, x, 220., explanation, 13., MUTED, UI);
}

unsafe fn trace(g: Id, origin: Point, width: f64, samples: &[f32; 32], mix: bool, color: u32) {
    let Point { x, y } = origin;
    pen(g, 0.65, 0xb5a48c, 0.29);
    CGContextMoveToPoint(g, x, y);
    CGContextAddLineToPoint(g, x + width, y);
    CGContextStrokePath(g);
    let at = |i: usize| {
        let s = f64::from(samples[i]);
        y - if mix {
            (s * 0.27).tanh() * 25.
        } else {
            s * 14.
        }
    };
    let step = width / 31.;
    pen(g, 1.45, color, 1.);
    CGContextMoveToPoint(g, x, at(0));
    for i in 0..31 {
        let a = x + i as f64 * step;
        let b = a + step;
        let left = (at(i + 1) - at(i.saturating_sub(1))) / 6.;
        let right = (at((i + 2).min(31)) - at(i)) / 6.;
        CGContextAddCurveToPoint(
            g,
            a + step / 3.,
            at(i) + left,
            b - step / 3.,
            at(i + 1) - right,
            b,
            at(i + 1),
        );
    }
    CGContextStrokePath(g);
}

fn path_color(m: &Motion, active: bool) -> u32 {
    match (active, m.last.0) {
        (true, 1) => ICE,
        (true, _) => GOLD,
        (false, 1) => 0x537784,
        (false, _) => 0x85735b,
    }
}

unsafe fn wheel_detail(g: Id, rig: &stage::ConsoleRig, m: &Motion, n: u8, active: bool) {
    let (teeth, rim, pole) = rig.air_gap();
    let gap = pt((rim.x + pole.x) * 0.5, (rim.y + pole.y) * 0.5);
    let energy = f64::from(m.speed) * if active { 1. } else { 0.42 };
    glow(g, gap, 19., ICE, 0.52 * energy);
    for sign in [-1., 1.] {
        for (k, alpha) in [0.94, 0.60, 0.28].into_iter().enumerate() {
            let rise = sign * (7. + 6. * k as f64);
            let extra = k as f64 * 2.;
            pen(g, 0.93, 0xa0e5ff, alpha * energy);
            CGContextMoveToPoint(g, pole.x + extra, pole.y + sign * 3.);
            CGContextAddCurveToPoint(
                g,
                pole.x + extra + 2.,
                pole.y + rise,
                rim.x - extra - 3.,
                rim.y + rise,
                rim.x - extra,
                rim.y + sign * 2.,
            );
            CGContextStrokePath(g);
        }
    }
    let source = wheel(m.last.0, n, 2);
    let hz = frequency(source) * m.speed;
    let color = path_color(m, true);
    let status = format!("{teeth} teeth   ·   8′  {hz:.1} Hz");
    if rig.columns() {
        text(g, 151., 351., &status, 15., color, UI);
        trace(
            g,
            pt(218., 294.),
            73.,
            &m.traces[0],
            false,
            path_color(m, active),
        );
    } else {
        caption(
            g,
            157.,
            &status,
            if source >= WHEELS {
                "A divider lowers the pitch one octave."
            } else {
                "Each passing tooth induces one cycle."
            },
            color,
        );
        trace(
            g,
            pt(266., 141.),
            108.,
            &m.traces[0],
            false,
            path_color(m, active),
        );
    }
}

unsafe fn mixer(g: Id, p: Panel, m: &Motion, active: bool, narrow: bool) {
    let manual = m.last.0;
    let bars = p.bars(manual);
    let color = path_color(m, true);
    let pedal = manual == 2;
    let perc = manual == 0 && p.percussion();
    let (center, top, step) = if narrow {
        (151., 429., 28.)
    } else {
        (552., 103., 33.)
    };
    for (i, level) in bars.into_iter().enumerate() {
        if pedal && i != 0 && i != 2 {
            continue;
        }
        let x = center
            + if pedal {
                44. * (i as f64 - 1.)
            } else {
                step * (i as f64 - 4.)
            };
        let width = if pedal { 42. } else { 18. };
        round(g, centered(x, top + 31., width, 62.), 2., 0x201e1c);
        if level > 0 {
            let h = f64::from(level) * 7.75;
            let palette = match (manual, active) {
                (1, true) => [0xc2f2ff, 0x5fa3bd, 0x2a5568],
                (1, false) => [0x638a9a, 0x3d5860, 0x243e4b],
                (_, true) => [0xffe1a6, 0xd59c56, 0x8f5526],
                _ => [0x957754, 0x7a5736, 0x523720],
            };
            gradient(
                g,
                rect(x - width * 0.5, top + 62. - h, width, h),
                1.8,
                &palette,
            );
        }
        for k in 1..8 {
            fill(
                g,
                rect(x - width * 0.5, top + 62. - 7.75 * k as f64, width, 1.1),
                0x0d0c0a,
            )
        }
        text(
            g,
            x,
            top + 76.,
            FEET[i],
            if narrow { 13.5 } else { 12. },
            if i == 2 { WARM } else { MUTED },
            UI,
        );
        if perc && i == 3 + p[THIRD] as usize {
            let a = if active { f64::from(m.percussion) } else { 0. };
            let hit = pt(x, top + 54. - a * 45.);
            glow(g, hit, 17., GOLD, 0.68 * a);
            dot(
                g,
                x,
                hit.y,
                2. + a * 1.6,
                if a > 0.02 { IVORY } else { 0xa48c67 },
            );
        }
    }
    let registration = if pedal {
        format!("Pedals   ·   {}  {}", bars[0], bars[2])
    } else {
        let bank = PRESETS[p[UPPER + manual] as usize];
        let digits = bars
            .map(|x| char::from(b'0' + x))
            .into_iter()
            .collect::<String>();
        format!("{} {bank}   ·   {digits}", ["Swell", "Great"][manual])
    };
    if narrow {
        text(g, 151., 536., &registration, 16., color, UI);
        trace(
            g,
            pt(823., 294.),
            57.,
            &m.traces[1],
            true,
            path_color(m, active),
        );
        return;
    }
    let voice;
    caption(
        g,
        552.,
        &registration,
        if pedal {
            "The pedals mix two bass registers."
        } else if perc {
            "The first key adds a percussion tone."
        } else if p[UPPER + manual] == 0 {
            "C cancels this manual."
        } else if let Some(name) = p.fixed_voice(manual) {
            voice = format!("Preset board   ·   {name}");
            &voice
        } else {
            "Each drawbar sets one pitch in the mix."
        },
        color,
    );
    trace(
        g,
        pt(729., 141.),
        104.,
        &m.traces[1],
        true,
        path_color(m, active),
    );
}

unsafe fn scanner(g: Id, rig: &stage::ConsoleRig, p: Panel, m: &Motion, active: bool) {
    let manual = m.last.0;
    let enabled = p[if manual == 0 { SWELL_VIB } else { GREAT_VIB }] != 0;
    let mode = p[SCANNER] as usize;
    let color = if enabled { ICE } else { MUTED };
    if enabled && m.speed > 0. {
        let mut prev = rig.scanner_tip(0.);
        let strength = if active { 1. } else { 0.43 };
        glow(g, prev, 16., ICE, strength * 0.77);
        dot(g, prev.x, prev.y, 2.8, 0xd6f8ff);
        for i in 1..=12 {
            let a = i as f32 / 12.;
            let next = rig.scanner_tip(a * 0.22 * m.speed);
            pen(
                g,
                3.6 - 2.1 * f64::from(a),
                ICE,
                strength * (1. - f64::from(a)),
            );
            CGContextMoveToPoint(g, prev.x, prev.y);
            CGContextAddLineToPoint(g, next.x, next.y);
            CGContextStrokePath(g);
            prev = next;
        }
    }
    let (x, y) = if rig.columns() {
        (1041., 286.)
    } else {
        (1018., 134.)
    };
    text(
        g,
        x,
        y,
        if enabled { MODES[mode] } else { "Bypass" },
        18.,
        color,
        UI,
    );
    text(
        g,
        x,
        y + 23.,
        &format!("{:.1} Hz", m.speed * SCANNER_HZ),
        13.,
        WARM,
        UI,
    );
    let (title, detail) = if !enabled {
        ("Direct signal", "This part skips the moving plates.")
    } else if mode >= 3 {
        ("Chorus", "The scanner blends dry and shifted tones.")
    } else {
        ("Vibrato", "Moving plates vary the delay and pitch.")
    };
    if rig.columns() {
        text(g, 962., 351., title, 16., color, UI);
    } else {
        caption(g, 954., title, detail, color);
    }
}

// The marker at the spindle stays still at tremolo speed. The moving tip
// fades as it turns away, leaving a short trail in its direction of travel.
unsafe fn rotor(g: Id, rig: &stage::ConsoleRig, i: usize, speed: f32, active: bool) {
    let (port, facing) = rig.speaker(i, 0.);
    let color = if i == 0 { GOLD } else { ICE };
    let mut last = port;
    for j in 1..=16 {
        let t = j as f32 / 16.;
        let (next, front) = rig.speaker(i, t * (0.18 + 0.00049 * speed));
        let strength = (0.55 + 0.58 * front).clamp(0.09, 1.) * (1. - f64::from(t));
        pen(g, 2.6 - 1.8 * f64::from(t), color, strength);
        CGContextMoveToPoint(g, last.x, last.y);
        CGContextAddLineToPoint(g, next.x, next.y);
        CGContextStrokePath(g);
        last = next;
    }
    if active {
        glow(g, port, 24., color, (0.38 + 0.36 * facing).max(0.));
    }
    if facing > 0. {
        dot(g, port.x, port.y, 1.8 + facing, color);
    }
}

unsafe fn cabinet(g: Id, rig: &stage::ConsoleRig, p: Panel, m: &Motion, active: bool) {
    let direct = p[DIRECT] != 0;
    if !direct {
        for (i, (_, speed)) in m.rotors.into_iter().enumerate() {
            rotor(g, rig, i, speed, active);
        }
    }
    let narrow = rig.columns();
    for (i, title) in ["Treble horn", "Crossover", "Bass rotor"]
        .into_iter()
        .enumerate()
    {
        let (x, y, bend) = if narrow {
            (974., 390. + 66. * i as f64, 805. - 14. * i as f64)
        } else {
            (1019., 303. + 105. * i as f64, 912.)
        };
        let at = rig.cabinet_anchor(i);
        let label = match i {
            1 if direct => "Direct output".into(),
            1 => "800 Hz".into(),
            _ => format!("{:.0} rpm", m.rotors[i / 2].1),
        };
        let detail = if direct {
            "Bypassed"
        } else {
            [
                "One bell carries treble.",
                "Splits highs and lows.",
                "Redirects low tones.",
            ][i]
        };
        let base = y + if narrow { 26. } else { 42. };
        leader(
            g,
            1.,
            &[pt(x - 20., base), pt(bend + 35., base), pt(bend, at.y), at],
        );
        mark(g, at, 1.);
        text(g, x, y - 10., title, 21., WARM, SERIF);
        text(
            g,
            x,
            y + 10.,
            &label,
            15.,
            if direct { MUTED } else { GOLD },
            UI,
        );
        if !narrow {
            text(g, x, y + 28., detail, 13., MUTED, UI);
        }
    }
}

unsafe fn console(g: Id, rig: &stage::ConsoleRig, m: &Motion, n: u8, active: bool) {
    let manual = m.last.0;
    let name = format!("{}{}", PRESETS[(n % 12) as usize], n / 12 - 1);
    let key = rig.key_front(manual, n);
    let color = path_color(m, true);
    let mut count = 0;
    for (at, light) in rig.pickup_lights() {
        count += 1;
        glow(
            g,
            at,
            10.,
            if light < 0. { ICE } else { GOLD },
            0.46 * f64::from(light.abs()),
        );
    }
    if rig.columns() {
        let status = if active {
            format!("{count} pickup{}", if count == 1 { "" } else { "s" })
        } else {
            "Released".into()
        };
        text(
            g,
            151.,
            380.,
            &format!("{name}   ·   {status}"),
            17.,
            color,
            UI,
        );
        leader(
            g,
            1.,
            &[pt(240., 380.), pt(275., 380.), pt(315., key.y), key],
        );
    } else {
        let (y, via) = if manual == 2 {
            (568., 640.)
        } else {
            (285., 262.)
        };
        leader(
            g,
            1.,
            &[
                pt(96., y + 33.),
                pt(150., y + 33.),
                pt(178., via),
                pt(key.x - 38., via),
                pt(key.x, via + (key.y - via) * 0.37),
                key,
            ],
        );
        text(g, 89., y - 6., &name, 26., color, SERIF);
        text(
            g,
            89.,
            y + 17.,
            if active { "Key down" } else { "Released" },
            14.,
            MUTED,
            UI,
        );
        let shaft = rig.generator();
        leader(
            g,
            1.,
            &[pt(96., 490.), pt(165., 490.), pt(194., shaft.y), shaft],
        );
        mark(g, shaft, 1.);
        text(g, 90., 453., "Generator", 21., WARM, SERIF);
        text(
            g,
            90.,
            475.,
            &format!("{count} of {WHEELS} pickups"),
            14.,
            MUTED,
            UI,
        );
    }
    if active {
        glow(g, key, 21., color, 0.66);
    }
    mark(g, key, 1.);
}

pub(super) unsafe fn draw(g: Id, p: Panel, m: Motion, rig: &stage::ConsoleRig) {
    let (manual, n) = m.last;
    let n = n.clamp(LOW, HIGH);
    let active = m.held[manual] != 0;
    let narrow = rig.columns();
    let headers = if narrow {
        [(151., 239.), (151., 414.), (962., 239.)]
    } else {
        [(157., 76.), (552., 76.), (954., 76.)]
    };
    for ((x, y), title) in
        headers
            .into_iter()
            .zip(["Tonewheel & pickup", "Drawbars", "Vibrato scanner"])
    {
        text(g, x, y, title, 21., WARM, SERIF)
    }
    wheel_detail(g, rig, &m, n, active);
    mixer(g, p, &m, active, narrow);
    scanner(g, rig, p, &m, active);
    cabinet(g, rig, p, &m, active);
    console(g, rig, &m, n, active);
}
