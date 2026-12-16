//! Part drawing functions. Geometry/colors are the measured Sequoia values
//! (params.toml); Tahoe/GoldenGate switch size/face/gradient per theme.
//! Coordinates are pt, extents [x,x+w) x [y,y+h).

use super::canvas::{mask_ellipse, mask_rounded, mask_super, Canvas, Mask};
use super::text::{text_center, text_left};
use super::theme::{ControlState, ControlTheme, Generation, Rgb};

fn gray(v: u8) -> Rgb { (v, v, v) }

pub fn checkbox(c: &mut Canvas, x: f32, y: f32, checked: bool, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let size = if theme.generation == Generation::GoldenGate { 16.0 } else { 14.0 };
    let m = mask_super(c.ss, x, y, size, size, 4.5);
    if checked {
        if theme.generation == Generation::Sequoia {
            c.shadow(&m, if dark { 95 } else { 80 }, 0.0, 0.9, 0.55, (0, 0, 0), None);
        }
        c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
        let s = size / 14.0;
        let pts = [
            (x + 3.2 * s, y + 7.9 * s),
            (x + 5.6 * s, y + 11.1 * s),
            (x + 10.6 * s, y + 3.9 * s),
        ];
        c.stroke_polyline(&pts, 1.9 * s, pal.glyph);
    } else if dark {
        c.shadow(&m, 110, 0.0, 0.9, 0.5, (0, 0, 0), None);
        c.grad_mask(&m, gray(87), gray(113));
    } else {
        let r = 3.5;
        c.fill_mask(&mask_rounded(c.ss, x, y, size, size, r), gray(203));
        c.band(x, y, size, size, r, y, 1.0, gray(180));
        c.fill_mask(&mask_rounded(c.ss, x + 1.0, y + 1.0, size - 2.0, size - 2.0, 3.0), gray(255));
        c.band(x, y, size, size, r, y + 1.0, 1.0, gray(239));
        c.band(x, y, size, size, r, y + size - 2.0, 1.0, gray(252));
    }
}

pub fn radio(c: &mut Canvas, x: f32, y: f32, checked: bool, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let size = if theme.generation == Generation::Sequoia { 14.0 } else { 16.0 };
    let m = mask_ellipse(c.ss, x, y, size, size);
    if checked {
        if theme.generation == Generation::Sequoia {
            c.shadow(&m, if dark { 95 } else { 80 }, 0.0, 0.9, 0.55, (0, 0, 0), None);
        }
        c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
        let d = 5.5 * size / 14.0;
        let o = (size - d) / 2.0;
        c.fill_mask(&mask_ellipse(c.ss, x + o, y + o, d, d), pal.glyph);
    } else if dark {
        c.shadow(&m, 110, 0.0, 0.9, 0.5, (0, 0, 0), None);
        c.grad_mask(&m, gray(87), gray(113));
    } else {
        c.fill_mask(&m, gray(203));
        c.band(x, y, size, size, size / 2.0, y, 1.0, gray(180));
        c.fill_mask(&mask_ellipse(c.ss, x + 1.0, y + 1.0, size - 2.0, size - 2.0), gray(255));
        c.band(x, y, size, size, size / 2.0, y + 1.0, 1.0, gray(239));
        c.band(x, y, size, size, size / 2.0, y + size - 2.0, 1.0, gray(252));
    }
}

pub fn switch(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let (w, h, knob_d) = match theme.generation {
        Generation::Sequoia => (38.0, 21.0, 20.0),
        _ => (36.0, 16.0, 13.0),
    };
    let r = if theme.generation == Generation::Sequoia { 11.0 } else { h / 2.0 };
    let m = mask_rounded(c.ss, x, y, w, h, r);
    if on {
        c.grad_mask(&m, pal.switch_grad.0, pal.switch_grad.1);
    } else if dark {
        c.grad_mask(&m, gray(74), gray(79));
    } else {
        c.grad_mask(&m, gray(207), gray(211));
    }
    if dark && theme.generation == Generation::Sequoia {
        // inner rim: left/right/bottom 1px, white alpha ~40, no top edge
        let inner = mask_rounded(c.ss, x + 1.0, y, w - 2.0, h - 1.0, (r - 1.0).max(1.0));
        let mut rim = m.data.clone();
        for j in 0..m.h {
            for i in 0..m.w {
                let (ix, iy) = (m.ox + i as i32 - inner.ox, m.oy + j as i32 - inner.oy);
                if ix >= 0 && iy >= 0 && (ix as usize) < inner.w && (iy as usize) < inner.h
                    && inner.data[iy as usize * inner.w + ix as usize] > 0
                {
                    rim[j * m.w + i] = 0;
                } else {
                    rim[j * m.w + i] = (rim[j * m.w + i] as u32 * 40 / 255) as u8;
                }
            }
        }
        c.paste_mask(&rim, m.w, m.h, m.ox, m.oy, (255, 255, 255));
    }
    let kx = if on { x + w - knob_d - 1.0 } else { x + 1.0 };
    let ky = if theme.generation == Generation::Sequoia { y } else { y + (h - knob_d) / 2.0 };
    if theme.generation == Generation::Sequoia {
        c.shadow(&mask_ellipse(c.ss, kx, ky, knob_d, knob_d), if dark { 115 } else { 105 }, 0.0, 1.1, 0.5, (0, 0, 0), None);
    }
    c.fill_mask(&mask_ellipse(c.ss, kx, ky, knob_d, knob_d), if dark { gray(205) } else { gray(255) });
}

