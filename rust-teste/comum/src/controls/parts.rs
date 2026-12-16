//! Part drawing functions. Geometry/colors are the measured Sequoia values
//! (params.toml); Tahoe/GoldenGate switch size/face/gradient per theme.
//! Coordinates are pt, extents [x,x+w) x [y,y+h).

use super::canvas::{mask_ellipse, mask_rounded, mask_super, Canvas, Mask, Rgba};
use super::text::{text_center, text_left};
use super::theme::{ControlState, ControlTheme, Generation, Rgb, Style};

fn gray(v: u8) -> Rgb { (v, v, v) }

pub fn checkbox(c: &mut Canvas, x: f32, y: f32, checked: bool, theme: &ControlTheme) {
    checkbox_state(c, x, y, checked, ControlState::Normal, theme);
}

/// Checkbox with an explicit state. In the WacOS style an inactive window
/// keeps the check glyph over the empty box (light: gray check, dark: white).
pub fn checkbox_state(c: &mut Canvas, x: f32, y: f32, checked: bool, state: ControlState, theme: &ControlTheme) {
    if theme.style == Style::Wacos {
        let e = theme.dark();
        let seq = theme.generation == Generation::Sequoia;
        let size = if seq { 14.0 } else { 16.0 };
        let inativa = state == ControlState::Inactive || state == ControlState::Disabled;
        if checked && !inativa {
            let m = mask_rounded(c.ss, x, y, size, size, if seq { 3.8 } else { 4.0 });
            if seq {
                let (t, b) = theme.wacos_check_grad();
                c.grad_mask_rgba(&m, Rgba::opaque(t), Rgba::opaque(b));
            } else {
                c.fill_mask_rgba(&m, Rgba::opaque(theme.wacos_flat()));
            }
        } else {
            wacos_checkbox_off(c, x, y, size, theme);
        }
        if checked {
            let cor = if inativa {
                if e { Rgba::new(255, 255, 255, 255) } else { Rgba::opaque(theme.wacos_gray()) }
            } else if seq && e {
                Rgba::new(220, 234, 249, 255)
            } else {
                Rgba::new(255, 255, 255, 255)
            };
            wacos_check_glyph(c, x, y, size, cor);
        }
        return;
    }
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

fn wacos_check_glyph(c: &mut Canvas, x: f32, y: f32, size: f32, color: Rgba) {
    let k = size / 14.0;
    let cy = y + size / 2.0;
    let pts = [
        (x + 3.36 * k, cy + 0.28 * k),
        (x + 6.02 * k, cy + 3.08 * k),
        (x + 10.78 * k, cy - 3.36 * k),
    ];
    c.stroke_polyline_rgba(&pts, 1.9 * k, color);
}

/// Empty checkbox in the WacOS/Safari specification.
fn wacos_checkbox_off(c: &mut Canvas, x: f32, y: f32, size: f32, theme: &ControlTheme) {
    let e = theme.dark();
    if theme.generation == Generation::Sequoia {
        if e {
            // aro externo preto translúcido + face branca translúcida (alpha 46 → 73)
            let outer = mask_rounded(c.ss, x - 1.4, y - 1.4, size + 2.8, size + 2.8, 4.9);
            let inner = mask_rounded(c.ss, x, y, size, size, 3.5);
            c.paste_ring_rgba(&outer, &inner, Rgba::new(0, 0, 0, 46));
            let m = mask_rounded(c.ss, x, y, size, size, 3.8);
            c.grad_mask_rgba(&m, Rgba::new(255, 255, 255, 46), Rgba::new(255, 255, 255, 73));
        } else {
            // face branca, borda superior #BBBBBB / laterais #CFCFCF / inferior #D0D0D0,
            // sombra interna no topo (~5 pt)
            let m = mask_rounded(c.ss, x, y, size, size, 3.8);
            c.fill_mask_rgba(&m, Rgba::new(255, 255, 255, 255));
            let sh = mask_rounded(c.ss, x + 1.2, y + 1.0, size - 2.4, 5.0, 2.0);
            c.grad_mask_rgba(&sh, Rgba::new(0, 0, 0, 26), Rgba::new(0, 0, 0, 0));
            c.stroke_rounded_rgba(x, y, size, size, 3.8, 1.0, Rgba::new(207, 207, 207, 255));
            let mt = mask_rounded(c.ss, x + 2.0, y + 0.3, size - 4.0, 0.9, 0.45);
            c.fill_mask_rgba(&mt, Rgba::new(187, 187, 187, 255));
            let mb = mask_rounded(c.ss, x + 2.0, y + size - 1.2, size - 4.0, 0.9, 0.45);
            c.fill_mask_rgba(&mb, Rgba::new(208, 208, 208, 255));
        }
    } else {
        // Tahoe / Golden Gate: face translúcida e aro de 1 pt
        let m = mask_rounded(c.ss, x, y, size, size, 4.0);
        if e {
            c.fill_mask_rgba(&m, Rgba::new(255, 255, 255, 31));
            c.stroke_rounded_rgba(x, y, size, size, 4.0, 1.0, Rgba::new(255, 255, 255, 46));
        } else {
            c.fill_mask_rgba(&m, Rgba::new(255, 255, 255, 255));
            c.stroke_rounded_rgba(x, y, size, size, 4.0, 1.0, Rgba::new(0, 0, 0, 71));
        }
    }
}

/// Radio button with an explicit state. In the WacOS style an inactive
/// window shows the selected radio in gray.
pub fn radio_state(c: &mut Canvas, x: f32, y: f32, checked: bool, state: ControlState, theme: &ControlTheme) {
    if theme.style == Style::Wacos {
        let e = theme.dark();
        let seq = theme.generation == Generation::Sequoia;
        let size = if seq { 14.0 } else { 16.0 };
        let r = size / 2.0;
        let cx = x + r;
        let cy = y + r;
        let inativa = state == ControlState::Inactive || state == ControlState::Disabled;
        let cinza = theme.wacos_gray();
        if checked {
            let m = mask_ellipse(c.ss, cx - r, cy - r, size, size);
            if inativa {
                c.fill_mask_rgba(&m, Rgba::opaque(cinza));
            } else if seq {
                let (t, b) = theme.wacos_check_grad();
                c.grad_mask_rgba(&m, Rgba::opaque(t), Rgba::opaque(b));
            } else {
                c.fill_mask_rgba(&m, Rgba::opaque(theme.wacos_flat()));
            }
            let dr = if seq { 3.0 } else { 3.5 };
            let dot = if inativa && e { Rgba::new(60, 60, 63, 255) } else { Rgba::new(255, 255, 255, 255) };
            let md = mask_ellipse(c.ss, cx - dr, cy - dr, dr * 2.0, dr * 2.0);
            c.fill_mask_rgba(&md, dot);
        } else if seq {
            if e {
                let m = mask_ellipse(c.ss, cx - r, cy - r, size, size);
                c.grad_mask_rgba(&m, Rgba::new(255, 255, 255, 46), Rgba::new(255, 255, 255, 73));
                c.stroke_ellipse_rgba(cx, cy, r, r, 1.0, Rgba::new(255, 255, 255, 41));
            } else {
                let m = mask_ellipse(c.ss, cx - r, cy - r, size, size);
                c.fill_mask_rgba(&m, Rgba::new(255, 255, 255, 255));
                c.stroke_ellipse_rgba(cx, cy, r, r, 1.2, Rgba::new(187, 187, 187, 255));
            }
        } else {
            let cor = if e { Rgba::new(255, 255, 255, 64) } else { Rgba::new(0, 0, 0, 71) };
            c.stroke_ellipse_rgba(cx, cy, r, r, 1.2, cor);
        }
        return;
    }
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

pub fn radio(c: &mut Canvas, x: f32, y: f32, checked: bool, theme: &ControlTheme) {
    radio_state(c, x, y, checked, ControlState::Normal, theme);
}

pub fn switch(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    switch_state(c, x, y, on, ControlState::Normal, theme);
}

/// WacOS switch sizes: Sequoia has a regular switch (38×22, 20 pt knob) and a mini switch
/// (26×15, 13 pt knob); Tahoe/Golden Gate use the 36×16 mini as their standard size.
pub fn switch_size_for(theme: &ControlTheme, mini: bool) -> (f32, f32) {
    if theme.generation == Generation::Sequoia {
        if mini { (26.0, 15.0) } else { (38.0, 22.0) }
    } else {
        (36.0, 16.0)
    }
}
/// Regular switch size (WacOS style): 38×22 (Sequoia) or 36×16 (Tahoe/Golden Gate).
pub fn switch_size(theme: &ControlTheme) -> (f32, f32) {
    switch_size_for(theme, false)
}
/// Mini switch size (WacOS style): 26×15 (Sequoia) or 36×16 (Tahoe/Golden Gate).
pub fn switch_size_mini(theme: &ControlTheme) -> (f32, f32) {
    switch_size_for(theme, true)
}

pub fn switch_state(c: &mut Canvas, x: f32, y: f32, on: bool, state: ControlState, theme: &ControlTheme) {
    switch_pos_state(c, x, y, on, if on { 1.0 } else { 0.0 }, state, theme);
}

/// Mini switch (WacOS style: 26×15 on Sequoia; same as regular on Tahoe/Golden Gate).
pub fn switch_mini(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    switch_mini_pos_state(c, x, y, on, if on { 1.0 } else { 0.0 }, ControlState::Normal, theme);
}

/// Mini switch with the knob at position `pos` (0 = off side, 1 = on side).
pub fn switch_mini_pos_state(c: &mut Canvas, x: f32, y: f32, on: bool, pos: f32, state: ControlState, theme: &ControlTheme) {
    switch_pos_state_sized(c, x, y, on, pos, state, theme, true);
}

/// Switch with the knob at position `pos` (0 = off side, 1 = on side): the knob slides between the
/// two rest positions and the track cross-fades from the off color to the on color, so apps that
/// animate toggles can pass their animation progress (`if on { t } else { 1.0 - t }`) and still use
/// the library drawing. Static on/off are `pos = 1.0` / `pos = 0.0`.
pub fn switch_pos_state(c: &mut Canvas, x: f32, y: f32, on: bool, pos: f32, state: ControlState, theme: &ControlTheme) {
    switch_pos_state_sized(c, x, y, on, pos, state, theme, false);
}

fn switch_pos_state_sized(c: &mut Canvas, x: f32, y: f32, on: bool, pos: f32, state: ControlState, theme: &ControlTheme, mini: bool) {
    if theme.style == Style::Wacos {
        let e = theme.dark();
        let seq = theme.generation == Generation::Sequoia;
        let (w, h, knob_d) = if seq {
            if mini { (26.0, 15.0, 13.0) } else { (38.0, 22.0, 20.0) }
        } else {
            (36.0, 16.0, 13.0)
        };
        let r = h / 2.0;
        let pos = pos.clamp(0.0, 1.0);
        let desab = state == ControlState::Disabled;
        let m = mask_rounded(c.ss, x, y, w, h, r);
        // track: off color first
        if desab {
            let g = if e { gray(92) } else { gray(205) };
            c.fill_mask_rgba(&m, Rgba::opaque(g));
        } else if e {
            c.grad_mask(&m, gray(74), gray(79));
        } else {
            c.grad_mask(&m, gray(207), gray(211));
        }
        // on color cross-faded by pos
        if !desab && pos > 0.0 {
            let a = (pos * 255.0).round().clamp(0.0, 255.0) as u8;
            if seq {
                let (top, bot) = theme.wacos_switch_grad();
                let (t, b) = (Rgba::opaque(top).with_alpha(a), Rgba::opaque(bot).with_alpha(a));
                c.grad_mask_rgba(&m, t, b);
            } else {
                let flat = theme.wacos_flat();
                c.fill_mask_rgba(&m, Rgba::opaque(flat).with_alpha(a));
            }
            if e && seq {
                // inner rim: left/right/bottom 1px, white alpha ~40, no top edge
                let inner = mask_rounded(c.ss, x + 1.0, y, w - 2.0, h - 1.0, (r - 1.0).max(1.0));
                let ra = ((40.0 * pos).round() as u8).clamp(0, 255);
                c.paste_ring_rgba(&m, &inner, Rgba::new(255, 255, 255, ra));
            }
        }
        let kx = x + 1.0 + pos * (w - knob_d - 2.0);
        // pino centrado na altura do trilho: no Sequoia 20 pt em 22 pt (regular) ou 13 pt em 15 pt (mini)
        // = 1 pt de folga em cima e embaixo
        let ky = y + (h - knob_d) / 2.0;
        let km = mask_ellipse(c.ss, kx, ky, knob_d, knob_d);
        if seq {
            c.shadow(&km, if e { 115 } else { 105 }, 0.0, 1.1, 0.5, (0, 0, 0), None);
        }
        let kc = if desab {
            if e { gray(150) } else { gray(248) }
        } else if e {
            gray(205)
        } else {
            gray(255)
        };
        c.fill_mask_rgba(&km, Rgba::opaque(kc));
        return;
    }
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
    if theme.style == Style::Wacos {
        let e = theme.dark();
        let seq = theme.generation == Generation::Sequoia;
        let th = if seq { 4.0 } else { 6.0 };
        let v = value.clamp(0.0, 1.0);
        let track = if e { gray(77) } else { gray(225) };
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y, w, th, th / 2.0), Rgba::opaque(track));
        let fill_w = w * v;
        let fill = if seq { theme.wacos_fill() } else { theme.wacos_flat() };
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y, fill_w, th, th / 2.0), Rgba::opaque(fill));
        let knob_d = 20.0;
        let cx = x + fill_w;
        let kx = cx - knob_d / 2.0;
        let ky = y + th / 2.0 - knob_d / 2.0;
        let km = mask_ellipse(c.ss, kx, ky, knob_d, knob_d);
        c.shadow(&km, if e { 115 } else { 100 }, 0.0, 1.1, 0.5, (0, 0, 0), None);
        c.fill_mask_rgba(&km, Rgba::opaque(if e { gray(156) } else { gray(255) }));
        return;
    }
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
    if theme.style == Style::Wacos {
        let e = theme.dark();
        let seq = theme.generation == Generation::Sequoia;
        let h = if theme.generation == Generation::GoldenGate { 10.0 } else { 6.0 };
        let track = if e { gray(77) } else { gray(225) };
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y, w, h, h / 2.0), Rgba::opaque(track));
        let fill = if seq { theme.wacos_fill() } else { theme.wacos_flat() };
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y, w * value.clamp(0.0, 1.0), h, h / 2.0), Rgba::opaque(fill));
        return;
    }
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

