//! Mechanical cutaway. Rotor azimuth comes from the two audio delay paths.
//! The tonewheel mesh turns slowly to reveal the teeth at display rates.
use super::*;
pub(super) unsafe fn draw(g: Id, p: Panel, m: Motion, rig: &stage::ConsoleRig) {
    let (manual, n) = m.last;
    let n = n.clamp(36, 96);
    let active = m.held[manual] != 0;
    let name = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ][(n % 12) as usize];
    for (x, title) in [
        (186., "Tonewheel & pickup"),
        (554., "Harmonic mixer"),
        (929., "Vibrato scanner"),
    ] {
        text(g, x, 77., title, 20., WARM, SERIF)
    }
    let y = 139.;
    let signal = if active { GOLD } else { 0x685745 };
    let bars = p.bars(manual);
    for i in 0..9 {
        let x = 421. + 33. * i as f64;
        let top = 163. - bars[i] as f64 * 7.;
        for k in 0..8 {
            let c = if k < bars[i] {
                if active {
                    GOLD
                } else {
                    0x8a6d4c
                }
            } else {
                0x2a2724
            };
            round(g, rect(x - 10., 157. - f64::from(k) * 7., 20., 5.), 1., c)
        }
        text(g, x, 175., FEET[i], 10., MUTED, UI);
        if i == 2 {
            dot(g, x, top - 4., 2., WARM)
        }
    }
    for (j, start) in [256., 705.].into_iter().enumerate() {
        let point = |i: usize| {
            let sample = m.traces[j][i] as f64;
            let amplitude = if j == 0 {
                sample * 11.
            } else {
                (sample * 0.24).tanh() * 23.
            };
            pt(start + i as f64 * 3.3, y - amplitude)
        };
        for i in 0..31 {
            line(g, point(i), point(i + 1), 1.3, signal)
        }
    }
    let enabled = p[if manual == 0 { SWELL_VIB } else { GREAT_VIB }] != 0;
    text(
        g,
        986.,
        132.,
        if enabled {
            MODES[p[SCANNER] as usize]
        } else {
            "Bypass"
        },
        16.,
        if enabled { ICE } else { MUTED },
        UI,
    );
    text(
        g,
        986.,
        153.,
        &format!("{:.1} Hz", m.speed * 6.9),
        12.,
        WARM,
        UI,
    );
    let label = format!(
        "{}   ·   {name}{}   ·   8′  {:.1} Hz",
        ["Swell", "Great", "Pedal"][manual],
        n / 12 - 1,
        frequency(wheel(manual, n, 2)) * m.speed
    );
    text(g, 186., 199., &label, 14., GOLD, UI);
    text(
        g,
        186.,
        217.,
        "Passing teeth vary the pickup’s magnetic field.",
        12.,
        MUTED,
        UI,
    );
    text(
        g,
        554.,
        199.,
        if p.percussion() && manual == 0 {
            "Percussion  ·  single trigger"
        } else {
            "Drawbar levels"
        },
        14.,
        GOLD,
        UI,
    );
    text(
        g,
        554.,
        217.,
        "Each key connects several pitches at once.",
        12.,
        MUTED,
        UI,
    );
    if manual == 0 && p.percussion() {
        dot(g, 439., 199., 2. + 4. * m.percussion as f64, GOLD)
    }
    text(
        g,
        929.,
        199.,
        if enabled {
            "Delay taps in motion"
        } else {
            "Straight to the amplifier"
        },
        14.,
        ICE,
        UI,
    );
    text(
        g,
        929.,
        217.,
        "The rotating contact varies pitch.",
        12.,
        MUTED,
        UI,
    );
    for (i, label) in ["Horn", "Drum"].into_iter().enumerate() {
        let Point { x, y } = rig.speaker(i == 0);
        line(g, pt(x, y), pt(1000., y), 1., GOLD);
        dot(g, x, y, 2.8, GOLD);
        text(g, 1053., y - 12., label, 18., WARM, SERIF);
        text(
            g,
            1053.,
            y + 8.,
            &format!("{:.0} rpm", m.rotors[i].1),
            13.,
            GOLD,
            UI,
        );
        text(
            g,
            1053.,
            y + 26.,
            if p[DIRECT] != 0 {
                "Bypassed"
            } else if i == 0 {
                "Above 800 Hz"
            } else {
                "Below 800 Hz"
            },
            12.,
            MUTED,
            UI,
        )
    }
    let Point { x, y } = rig.key_front(manual, n);
    let c = if manual == 1 { ICE } else { GOLD };
    line(g, pt(110., y), pt(x, y), 0.9, c);
    dot(g, x, y, 3., c);
    text(
        g,
        62.,
        y - 9.,
        &format!("{name}{}", n / 12 - 1),
        21.,
        c,
        SERIF,
    );
    text(
        g,
        62.,
        y + 12.,
        if active { "Key down" } else { "Released" },
        12.,
        MUTED,
        UI,
    )
}