/// Slider with track extent x..x+w at y (track height 4 Sequoia / 6 GG),
/// value 0..=1; knob circle diameter 20, center on track center.
pub fn slider(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let th = if theme.generation == Generation::GoldenGate { 6.0 } else { 4.0 };
    let track = if dark { gray(77) } else { gray(225) };
    c.fill_mask(&mask_rounded(c.ss, x, y, w, th, th / 2.0), track);
    let fill_w = w * value.clamp(0.0, 1.0);
    c.fill_mask(&mask_rounded(c.ss, x, y, fill_w, th, th / 2.0), pal.fill);
    let knob_d = 20.0;
    let cx = x + fill_w + 10.0; // reference scene: fill ends left of knob center
    let kx = cx - knob_d / 2.0;
    let ky = y + th / 2.0 - knob_d / 2.0;
    c.shadow(&mask_ellipse(c.ss, kx, ky, knob_d, knob_d), if dark { 115 } else { 100 }, 0.0, 1.1, 0.5, (0, 0, 0), None);
    c.fill_mask(&mask_ellipse(c.ss, kx, ky, knob_d, knob_d), if dark { gray(156) } else { gray(255) });
}

pub fn progress(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let h = if theme.generation == Generation::GoldenGate { 10.0 } else { 6.0 };
    let track = if dark { gray(77) } else { gray(225) };
    c.fill_mask(&mask_rounded(c.ss, x, y, w, h, h / 2.0), track);
    c.fill_mask(&mask_rounded(c.ss, x, y, w * value.clamp(0.0, 1.0), h, h / 2.0), pal.fill);
}

fn bezel(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, dark: bool, face: Rgb, kind: &str) {
    let (side, top, hl, shade, bot);
    if dark {
        side = gray(52); top = gray(55); hl = gray(92); shade = gray(91); bot = gray(50);
        let (side, top, hl, shade, bot) = if kind == "disabled" {
            (gray(57), gray(57), face, face, gray(57))
        } else { (side, top, hl, shade, bot) };
        draw_bezel(c, x, y, w, h, r, side, top, hl, shade, bot, face, false);
        return;
    }
    side = gray(216); top = gray(226); hl = gray(243); shade = gray(232); bot = gray(194);
    let (side, top, hl, shade, bot) = match kind {
        "disabled" => (gray(227), gray(232), face, face, gray(220)),
        "popup" => (side, gray(229), gray(240), gray(230), gray(199)),
        _ => (side, top, hl, shade, bot),
    };
    draw_bezel(c, x, y, w, h, r, side, top, hl, shade, bot, face, kind != "disabled");
}

fn draw_bezel(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32,
              side: Rgb, top: Rgb, hl: Rgb, shade: Rgb, bot: Rgb, face: Rgb, contact: bool) {
    if contact {
        // Contact shadow follows the rounded shape (incl. corners), not a
        // straight inset line that stops short of the corner arc.
        c.shadow(&mask_rounded(c.ss, x, y, w, h, r), 7, 0.0, 0.9, 0.5, (0, 0, 0), None);
    }
    // Outer ring: edge colors follow the corner arc (bottom color along
    // the lower arc, top color along the upper arc), instead of only the
    // top/bottom rows, which left diagonal corners pale.
    let outer = mask_rounded(c.ss, x, y, w, h, r);
    let ir = (r - 1.0).max(0.5);
    let inner = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, ir);
    ring(c, &outer, &inner, x, y, w, h, r, top, side, bot);
    c.fill_mask(&inner, face);
    c.band(x + 1.0, y + 1.0, w - 2.0, h - 2.0, ir, y + 1.0, 1.0, hl);
    c.band(x + 1.0, y + 1.0, w - 2.0, h - 2.0, ir, y + h - 2.0, 1.0, shade);
}