/// Button chrome only (no label), used by real windows that draw their own
/// localized text with the app's DirectWrite formats. `estado`: Normal,
/// Pressed (hover/held), Disabled or Inactive (window without focus; a
/// primary button falls back to the normal face).
pub fn button_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, primary: bool, state: ControlState, theme: &ControlTheme) {
    if theme.style != Style::Wacos {
        let hh = if theme.generation == Generation::Sequoia { 22.0 } else { 24.0 };
        // Medido: reaproveita o desenho original sem texto usando a altura da geração
        let dark = theme.dark();
        let pal = theme.palette();
        if primary {
            if theme.generation == Generation::Sequoia {
                c.shadow(&mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0),
                         if dark { 60 } else { 45 }, 0.0, 1.0, 0.5, (0, 0, 0), None);
                let m = mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0);
                c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
            } else {
                let m = mask_rounded(c.ss, x, y, w, hh, 6.0);
                c.fill_mask(&m, pal.fill);
            }
            let _ = (h, hh);
            return;
        }
        if theme.generation != Generation::Sequoia {
            let face = if dark { gray(60) } else { gray(236) };
            c.fill_mask(&mask_rounded(c.ss, x, y, w, hh, 6.0), face);
            return;
        }
        let (face, kind) = match state {
            ControlState::Pressed => (if dark { gray(128) } else { gray(238) }, "pressed"),
            ControlState::Disabled => (if dark { gray(82) } else { gray(246) }, "disabled"),
            _ => (if dark { gray(107) } else { gray(255) }, "normal"),
        };
        bezel(c, x, y, w, hh, 6.5, dark, face, kind);
        return;
    }
    let e = theme.dark();
    let seq = theme.generation == Generation::Sequoia;
    let rad = if seq { 5.0 } else { 6.0 };
    let apertado = state == ControlState::Pressed;
    let inativo = state == ControlState::Inactive;
    let desabilitado = state == ControlState::Disabled;
    if primary && !inativo && !desabilitado {
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        if seq {
            let (t, b) = theme.wacos_primary_grad();
            c.grad_mask_rgba(&m, Rgba::opaque(t), Rgba::opaque(b));
        } else {
            c.fill_mask_rgba(&m, Rgba::opaque(theme.wacos_flat()));
        }
        if apertado {
            c.fill_mask_rgba(&m, Rgba::new(255, 255, 255, 31));
        }
        return;
    }
    if !seq {
        // Tahoe / Golden Gate: face translúcida plana, sem sombra nem borda
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        c.fill_mask_rgba(&m, if e { Rgba::new(255, 255, 255, 31) } else { Rgba::new(0, 0, 0, 18) });
        if apertado {
            c.fill_mask_rgba(&m, if e { Rgba::new(255, 255, 255, 13) } else { Rgba::new(0, 0, 0, 8) });
        }
        return;
    }
    if desabilitado {
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        if e {
            c.fill_mask_rgba(&m, Rgba::new(70, 63, 62, 255));
        } else {
            c.fill_mask_rgba(&m, Rgba::new(247, 245, 244, 255));
            c.stroke_rounded_rgba(x + 0.1, y + 0.1, w - 0.2, h - 0.2, 4.9, 0.8, Rgba::new(223, 219, 218, 255));
        }
        return;
    }
    if e {
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        c.fill_mask_rgba(&m, Rgba::opaque(if apertado { (120, 115, 114) } else { (97, 91, 89) }));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 3.0, y + 0.5, w - 6.0, 0.9, 0.0), Rgba::new(103, 97, 96, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 3.0, y + h - 1.4, w - 6.0, 0.9, 0.0), Rgba::new(37, 30, 29, 255));
    } else {
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y + 0.5, w, h + 0.5, rad), Rgba::new(0, 0, 0, 36));
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        c.fill_mask_rgba(&m, Rgba::opaque(if apertado { (238, 238, 238) } else { (255, 255, 255) }));
        c.stroke_rounded_rgba(x, y, w, h, rad, 1.0, Rgba::new(206, 204, 203, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 2.0, y + 0.4, w - 4.0, 0.85, 0.4), Rgba::new(223, 219, 218, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 2.0, y + h - 1.25, w - 4.0, 0.85, 0.4), Rgba::new(182, 179, 178, 255));
    }
}

pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, default: bool, theme: &ControlTheme) {
    if theme.style == Style::Wacos {
        let h = if theme.generation == Generation::Sequoia { 20.0 } else { 24.0 };
        button_face(c, x, y, w, h, default, state, theme);
        let dark = theme.dark();
        let tc = if state == ControlState::Disabled {
            if dark { gray(140) } else { gray(184) }
        } else if default && state != ControlState::Inactive {
            (255, 255, 255)
        } else {
            theme.wacos_fg()
        };
        text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 12.0);
        return;
    }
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

/// Popup chrome only (face + right segment/chevrons, no label), used by real
/// windows that draw the localized label/icon themselves.
pub fn popup_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, state: ControlState, theme: &ControlTheme) {
    if theme.style != Style::Wacos {
        let dark = theme.dark();
        let pal = theme.palette();
        let hh = if theme.generation == Generation::Sequoia { 22.0 } else { 24.0 };
        let _ = h;
        if theme.generation != Generation::Sequoia {
            let face = if dark { gray(60) } else { gray(236) };
            c.fill_mask(&mask_rounded(c.ss, x, y, w, hh, 6.0), face);
            chevrons(c, x + w - 12.0, y + hh / 2.0, if dark { gray(180) } else { gray(90) });
            return;
        }
        bezel(c, x, y, w, hh, 6.5, dark, if dark { gray(107) } else { gray(255) }, "popup");
        let chev_x = x + w - 19.0;
        let chev = mask_rounded(c.ss, chev_x, y + 3.5, 16.0, 15.0, 4.5);
        let clip = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, hh - 2.0, 5.5);
        c.shadow(&chev, if dark { 44 } else { 25 }, -0.8, 0.5, 0.3,
                 if dark { (0, 0, 0) } else { (80, 130, 250) }, Some(&clip));
        c.grad_mask(&chev, pal.blue_grad.0, pal.blue_grad.1);
        chevrons(c, chev_x + 8.0, y + 11.5, pal.glyph);
        return;
    }
    let e = theme.dark();
    let seq = theme.generation == Generation::Sequoia;
    let rad = if seq { 5.0 } else { 6.0 };
    let apertado = state == ControlState::Pressed;
    let inativo = state == ControlState::Inactive;
    let desabilitado = state == ControlState::Disabled;
    let habilitado = !inativo && !desabilitado;
    let cy = y + h / 2.0;
    if !seq {
        // Tahoe / Golden Gate: face translúcida, sem quadrado azul; só chevrons monocromáticos
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        let face = if e {
            Rgba::new(255, 255, 255, if habilitado { 31 } else { 15 })
        } else {
            Rgba::new(0, 0, 0, if habilitado { 18 } else { 8 })
        };
        c.fill_mask_rgba(&m, face);
        if apertado && habilitado {
            c.fill_mask_rgba(&m, if e { Rgba::new(255, 255, 255, 10) } else { Rgba::new(0, 0, 0, 8) });
        }
        let cx = x + w - 14.0;
        let cor = if habilitado {
            Rgba::opaque(theme.wacos_fg())
        } else {
            let g = theme.wacos_gray();
            Rgba::new(g.0, g.1, g.2, 179)
        };
        let p1 = [(cx - 4.2, cy - 2.1), (cx, cy - 2.1 - 2.73), (cx + 4.2, cy - 2.1)];
        let p2 = [(cx - 4.2, cy + 2.1), (cx, cy + 2.1 + 2.73), (cx + 4.2, cy + 2.1)];
        c.stroke_polyline_rgba(&p1, 1.4, cor);
        c.stroke_polyline_rgba(&p2, 1.4, cor);
        return;
    }
    // Sequoia: face plana (mesma família dos botões) + segmento azul 16×15 a 3 pt da borda
    if desabilitado {
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        if e {
            c.fill_mask_rgba(&m, Rgba::new(70, 63, 62, 255));
        } else {
            c.fill_mask_rgba(&m, Rgba::new(247, 245, 244, 255));
            c.stroke_rounded_rgba(x + 0.1, y + 0.1, w - 0.2, h - 0.2, 4.9, 0.8, Rgba::new(223, 219, 218, 255));
        }
    } else if e {
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        c.fill_mask_rgba(&m, Rgba::opaque(if apertado { (120, 115, 114) } else { (97, 91, 89) }));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 3.0, y + 0.5, w - 6.0, 0.9, 0.0), Rgba::new(103, 97, 96, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 3.0, y + h - 1.4, w - 6.0, 0.9, 0.0), Rgba::new(37, 30, 29, 255));
    } else {
        c.fill_mask_rgba(&mask_rounded(c.ss, x, y + 0.5, w, h + 0.5, rad), Rgba::new(0, 0, 0, 36));
        let m = mask_rounded(c.ss, x, y, w, h, rad);
        c.fill_mask_rgba(&m, Rgba::opaque(if apertado { (238, 238, 238) } else { (255, 255, 255) }));
        c.stroke_rounded_rgba(x, y, w, h, rad, 1.0, Rgba::new(206, 204, 203, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 2.0, y + 0.4, w - 4.0, 0.85, 0.4), Rgba::new(223, 219, 218, 255));
        c.fill_mask_rgba(&mask_rounded(c.ss, x + 2.0, y + h - 1.25, w - 4.0, 0.85, 0.4), Rgba::new(182, 179, 178, 255));
    }
    let sq_x = x + w - 3.0 - 16.0;
    let msq = mask_rounded(c.ss, sq_x, cy - 7.5, 16.0, 15.0, 2.5);
    if habilitado {
        let (t, b) = theme.wacos_primary_grad();
        c.grad_mask_rgba(&msq, Rgba::opaque(t), Rgba::opaque(b));
    } else if e {
        c.fill_mask_rgba(&msq, Rgba::new(255, 255, 255, 41));
    } else {
        c.fill_mask_rgba(&msq, Rgba::new(0, 0, 0, 33));
    }
    let mx = sq_x + 8.0;
    let cor = if habilitado { Rgba::new(255, 255, 255, 255) } else { Rgba::new(255, 255, 255, 209) };
    let p1 = [(mx - 3.4, cy - 1.7), (mx, cy - 1.7 - 2.2), (mx + 3.4, cy - 1.7)];
    let p2 = [(mx - 3.4, cy + 1.7), (mx, cy + 1.7 + 2.2), (mx + 3.4, cy + 1.7)];
    c.stroke_polyline_rgba(&p1, 1.4, cor);
    c.stroke_polyline_rgba(&p2, 1.4, cor);
}

pub fn popup(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, theme: &ControlTheme) {
    if theme.style == Style::Wacos {
        let h = if theme.generation == Generation::Sequoia { 20.0 } else { 24.0 };
        popup_face(c, x, y, w, h, ControlState::Normal, theme);
        let dark = theme.dark();
        let _ = dark;
        text_left(c, x + 9.0, y + h / 2.0, label, theme.wacos_fg(), 13.0);
        return;
    }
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
    let pal = if theme.style == Style::Wacos { theme.wacos_palette() } else { theme.palette() };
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
    if theme.is_wacos() {
        let q = if theme.generation == Generation::Sequoia { 14.0 } else { 16.0 };
        match part {
            "checkbox" | "radio" => return (q, q),
            "switch" => return switch_size(theme),
            "button" => return (77.0, if theme.generation == Generation::Sequoia { 20.0 } else { 24.0 }),
            "popup" => return (112.0, if theme.generation == Generation::Sequoia { 20.0 } else { 24.0 }),
            _ => {}
        }
    }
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