/// Paste the ring between outer and inner rounded masks, coloring by
/// position: top arc/row = top, bottom arc/row = bot, sides = side.
fn ring(c: &mut Canvas, outer: &Mask, inner: &Mask, _x: f32, y: f32, _w: f32, h: f32, r: f32,
        top: Rgb, side: Rgb, bot: Rgb) {
    let ss = c.ss as f32;
    let mut masks: [Vec<u8>; 3] = [vec![0; outer.w * outer.h], vec![0; outer.w * outer.h], vec![0; outer.w * outer.h]];
    for j in 0..outer.h {
        let py = y + (j as f32 + 0.5) / ss;
        for i in 0..outer.w {
            if outer.data[j * outer.w + i] == 0 { continue; }
            let (ix, iy) = (outer.ox + i as i32 - inner.ox, outer.oy + j as i32 - inner.oy);
            if ix >= 0 && iy >= 0 && (ix as usize) < inner.w && (iy as usize) < inner.h
                && inner.data[iy as usize * inner.w + ix as usize] > 0
            {
                continue;
            }
            // Corner-center relative position decides arc coloring.
            let cy = py.clamp(y + r, y + h - r);
            let dy = py - cy;
            let idx = if dy < -0.01 || py < y + 1.0 {
                0
            } else if dy > 0.01 || py > y + h - 1.0 {
                2
            } else {
                1
            };
            masks[idx][j * outer.w + i] = 255;
        }
    }
    for (data, col) in masks.iter().zip([top, side, bot]) {
        c.paste_mask(data, outer.w, outer.h, outer.ox, outer.oy, col);
    }
}

pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, default: bool, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let h = if theme.generation == Generation::Sequoia { 22.0 } else { 24.0 };
    if default {
        if theme.generation == Generation::Sequoia {
            c.shadow(&mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0),
                     if dark { 60 } else { 45 }, 0.0, 1.0, 0.5, (0, 0, 0), None);
            let m = mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0);
            c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
        } else {
            let m = mask_rounded(c.ss, x, y, w, h, 6.0);
            c.fill_mask(&m, pal.fill);
        }
        text_center(c, x + w / 2.0, y + h / 2.0, label, (255, 255, 255), 12.0);
        return;
    }
    if theme.generation != Generation::Sequoia {
        let face = if dark { gray(60) } else { gray(236) };
        c.fill_mask(&mask_rounded(c.ss, x, y, w, h, 6.0), face);
        text_center(c, x + w / 2.0, y + h / 2.0, label, pal.fg, 12.0);
        return;
    }
    let (face, kind) = match state {
        ControlState::Pressed => (if dark { gray(128) } else { gray(238) }, "pressed"),
        ControlState::Disabled => (if dark { gray(82) } else { gray(246) }, "disabled"),
        _ => (if dark { gray(107) } else { gray(255) }, "normal"),
    };
    bezel(c, x, y, w, h, 6.5, dark, face, kind);
    let tc = if state == ControlState::Disabled {
        if dark { gray(140) } else { gray(184) }
    } else { pal.fg };
    text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 12.0);
}

pub fn popup(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let h = if theme.generation == Generation::Sequoia { 22.0 } else { 24.0 };
    if theme.generation != Generation::Sequoia {
        let face = if dark { gray(60) } else { gray(236) };
        c.fill_mask(&mask_rounded(c.ss, x, y, w, h, 6.0), face);
        // achromatic chevrons, no blue box (Tahoe measured)
        chevrons(c, x + w - 12.0, y + h / 2.0, if dark { gray(180) } else { gray(90) });
        text_left(c, x + 9.0, y + h / 2.0, label, pal.fg, 13.0);
        return;
    }
    bezel(c, x, y, w, h, 6.5, dark, if dark { gray(107) } else { gray(255) }, "popup");
    let chev_x = x + w - 19.0;
    let chev = mask_rounded(c.ss, chev_x, y + 3.5, 16.0, 15.0, 4.5);
    let clip = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, 5.5);
    c.shadow(&chev, if dark { 44 } else { 25 }, -0.8, 0.5, 0.3,
             if dark { (0, 0, 0) } else { (80, 130, 250) }, Some(&clip));
    c.grad_mask(&chev, pal.blue_grad.0, pal.blue_grad.1);
    chevrons(c, chev_x + 8.0, y + 11.5, pal.glyph);
    text_left(c, x + 9.0, y + h / 2.0, label, pal.fg, 13.0);
}

fn chevrons(c: &mut Canvas, cx: f32, cy: f32, fill: Rgb) {
    for s in [-1.0f32, 1.0] {
        let pts = [(cx - 2.5, cy + s * 2.0), (cx, cy + s * 4.5), (cx + 2.5, cy + s * 2.0)];
        c.stroke_polyline(&pts, 1.25, fill);
    }
}

pub fn segmented(c: &mut Canvas, x: f32, y: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let seg_w = 70.0;
    let w = seg_w * labels.len() as f32;
    let (track_h, pill_h) = if theme.generation == Generation::Sequoia { (23.0, 21.0) } else { (28.0, 26.0) };
    let track = if dark { gray(67) } else { gray(225) };
    c.fill_mask(&mask_rounded(c.ss, x, y, w, track_h, 6.0), track);
    if theme.generation == Generation::Sequoia {
        c.band(x, y, w, track_h, 6.0, y, 1.0, if dark { gray(66) } else { gray(226) });
        c.band(x, y, w, track_h, 6.0, y + 1.0, 1.0, if dark { gray(71) } else { gray(220) });
        c.band(x, y, w, track_h, 6.0, y + 21.0, 1.0, if dark { gray(88) } else { gray(220) });
        c.band(x, y, w, track_h, 6.0, y + 22.0, 1.0, if dark { gray(83) } else { gray(226) });
    }
    let pill_x = x + seg_w * selected as f32 - 2.0;
    let pill_y = y + 1.0;
    let pill_w = seg_w + 2.0;
    let pill = mask_rounded(c.ss, pill_x, pill_y, pill_w, pill_h, 8.0);
    let track_mask = mask_rounded(c.ss, x, y, w, track_h, 6.0);
    c.shadow(&pill, if dark { 42 } else { 58 }, 0.0, 0.85, 0.95, (0, 0, 0), Some(&track_mask));
    c.band(pill_x, y, pill_w, 1.0, 0.5, y, 1.0, if dark { gray(66) } else { gray(219) });
    c.fill_mask(&pill, if dark { gray(114) } else { gray(255) });
    if theme.generation == Generation::Sequoia {
        c.band(pill_x, pill_y, pill_w, pill_h, 8.0, pill_y, 1.0, if dark { gray(94) } else { gray(230) });
        c.band(pill_x, pill_y, pill_w, pill_h, 8.0, pill_y + pill_h - 1.0, 1.0, if dark { gray(102) } else { gray(210) });
        for ex in [pill_x, pill_x + pill_w - 1.0] {
            let m = mask_rounded(c.ss, ex, y + 3.0, 1.0, 17.0, 0.5);
            let data: Vec<u8> = m.data.iter().map(|v| (*v as u32 * 235 / 255) as u8).collect();
            c.paste_mask(&data, m.w, m.h, m.ox, m.oy, if dark { gray(75) } else { gray(205) });
        }
    }
    for (i, l) in labels.iter().enumerate() {
        text_center(c, x + i as f32 * seg_w + 34.5, y + track_h / 2.0 - 1.0, l, pal.fg, 13.0);
    }
}

/// Intrinsic size (pt) of a part under a theme, for layout use.
pub fn intrinsic_size(part: &str, theme: &ControlTheme) -> (f32, f32) {
    match (part, theme.generation) {
        ("checkbox", Generation::GoldenGate) => (16.0, 16.0),
        ("checkbox", _) => (14.0, 14.0),
        ("radio", Generation::Sequoia) => (14.0, 14.0),
        ("radio", _) => (16.0, 16.0),
        ("switch", Generation::Sequoia) => (38.0, 21.0),
        ("switch", _) => (36.0, 16.0),
        ("button", Generation::Sequoia) => (77.0, 22.0),
        ("button", _) => (77.0, 24.0),
        ("popup", Generation::Sequoia) => (112.0, 22.0),
        ("popup", _) => (112.0, 24.0),
        _ => (0.0, 0.0),
    }
}

pub(crate) fn _unused(_m: &Mask) {}
