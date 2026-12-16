//! Part drawing functions. Geometry/colors are measured values (params.toml,
//! TAHOE_MEASURE.md). Tahoe: flat accent (sRGB-converted measured blue),
//! checkbox/radio 16, switch mini 36x16 knob 21x13, slider regular track 6
//! knob 20x16 (small track 4 knob 17x13.5 via `slider_small`), progress
//! fill 8 / track 7, button/popup/segmented regular 24 (corner radius
//! ~7.5, segmented ~8), button large 28 capsule via `button_large`.
//! Segmented control has two Tahoe content sizes (TAHOE_SOURCES.md,
//! SEGMENTED_LARGE.md): regular (track/pill height 24, radius ~8, full
//! accent pill) and large (track/pill height 28, capsule radius 14,
//! full accent pill). The toolbar glass capsule (track height 36, gray
//! pill height 28) is a separate presentation: the HIG comparison figure
//! labels Calendar Day/Week/Month/Year a Tab view and New/Replied a
//! Segmented control, so Calendar/Clock/Activity Monitor-style pane
//! switching is `tab_view_toolbar`, while Finder view-mode icons are a
//! toolbar segmented control (`segmented_toolbar`, estimated; identical
//! measured geometry). Pill horizontal inset: 4pt at the track ends,
//! 1.5pt (measured 1-2pt) on inner sides.
//! Switch sizes: Tahoe regular 44x20 knob 26x16 inset 2.0, mini 36x16
//! knob 21x13 inset 1.5 (Wi-Fi/Bluetooth header vs settings rows).
//! Switch pressed/disabled/glyph states measured from the user 3x3
//! reference (see `switch_state`). Other unmeasured Tahoe states
//! (light progress, dark popup face) use GoldenGate-kit overlay rules.
//! Coordinates are pt, extents [x,x+w) x [y,y+h).
//! Gray-face alpha has two measured systems (audit 2026-12-16): the
//! user reference sheets read ~5% (light) while catalog/settings
//! captures read ~7.5% for button/popup faces and ~10% for off/track
//! faces. Which system is canonical is unresolved (context/material
//! difference suspected); current per-part alphas are kept as-is and
//! only recorded here, not unified.

use super::canvas::{mask_ellipse, mask_rounded, mask_super, Canvas, Mask, Rgba};
use super::text::{text_center, text_left};
use super::theme::{ControlState, ControlTheme, Generation, Rgb};

fn gray(v: u8) -> Rgb { (v, v, v) }

/// Fill a mask with black (light) or white (dark) at the given alpha
/// (0..=255). Tahoe gray faces are alpha overlays over the background:
/// measured light faces are 90-92.5% of their source background
/// (black 7.5-10%), dark faces white ~7-11% over the sheet.
fn fill_alpha(c: &mut Canvas, m: &Mask, dark: bool, alpha: u8) {
    let data: Vec<u8> = m.data.iter().map(|v| (*v as u32 * alpha as u32 / 255) as u8).collect();
    c.paste_mask(&data, m.w, m.h, m.ox, m.oy, if dark { (255, 255, 255) } else { (0, 0, 0) });
}

/// Fill a mask with an arbitrary color at the given alpha (0..=255),
/// for tinted/destructive button faces (accent/red alpha overlays).
fn fill_tint(c: &mut Canvas, m: &Mask, color: Rgb, alpha: u8) {
    let data: Vec<u8> = m.data.iter().map(|v| (*v as u32 * alpha as u32 / 255) as u8).collect();
    c.paste_mask(&data, m.w, m.h, m.ox, m.oy, color);
}

/// Vertical alpha gradient fill (white on dark, black on light),
/// alpha top->bottom. Sequoia checkbox/radio off face is a white-alpha
/// gradient in DarkAqua.car (measured alpha ~40 top -> 73 bottom
/// against truth.png bg 57: face 87 -> 114).
fn fill_grad_alpha(c: &mut Canvas, m: &Mask, dark: bool, top_alpha: u8, bottom_alpha: u8) {
    let mut data = vec![0u8; m.w * m.h];
    for j in 0..m.h {
        let t = (j as f32 + 0.5) / m.h.max(1) as f32;
        let a = top_alpha as f32 + (bottom_alpha as f32 - top_alpha as f32) * t;
        for i in 0..m.w {
            data[j * m.w + i] = (m.data[j * m.w + i] as f32 * a / 255.0) as u8;
        }
    }
    c.paste_mask(&data, m.w, m.h, m.ox, m.oy, if dark { (255, 255, 255) } else { (0, 0, 0) });
}

/// Gradient fill at a fixed alpha (disabled Sequoia switch on-track:
/// blue gradient alpha 128 in DarkAqua.car).
fn grad_mask_alpha(c: &mut Canvas, m: &Mask, top: Rgb, bottom: Rgb, alpha: u8) {
    let data: Vec<u8> = m.data.iter().map(|v| (*v as u32 * alpha as u32 / 255) as u8).collect();
    c.paste_mask_grad(&data, m.w, m.h, m.ox, m.oy, top, bottom);
}

fn modern(theme: &ControlTheme) -> bool {
    theme.generation != Generation::Sequoia
}

/// Blend `c` toward black (light pressed) or white (dark pressed) by `pct`.
/// Pressed-state rule from the GoldenGate kit (black/white 8% overlay);
/// Tahoe pressed states are unmeasured.
fn pressed_overlay(c: Rgb, dark: bool, pct: f32) -> Rgb {
    let f = |v: u8| {
        let v = v as f32;
        let out = if dark { v + (255.0 - v) * pct } else { v * (1.0 - pct) };
        out.round().clamp(0.0, 255.0) as u8
    };
    (f(c.0), f(c.1), f(c.2))
}

/// Unified disabled label/glyph token for every generation and part
/// (Tahoe measured 185 light / 110 dark; Sequoia 184/140 and
/// GoldenGate 182/140 were unmeasured estimates, catalog parts
/// already used 185/110). Textured-button disabled labels are the
/// measured exception (111/146 modern, 107/170 Sequoia) and keep
/// their own values.
fn disabled_text(theme: &ControlTheme) -> Rgb {
    if theme.dark() { gray(110) } else { gray(185) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToggleState {
    Off,
    On,
    Mixed,
}

pub fn checkbox(c: &mut Canvas, x: f32, y: f32, checked: bool, theme: &ControlTheme) {
    checkbox_state(c, x, y, if checked { ToggleState::On } else { ToggleState::Off }, theme);
}

pub fn checkbox_mixed(c: &mut Canvas, x: f32, y: f32, theme: &ControlTheme) {
    checkbox_state(c, x, y, ToggleState::Mixed, theme);
}

pub fn checkbox_state(c: &mut Canvas, x: f32, y: f32, state: ToggleState, theme: &ControlTheme) {
    // Sequoia WacOS keeps the asset-style helper; Tahoe/Golden Gate follow
    // the measured generation design (flat accent, white check/dot, gray
    // translucent off face).
    if theme.is_wacos() && !modern(theme) {
        wacos_checkbox(c, x, y, state, ControlState::Normal, theme);
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    if modern(theme) {
        // Tahoe measured: 16x16, corner radius ~5.5, flat accent
        // (13,111,255) on/mixed, off face 242 on white = black ~5%
        // overlay (light, alpha 13); dark off white ~10% (measured
        // 9-12%, alpha 26). Light keeps the 5% sheet system (see the
        // gray-alpha note at the top of this file).
        // Mixed bar measured 22x6px at 3.5px/pt = 6.3x1.7pt, centered.
        let size = 16.0;
        let m = mask_rounded(c.ss, x, y, size, size, 5.5);
        if state != ToggleState::Off {
            c.fill_mask(&m, pal.fill);
            if state == ToggleState::Mixed {
                // GG kit mixed bar 6.5x2; Tahoe measured 6.3x1.7.
                let (bw, bh) = if theme.generation == Generation::GoldenGate { (6.5, 2.0) } else { (6.3, 1.7) };
                let bar = mask_rounded(c.ss, x + (size - bw) / 2.0, y + (size - bh) / 2.0, bw, bh, bh / 2.0);
                c.fill_mask(&bar, (255, 255, 255));
            } else {
                let pts = [(x + 3.7, y + 8.8), (x + 7.0, y + 11.9), (x + 12.3, y + 4.4)];
                c.stroke_polyline(&pts, 1.9, (255, 255, 255));
            }
        } else {
            // GG kit unchecked: black/white 10% (alpha 26) both modes.
            let a = if theme.generation == Generation::GoldenGate { 26 } else if dark { 26 } else { 13 };
            fill_alpha(c, &m, dark, a);
        }
        return;
    }
    let size = 14.0;
    let m = mask_super(c.ss, x, y, size, size, 4.5);
    if state != ToggleState::Off {
        c.shadow(&m, if dark { 95 } else { 80 }, 0.0, 0.9, 0.55, (0, 0, 0), None);
        c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
        if state == ToggleState::Mixed {
            let bar = mask_rounded(c.ss, x + 4.25, y + 6.25, 5.5, 1.5, 0.75);
            c.fill_mask(&bar, pal.glyph);
        } else {
            let pts = [(x + 3.2, y + 7.9), (x + 5.6, y + 11.1), (x + 10.6, y + 3.9)];
            c.stroke_polyline(&pts, 1.9, pal.glyph);
        }
    } else if dark {
        // Shadow clipped outside the shape: the alpha face must
        // composite over the window background, not its own shadow.
        let outer = mask_rounded(c.ss, x - 3.0, y - 3.0, size + 6.0, size + 6.0, 6.5);
        c.shadow(&m, 110, 0.0, 0.9, 0.5, (0, 0, 0), Some(&mask_ring(&outer, &m)));
        // White-alpha gradient face (asset alpha 46->73; fitted
        // 40->73 vs truth.png: 87 top -> 114 bottom on bg 57).
        // Absolute grays read too bright on darker panels.
        fill_grad_alpha(c, &m, true, 40, 73);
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
    radio_state(c, x, y, if checked { ToggleState::On } else { ToggleState::Off }, theme);
}

pub fn radio_mixed(c: &mut Canvas, x: f32, y: f32, theme: &ControlTheme) {
    radio_state(c, x, y, ToggleState::Mixed, theme);
}

pub fn radio_state(c: &mut Canvas, x: f32, y: f32, state: ToggleState, theme: &ControlTheme) {
    if theme.is_wacos() && !modern(theme) {
        wacos_radio(c, x, y, state, ControlState::Normal, theme);
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    if modern(theme) {
        // Tahoe measured: 16 diameter, flat accent (13,111,255)
        // on/mixed, white dot ~4-5, mixed bar 6.3x1.7pt centered,
        // off face 242 on white = black ~5% overlay (light, alpha 13).
        // Dark off white ~10% (measured, Notifications/Appearance,
        // alpha 26).
        let size = 16.0;
        let m = mask_ellipse(c.ss, x, y, size, size);
        if state != ToggleState::Off {
            c.fill_mask(&m, pal.fill);
            if state == ToggleState::Mixed {
                let (bw, bh) = if theme.generation == Generation::GoldenGate { (6.5, 2.0) } else { (6.3, 1.7) };
                let bar = mask_rounded(c.ss, x + (size - bw) / 2.0, y + (size - bh) / 2.0, bw, bh, bh / 2.0);
                c.fill_mask(&bar, (255, 255, 255));
            } else {
                let d = 4.8;
                let o = (size - d) / 2.0;
                c.fill_mask(&mask_ellipse(c.ss, x + o, y + o, d, d), (255, 255, 255));
            }
        } else {
            let a = if theme.generation == Generation::GoldenGate { 26 } else if dark { 26 } else { 13 };
            fill_alpha(c, &m, dark, a);
        }
        return;
    }
    let size = 14.0;
    let m = mask_ellipse(c.ss, x, y, size, size);
    if state != ToggleState::Off {
        c.shadow(&m, if dark { 95 } else { 80 }, 0.0, 0.9, 0.55, (0, 0, 0), None);
        c.grad_mask(&m, pal.blue_grad.0, pal.blue_grad.1);
        if state == ToggleState::Mixed {
            let bar = mask_rounded(c.ss, x + 4.25, y + 6.25, 5.5, 1.5, 0.75);
            c.fill_mask(&bar, pal.glyph);
            return;
        }
        let d = 5.5;
        let o = (size - d) / 2.0;
        c.fill_mask(&mask_ellipse(c.ss, x + o, y + o, d, d), pal.glyph);
    } else if dark {
        // Shadow clipped outside the shape: the alpha face must
        // composite over the window background, not its own shadow.
        let outer = mask_rounded(c.ss, x - 3.0, y - 3.0, size + 6.0, size + 6.0, 6.5);
        c.shadow(&m, 110, 0.0, 0.9, 0.5, (0, 0, 0), Some(&mask_ring(&outer, &m)));
        // White-alpha gradient face (asset alpha 46->73; fitted
        // 40->73 vs truth.png: 87 top -> 114 bottom on bg 57).
        // Absolute grays read too bright on darker panels.
        fill_grad_alpha(c, &m, true, 40, 73);
    } else {
        c.fill_mask(&m, gray(203));
        c.band(x, y, size, size, size / 2.0, y, 1.0, gray(180));
        c.fill_mask(&mask_ellipse(c.ss, x + 1.0, y + 1.0, size - 2.0, size - 2.0), gray(255));
        c.band(x, y, size, size, size / 2.0, y + 1.0, 1.0, gray(239));
        c.band(x, y, size, size, size / 2.0, y + size - 2.0, 1.0, gray(252));
    }
}

/// Checkbox with value (off/on/mixed) x interaction state
/// (Normal/Pressed/Disabled/Inactive). `checkbox_state` is the
/// Normal-state entry point and draws the identical idle picture.
///
/// State values by generation:
/// - Sequoia (Aqua/DarkAqua asset measurement, REPORT.md): pressed
///   on/mixed gradient darkens on light (#147DEB->#0066EB asset) and
///   lightens on dark (#24A0F2->#1F92E5), approximated here as an 8%
///   black/white overlay on the capture gradient (same rule as the
///   Sequoia default button; exact asset endpoints would break the
///   capture color system); pressed off body #F2F2F2 light / white
///   alpha ~92 dark; disabled on/mixed white face alpha 128 with
///   glyph #999999 alpha 160 light, translucent face with white
///   glyph alpha ~85 dark (face alpha unseparated: off gradient
///   reused, estimate); disabled off is the idle picture at alpha
///   128 light (approximated with alpha fills, bands omitted) and
///   white alpha 20->37 dark; inactive on/mixed white face with
///   #262626 glyph light, off-gradient face with white glyph alpha
///   225 dark; inactive off = idle (unseparated in the assets).
/// - Tahoe: disabled radio measured (on face (155,187,238) on card
///   247, off black ~5%); checkbox disabled reuses it (estimate),
///   dark disabled is an estimate (accent blended 60% toward the
///   dark background). Pressed (accent x0.85 on, face alpha 38/43
///   off) and inactive (GoldenGate-kit gray face/glyph) are
///   estimates, unmeasured for Tahoe.
/// - GoldenGate (kit): unchecked black/white 10% idle, 19% pressed,
///   5% disabled, 10% inactive; checked pressed black/white 8%
///   overlay (kit checkbox light reads 7%; unified to the 8% rule
///   used by every other GG pressed accent), disabled accent with
///   5% overlay at layer opacity 45% and glyph white opacity 50%,
///   inactive black 14% / white 10% face with black/white 70%
///   glyph.
pub fn checkbox_value_state(c: &mut Canvas, x: f32, y: f32, value: ToggleState,
                            state: ControlState, theme: &ControlTheme) {
    toggle_value_state(c, x, y, value, state, true, theme);
}

/// Radio button with value x interaction state; same state values
/// as `checkbox_value_state`.
pub fn radio_value_state(c: &mut Canvas, x: f32, y: f32, value: ToggleState,
                         state: ControlState, theme: &ControlTheme) {
    toggle_value_state(c, x, y, value, state, false, theme);
}

fn toggle_value_state(c: &mut Canvas, x: f32, y: f32, value: ToggleState,
                      state: ControlState, checkbox: bool, theme: &ControlTheme) {
    if theme.is_wacos() && !modern(theme) {
        if checkbox {
            wacos_checkbox(c, x, y, value, state, theme);
        } else {
            wacos_radio(c, x, y, value, state, theme);
        }
        return;
    }
    if state == ControlState::Normal {
        if checkbox {
            checkbox_state(c, x, y, value, theme);
        } else {
            radio_state(c, x, y, value, theme);
        }
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    let on = value != ToggleState::Off;
    // Glyph drawing shared by every state: (color, alpha).
    let glyph = |c: &mut Canvas, size: f32, color: Rgb, alpha: u8| {
        if value == ToggleState::Mixed {
            let (bw, bh) = if modern(theme) {
                if theme.generation == Generation::GoldenGate { (6.5, 2.0) } else { (6.3, 1.7) }
            } else { (5.5, 1.5) };
            let bar = mask_rounded(c.ss, x + (size - bw) / 2.0, y + (size - bh) / 2.0, bw, bh, bh / 2.0);
            fill_tint(c, &bar, color, alpha);
        } else if checkbox {
            let pts = if modern(theme) {
                [(x + 3.7, y + 8.8), (x + 7.0, y + 11.9), (x + 12.3, y + 4.4)]
            } else {
                [(x + 3.2, y + 7.9), (x + 5.6, y + 11.1), (x + 10.6, y + 3.9)]
            };
            c.stroke_polyline_alpha(&pts, 1.9, color, alpha);
        } else {
            let d = if modern(theme) { 4.8 } else { 5.5 };
            let o = (size - d) / 2.0;
            fill_tint(c, &mask_ellipse(c.ss, x + o, y + o, d, d), color, alpha);
        }
    };
    if modern(theme) {
        let size = 16.0;
        let m = if checkbox {
            mask_rounded(c.ss, x, y, size, size, 5.5)
        } else {
            mask_ellipse(c.ss, x, y, size, size)
        };
        let gg = theme.generation == Generation::GoldenGate;
        match (on, state) {
            (true, ControlState::Pressed) => {
                // GG kit 8% overlay; Tahoe estimate x0.85 (button rule).
                let face = if gg {
                    pressed_overlay(pal.fill, dark, 0.08)
                } else {
                    pressed_overlay(pal.fill, false, 0.15)
                };
                c.fill_mask(&m, face);
                glyph(c, size, (255, 255, 255), 255);
            }
            (true, ControlState::Disabled) => {
                if gg {
                    // Kit: accent + 5% overlay, layer opacity 45%,
                    // glyph white opacity 50%.
                    fill_tint(c, &m, pressed_overlay(pal.fill, dark, 0.05), 115);
                    glyph(c, size, (255, 255, 255), 128);
                } else if dark {
                    // Estimate: light measured face blended toward dark bg.
                    c.fill_mask(&m, blend(pal.fill, gray(30), 0.60));
                    glyph(c, size, (255, 255, 255), 255);
                } else {
                    // Tahoe disabled radio measured on card 247;
                    // checkbox reuses it (estimate).
                    c.fill_mask(&m, (155, 187, 238));
                    glyph(c, size, (255, 255, 255), 255);
                }
            }
            (true, ControlState::Inactive) => {
                // GG kit gray face + 70% glyph; Tahoe estimate (same).
                fill_alpha(c, &m, dark, if dark { 26 } else { 36 });
                glyph(c, size, if dark { (255, 255, 255) } else { (0, 0, 0) }, 179);
            }
            (false, ControlState::Pressed) => {
                // GG kit unchecked pressed 19%; Tahoe estimate 38/43.
                fill_alpha(c, &m, dark, if gg { 48 } else if dark { 43 } else { 38 });
            }
            (false, ControlState::Disabled) => {
                // GG kit unchecked disabled 5%; Tahoe measured off
                // black ~5% light, dark estimate white 5%.
                fill_alpha(c, &m, dark, 13);
            }
            _ => {
                // Inactive off = idle face (GG kit 10%; Tahoe idle alpha).
                let a = if gg || dark { 26 } else { 13 };
                fill_alpha(c, &m, dark, a);
            }
        }
        return;
    }
    // Sequoia asset states (see doc comment above).
    let size = 14.0;
    let m = if checkbox {
        mask_super(c.ss, x, y, size, size, 4.5)
    } else {
        mask_ellipse(c.ss, x, y, size, size)
    };
    match (on, state) {
        (true, ControlState::Pressed) => {
            c.shadow(&m, if dark { 95 } else { 80 }, 0.0, 0.9, 0.55, (0, 0, 0), None);
            c.grad_mask(&m,
                        pressed_overlay(pal.blue_grad.0, dark, 0.08),
                        pressed_overlay(pal.blue_grad.1, dark, 0.08));
            glyph(c, size, pal.glyph, 255);
        }
        (true, ControlState::Disabled) => {
            if dark {
                fill_grad_alpha(c, &m, true, 40, 73);
                glyph(c, size, (255, 255, 255), 85);
            } else {
                fill_tint(c, &m, gray(255), 128);
                glyph(c, size, gray(153), 160);
            }
        }
        (true, ControlState::Inactive) => {
            if dark {
                fill_grad_alpha(c, &m, true, 40, 73);
                glyph(c, size, (255, 255, 255), 225);
            } else {
                c.fill_mask(&m, gray(255));
                glyph(c, size, gray(38), 255);
            }
        }
        (false, ControlState::Pressed) => {
            if dark {
                fill_alpha(c, &m, true, 92);
            } else if checkbox {
                c.fill_mask(&mask_rounded(c.ss, x, y, size, size, 3.5), gray(242));
            } else {
                c.fill_mask(&m, gray(242));
            }
        }
        (false, ControlState::Disabled) => {
            if dark {
                fill_grad_alpha(c, &m, true, 20, 37);
            } else if checkbox {
                // Idle picture at alpha 128 (bands omitted, estimate).
                fill_tint(c, &mask_rounded(c.ss, x, y, size, size, 3.5), gray(203), 128);
                fill_tint(c, &mask_rounded(c.ss, x + 1.0, y + 1.0, size - 2.0, size - 2.0, 3.0), gray(255), 128);
            } else {
                fill_tint(c, &m, gray(203), 128);
                fill_tint(c, &mask_ellipse(c.ss, x + 1.0, y + 1.0, size - 2.0, size - 2.0), gray(255), 128);
            }
        }
        _ => {
            // Inactive off = idle (unseparated in the assets).
            if checkbox {
                checkbox_state(c, x, y, value, theme);
            } else {
                radio_state(c, x, y, value, theme);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwitchSize {
    Regular,
    Mini,
}

/// Switch, mini size on Tahoe/GG (36x16), regular on Sequoia (38x21).
/// Kept as the default entry point for the verification scene.
pub fn switch(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    let size = if modern(theme) { SwitchSize::Mini } else { SwitchSize::Regular };
    switch_sized(c, x, y, on, size, theme);
}

pub fn switch_regular(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    switch_sized(c, x, y, on, SwitchSize::Regular, theme);
}

pub fn switch_mini(c: &mut Canvas, x: f32, y: f32, on: bool, theme: &ControlTheme) {
    switch_sized(c, x, y, on, SwitchSize::Mini, theme);
}

pub fn switch_sized(c: &mut Canvas, x: f32, y: f32, on: bool, size: SwitchSize, theme: &ControlTheme) {
    let value = if on { ToggleState::On } else { ToggleState::Off };
    switch_state(c, x, y, value, ControlState::Normal, size, false, theme);
}

/// Switch sizes shared by both styles: Sequoia regular 38x21 (20 pt knob) and
/// mini 26x15 (13 pt knob); Tahoe regular 44x20 / mini 36x16; GoldenGate
/// regular 54x24 / mini 36x16 (kit geometry).
pub fn switch_size_for(theme: &ControlTheme, mini: bool) -> (f32, f32) {
    match (theme.generation, mini) {
        (Generation::Sequoia, false) => (38.0, 21.0),
        (Generation::Sequoia, true) => (26.0, 15.0),
        (Generation::GoldenGate, false) => (54.0, 24.0),
        (Generation::GoldenGate, true) => (36.0, 16.0),
        (_, false) => (44.0, 20.0),
        (_, true) => (36.0, 16.0),
    }
}

/// Regular switch size for the theme's style.
pub fn switch_size(theme: &ControlTheme) -> (f32, f32) {
    switch_size_for(theme, false)
}

/// Mini switch size for the theme's style.
pub fn switch_size_mini(theme: &ControlTheme) -> (f32, f32) {
    switch_size_for(theme, true)
}

/// Switch with the knob at position `pos` (0 = off side, 1 = on side): the knob
/// slides between the two rest positions and the track cross-fades from the
/// off color to the on color, so apps that animate toggles can pass their
/// animation progress. Static on/off are `pos = 1.0` / `pos = 0.0`.
/// In the WacOS style this is the real drawing used by windows; in the
/// Measured style the static switch picture is used.
pub fn switch_pos_state(c: &mut Canvas, x: f32, y: f32, on: bool, pos: f32, state: ControlState, theme: &ControlTheme) {
    let value = if on { ToggleState::On } else { ToggleState::Off };
    switch_render(c, x, y, value, state, SwitchSize::Regular, false, pos, theme);
}

/// Mini switch with the knob at position `pos` (0 = off side, 1 = on side).
pub fn switch_mini_pos_state(c: &mut Canvas, x: f32, y: f32, on: bool, pos: f32, state: ControlState, theme: &ControlTheme) {
    let value = if on { ToggleState::On } else { ToggleState::Off };
    switch_render(c, x, y, value, state, SwitchSize::Mini, false, pos, theme);
}

/// Switch with value (off/on/mixed) x interaction (idle=Normal /
/// clicked=Pressed / Disabled). `glyphs` draws the I/O marks (○ off,
/// │ on, ─ mixed); they appear only with the On/Off-labels
/// accessibility setting, so the default entry points keep them off.
///
/// Tahoe regular measured from the user-supplied 3x3 reference
/// (598x270, track 148x67px = 44x20pt at 3.36px/pt, knob 87x54px =
/// 26x16pt): idle on/mixed track accent (13,110,253), off track
/// 239-240 on white (black ~6%); clicked track darkens (on
/// (11,94,217) = accent x0.85, off 219-222 = black ~13%) and the
/// knob turns to glass: same 26x16 extent (no expansion), interior
/// shows the pressed track color, ~0.9pt white edge highlight
/// (231,239,252 -> 99,153,231 over blue); disabled on track
/// (223,235,253) knob (240,246,255), off track 247-248 knob 252.
/// Glyphs: ○ dia 5.1pt stroke 0.9pt gray 182 (clicked 162,
/// disabled 218), │ 1.5x8.0pt white, ─ 7.7x1.8pt white, center
/// 8.9pt from the track end opposite the knob. Mixed knob sits at
/// the on position.
pub fn switch_state(
    c: &mut Canvas,
    x: f32,
    y: f32,
    value: ToggleState,
    state: ControlState,
    size: SwitchSize,
    glyphs: bool,
    theme: &ControlTheme,
) {
    let pos = if value == ToggleState::Off { 0.0 } else { 1.0 };
    switch_render(c, x, y, value, state, size, glyphs, pos, theme);
}

/// Shared switch renderer with knob animation position (`pos` 0 = off side,
/// 1 = on side). Real windows animate `pos`; static on/off use 1/0 and
/// reproduce the measured pictures. Sequoia keeps its opaque circle knob and
/// asset state colors; Tahoe/Golden Gate use the measured track/glass knob
/// geometry and pressed glass states.
#[allow(clippy::too_many_arguments)]
fn switch_render(
    c: &mut Canvas,
    x: f32,
    y: f32,
    value: ToggleState,
    state: ControlState,
    size: SwitchSize,
    glyphs: bool,
    pos: f32,
    theme: &ControlTheme,
) {
    let dark = theme.dark();
    let pal = theme.palette();
    let on = value != ToggleState::Off;
    let pos = pos.clamp(0.0, 1.0);
    if modern(theme) {
        // Tahoe regular 44x20 knob 26x16 inset 2, mini 36x16 knob
        // 21x13 inset 1.5 (measured). GoldenGate regular is the kit
        // value 54x24 knob 32x20 inset 2 (kit geometry, unmeasured on
        // device: estimate); GG mini 36x16 matches the kit.
        let gg_regular = theme.generation == Generation::GoldenGate
            && size == SwitchSize::Regular;
        let (w, h) = if gg_regular {
            (54.0, 24.0)
        } else {
            match size {
                SwitchSize::Regular => (44.0, 20.0),
                SwitchSize::Mini => (36.0, 16.0),
            }
        };
        let (kw, kh, inset) = if gg_regular {
            (32.0, 20.0, 2.0)
        } else {
            match size {
                SwitchSize::Regular => (26.0, 16.0, 2.0),
                SwitchSize::Mini => (21.0, 13.0, 1.5),
            }
        };
        let m = mask_rounded(c.ss, x, y, w, h, h / 2.0);
        // Track. GG kit pressed: black/white 8% overlay; Tahoe clicked x0.85.
        let gg = theme.generation == Generation::GoldenGate;
        let off_alpha = if gg {
            match state { ControlState::Pressed => 48, _ => 26 }
        } else {
            match state {
                ControlState::Pressed => if dark { 51 } else { 34 },
                ControlState::Disabled => if dark { 13 } else { 8 },
                _ => if dark { 26 } else { 16 },
            }
        };
        let track_color = match state {
            ControlState::Pressed if gg => pressed_overlay(pal.fill, dark, 0.08),
            ControlState::Pressed => pressed_overlay(pal.fill, false, 0.15),
            ControlState::Disabled if gg => pal.fill,
            ControlState::Disabled => blend(pal.fill, if dark { gray(30) } else { gray(255) }, 0.88),
            _ => pal.fill,
        };
        // Inactive window: accent is removed (HIG appearsActive rule).
        // Tahoe on-track measured on a background window: light
        // 208-212 on card 247 = black ~15% (alpha 38), dark 71-73 on
        // card ~46 = white ~12% (alpha 31), knob 255 light / 228
        // dark. GoldenGate reuses these values (estimate, unmeasured;
        // kit inactive reads black/white 10%).
        let on_alpha = if state == ControlState::Inactive {
            if gg { 26 } else if dark { 31 } else { 38 }
        } else {
            255
        };
        let draw_on = |c: &mut Canvas, scale: f32| {
            let a = (on_alpha as f32 * scale).round().clamp(0.0, 255.0) as u8;
            if state == ControlState::Inactive {
                fill_alpha(c, &m, dark, a);
            } else {
                c.fill_mask_rgba(&m, Rgba::opaque(track_color).with_alpha(a));
            }
        };
        if pos <= 0.001 {
            fill_alpha(c, &m, dark, off_alpha);
        } else if pos >= 0.999 {
            draw_on(c, 1.0);
        } else {
            fill_alpha(c, &m, dark, off_alpha);
            draw_on(c, pos);
        }
        // I/O glyph on the exposed track end.
        if glyphs {
            let gx = if on { x + h * 0.445 } else { x + w - h * 0.445 };
            let gy = y + h / 2.0;
            let s = h / 20.0;
            let gc = match (on, state) {
                // Inactive glyph color unmeasured (estimate: same gray
                // as the off glyph, since the track is gray).
                (true, ControlState::Inactive) => gray(if dark { 170 } else { 182 }),
                (true, ControlState::Disabled) => blend(pal.fill, gray(255), 0.93),
                (true, _) => gray(252),
                (false, ControlState::Pressed) => gray(if dark { 150 } else { 162 }),
                (false, ControlState::Disabled) => gray(if dark { 110 } else { 218 }),
                (false, _) => gray(if dark { 170 } else { 182 }),
            };
            match value {
                ToggleState::Off => {
                    let d = 5.1 * s;
                    let outer = mask_ellipse(c.ss, gx - d / 2.0, gy - d / 2.0, d, d);
                    let id = d - 2.2 * s;
                    let inner = mask_ellipse(c.ss, gx - id / 2.0, gy - id / 2.0, id, id);
                    c.fill_mask(&mask_ring(&outer, &inner), gc);
                }
                ToggleState::On => {
                    let (gw, gh) = (1.5 * s, 8.0 * s);
                    c.fill_mask(&mask_rounded(c.ss, gx - gw / 2.0, gy - gh / 2.0, gw, gh, gw / 2.0), gc);
                }
                ToggleState::Mixed => {
                    let (gw, gh) = (7.7 * s, 1.8 * s);
                    c.fill_mask(&mask_rounded(c.ss, gx - gw / 2.0, gy - gh / 2.0, gw, gh, gh / 2.0), gc);
                }
            }
        }
        // Knob.
        let off_kx = x + inset;
        let on_kx = x + w - inset - kw;
        let kx = off_kx + (on_kx - off_kx) * pos;
        let ky = y + inset;
        let knob = mask_rounded(c.ss, kx, ky, kw, kh, kh / 2.0);
        match state {
            ControlState::Pressed => {
                // Liquid Glass knob: no expansion, translucent interior
                // (pressed track shows through), white edge highlight
                // ring ~0.9pt, soft inner shadow at the bottom.
                if on {
                    c.fill_mask(&knob, track_color);
                }
                // off: interior is the pressed track itself (222),
                // no extra fill (measured).
                let inner = mask_rounded(c.ss, kx + 0.9, ky + 0.9, kw - 1.8, kh - 1.8, (kh - 1.8) / 2.0);
                let edge = mask_ring(&knob, &inner);
                let data: Vec<u8> = edge.data.iter().map(|v| (*v as u32 * 190 / 255) as u8).collect();
                c.paste_mask(&data, edge.w, edge.h, edge.ox, edge.oy, (255, 255, 255));
                let inner2 = mask_rounded(c.ss, kx + 0.45, ky + 0.45, kw - 0.9, kh - 0.9, (kh - 0.9) / 2.0);
                let edge2 = mask_ring(&knob, &inner2);
                let data2: Vec<u8> = edge2.data.iter().map(|v| (*v as u32 * 120 / 255) as u8).collect();
                c.paste_mask(&data2, edge2.w, edge2.h, edge2.ox, edge2.oy, (255, 255, 255));
                c.shadow(&knob, 40, 0.0, 0.6, 0.7, (0, 0, 0), Some(&mask_ring(&m, &knob)));
            }
            _ => {
                let shadow_alpha = if state == ControlState::Disabled { 8 } else if dark { 50 } else { 18 };
                c.shadow(&knob, shadow_alpha, 0.0, 0.8, 0.8, (0, 0, 0), None);
                let knob_color = match (state, dark) {
                    // Inactive dark knob 228 measured (Tahoe background
                    // window); GG estimate. Light stays 255 (measured).
                    (ControlState::Inactive, true) if on => gray(228),
                    (ControlState::Disabled, false) => {
                        if on { blend(pal.fill, gray(255), 0.94) } else { gray(252) }
                    }
                    (ControlState::Disabled, true) => gray(200),
                    (_, false) => gray(255),
                    (_, true) if theme.generation == Generation::GoldenGate => gray(217),
                    (_, true) => gray(235),
                };
                c.fill_mask(&knob, knob_color);
            }
        }
        return;
    }
    // Sequoia regular 38x21 knob 20 (measured); mini 26x15 knob 13
    // (kit dimensions, knob diameter unmeasured).
    // State colors from DarkAqua/Aqua.car asset measurement
    // (REPORT.md): off track is a white-alpha 26 fill on dark
    // (black-alpha 26 on light) -- 77 on truth bg 57, ~57 on a 34
    // panel; absolute grays read too bright on darker panels.
    // Pressed off alpha 41, disabled off alpha 7 / on blue-gradient
    // alpha 128 / knob white alpha 64 (dark) or 128 (light) / border
    // alpha ~21, inactive on white-alpha 64 (dark) or gray gradient
    // #A8A8A8->#B9B9B9 (light). Normal on gradient and knob white 255
    // both modes: Sequoia catalog slider knob is 255 dark; the Ventura
    // capture knob 205 must not be used here.
    let (w, h, knob_d) = match size {
        SwitchSize::Regular => (38.0, 21.0, 20.0),
        SwitchSize::Mini => (26.0, 15.0, 13.0),
    };
    let r = h / 2.0 + 0.5;
    let m = mask_rounded(c.ss, x, y, w, h, r);
    let off_alpha = match state {
        ControlState::Pressed => 41,
        ControlState::Disabled => 7,
        _ => 26,
    };
    let draw_on = |c: &mut Canvas, scale: f32| {
        let a = |v: u8| (v as f32 * scale).round().clamp(0.0, 255.0) as u8;
        match state {
            ControlState::Disabled => grad_mask_alpha(c, &m, pal.switch_grad.0, pal.switch_grad.1, a(128)),
            ControlState::Inactive => {
                if dark {
                    fill_alpha(c, &m, true, a(64));
                } else {
                    c.grad_mask_rgba(
                        &m,
                        Rgba::opaque(gray(168)).with_alpha(a(255)),
                        Rgba::opaque(gray(185)).with_alpha(a(255)),
                    );
                }
            }
            ControlState::Pressed => {
                let (top, bottom) = (
                    pressed_overlay(pal.switch_grad.0, dark, 0.08),
                    pressed_overlay(pal.switch_grad.1, dark, 0.08),
                );
                c.grad_mask_rgba(
                    &m,
                    Rgba::opaque(top).with_alpha(a(255)),
                    Rgba::opaque(bottom).with_alpha(a(255)),
                );
            }
            _ => {
                c.grad_mask_rgba(
                    &m,
                    Rgba::opaque(pal.switch_grad.0).with_alpha(a(255)),
                    Rgba::opaque(pal.switch_grad.1).with_alpha(a(255)),
                );
            }
        }
    };
    if pos <= 0.001 {
        fill_alpha(c, &m, dark, off_alpha);
    } else if pos >= 0.999 {
        draw_on(c, 1.0);
    } else {
        fill_alpha(c, &m, dark, off_alpha);
        draw_on(c, pos);
    }
    if dark {
        // inner rim: left/right/bottom 1px, white alpha ~40
        // (disabled ~21), no top edge
        let rim_alpha: u32 = if state == ControlState::Disabled { 21 } else { 40 };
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
                    rim[j * m.w + i] = (rim[j * m.w + i] as u32 * rim_alpha / 255) as u8;
                }
            }
        }
        c.paste_mask(&rim, m.w, m.h, m.ox, m.oy, (255, 255, 255));
    }
    let kx = x + 1.0 + pos * (w - knob_d - 2.0);
    // knob centred vertically (the track is 21 high and the knob 20: 0.5 top/bottom)
    let ky = y + (h - knob_d) / 2.0;
    let knob = mask_ellipse(c.ss, kx, ky, knob_d, knob_d);
    let shadow_alpha = if state == ControlState::Disabled { 28 } else if dark { 64 } else { 105 };
    c.shadow(&knob, shadow_alpha, 0.0, 1.1, 0.5, (0, 0, 0), None);
    match state {
        ControlState::Disabled => {
            // Knob white alpha 64 (dark) / 128 (light) over the track.
            fill_tint(c, &knob, gray(255), if dark { 64 } else { 128 });
        }
        ControlState::Pressed => c.fill_mask(&knob, gray(240)),
        ControlState::Inactive if dark => c.fill_mask(&knob, gray(228)),
        _ => c.fill_mask(&knob, gray(255)),
    }
}

/// Blend `a` toward `b` by `t` (0 = a, 1 = b).
fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * t).round().clamp(0.0, 255.0) as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

/// Mask difference outer - inner (both in pt coordinates via ox/oy).
fn mask_ring(outer: &Mask, inner: &Mask) -> Mask {
    let mut data = outer.data.clone();
    for j in 0..outer.h {
        for i in 0..outer.w {
            let (ix, iy) = (outer.ox + i as i32 - inner.ox, outer.oy + j as i32 - inner.oy);
            if ix >= 0 && iy >= 0 && (ix as usize) < inner.w && (iy as usize) < inner.h {
                let iv = inner.data[iy as usize * inner.w + ix as usize] as u32;
                let ov = data[j * outer.w + i] as u32;
                data[j * outer.w + i] = (ov * (255 - iv) / 255) as u8;
            }
        }
    }
    Mask { data, w: outer.w, h: outer.h, ox: outer.ox, oy: outer.oy }
}


/// Box-blur a mask edge (glass knob soft rim), sigma in pt approx.
fn blur_mask(m: &Mask, ss: usize, sigma_pt: f32) -> Mask {
    let r = ((sigma_pt * ss as f32) as i32).max(1);
    let pad = r as usize;
    let (w, h) = (m.w + 2 * pad, m.h + 2 * pad);
    let mut src = vec![0u32; w * h];
    for j in 0..m.h {
        for i in 0..m.w {
            src[(j + pad) * w + i + pad] = m.data[j * m.w + i] as u32;
        }
    }
    for _ in 0..2 {
        let mut tmp = vec![0u32; w * h];
        for j in 0..h {
            for i in 0..w {
                let (mut sum, mut n) = (0u32, 0u32);
                for d in -r..=r {
                    let x = i as i32 + d;
                    if x >= 0 && (x as usize) < w {
                        sum += src[j * w + x as usize]; n += 1;
                    }
                }
                tmp[j * w + i] = sum / n.max(1);
            }
        }
        for j in 0..h {
            for i in 0..w {
                let (mut sum, mut n) = (0u32, 0u32);
                for d in -r..=r {
                    let y = j as i32 + d;
                    if y >= 0 && (y as usize) < h {
                        sum += tmp[y as usize * w + i]; n += 1;
                    }
                }
                src[j * w + i] = sum / n.max(1);
            }
        }
    }
    Mask {
        data: src.iter().map(|v| (*v).min(255) as u8).collect(),
        w, h, ox: m.ox - r, oy: m.oy - r,
    }
}

/// Slider size class. The knob is a Liquid Glass capsule in every
/// modern (Tahoe/GoldenGate) size class and state; only its extent
/// changes: idle/disabled/inactive share the rest extent, pressed
/// expands (regular Tahoe 20x16 -> 29x23 measured in the user
/// reference, GG kit 20x16 -> 25x20; small scales by the same ratio,
/// estimate; large is already the 29x23 reference extent in all
/// states). Earlier code mixed three pictures: idle was an opaque
/// 20x16 ellipse, pressed/disabled a 29x23 glass capsule, inactive
/// (via slider_state) the glass capsule, small an ellipse with the
/// regular glass tint, and dark an opaque gray ellipse in all
/// states. That is the inconsistency this size-class split removes:
/// the user reference sheet (track 6pt, knob 29x23 in
/// idle/clicked/disabled alike) is the large class, settings
/// Trackpad/Charge Limit (track 6, knob ~40x32px @2.00 = 20x16) is
/// regular, Finder bottom bar (track 4, knob 17x13.5) is small.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderSize { Small, Regular, Large }

/// Slider, regular size: track extent x..x+w at y, value 0..=1.
/// The fill runs under the knob and ends at the knob center; the
/// unfilled track starts at the center.
pub fn slider(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, ControlState::Normal, 0, theme, SliderSize::Regular);
}

/// Slider, small/mini size (track 4, knob 17x13.5 rest extent).
pub fn slider_small(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, ControlState::Normal, 0, theme, SliderSize::Small);
}

/// Slider, large size: the user-reference picture (track 6, glass
/// knob 29x23 in idle/clicked/disabled alike, value 0.40 there).
pub fn slider_large(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, ControlState::Normal, 0, theme, SliderSize::Large);
}

/// Slider with interaction state and optional tick marks. `ticks` is
/// the tick-mark count (0 or 1 = none; display is opt-in, NSSlider
/// numberOfTickMarks-style, no default). Tahoe large states measured
/// from the user reference (white bg, track 6pt = 23px at
/// 3.83px/pt, track width ~152pt): fill idle accent (13,111,254),
/// clicked accent x0.85 (11,94,215), disabled accent ~18%
/// (212,224,243); unfilled 242 in all states (black 5%); ticks 11
/// dots dia ~2.4x2.8pt, center 7.3pt below track center, gray 190
/// (black 25%), disabled 227 (black 11%). Knob face is a horizontal
/// gradient, dense pale blue on the fill side (239,246,254) fading
/// to (251,252,253), white rim top/bottom (253), soft edge;
/// clicked shows Liquid Glass refraction of the fill inside the
/// knob (approximated with a clipped, blurred accent blob, no real
/// refraction). The same glass recipe (soft edge, white face alpha,
/// accent tint fading from the fill side, rim ring, shadow
/// dy/sigma 0.9) applies to every modern size/state/mode; only the
/// alphas step down for disabled/inactive and the face alpha is
/// lower in dark so the fill/track boundary stays visible through
/// the knob (dark knob 235 over the sheet, GG kit #DEDEDE).
/// Dark clicked/disabled/inactive and small/regular pressed are
/// estimates from these rules, unmeasured.
pub fn slider_state(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32,
                    state: ControlState, ticks: u32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, state, ticks, theme, SliderSize::Regular);
}

pub fn slider_small_state(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32,
                          state: ControlState, ticks: u32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, state, ticks, theme, SliderSize::Small);
}

pub fn slider_large_state(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32,
                          state: ControlState, ticks: u32, theme: &ControlTheme) {
    slider_impl(c, x, y, w, value, state, ticks, theme, SliderSize::Large);
}

fn slider_impl(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32,
               state: ControlState, ticks: u32, theme: &ControlTheme,
               size: SliderSize) {
    let dark = theme.dark();
    let pal = theme.palette();
    let disabled = state == ControlState::Disabled;
    let pressed = state == ControlState::Pressed;
    let gg = theme.generation == Generation::GoldenGate;
    // Rest extent per size class; pressed expands regular/small to
    // the glass extent, large is already there. Disabled/inactive
    // keep the rest extent (reference disabled knob = idle extent).
    let (th, knob_w, knob_h) = if modern(theme) {
        match (size, pressed) {
            (SliderSize::Small, false) => (4.0, 17.0, 13.5),
            (SliderSize::Small, true) => (4.0, 24.5, 19.5),
            (SliderSize::Regular, false) => (6.0, 20.0, 16.0),
            (SliderSize::Regular, true) if gg => (6.0, 25.0, 20.0),
            (SliderSize::Regular, true) => (6.0, 29.0, 23.0),
            (SliderSize::Large, _) => (6.0, 29.0, 23.0),
        }
    } else {
        (4.0, 20.0, 20.0) // Sequoia track 4, knob 20 circle
    };
    if modern(theme) {
        // Unfilled alpha is state-independent: Tahoe light black 5%
        // (242 on white, measured in idle/clicked/disabled alike),
        // Tahoe dark white ~10% (screenshot estimate), GG kit
        // black/white 10% (alpha 26) in all states.
        fill_alpha(c, &mask_rounded(c.ss, x, y, w, th, th / 2.0), dark,
                   if gg || dark { 26 } else { 13 });
    } else {
        // Sequoia unfilled track is an alpha fill (asset: white 26
        // dark / black 13 light; disabled 13 / 7).
        fill_alpha(c, &mask_rounded(c.ss, x, y, w, th, th / 2.0), dark,
                   if disabled { if dark { 13 } else { 7 } } else if dark { 26 } else { 13 });
    }
    // Sequoia asset rule: pressed/disabled change the knob only, the
    // fill is unchanged. Tahoe pressed fill is accent x0.85,
    // disabled accent ~18%; GG kit pressed/disabled are 8% / 2-3%
    // overlays. Inactive fill grays to black/white 10% (GG kit
    // value; Tahoe inactive slider unmeasured, estimate).
    let fill_color = match state {
        ControlState::Pressed if gg && modern(theme) => pressed_overlay(pal.fill, dark, 0.08),
        ControlState::Pressed if modern(theme) => pressed_overlay(pal.fill, false, 0.15),
        ControlState::Disabled if gg && modern(theme) => pressed_overlay(pal.fill, dark, if dark { 0.03 } else { 0.02 }),
        ControlState::Disabled if modern(theme) => blend(pal.fill, if dark { gray(30) } else { gray(243) }, if dark { 0.82 } else { 0.88 }),
        _ => pal.fill,
    };
    // The knob centre travels inside the track (half a knob of inset at both ends), and the fill ends at the
    // knob centre (it passes under the knob). Previously cx = x + w*value let the knob hang outside at 0/1 and
    // left only a dot of fill near 0.
    let v = value.clamp(0.0, 1.0);
    let travel = (w - knob_w).max(0.0);
    let cx = x + knob_w / 2.0 + travel * v;
    let fill_w = (cx - x).max(0.0);
    let fill_mask = mask_rounded(c.ss, x, y, fill_w, th, th / 2.0);
    if state == ControlState::Inactive {
        fill_alpha(c, &fill_mask, dark, 26);
    } else {
        c.fill_mask(&fill_mask, fill_color);
    }
    if ticks >= 2 {
        let alpha = if disabled { 27 } else { 65 };
        for i in 0..ticks {
            let tx = x + knob_w / 2.0 + travel * i as f32 / (ticks - 1) as f32;
            let cy = y + th / 2.0 + 7.3;
            fill_alpha(c, &mask_ellipse(c.ss, tx - 1.2, cy - 1.4, 2.4, 2.8), dark, alpha);
        }
    }
    let kx = cx - knob_w / 2.0;
    let ky = y + th / 2.0 - knob_h / 2.0;
    if !modern(theme) {
        // Sequoia: opaque circle knob, asset state colors.
        let knob = mask_ellipse(c.ss, kx, ky, knob_w, knob_h);
        c.shadow(&knob, if dark { 115 } else { 100 }, 0.0, 1.1, 0.5, (0, 0, 0), None);
        match state {
            ControlState::Pressed if dark => fill_tint(c, &knob, gray(255), 158),
            ControlState::Pressed => c.fill_mask(&knob, gray(240)),
            ControlState::Disabled => fill_tint(c, &knob, gray(255), if dark { 32 } else { 128 }),
            _ => c.fill_mask(&knob, gray(255)),
        }
        return;
    }
    // Modern glass knob, one recipe for all sizes/states/modes.
    // Shadow: dy/sigma 0.9 everywhere; alpha steps by state only
    // (pressed strongest, disabled weakest), dark stronger than
    // light at the same state.
    let shadow_alpha = match (state, dark) {
        (ControlState::Pressed, true) => 80,
        (ControlState::Pressed, false) => 65,
        (ControlState::Disabled, _) => 18,
        (ControlState::Inactive, true) => 45,
        (ControlState::Inactive, false) => 35,
        (_, true) => 70,
        (_, false) => 55,
    };
    let knob = mask_rounded(c.ss, kx, ky, knob_w, knob_h, knob_h / 2.0);
    c.shadow(&knob, shadow_alpha, 0.0, 0.9, 0.9, (0, 0, 0), None);
    // Face: white alpha over fill/track. Light idle/pressed 244
    // (measured gradient 239..251 on white), disabled 120
    // (measured (232,239,248)->247), inactive 200 (estimate).
    // Dark face alpha is lower so the boundary under the knob
    // center stays visible: idle/pressed 215 (knob ~235 over the
    // sheet), disabled 90, inactive 150 (estimates).
    // Rest-extent regular/small idle is opaque (settings measured
    // white 255 light / gray ~224 dark, no tint); the translucent
    // gradient face is the large class and the pressed expansion.
    let glass = pressed || size == SliderSize::Large;
    let face_alpha = match (state, dark) {
        (ControlState::Disabled, true) => 90,
        (ControlState::Disabled, false) => 120,
        (ControlState::Inactive, _) => 255,
        _ if !glass => 255,
        (_, true) => 215,
        (_, false) => 244,
    };
    let face_color = if dark && !glass {
        if gg { gray(222) } else { gray(235) }
    } else if state == ControlState::Inactive {
        if dark { gray(228) } else { gray(245) }
    } else {
        gray(255)
    };
    let soft = if glass { blur_mask(&knob, c.ss, 0.7) } else { mask_rounded(c.ss, kx, ky, knob_w, knob_h, knob_h / 2.0) };
    fill_tint(c, &soft, face_color, face_alpha);
    // Accent tint fading from the fill (left) side; none when
    // inactive (accent removed), weaker when disabled.
    let tint_max = match (state, dark) {
        (ControlState::Inactive, _) => 0.0,
        _ if !glass && !disabled => 0.0,
        (ControlState::Disabled, true) => 6.0,
        (ControlState::Disabled, false) => 10.0,
        (_, true) => 18.0,
        (_, false) => 24.0,
    };
    if tint_max > 0.0 {
        let mut tint = soft.data.clone();
        for j in 0..soft.h {
            for i in 0..soft.w {
                let f = 1.0 - i as f32 / soft.w.max(1) as f32;
                let a = tint_max * f * f;
                tint[j * soft.w + i] =
                    (soft.data[j * soft.w + i] as f32 * a / 255.0) as u8;
            }
        }
        c.paste_mask(&tint, soft.w, soft.h, soft.ox, soft.oy, (110, 165, 255));
    }
    // Rim ring: outer mask minus inset mask, white highlight.
    let rim_alpha = match (state, dark) {
        _ if !glass && !disabled => 0,
        (ControlState::Disabled, true) => 40,
        (ControlState::Disabled, false) => 70,
        (ControlState::Inactive, true) => 50,
        (ControlState::Inactive, false) => 80,
        (_, true) => 90,
        (_, false) => 150,
    };
    let inner = mask_rounded(c.ss, kx + 0.9, ky + 0.9,
                             knob_w - 1.8, knob_h - 1.8, knob_h / 2.0 - 0.9);
    let mut ring = vec![0u8; knob.w * knob.h];
    for j in 0..knob.h {
        for i in 0..knob.w {
            let gx = knob.ox + i as i32 - inner.ox;
            let gy = knob.oy + j as i32 - inner.oy;
            let iv = if gx >= 0 && gy >= 0
                && (gx as usize) < inner.w && (gy as usize) < inner.h {
                inner.data[gy as usize * inner.w + gx as usize] as u32
            } else { 0 };
            ring[j * knob.w + i] =
                (knob.data[j * knob.w + i] as u32 * (255 - iv) / 255) as u8;
        }
    }
    let ring = blur_mask(&Mask { data: ring, w: knob.w, h: knob.h,
                                 ox: knob.ox, oy: knob.oy }, c.ss, 0.5);
    fill_tint(c, &ring, gray(255), rim_alpha);
    if pressed {
        // Liquid Glass refraction approximation: the fill bends into
        // the left half of the glass knob as a soft accent blob,
        // blurred before clipping so its edge is not hard.
        let blob = blur_mask(&mask_ellipse(c.ss, kx - knob_w * 0.08, ky + knob_h * 0.22,
                                           knob_w * 0.66, knob_h * 0.56), c.ss, 1.2);
        let mut data = vec![0u8; blob.w * blob.h];
        for j in 0..blob.h {
            for i in 0..blob.w {
                let gx = blob.ox + i as i32 - knob.ox;
                let gy = blob.oy + j as i32 - knob.oy;
                if gx >= 0 && gy >= 0 && (gx as usize) < knob.w && (gy as usize) < knob.h {
                    let kv = knob.data[gy as usize * knob.w + gx as usize];
                    data[j * blob.w + i] =
                        (blob.data[j * blob.w + i] as u32 * kv as u32 / 255) as u8;
                }
            }
        }
        let clipped = Mask { data, w: blob.w, h: blob.h, ox: blob.ox, oy: blob.oy };
        fill_tint(c, &clipped, fill_color, 235);
        let core = blur_mask(&mask_ellipse(c.ss, kx + knob_w * 0.10, ky + knob_h * 0.34,
                                           knob_w * 0.34, knob_h * 0.32), c.ss, 1.0);
        fill_tint(c, &core, fill_color, 120);
    }
}

/// Linear progress bar. Tahoe measured (dark settings + AppKit
/// catalog light/dark): fill height 8, track height 7 centered on the
/// fill, track black ~6% light (232 on card 247, edge 216) / white
/// ~7.5% dark (54 on card 37, edge 62), fill flat accent. `y` is the
/// fill top. GG kit height 10, Sequoia 6 (catalog track 226 light).
pub fn progress(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    progress_state(c, x, y, w, value, ControlState::Normal, theme);
}

/// Progress bar with interaction state. Inactive fill: Sequoia
/// asset #B9B9B9 light / white alpha 64 dark; GoldenGate kit black
/// 10% light / white 25% dark; Tahoe reuses the kit values
/// (estimate, unmeasured). Disabled fill is accent alpha 64
/// (estimate, segmented-disabled rule); pressed = idle (a progress
/// bar takes no press).
pub fn progress_state(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32,
                      state: ControlState, theme: &ControlTheme) {
    if theme.is_wacos() {
        wacos_progress(c, x, y, w, value, theme);
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    let (fill_h, track_h, track) = match theme.generation {
        Generation::Tahoe => (
            8.0,
            7.0,
            if dark { gray(54) } else { gray(232) },
        ),
        Generation::GoldenGate => (10.0, 10.0, if dark { gray(77) } else { gray(225) }),
        Generation::Sequoia => (6.0, 6.0, if dark { gray(77) } else { gray(225) }),
    };
    let ty = y + (fill_h - track_h) / 2.0;
    if modern(theme) {
        // Track alpha overlay. Tahoe catalog measured: light track 232
        // on card 247 (black ~6%) with 216 edge rows, dark track 54 on
        // card 37 (white ~7.5%) with 62 edge rows; the earlier dark
        // settings value #403736 was warm/card-dependent. GG kit:
        // black 6% light / white 8% dark.
        let track_mask = mask_rounded(c.ss, x, ty, w, track_h, track_h / 2.0);
        fill_alpha(c, &track_mask, dark, if theme.generation == Generation::GoldenGate { if dark { 20 } else { 15 } } else if dark { 19 } else { 15 });
        if theme.generation == Generation::GoldenGate {
            // GG kit border 0.5 inside: black 7% light / white 4% dark.
            let inner = mask_rounded(c.ss, x + 0.5, ty + 0.5, w - 1.0, track_h - 1.0,
                                      track_h / 2.0 - 0.5);
            fill_alpha(c, &mask_ring(&track_mask, &inner), dark, if dark { 10 } else { 18 });
        }
        if theme.generation == Generation::Tahoe {
            // Edge ring: measured edge 216 light (card 247) / 62 dark
            // (card 37) is the TOTAL overlay (black ~12.5% / white
            // ~11.5%), so the ring drawn over the track (alpha 15/19)
            // only adds the remainder: alpha 18 light / 11 dark.
            // Drawing the total again double-counted the track.
            let inner = mask_rounded(c.ss, x + 0.5, ty + 0.5, w - 1.0, track_h - 1.0,
                                      track_h / 2.0 - 0.5);
            fill_alpha(c, &mask_ring(&track_mask, &inner), dark, if dark { 11 } else { 18 });
        }
    } else {
        // Sequoia track alpha fill (white 26 dark / black 13 light).
        let _ = track;
        fill_alpha(c, &mask_rounded(c.ss, x, ty, w, track_h, track_h / 2.0), dark,
                   if dark { 26 } else { 13 });
    }
    let fill_mask = mask_rounded(c.ss, x, y, w * value.clamp(0.0, 1.0), fill_h, fill_h / 2.0);
    match state {
        ControlState::Inactive => match (theme.generation, dark) {
            (Generation::Sequoia, false) => c.fill_mask(&fill_mask, gray(185)),
            (Generation::Sequoia, true) => fill_alpha(c, &fill_mask, true, 64),
            (_, false) => fill_alpha(c, &fill_mask, false, 26),
            (_, true) => fill_alpha(c, &fill_mask, true, 64),
        },
        ControlState::Disabled => fill_tint(c, &fill_mask, pal.fill, 64),
        _ => c.fill_mask(&fill_mask, pal.fill),
    }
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

/// Push-button style. Tahoe light measured from the user-supplied
/// 4x3 reference (898x331, regular 24pt at ~3.04px/pt, radius ~7.5;
/// columns normal/default/tinted/destructive, rows
/// idle/clicked/disabled; face/text on white):
/// normal 242/13, 217/0, 249/185 (black ~5/15/2.4% overlay);
/// default accent (13,111,255)/white 87.5%, accent x0.85
/// (11,94,217)/white 50%, accent 25% (194,219,255)/white 50%
/// (224,237,255); tinted accent 10% (230,240,255)/(0,121,255),
/// +black ~7.8% (212,221,235)/(0,102,235), accent 5%
/// (243,248,255)/(154,206,255); destructive red (255,6,11) 20%
/// (255,205,206)/red, +black 15% (217,174,175)/(217,0,0),
/// red 10% (255,230,231)/(255,160,163).
/// Dark tinted/destructive alphas reuse the light values over the
/// dark background (unmeasured).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonStyle {
    Normal,
    /// Prominent/default (solid accent).
    Default,
    /// Accent-tinted face, accent label.
    Tinted,
    /// Red-tinted face, red label.
    Destructive,
}

/// Push button, regular size (Tahoe/GG height 24 radius ~7.5/6;
/// Sequoia height 22 bezel). `default` selects the prominent style.
pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, default: bool, theme: &ControlTheme) {
    button_styled(c, x, y, w, label, state,
                  if default { ButtonStyle::Default } else { ButtonStyle::Normal }, theme);
}

pub fn button_styled(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, style: ButtonStyle, theme: &ControlTheme) {
    if theme.is_wacos() {
        let h = if modern(theme) { 24.0 } else { 20.0 };
        wacos_button(c, x, y, w, h, label, state, style, theme);
        return;
    }
    let h = if modern(theme) { 24.0 } else { 22.0 };
    button_impl(c, x, y, w, h, label, state, style, theme);
}

/// Button chrome only (no label), used by real windows that draw their own
/// localized text with the app's DirectWrite formats.
pub fn button_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, primary: bool, state: ControlState, theme: &ControlTheme) {
    if theme.is_wacos() {
        wacos_button_face(c, x, y, w, h, primary, state, theme);
    } else {
        let style = if primary { ButtonStyle::Default } else { ButtonStyle::Normal };
        button_impl(c, x, y, w, h, "", state, style, theme);
    }
}

/// Push button, large size: Tahoe measured height 28, capsule (radius 14).
/// Sequoia large bezel.
pub fn button_large(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, default: bool, theme: &ControlTheme) {
    button_large_styled(c, x, y, w, label, state,
                        if default { ButtonStyle::Default } else { ButtonStyle::Normal }, theme);
}

pub fn button_large_styled(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, style: ButtonStyle, theme: &ControlTheme) {
    if theme.is_wacos() {
        wacos_button(c, x, y, w, 28.0, label, state, style, theme);
        return;
    }
    button_impl(c, x, y, w, 28.0, label, state, style, theme);
}

fn button_impl(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, state: ControlState, style: ButtonStyle, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    if modern(theme) {
        // Regular corner radius measured ~7.5 (corner inset profile @2.00
        // on Charge Limit/Safari buttons, user button reference);
        // GoldenGate kit keeps 6.
        let r = if h >= 28.0 {
            h / 2.0
        } else if theme.generation == Generation::Tahoe {
            7.5
        } else {
            6.0
        };
        let font = if h >= 28.0 { 15.0 } else { 13.0 };
        let tahoe_light = theme.generation == Generation::Tahoe && !dark;
        let accent = pal.fill;
        let red: Rgb = if dark { (255, 69, 58) } else { (255, 6, 11) };
        let mask = mask_rounded(c.ss, x, y, w, h, r);
        // Inactive window: prominent/tinted/destructive collapse to the
        // plain face (existing default-button fallback behavior).
        let style = if state == ControlState::Inactive { ButtonStyle::Normal } else { style };
        let tc = match style {
            ButtonStyle::Default => {
                let face = match state {
                    // Clicked darkens x0.85 in sRGB (measured light;
                    // dark estimate: same accent multiplication).
                    // Tahoe clicked x0.85 darken (light measured;
                    // dark estimate). GG kit pressed accent is a
                    // black/white 8% overlay on every part.
                    ControlState::Pressed => if theme.generation == Generation::GoldenGate {
                        pressed_overlay(accent, dark, 0.08)
                    } else {
                        pressed_overlay(accent, false, 0.15)
                    },
                    ControlState::Disabled => {
                        // Accent 25% over the background; text is white
                        // 50% over that face (measured on white).
                        fill_tint(c, &mask, accent, 64);
                        let bg = if dark { gray(57) } else { gray(255) };
                        blend(blend(bg, accent, 0.25), (255, 255, 255), 0.5)
                    }
                    _ => accent,
                };
                if state != ControlState::Disabled {
                    c.fill_mask(&mask, face);
                }
                if state == ControlState::Disabled {
                    face
                } else if state == ControlState::Pressed {
                    blend(face, (255, 255, 255), 0.5)
                } else {
                    // Idle label is white at 87.5% over the accent face.
                    blend(face, (255, 255, 255), 0.875)
                }
            }
            ButtonStyle::Tinted | ButtonStyle::Destructive => {
                let tint = if style == ButtonStyle::Tinted { accent } else { red };
                // Tinted label blue is brighter than the face accent
                // (0,121,255 vs 13,111,255, measured); other accents
                // use the accent itself. Dark labels lighten (estimate).
                let label_color = if style == ButtonStyle::Destructive {
                    red
                } else if tahoe_light && accent == (13, 111, 255) {
                    (0, 121, 255)
                } else if dark {
                    blend(accent, (255, 255, 255), 0.2)
                } else {
                    accent
                };
                match state {
                    ControlState::Pressed => {
                        // Idle tint plus a black overlay: tinted
                        // 10% accent + ~7.8% black, destructive
                        // 20% red + 15% black (measured on white).
                        let (tint_alpha, black_alpha) =
                            if style == ButtonStyle::Tinted { (26, 20) } else { (51, 38) };
                        fill_tint(c, &mask, tint, tint_alpha);
                        if theme.generation == Generation::GoldenGate {
                            // GG pressed accent: black/white 8%
                            // overlay (alpha 20) in both modes.
                            fill_alpha(c, &mask, dark, 20);
                            pressed_overlay(label_color, dark, 0.08)
                        } else {
                            fill_tint(c, &mask, (0, 0, 0), black_alpha);
                            if style == ButtonStyle::Tinted {
                                pressed_overlay(label_color, false, 0.078)
                            } else if tahoe_light {
                                (217, 0, 0)
                            } else {
                                pressed_overlay(label_color, dark, 0.15)
                            }
                        }
                    }
                    ControlState::Disabled => {
                        // Half the idle tint alpha; label blended
                        // ~62% toward white (measured light).
                        fill_tint(c, &mask, tint,
                                  if style == ButtonStyle::Tinted { 12 } else { 25 });
                        // Light label pales toward white (measured);
                        // dark label dims toward the background
                        // (estimate, cf. normal disabled text 110).
                        if dark {
                            blend(label_color, gray(57), 0.62)
                        } else {
                            blend(label_color, (255, 255, 255), 0.62)
                        }
                    }
                    _ => {
                        fill_tint(c, &mask, tint,
                                  if style == ButtonStyle::Tinted { 26 } else { 51 });
                        label_color
                    }
                }
            }
            ButtonStyle::Normal => {
                // Tahoe light face/text measured (same values as the
                // popup button): black 5/15/2.4%, text 13/0/185.
                // Dark/GG keep the earlier overlay estimates.
                let (face_alpha, tc) = match state {
                    // Dark idle face white ~6.9% (52 on card 37,
                    // AppKit catalog); pressed +10pt overlay like
                    // light 5%->15% (dark estimate).
                    ControlState::Pressed => (if dark { 43 } else { 38 }, if tahoe_light { gray(0) } else { pal.fg }),
                    ControlState::Disabled => (
                        if dark { 10 } else { 6 },
                        disabled_text(theme),
                    ),
                    _ => (if dark { 18 } else { 13 },
                          if tahoe_light { gray(13) } else { pal.fg }),
                };
                fill_alpha(c, &mask, dark, face_alpha);
                tc
            }
        };
        text_center(c, x + w / 2.0, y + h / 2.0, label, tc, font);
        return;
    }
    // Inactive window: the default button loses its accent and falls
    // through to the plain bezel below (HIG appearsActive rule;
    // measured blue removal on Sequoia, exact face = normal bezel).
    if style == ButtonStyle::Default && state != ControlState::Inactive {
        // Pressed/disabled default face is unmeasured for the button
        // itself (estimate from the Aqua/DarkAqua asset rules used by
        // checkbox/switch: pressed = 8% overlay, darkening on light
        // and lightening on dark; disabled = gradient at alpha 128).
        let (top, bottom) = if state == ControlState::Pressed {
            (
                pressed_overlay(pal.blue_grad.0, dark, 0.08),
                pressed_overlay(pal.blue_grad.1, dark, 0.08),
            )
        } else {
            pal.blue_grad
        };
        let disabled = state == ControlState::Disabled;
        if h <= 22.0 {
            c.shadow(&mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0),
                     if disabled { 20 } else if dark { 60 } else { 45 },
                     0.0, 1.0, 0.5, (0, 0, 0), None);
            let m = mask_rounded(c.ss, x + 1.0, y + 1.3, w - 2.0, 19.5, 5.0);
            if disabled {
                grad_mask_alpha(c, &m, top, bottom, 128);
            } else {
                c.grad_mask(&m, top, bottom);
            }
            text_center(c, x + w / 2.0, y + h / 2.0, label, (255, 255, 255), 12.0);
        } else {
            let m = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, 6.5);
            if disabled {
                grad_mask_alpha(c, &m, top, bottom, 128);
            } else {
                c.grad_mask(&m, top, bottom);
            }
            text_center(c, x + w / 2.0, y + h / 2.0, label, (255, 255, 255), 13.0);
        }
        return;
    }
    let (face, kind) = match state {
        ControlState::Pressed => (if dark { gray(128) } else { gray(238) }, "pressed"),
        ControlState::Disabled => (if dark { gray(82) } else { gray(246) }, "disabled"),
        _ => (if dark { gray(93) } else { gray(255) }, "normal"),
    };
    bezel(c, x, y, w, h, 6.5, dark, face, kind);
    // Sequoia has no tinted/destructive bezel variant measured; keep the
    // plain bezel and color only the label.
    let tc = if state == ControlState::Disabled {
        disabled_text(theme)
    } else {
        match style {
            ButtonStyle::Tinted => pal.fill,
            ButtonStyle::Destructive => if dark { (255, 69, 58) } else { (255, 6, 11) },
            _ => pal.fg,
        }
    };
    text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 12.0);
}

pub fn popup(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, theme: &ControlTheme) {
    popup_state(c, x, y, w, label, ControlState::Normal, theme);
}

pub fn pulldown(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, theme: &ControlTheme) {
    pulldown_state(c, x, y, w, label, ControlState::Normal, theme);
}

/// Popup button with state (double chevron). Tahoe light measured from
/// the user-supplied reference (regular, 99x24pt at 3.29px/pt): radius
/// ~7.5, face 242 idle / 217 clicked / 249 disabled on white (black
/// ~5% / ~15% / ~2.4% overlay), text 25 / 0 / 185, achromatic double
/// chevron 36 / 32 / 185 centered 12.5pt from the right edge, bbox
/// ~7.9x11.5, label starts 13pt from the left edge. Dark values keep
/// the earlier settings-disc measurements (chevron ~232, disabled
/// ~110, white-overlay face).
pub fn popup_state(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, theme: &ControlTheme) {
    menu_button_state(c, x, y, w, label, state, false, theme);
}

/// Pull-down button with state (single down chevron, bbox ~8.8x5.2pt,
/// same face/text/chevron colors as the popup button).
pub fn pulldown_state(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, theme: &ControlTheme) {
    menu_button_state(c, x, y, w, label, state, true, theme);
}

/// Popup chrome only (face + right segment/chevrons, no label), used by real
/// windows that draw the localized label/icon themselves.
pub fn popup_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, state: ControlState, theme: &ControlTheme) {
    if theme.is_wacos() {
        wacos_popup_face(c, x, y, w, h, state, theme);
    } else {
        menu_button_state(c, x, y, w, "", state, false, theme);
    }
}

fn menu_button_state(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, state: ControlState, pulls_down: bool, theme: &ControlTheme) {
    if theme.is_wacos() {
        let h = if modern(theme) { 24.0 } else { 20.0 };
        wacos_popup(c, x, y, w, h, label, state, theme);
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    let h = if modern(theme) { 24.0 } else { 22.0 };
    if modern(theme) {
        let chev = if dark {
            if theme.generation == Generation::Tahoe { gray(224) } else { gray(200) } // catalog popup chevron 224 (settings disc 229-233)
        } else {
            gray(36)
        };
        let tahoe_light = theme.generation == Generation::Tahoe && !dark;
        let disabled_fg = disabled_text(theme);
        let (face_alpha, tc, chev_color) = match state {
            ControlState::Pressed => (
                if dark { 43 } else { 38 },
                if tahoe_light { gray(0) } else { pal.fg },
                if tahoe_light { gray(32) } else { chev },
            ),
            ControlState::Disabled => (
                if dark { 10 } else { 6 },
                disabled_fg,
                disabled_fg,
            ),
            // Inactive window (all generations): the face stays,
            // label/chevron gray out (Sequoia measured for the
            // chevron box; modern values are estimates between the
            // idle and disabled grays).
            ControlState::Inactive => (
                if dark { 18 } else { 13 },
                if dark { gray(150) } else { gray(128) },
                if dark { gray(150) } else { gray(128) },
            ),
            _ => (
                if dark { 18 } else { 13 },
                if tahoe_light { gray(25) } else { pal.fg },
                chev,
            ),
        };
        let r = if theme.generation == Generation::Tahoe { 7.5 } else { 6.0 };
        fill_alpha(c, &mask_rounded(c.ss, x, y, w, h, r), dark, face_alpha);
        // Geometry is mode/generation independent: label x+13,
        // chevron center 12.5 from the right edge (Tahoe light
        // measured; dark/GG reuse it as an estimate). The earlier
        // x+9 / right-14 values were a tahoe_light branch artifact.
        let chev_cx = x + w - 12.5;
        if pulls_down {
            chevron_down_modern(c, chev_cx, y + h / 2.0, chev_color);
        } else {
            chevrons_modern(c, chev_cx, y + h / 2.0, chev_color);
        }
        text_left(c, x + 13.0, y + h / 2.0, label, tc, 13.0);
        return;
    }
    let disabled = state == ControlState::Disabled;
    // Pressed face follows the Sequoia push-button pressed face
    // (238 light / 128 dark; popup pressed itself unmeasured,
    // estimate). Disabled weakens the bezel edges like the push
    // button (kind "disabled"), instead of keeping the popup edges.
    // Inactive: face unchanged, chevron box grays out (Ventura
    // non-key window measured; gray value = disabled box, estimate).
    let (face, kind) = match state {
        ControlState::Pressed => (if dark { gray(128) } else { gray(238) }, "popup"),
        ControlState::Disabled => (if dark { gray(82) } else { gray(246) }, "disabled"),
        _ => (if dark { gray(93) } else { gray(255) }, "popup"),
    };
    bezel(c, x, y, w, h, 6.5, dark, face, kind);
    let chev_x = x + w - 19.0;
    let chev = mask_rounded(c.ss, chev_x, y + 3.5, 16.0, 15.0, 4.5);
    let clip = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, 5.5);
    if disabled || state == ControlState::Inactive {
        c.fill_mask(&chev, if dark { gray(90) } else { gray(200) });
    } else {
        c.shadow(&chev, if dark { 44 } else { 25 }, -0.8, 0.5, 0.3,
                 if dark { (0, 0, 0) } else { (80, 130, 250) }, Some(&clip));
        if state == ControlState::Pressed {
            // Chevron-box accent pressed: 8% overlay (asset rule).
            c.grad_mask(&chev,
                        pressed_overlay(pal.blue_grad.0, dark, 0.08),
                        pressed_overlay(pal.blue_grad.1, dark, 0.08));
        } else {
            c.grad_mask(&chev, pal.blue_grad.0, pal.blue_grad.1);
        }
    }
    if pulls_down {
        let pts = [(chev_x + 5.5, y + 9.5), (chev_x + 8.0, y + 13.0), (chev_x + 10.5, y + 9.5)];
        c.stroke_polyline(&pts, 1.25, pal.glyph);
    } else {
        chevrons(c, chev_x + 8.0, y + 11.5, pal.glyph);
    }
    let tc = if disabled {
        disabled_text(theme)
    } else if state == ControlState::Inactive {
        if dark { gray(150) } else { gray(128) }
    } else { pal.fg };
    text_left(c, x + 9.0, y + h / 2.0, label, tc, 13.0);
}

fn chevrons(c: &mut Canvas, cx: f32, cy: f32, fill: Rgb) {
    for s in [-1.0f32, 1.0] {
        let pts = [(cx - 2.5, cy + s * 2.0), (cx, cy + s * 4.5), (cx + 2.5, cy + s * 2.0)];
        c.stroke_polyline(&pts, 1.25, fill);
    }
}

/// Tahoe chevron pair measured from the reference image: bbox
/// ~7.9x11.5pt, arm ends 1.8pt from center, apexes 5.6pt from center,
/// stroke ~1.6.
fn chevrons_modern(c: &mut Canvas, cx: f32, cy: f32, fill: Rgb) {
    for s in [-1.0f32, 1.0] {
        let pts = [(cx - 3.8, cy + s * 1.8), (cx, cy + s * 5.6), (cx + 3.8, cy + s * 1.8)];
        c.stroke_polyline(&pts, 1.6, fill);
    }
}

/// Tahoe pull-down chevron measured from the reference image: bbox
/// ~8.8x5.2pt, arm ends 1.7pt above center, apex 2.9pt below, stroke ~1.6.
fn chevron_down_modern(c: &mut Canvas, cx: f32, cy: f32, fill: Rgb) {
    let pts = [(cx - 4.25, cy - 1.7), (cx, cy + 2.9), (cx + 4.25, cy - 1.7)];
    c.stroke_polyline(&pts, 1.6, fill);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SegmentedStyle {
    /// Content area, regular: track/pill height 24, radius ~8, full
    /// accent pill (Tahoe; Trackpad/Battery, HIG New/Replied).
    Content,
    /// Content area, large: track/pill height 28, capsule radius 14,
    /// full accent pill, divider 1x18 with 5pt vertical inset, label
    /// 13pt, minimum label margin 12pt (SEGMENTED_LARGE.md).
    Large,
}

/// Segmented control, content style, 70pt segments.
pub fn segmented(c: &mut Canvas, x: f32, y: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    segmented_styled(c, x, y, 70.0, labels, selected, SegmentedStyle::Content, theme);
}

/// Segmented control, large capsule style, 70pt segments.
pub fn segmented_large(c: &mut Canvas, x: f32, y: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    segmented_styled(c, x, y, 70.0, labels, selected, SegmentedStyle::Large, theme);
}

/// Minimum segment width (pt) for a text label under the measured
/// minimum margins: regular 10pt per side, large 12pt per side.
/// Label width is approximated at 13pt SF Pro Medium (~6.5pt/char);
/// callers with measured segment widths should pass them explicitly.
pub fn segmented_min_seg_w(label: &str, style: SegmentedStyle) -> f32 {
    let margin = match style {
        SegmentedStyle::Content => 10.0,
        SegmentedStyle::Large => 12.0,
    };
    label.chars().count() as f32 * 6.5 + margin * 2.0
}

/// Shared toolbar glass-capsule geometry (measured @2.00, Calendar/
/// Clock/Finder): track height 36 capsule, gray pill height 28 radius
/// 14, vertical inset 4, horizontal inset 4 at the track ends and
/// 1.5 (measured 1-2) on inner sides, divider 1x20 only between
/// unselected segments; light track ~254 / pill 228-230 / divider
/// 240-242, dark track 27 / pill 62 / divider 47 (glass approximated
/// as opaque faces). Sequoia falls back to the content drawing
/// (unmeasured).
fn toolbar_capsule(c: &mut Canvas, x: f32, y: f32, seg_w: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    if !modern(theme) {
        segmented_styled(c, x, y, seg_w, labels, selected, SegmentedStyle::Content, theme);
        return;
    }
    let dark = theme.dark();
    let pal = theme.palette();
    let n = labels.len();
    let w = seg_w * n as f32;
    // GG measured (inactive Finder): capsule h37, face 240, selected
    // pill 221, edge stroke 192. Dark GG unmeasured (Tahoe values).
    // Glass faces are alpha overlays, calibrated to the measured
    // absolute values on their source backgrounds (light on white,
    // dark on gray 30; calibration background is an estimate):
    // Tahoe light track 254 = black alpha 1, pill 229 over it =
    // black alpha 26, divider 241 = black alpha 14; GG light track
    // 240 = black alpha 15, pill 221 over it = black alpha 20,
    // divider 225 over it = black alpha 16, edge 192 over it =
    // black alpha 51; dark track 27 on 30 = black alpha 26, pill
    // 62 over it = white alpha 39, divider 47 over it = white
    // alpha 23.
    let gg = theme.generation == Generation::GoldenGate;
    let track_h = if gg { 37.0 } else { 36.0 };
    let (track_alpha, pill_alpha, divider_alpha) = if dark {
        (26, 39, 23)
    } else if gg {
        (15, 20, 16)
    } else {
        (1, 26, 14)
    };
    let track_mask = mask_rounded(c.ss, x, y, w, track_h, track_h / 2.0);
    fill_alpha(c, &track_mask, false, track_alpha); // black overlay both modes
    if gg && !dark {
        let inner = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, track_h - 2.0, track_h / 2.0 - 1.0);
        fill_alpha(c, &mask_ring(&track_mask, &inner), false, 51);
    }
    if selected < n {
        let inset_l = if selected == 0 { 4.0 } else { 1.5 };
        let inset_r = if selected + 1 == n { 4.0 } else { 1.5 };
        let pill_x = x + seg_w * selected as f32 + inset_l;
        fill_alpha(
            c,
            &mask_rounded(c.ss, pill_x, y + (track_h - 28.0) / 2.0, seg_w - inset_l - inset_r, 28.0, 14.0),
            dark,
            pill_alpha,
        );
    }
    for i in 1..n {
        if i != selected && i - 1 != selected {
            let dx = x + seg_w * i as f32 - 0.5;
            fill_alpha(c, &mask_rounded(c.ss, dx, y + 8.0, 1.0, 20.0, 0.5), dark, divider_alpha);
        }
    }
    for (i, l) in labels.iter().enumerate() {
        text_center(c, x + i as f32 * seg_w + seg_w / 2.0, y + track_h / 2.0, l, pal.fg, 13.0);
    }
}

/// Tab view, toolbar presentation: pane switching in a toolbar glass
/// capsule with a gray selected pill. Classification is fixed by the
/// HIG comparison figure annotation (Calendar Day/Week/Month/Year =
/// Tab view, New/Replied = Segmented control); Clock/Activity Monitor
/// pane switching follows the same presentation. This is not a
/// segmented control and is not part of `SegmentedStyle`.
pub fn tab_view_toolbar(c: &mut Canvas, x: f32, y: f32, seg_w: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    toolbar_capsule(c, x, y, seg_w, labels, selected, theme);
}

/// Segmented control inside a toolbar (estimated classification:
/// Finder/Font Book view-mode icon groups, back/forward). Measured
/// geometry is identical to the tab-view toolbar presentation; only
/// the part classification differs.
pub fn segmented_toolbar(c: &mut Canvas, x: f32, y: f32, seg_w: f32, labels: &[&str], selected: usize, theme: &ControlTheme) {
    toolbar_capsule(c, x, y, seg_w, labels, selected, theme);
}

/// Segmented control with explicit segment width and size.
/// Tahoe regular measured (Trackpad/Battery @2.00/@1.00): track height
/// 24 radius ~8, track face 237 on white (black ~7% overlay), selected pill
/// full-height 24 accent face (outer corners radius ~8, inner edges
/// square), selected label white, divider 1x14 (5pt vertical inset)
/// between unselected segments, label 13pt, minimum margin 10pt.
/// Tahoe large measured (SEGMENTED_LARGE.md): track height 28 capsule
/// radius 14, selected pill full-height 28 accent face (capsule radius 14
/// on all four corners), divider 1x18 (5pt vertical
/// inset) between unselected segments, label 13pt, minimum margin
/// 12pt. GoldenGate regular keeps the kit-style inset pill; large is
/// the same capsule geometry. Sequoia regular track 22/pill 20 inset 1;
/// Sequoia large falls back to the regular drawing (unmeasured).
pub fn segmented_styled(c: &mut Canvas, x: f32, y: f32, seg_w: f32, labels: &[&str], selected: usize, style: SegmentedStyle, theme: &ControlTheme) {
    segmented_state(c, x, y, seg_w, labels, selected, style, ControlState::Normal, theme);
}

/// Segmented control with interaction state. Pressed/disabled follow
/// the measured Tahoe button rules (accent x0.85 pressed, accent 25%
/// disabled, plain-face alpha 13/38/6 light); segmented-specific
/// pressed/disabled originals are unmeasured.
pub fn segmented_state(c: &mut Canvas, x: f32, y: f32, seg_w: f32, labels: &[&str], selected: usize, style: SegmentedStyle, state: ControlState, theme: &ControlTheme) {
    if labels.is_empty() || seg_w <= 0.0 {
        return;
    }
    let selected = selected.min(labels.len() - 1);
    let dark = theme.dark();
    let pal = theme.palette();
    // WacOS keeps its text color; geometry and accent faces follow the
    // generation (Sequoia inset gray pill, Tahoe/Golden Gate full-accent pill).
    let fg = if theme.is_wacos() { theme.wacos_fg() } else { pal.fg };
    let w = seg_w * labels.len() as f32;
    if modern(theme) {
        // GG content segmented is unmeasured; it follows the modern
        // full-accent pill (not the Sequoia inset white pill) with the
        // GG regular corner radius 6 (kit pattern, estimate).
        let (track_h, radius, divider_h) = match style {
            SegmentedStyle::Content => (24.0, if theme.generation == Generation::GoldenGate { 6.0 } else { 8.0 }, 14.0),
            SegmentedStyle::Large => (28.0, 14.0, 18.0),
        };
        let track_alpha = match state {
            ControlState::Pressed => if dark { 43 } else { 38 },
            ControlState::Disabled => if dark { 10 } else { 6 },
            _ => 18,
        };
        fill_alpha(c, &mask_rounded(c.ss, x, y, w, track_h, radius), dark, track_alpha);
        // Selected pill is a full-height rounded rect: all four corners
        // carry the track radius (catalog Test/One/Two @2.00 and the
        // user reference both show track showing at the pill's inner
        // corners; the earlier square-inner-edge model was wrong).
        let pill_x = x + seg_w * selected as f32;
        let pill = mask_rounded(c.ss, pill_x, y, seg_w, track_h, radius);
        match state {
            // Tahoe pressed pill x0.85 (button rule, estimate);
            // GG kit pressed accent black/white 8% overlay.
            ControlState::Pressed => c.fill_mask(&pill, if theme.generation == Generation::GoldenGate {
                pressed_overlay(pal.fill, dark, 0.08)
            } else {
                pressed_overlay(pal.fill, false, 0.15)
            }),
            ControlState::Disabled => fill_tint(c, &pill, pal.fill, 64),
            // Inactive pill: light measured selection gray 215-219
            // (background Finder window); alpha 21 over the track
            // (alpha 18) gives ~217 on white, where alpha 43 gave
            // 197. Dark keeps alpha 43 (~80 on bg 30, unmeasured
            // against a background window: estimate).
            ControlState::Inactive => fill_alpha(c, &pill, dark, if dark { 43 } else { 21 }),
            ControlState::Normal => c.fill_mask(&pill, pal.fill),
        }
        for i in 1..labels.len() {
            if i != selected && i - 1 != selected {
                let dx = x + seg_w * i as f32 - 0.5;
                // Divider darkens the track in both modes (light
                // 199 on 237; HIG dark 92 on 105 = black ~12%).
                fill_tint(c, &mask_rounded(c.ss, dx, y + 5.0, 1.0, divider_h, 0.5), (0, 0, 0), if dark { 32 } else { 41 });
            }
        }
        for (i, l) in labels.iter().enumerate() {
            let tc = if state == ControlState::Disabled {
                disabled_text(theme)
            } else if i == selected && state != ControlState::Inactive {
                (255, 255, 255)
            } else {
                fg
            };
            text_center(c, x + i as f32 * seg_w + seg_w / 2.0, y + track_h / 2.0, l, tc, 13.0);
        }
        return;
    }
    // Sequoia geometry (Ventura measured): track height 22, pill
    // inset 1 on every side (height 20, width seg_w - 2), pill
    // corner radius 5 concentric with the track radius 6. The
    // earlier pill (x - 2, width seg_w + 2, radius 8) overflowed
    // the track at the first/last segment.
    let (track_h, pill_h) = (22.0, 20.0);
    let disabled = state == ControlState::Disabled;
    let track = if dark { gray(67) } else { gray(225) };
    c.fill_mask(&mask_rounded(c.ss, x, y, w, track_h, 6.0), track);
    c.band(x, y, w, track_h, 6.0, y, 1.0, if dark { gray(66) } else { gray(226) });
    c.band(x, y, w, track_h, 6.0, y + 1.0, 1.0, if dark { gray(71) } else { gray(220) });
    c.band(x, y, w, track_h, 6.0, y + 20.0, 1.0, if dark { gray(88) } else { gray(220) });
    c.band(x, y, w, track_h, 6.0, y + 21.0, 1.0, if dark { gray(83) } else { gray(226) });
    let pill_x = x + seg_w * selected as f32 + 1.0;
    let pill_y = y + 1.0;
    let pill_w = seg_w - 2.0;
    let pill = mask_rounded(c.ss, pill_x, pill_y, pill_w, pill_h, 5.0);
    let track_mask = mask_rounded(c.ss, x, y, w, track_h, 6.0);
    // Disabled fade (estimate, unmeasured): pill blended halfway
    // toward the track, shadow/bands/edges weakened, label uses
    // the unified disabled token.
    let pill_face = if disabled {
        blend(if dark { gray(114) } else { gray(255) }, track, 0.5)
    } else if dark { gray(114) } else { gray(255) };
    c.shadow(&pill, if disabled { 20 } else if dark { 42 } else { 58 }, 0.0, 0.85, 0.95, (0, 0, 0), Some(&track_mask));
    c.fill_mask(&pill, pill_face);
    if !disabled {
        c.band(pill_x, pill_y, pill_w, pill_h, 5.0, pill_y, 1.0, if dark { gray(94) } else { gray(230) });
        c.band(pill_x, pill_y, pill_w, pill_h, 5.0, pill_y + pill_h - 1.0, 1.0, if dark { gray(102) } else { gray(210) });
        for ex in [pill_x, pill_x + pill_w - 1.0] {
            let m = mask_rounded(c.ss, ex, pill_y + 3.0, 1.0, pill_h - 6.0, 0.5);
            let data: Vec<u8> = m.data.iter().map(|v| (*v as u32 * 235 / 255) as u8).collect();
            c.paste_mask(&data, m.w, m.h, m.ox, m.oy, if dark { gray(75) } else { gray(205) });
        }
    }
    for (i, l) in labels.iter().enumerate() {
        let tc = if disabled { disabled_text(theme) } else { fg };
        text_center(c, x + i as f32 * seg_w + seg_w / 2.0, y + track_h / 2.0, l, tc, 13.0);
    }
}

// ---- Catalog parts: text/search/combo/date fields, stepper, help,
// tab view frame, rounded/textured bezels ----
// Measured 2026-12-16 from the AppKit catalog windows (Sequoia light
// 1066x816 / dark 1129x864, Tahoe light/dark 1066x824; traffic-light
// calibration Sequoia 12pt dia / 20pt pitch, Tahoe 14/23, all @2.00px/pt
// except Sequoia dark resized to ~2.12px/pt and slightly blurred).
// Tahoe catalog colors are Display-P3 encoded; blues convert to the
// existing accent, grays are unchanged. Idle state unless noted;
// pressed/disabled for these parts are unmeasured estimates except
// textured disabled (catalog) and are marked as such.

/// Catalog dark faces are alpha overlays, calibrated to the
/// measured absolute values on the catalog card (Tahoe card 37,
/// Sequoia card ~40; calibration background is an estimate):
/// Tahoe text/search face 30 = black alpha 48 on 37 (inset face,
/// darker than the card), combo 48 = white alpha 13, date 41 =
/// white alpha 5, stepper 47 = white alpha 12, help 52 = white
/// alpha 17, tab unselected 46 = white alpha 11; Sequoia field
/// 51 = white alpha 13 on 40, stepper 94 / help 93 / rounded 93 /
/// textured 93 = white alpha 63/62, tab unselected 49 = white
/// alpha 11, tab selected 98 = white alpha 69. Light faces stay
/// opaque white (measured 255). Borders keep their measured
/// absolute grays.
fn fill_catalog_dark(c: &mut Canvas, m: &Mask, white: bool, alpha: u8) {
    fill_tint(c, m, if white { (255, 255, 255) } else { (0, 0, 0) }, alpha);
}

/// Field face/border colors per generation x mode (catalog measured).
/// Returns (face, border, bottom_edge, placeholder).
fn field_colors(theme: &ControlTheme) -> (Rgb, Rgb, Rgb, Rgb) {
    let dark = theme.dark();
    match (theme.generation, dark) {
        // Sequoia light: face 255, top/side border 219-220, bottom 181
        // (+209 shadow row), placeholder 191.
        (Generation::Sequoia, false) => (gray(255), gray(220), gray(181), gray(191)),
        // Sequoia dark: face 50-51, border 58-61, bottom 82, placeholder ~105.
        (Generation::Sequoia, true) => (gray(51), gray(60), gray(82), gray(105)),
        // Tahoe light text/search: face 255, border 235 (1pt), placeholder 191.
        (_, false) => (gray(255), gray(235), gray(235), gray(191)),
        // Tahoe dark text/search: face 30 (below card 37), border 46,
        // placeholder 86.
        (_, true) => (gray(30), gray(46), gray(46), gray(86)),
    }
}

/// Draw a field body: rounded rect face with a 0.5-1pt border ring and,
/// on Sequoia, a darker bottom edge + faint shadow row (measured
/// bottom 181 / shadow 209 light, 82 dark).
fn field_body(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, theme: &ControlTheme) {
    let (face, border, bottom, _) = field_colors(theme);
    let outer = mask_rounded(c.ss, x, y, w, h, r);
    if theme.generation == Generation::Sequoia {
        c.shadow(&outer, 18, 0.0, 0.7, 0.4, (0, 0, 0), None);
    }
    if theme.dark() {
        // Dark face as alpha overlay (see fill_catalog_dark).
        if theme.generation == Generation::Sequoia {
            fill_catalog_dark(c, &outer, true, 13);
        } else {
            fill_catalog_dark(c, &outer, false, 48);
        }
    } else {
        c.fill_mask(&outer, face);
    }
    let bw = if modern(theme) { 1.0 } else { 0.5 };
    let inner = mask_rounded(c.ss, x + bw, y + bw, w - 2.0 * bw, h - 2.0 * bw, (r - bw).max(0.5));
    c.fill_mask(&mask_ring(&outer, &inner), border);
    if theme.generation == Generation::Sequoia {
        c.band(x, y, w, h, r, y + h - 0.5, 0.5, bottom);
    }
}

fn field_text(c: &mut Canvas, x: f32, cy: f32, text: &str, placeholder: &str,
              state: ControlState, theme: &ControlTheme) {
    let pal = theme.palette();
    let (_, _, _, ph) = field_colors(theme);
    if text.is_empty() {
        if !placeholder.is_empty() {
            text_left(c, x, cy, placeholder, ph, 13.0);
        }
    } else {
        let tc = if state == ControlState::Disabled {
            disabled_text(theme)
        } else { pal.fg };
        text_left(c, x, cy, text, tc, 13.0);
    }
}

/// Text field (NSTextField, square bezel on Sequoia). Heights measured:
/// Sequoia 21.5 (square corners r~2, text inset 7, placeholder 191/105),
/// Tahoe 24 (r7.5, border 235/46 1pt, face 255/30, text inset 10.5,
/// placeholder 191/86). GoldenGate follows Tahoe (kit 24/r6, unmeasured
/// here). Disabled/pressed unmeasured (estimate: pale text only).
pub fn text_field(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str, placeholder: &str,
                  state: ControlState, theme: &ControlTheme) {
    // GG kit text field regular h24 r6, text inset 6.
    let (h, r, inset) = if theme.generation == Generation::GoldenGate {
        (24.0, 6.0, 6.0)
    } else if modern(theme) { (24.0, 7.5, 10.5) } else { (21.5, 2.0, 7.0) };
    field_body(c, x, y, w, h, r, theme);
    field_text(c, x + inset, y + h / 2.0 + 0.75, text, placeholder, state, theme);
}

/// Search field (NSSearchField). Heights measured: Sequoia 21.5 r5.5,
/// magnifier glyph 12.5 bbox centered 13.5 from left, placeholder x
/// inset 33.5, glyph fg 38/228; Tahoe 26 r7.5, magnifier centered
/// 14.5 from left in gray 127 light / 153 dark, placeholder inset
/// 24.5. A clear (x) button is drawn when text is non-empty
/// (unmeasured estimate, catalog shows placeholder only).
pub fn search_field(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str, placeholder: &str,
                    state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    // GG kit search regular: capsule h24, left inset 8, text x32.
    let (h, r, mag_cx, inset) = if theme.generation == Generation::GoldenGate {
        (24.0, 12.0, 16.0, 32.0)
    } else if modern(theme) {
        (26.0, 7.5, 14.5, 24.5)
    } else {
        (21.5, 5.5, 13.5, 33.5)
    };
    field_body(c, x, y, w, h, r, theme);
    let glyph = if modern(theme) {
        if dark { gray(153) } else { gray(127) }
    } else if dark { gray(228) } else { gray(38) };
    // Magnifier: ring (outer d10, stroke ~1.6) + handle to lower right;
    // measured glyph bbox 12.5x12.5.
    let cy = y + h / 2.0;
    let ring = mask_ring(
        &mask_ellipse(c.ss, x + mag_cx - 5.25, cy - 5.75, 9.5, 9.5),
        &mask_ellipse(c.ss, x + mag_cx - 3.85, cy - 4.35, 6.7, 6.7),
    );
    c.fill_mask(&ring, glyph);
    c.stroke_polyline(
        &[(x + mag_cx + 2.8, cy + 2.8), (x + mag_cx + 5.8, cy + 5.8)],
        1.4, glyph,
    );
    field_text(c, x + inset, cy + 0.75, text, placeholder, state, theme);
    if !text.is_empty() {
        // Clear button (estimate): gray disc d14 with white x, right inset 6.
        let ccx = x + w - 13.0;
        c.fill_mask(&mask_ellipse(c.ss, ccx - 7.0, cy - 7.0, 14.0, 14.0),
                    if dark { gray(90) } else { gray(190) });
        for s in [-1.0f32, 1.0] {
            c.stroke_polyline(&[(ccx - 3.0, cy + s * 3.0), (ccx + 3.0, cy - s * 3.0)],
                              1.6, if dark { gray(30) } else { gray(255) });
        }
    }
}

/// Combo box (NSComboBox). Legacy geometry in both generations
/// (catalog): height 21.5 r5.5, face 255 light / 51 Sequoia dark /
/// 48 Tahoe dark, border top 219-227 / bottom 181-188 light and
/// 66 top / 93 bottom Tahoe dark, text inset 11.5. Blue chevron box
/// 16x16.5 inset 2.5 from right/top/bottom, r4.5, accent gradient on
/// Sequoia / flat accent on Tahoe, white down chevron.
pub fn combo_box(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str,
                 state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let (h, r) = (21.5, 5.5);
    if modern(theme) {
        // Tahoe combo (GG unmeasured, same legacy body estimate) keeps the legacy field body with its own colors.
        let (face, top, bottom) = if dark {
            (gray(48), gray(66), gray(93))
        } else {
            (gray(255), gray(227), gray(188))
        };
        let outer = mask_rounded(c.ss, x, y, w, h, r);
        c.shadow(&outer, 18, 0.0, 0.7, 0.4, (0, 0, 0), None);
        if dark {
            fill_catalog_dark(c, &outer, true, 13);
        } else {
            c.fill_mask(&outer, face);
        }
        let inner = mask_rounded(c.ss, x + 0.5, y + 0.5, w - 1.0, h - 1.0, r - 0.5);
        c.fill_mask(&mask_ring(&outer, &inner), top);
        c.band(x, y, w, h, r, y + h - 0.5, 0.5, bottom);
    } else {
        field_body(c, x, y, w, h, r, theme);
    }
    let bx = x + w - 18.5;
    let chev = mask_rounded(c.ss, bx, y + 2.5, 16.0, 16.5, 4.5);
    if state == ControlState::Disabled || state == ControlState::Inactive {
        // Inactive chevron box grays out (menu rule, all generations).
        c.fill_mask(&chev, if dark { gray(90) } else { gray(200) });
    } else if state == ControlState::Pressed {
        // Pressed chevron-box accent: GG kit black/white 8%
        // overlay, Sequoia asset 8% overlay on the gradient,
        // Tahoe x0.85 (button rule, estimate).
        match theme.generation {
            Generation::GoldenGate => c.fill_mask(&chev, pressed_overlay(pal.fill, dark, 0.08)),
            Generation::Sequoia => c.grad_mask(&chev,
                pressed_overlay(pal.blue_grad.0, dark, 0.08),
                pressed_overlay(pal.blue_grad.1, dark, 0.08)),
            Generation::Tahoe => c.fill_mask(&chev, pressed_overlay(pal.fill, false, 0.15)),
        }
    } else if modern(theme) {
        c.fill_mask(&chev, pal.fill);
    } else {
        c.grad_mask(&chev, pal.blue_grad.0, pal.blue_grad.1);
    }
    let pts = [(bx + 5.0, y + 9.0), (bx + 8.0, y + 12.5), (bx + 11.0, y + 9.0)];
    c.stroke_polyline(&pts, 1.6, (255, 255, 255));
    let tc = if state == ControlState::Disabled {
        disabled_text(theme)
    } else { pal.fg };
    text_left(c, x + 11.5, y + h / 2.0 + 0.75, text, tc, 13.0);
}

/// Date field (NSDatePicker text-field style, as in the catalog
/// "1/24/1984"). Square corners. Sequoia 23 high, face 255/50,
/// border 220/61 top, 181 bottom; Tahoe 20 high, face 255/41,
/// border 227/66 top, 187/94 bottom. Text inset 11.5, 13pt.
pub fn date_field(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str,
                  state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let h = if modern(theme) { 20.0 } else { 23.0 };
    if modern(theme) {
        let (face, top, bottom) = if dark {
            (gray(41), gray(66), gray(94))
        } else {
            (gray(255), gray(227), gray(187))
        };
        let outer = mask_rounded(c.ss, x, y, w, h, 1.5);
        c.shadow(&outer, 18, 0.0, 0.7, 0.4, (0, 0, 0), None);
        if dark {
            fill_catalog_dark(c, &outer, true, 5);
        } else {
            c.fill_mask(&outer, face);
        }
        let inner = mask_rounded(c.ss, x + 0.5, y + 0.5, w - 1.0, h - 1.0, 1.0);
        c.fill_mask(&mask_ring(&outer, &inner), top);
        c.band(x, y, w, h, 1.5, y + h - 0.5, 0.5, bottom);
    } else {
        field_body(c, x, y, w, h, 1.5, theme);
    }
    let tc = if state == ControlState::Disabled {
        disabled_text(theme)
    } else { pal.fg };
    let dy = if modern(theme) { -0.25 } else { 0.75 };
    text_left(c, x + 11.5, y + h / 2.0 + dy, text, tc, 13.0);
}

/// Which stepper half is pressed (unmeasured estimate shading).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepperPress {
    None,
    Up,
    Down,
}

/// Stepper (NSStepper). Sequoia 15x21.5 r4, face 255/94, divider 214/82,
/// chevrons 38/233 (bbox 7 wide each); Tahoe 20x24 r5, face 234/47,
/// divider 210/68 (1pt at mid height), accent chevrons (bbox ~11 wide).
/// Pressed half shading is an estimate (catalog idle only).
pub fn stepper(c: &mut Canvas, x: f32, y: f32, theme: &ControlTheme) {
    stepper_state(c, x, y, StepperPress::None, ControlState::Normal, theme);
}

pub fn stepper_state(c: &mut Canvas, x: f32, y: f32, press: StepperPress,
                     state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let (w, h, r, face, divider, chev) = if modern(theme) {
        (20.0, 24.0, 5.0,
         if dark { gray(47) } else { gray(234) },
         if dark { gray(68) } else { gray(210) },
         pal.fill)
    } else {
        (15.0, 21.5, 4.0,
         if dark { gray(94) } else { gray(255) },
         if dark { gray(82) } else { gray(214) },
         if dark { gray(233) } else { gray(38) })
    };
    let outer = mask_rounded(c.ss, x, y, w, h, r);
    if !modern(theme) {
        c.shadow(&outer, 20, 0.0, 0.8, 0.45, (0, 0, 0), None);
        if dark {
            fill_catalog_dark(c, &outer, true, 63);
        } else {
            c.fill_mask(&outer, face);
        }
        let inner = mask_rounded(c.ss, x + 0.5, y + 0.5, w - 1.0, h - 1.0, r - 0.5);
        c.fill_mask(&mask_ring(&outer, &inner), if dark { gray(60) } else { gray(217) });
        c.band(x, y, w, h, r, y + h - 0.5, 0.5, if dark { gray(82) } else { gray(182) });
    } else if dark {
        fill_catalog_dark(c, &outer, true, 12);
    } else {
        c.fill_mask(&outer, face);
    }
    // Pressed half (estimate): black/white overlay on that half.
    for (half, pressed) in [(0.0f32, press == StepperPress::Up),
                            (h / 2.0, press == StepperPress::Down)] {
        if pressed {
            let m = mask_rounded(c.ss, x, y + half, w, h / 2.0, r);
            fill_alpha(c, &m, dark, 26);
        }
    }
    c.band(x, y, w, h, r, y + h / 2.0 - 0.5, 1.0, divider);
    let chev = if state == ControlState::Disabled {
        disabled_text(theme)
    } else { chev };
    let (hw, hh, stroke) = if modern(theme) { (5.0, 3.2, 1.8) } else { (3.5, 2.6, 1.6) };
    let cx = x + w / 2.0;
    // Up chevron apex above divider, down chevron apex below; measured
    // glyph bboxes: Sequoia y+3.5..y+18, Tahoe y+2.5..y+20.5.
    let up_cy = y + h * 0.28;
    let dn_cy = y + h * 0.72;
    c.stroke_polyline(&[(cx - hw, up_cy + hh / 2.0), (cx, up_cy - hh / 2.0),
                        (cx + hw, up_cy + hh / 2.0)], stroke, chev);
    c.stroke_polyline(&[(cx - hw, dn_cy - hh / 2.0), (cx, dn_cy + hh / 2.0),
                        (cx + hw, dn_cy - hh / 2.0)], stroke, chev);
}

/// Help button (NSButton .helpButton, "?"). Sequoia diameter 21,
/// face 255/93, border ~218, glyph 38/233; Tahoe diameter 24,
/// face 229/52, glyph 35/224. Glyph bbox 7x12 in both.
pub fn help_button(c: &mut Canvas, x: f32, y: f32, state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    let (d, face, glyph) = if modern(theme) {
        (24.0, if dark { gray(52) } else { gray(229) },
         if dark { gray(224) } else { gray(35) })
    } else {
        (21.0, if dark { gray(93) } else { gray(255) },
         if dark { gray(233) } else { gray(38) })
    };
    let outer = mask_ellipse(c.ss, x, y, d, d);
    if !modern(theme) {
        c.shadow(&outer, 22, 0.0, 0.9, 0.5, (0, 0, 0), None);
    }
    if dark {
        fill_catalog_dark(c, &outer, true, if modern(theme) { 17 } else { 62 });
    } else {
        c.fill_mask(&outer, face);
    }
    if state == ControlState::Pressed {
        fill_alpha(c, &outer, dark, 26);
    }
    if !modern(theme) {
        let inner = mask_ellipse(c.ss, x + 0.5, y + 0.5, d - 1.0, d - 1.0);
        c.fill_mask(&mask_ring(&outer, &inner), if dark { gray(60) } else { gray(218) });
    }
    let glyph = if state == ControlState::Disabled {
        disabled_text(theme)
    } else { glyph };
    text_center(c, x + d / 2.0, y + d / 2.0 + 0.75, "?", glyph, 16.0);
}

/// Tab view (NSTabView) with its group frame: frame rect (x,y,w,h)
/// plus the tab strip centered on the frame's top edge. Catalog
/// measured: frame 381x226 r4.5, fill black/white ~3% over the window
/// (238 on 246 / 40 on 34 Sequoia, 247 on 255 / 37 on 30 Tahoe),
/// border 228/236 light, ~60/57 dark. Strip: Sequoia seg 50x21.5 r6,
/// selected face 255/98, unselected 233/49, label 38/228; Tahoe seg
/// 52x24 r6, selected accent face + white label, unselected 237/46,
/// label 36/223.
pub fn tab_view(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32,
                labels: &[&str], selected: usize, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    // Frame.
    let frame = mask_rounded(c.ss, x, y, w, h, 4.5);
    fill_alpha(c, &frame, dark, 8);
    let inner = mask_rounded(c.ss, x + 0.5, y + 0.5, w - 1.0, h - 1.0, 4.0);
    let border = match (theme.generation, dark) {
        (Generation::Sequoia, false) => gray(228),
        (Generation::Sequoia, true) => gray(60),
        (_, false) => gray(236),
        (_, true) => gray(57),
    };
    c.fill_mask(&mask_ring(&frame, &inner), border);
    // Tab strip astride the top edge.
    let (seg_w, strip_h) = if modern(theme) { (52.0, 24.0) } else { (50.0, 21.5) };
    let strip_w = seg_w * labels.len() as f32;
    let sx = x + (w - strip_w) / 2.0;
    let sy = y - strip_h / 2.0;
    let (sel_face, unsel_face, sel_tc, unsel_tc) = if modern(theme) {
        (pal.fill, if dark { gray(46) } else { gray(237) },
         (255, 255, 255), if dark { gray(223) } else { gray(36) })
    } else {
        (if dark { gray(98) } else { gray(255) },
         if dark { gray(49) } else { gray(233) },
         pal.fg, pal.fg)
    };
    let strip = mask_rounded(c.ss, sx, sy, strip_w, strip_h, 6.0);
    if !modern(theme) {
        c.shadow(&strip, 24, 0.0, 0.9, 0.5, (0, 0, 0), None);
    }
    if dark {
        fill_catalog_dark(c, &strip, true, 11);
    } else {
        c.fill_mask(&strip, unsel_face);
    }
    if selected < labels.len() {
        let pill = mask_rounded(c.ss, sx + seg_w * selected as f32, sy, seg_w, strip_h, 6.0);
        if dark && !modern(theme) {
            // Sequoia selected tab 98 on card ~40 = white alpha 69
            // over the background; drawn over the unselected alpha
            // strip, so use the remainder (estimate).
            fill_catalog_dark(c, &pill, true, 62);
        } else {
            c.fill_mask(&pill, sel_face);
        }
    }
    if !modern(theme) {
        let sinner = mask_rounded(c.ss, sx + 0.5, sy + 0.5, strip_w - 1.0, strip_h - 1.0, 5.5);
        c.fill_mask(&mask_ring(&strip, &sinner), if dark { gray(60) } else { gray(205) });
        c.band(sx, sy, strip_w, strip_h, 6.0, sy + strip_h - 0.5, 0.5,
               if dark { gray(40) } else { gray(174) });
    }
    for (i, l) in labels.iter().enumerate() {
        let tc = if i == selected { sel_tc } else { unsel_tc };
        text_center(c, sx + seg_w * i as f32 + seg_w / 2.0, sy + strip_h / 2.0 + 0.75, l, tc, 13.0);
    }
}

/// Rounded bezel button (NSButton .rounded as in the catalog, bold
/// label). Sequoia 18 high r4.5, outline border 166 light with
/// transparent face (card shows through), dark face 93 with top
/// highlight ~112, label 35/228 bold 13; Tahoe 24 high r7.5, face
/// 230/52 (normal-button face), label 35/224 bold. Pressed/disabled
/// unmeasured (estimate overlays).
pub fn button_rounded(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str,
                      state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    if modern(theme) {
        let (h, r) = (24.0, if theme.generation == Generation::GoldenGate { 6.0 } else { 7.5 });
        let mask = mask_rounded(c.ss, x, y, w, h, r);
        let alpha = match state {
            ControlState::Pressed => if dark { 43 } else { 38 },
            ControlState::Disabled => if dark { 10 } else { 6 },
            _ => if dark { 18 } else { 13 },
        };
        fill_alpha(c, &mask, dark, alpha);
        let tc = if state == ControlState::Disabled {
            disabled_text(theme)
        } else if dark { gray(224) } else { gray(35) };
        super::text::text_center_bold(c, x + w / 2.0, y + h / 2.0 + 0.75, label, tc, 13.0);
        return;
    }
    let (h, r) = (18.0, 4.5);
    let outer = mask_rounded(c.ss, x, y, w, h, r);
    if dark {
        fill_catalog_dark(c, &outer, true, 62);
        c.band(x, y, w, h, r, y, 1.0, gray(112));
    }
    if state == ControlState::Pressed {
        fill_alpha(c, &outer, dark, 26);
    }
    let inner = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, r - 1.0);
    c.fill_mask(&mask_ring(&outer, &inner), if dark { gray(55) } else { gray(166) });
    let tc = if state == ControlState::Disabled {
        disabled_text(theme)
    } else if dark { gray(228) } else { gray(35) };
    super::text::text_center_bold(c, x + w / 2.0, y + h / 2.0 + 0.75, label, tc, 13.0);
}

/// Textured bezel button (NSButton .texturedRounded). Height 20 in
/// both generations. Catalog shows it disabled: Sequoia r5, border
/// 227 light / face 93 dark, label 107 light; Tahoe r6, transparent
/// face, border 234/48, label 111/146. Normal/pressed are unmeasured
/// estimates (button face + fg label).
pub fn button_textured(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str,
                       state: ControlState, theme: &ControlTheme) {
    let dark = theme.dark();
    let pal = theme.palette();
    let h = 20.0;
    let r = if modern(theme) { 6.0 } else { 5.0 };
    let outer = mask_rounded(c.ss, x, y, w, h, r);
    let disabled = state == ControlState::Disabled;
    if modern(theme) {
        if !disabled {
            fill_alpha(c, &outer, dark, if state == ControlState::Pressed { 38 } else { 13 });
        }
        let inner = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, r - 1.0);
        c.fill_mask(&mask_ring(&outer, &inner), if dark { gray(48) } else { gray(234) });
        let tc = if disabled {
            if dark { gray(146) } else { gray(111) }
        } else { pal.fg };
        text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 13.0);
        return;
    }
    if dark {
        fill_catalog_dark(c, &outer, true, 62);
    } else if !disabled {
        c.fill_mask(&outer, gray(255));
    }
    if state == ControlState::Pressed {
        fill_alpha(c, &outer, dark, 26);
    }
    let inner = mask_rounded(c.ss, x + 1.0, y + 1.0, w - 2.0, h - 2.0, r - 1.0);
    c.fill_mask(&mask_ring(&outer, &inner), if dark { gray(55) } else { gray(227) });
    let tc = if disabled {
        if dark { gray(170) } else { gray(107) }
    } else { pal.fg };
    text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 13.0);
}

// ---- WacOS style drawings -------------------------------------------------
// The WacOS/Safari control specification used by real windows
// (`ControlTheme::wacos`): translucent Tahoe faces, full-height asset
// gradients, WacOS accent & text colors. The `Measured` path above is the
// AppKit port fitted against the reference captures / catalog measurements and
// is used by the verification scenes.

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

fn wacos_checkbox(c: &mut Canvas, x: f32, y: f32, value: ToggleState, state: ControlState, theme: &ControlTheme) {
    let e = theme.dark();
    let seq = theme.generation == Generation::Sequoia;
    let size = if seq { 14.0 } else { 16.0 };
    let inativa = state == ControlState::Inactive || state == ControlState::Disabled;
    let marcada = value != ToggleState::Off;
    if marcada && !inativa {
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
    if marcada {
        let cor = if inativa {
            if e { Rgba::new(255, 255, 255, 255) } else { Rgba::opaque(theme.wacos_gray()) }
        } else if seq && e {
            Rgba::new(220, 234, 249, 255)
        } else {
            Rgba::new(255, 255, 255, 255)
        };
        if value == ToggleState::Mixed {
            let bw = 6.3;
            let bh = 1.7;
            let bar = mask_rounded(c.ss, x + (size - bw) / 2.0, y + (size - bh) / 2.0, bw, bh, bh / 2.0);
            c.fill_mask_rgba(&bar, cor);
        } else {
            wacos_check_glyph(c, x, y, size, cor);
        }
    }
}

fn wacos_radio(c: &mut Canvas, x: f32, y: f32, value: ToggleState, state: ControlState, theme: &ControlTheme) {
    let e = theme.dark();
    let seq = theme.generation == Generation::Sequoia;
    let size = if seq { 14.0 } else { 16.0 };
    let r = size / 2.0;
    let cx = x + r;
    let cy = y + r;
    let inativa = state == ControlState::Inactive || state == ControlState::Disabled;
    let cinza = theme.wacos_gray();
    let marcada = value != ToggleState::Off;
    if marcada {
        let m = mask_ellipse(c.ss, cx - r, cy - r, size, size);
        if inativa {
            c.fill_mask_rgba(&m, Rgba::opaque(cinza));
        } else if seq {
            let (t, b) = theme.wacos_check_grad();
            c.grad_mask_rgba(&m, Rgba::opaque(t), Rgba::opaque(b));
        } else {
            c.fill_mask_rgba(&m, Rgba::opaque(theme.wacos_flat()));
        }
        let dot = if inativa && e { Rgba::new(60, 60, 63, 255) } else { Rgba::new(255, 255, 255, 255) };
        if value == ToggleState::Mixed {
            let bw = 6.3;
            let bh = 1.7;
            let bar = mask_rounded(c.ss, cx - bw / 2.0, cy - bh / 2.0, bw, bh, bh / 2.0);
            c.fill_mask_rgba(&bar, dot);
        } else {
            let dr = if seq { 3.0 } else { 3.5 };
            let md = mask_ellipse(c.ss, cx - dr, cy - dr, dr * 2.0, dr * 2.0);
            c.fill_mask_rgba(&md, dot);
        }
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
}

fn wacos_progress(c: &mut Canvas, x: f32, y: f32, w: f32, value: f32, theme: &ControlTheme) {
    let e = theme.dark();
    let seq = theme.generation == Generation::Sequoia;
    let h = if theme.generation == Generation::GoldenGate { 10.0 } else { 6.0 };
    let track = if e { gray(77) } else { gray(225) };
    c.fill_mask_rgba(&mask_rounded(c.ss, x, y, w, h, h / 2.0), Rgba::opaque(track));
    let fill = if seq { theme.wacos_fill() } else { theme.wacos_flat() };
    c.fill_mask_rgba(&mask_rounded(c.ss, x, y, w * value.clamp(0.0, 1.0), h, h / 2.0), Rgba::opaque(fill));
}

fn wacos_button_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, primary: bool, state: ControlState, theme: &ControlTheme) {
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

fn wacos_button(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, state: ControlState, style: ButtonStyle, theme: &ControlTheme) {
    let primary = style == ButtonStyle::Default;
    wacos_button_face(c, x, y, w, h, primary, state, theme);
    let dark = theme.dark();
    let tc = if state == ControlState::Disabled {
        if dark { gray(140) } else { gray(184) }
    } else if primary && state != ControlState::Inactive {
        (255, 255, 255)
    } else if style == ButtonStyle::Tinted {
        theme.wacos_flat()
    } else if style == ButtonStyle::Destructive {
        if dark { (255, 69, 58) } else { (255, 6, 11) }
    } else {
        theme.wacos_fg()
    };
    text_center(c, x + w / 2.0, y + h / 2.0, label, tc, 12.0);
}

fn wacos_popup_face(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, state: ControlState, theme: &ControlTheme) {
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

fn wacos_popup(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, state: ControlState, theme: &ControlTheme) {
    wacos_popup_face(c, x, y, w, h, state, theme);
    text_left(c, x + 9.0, y + h / 2.0, label, theme.wacos_fg(), 13.0);
}

/// Intrinsic size (pt) of a part under a theme, for layout use.
/// Segmented/toolbar widths here assume 3 segments of 70pt; use
/// `intrinsic_size_count` / `segmented_intrinsic_size` for widths
/// that depend on the label count. Slider width 140 is the GG kit
/// component width (track 120); heights are the component heights
/// (Sequoia intrinsic 20 regular / 16 small, GG kit 24 / 20;
/// Tahoe reuses the kit heights, estimate).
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
        ("checkbox", Generation::Sequoia) => (14.0, 14.0),
        ("checkbox", _) => (16.0, 16.0),
        ("radio", Generation::Sequoia) => (14.0, 14.0),
        ("radio", _) => (16.0, 16.0),
        ("switch", Generation::Sequoia) => (38.0, 21.0),
        ("switch", _) => (36.0, 16.0),
        ("switch_regular", Generation::Sequoia) => (38.0, 21.0),
        // GoldenGate regular is the kit 54x24 (estimate, see switch_state).
        ("switch_regular", Generation::GoldenGate) => (54.0, 24.0),
        ("switch_regular", _) => (44.0, 20.0),
        ("switch_mini", Generation::Sequoia) => (26.0, 15.0),
        ("switch_mini", _) => (36.0, 16.0),
        ("button", Generation::Sequoia) => (77.0, 22.0),
        ("button", _) => (77.0, 24.0),
        ("button_large", _) => (77.0, 28.0),
        ("button_tinted", Generation::Sequoia) => (77.0, 22.0),
        ("button_tinted", _) => (77.0, 24.0),
        ("button_destructive", Generation::Sequoia) => (77.0, 22.0),
        ("button_destructive", _) => (77.0, 24.0),
        ("popup", Generation::Sequoia) => (112.0, 22.0),
        ("popup", _) => (112.0, 24.0),
        ("pulldown", Generation::Sequoia) => (112.0, 22.0),
        ("pulldown", _) => (112.0, 24.0),
        ("slider", Generation::Sequoia) => (140.0, 20.0),
        ("slider", _) => (140.0, 24.0),
        ("slider_small", Generation::Sequoia) => (140.0, 16.0),
        ("slider_small", _) => (140.0, 20.0),
        ("slider_large", _) => (140.0, 28.0),
        ("segmented", Generation::Sequoia) => (210.0, 22.0),
        ("segmented", _) => (210.0, 24.0),
        ("segmented_large", Generation::Sequoia) => (210.0, 22.0),
        ("segmented_large", _) => (210.0, 28.0),
        // Sequoia toolbar presentation falls back to the content
        // drawing (track 22); its intrinsic height is 22.
        ("segmented_toolbar", Generation::Sequoia) => (210.0, 22.0),
        ("segmented_toolbar", Generation::GoldenGate) => (210.0, 37.0),
        ("segmented_toolbar", _) => (210.0, 36.0),
        ("tab_view_toolbar", Generation::Sequoia) => (210.0, 22.0),
        ("tab_view_toolbar", Generation::GoldenGate) => (210.0, 37.0),
        ("tab_view_toolbar", _) => (210.0, 36.0),
        ("progress", Generation::Tahoe) => (140.0, 8.0),
        ("progress", Generation::GoldenGate) => (140.0, 10.0),
        ("progress", Generation::Sequoia) => (140.0, 6.0),
        ("text_field", Generation::Sequoia) => (153.0, 21.5),
        ("text_field", _) => (156.0, 24.0),
        ("search_field", Generation::Sequoia) => (153.0, 21.5),
        ("search_field", Generation::GoldenGate) => (156.0, 24.0),
        ("search_field", _) => (156.0, 26.0),
        ("combo_box", _) => (154.0, 21.5),
        ("date_field", Generation::Sequoia) => (84.0, 23.0),
        ("date_field", _) => (84.0, 20.0),
        ("stepper", Generation::Sequoia) => (15.0, 21.5),
        ("stepper", _) => (20.0, 24.0),
        ("help_button", Generation::Sequoia) => (21.0, 21.0),
        ("help_button", _) => (24.0, 24.0),
        ("tab_view", Generation::Sequoia) => (381.0, 226.0),
        ("tab_view", _) => (381.0, 226.0),
        ("button_rounded", Generation::Sequoia) => (84.0, 18.0),
        ("button_rounded", _) => (84.0, 24.0),
        ("button_textured", _) => (81.0, 20.0),
        _ => (0.0, 0.0),
    }
}

/// Intrinsic size with an explicit segment/label count: segmented
/// and toolbar widths scale with the count at 70pt per segment
/// (tab view strip at 50pt Sequoia / 52pt modern per tab); every
/// other part ignores the count.
pub fn intrinsic_size_count(part: &str, count: usize, theme: &ControlTheme) -> (f32, f32) {
    let (_, h) = intrinsic_size(part, theme);
    let seg_w = match part {
        "segmented" | "segmented_large" | "segmented_toolbar" => 70.0,
        // Tab-view / tab-view toolbar tabs are 52pt modern, 50pt Sequoia (see the doc comment above)
        "tab_view" | "tab_view_toolbar" => if modern(theme) { 52.0 } else { 50.0 },
        _ => return intrinsic_size(part, theme),
    };
    (seg_w * count.max(1) as f32, h)
}

/// Intrinsic size of a segmented control from its labels: the
/// uniform segment width is the widest label's minimum width
/// (`segmented_min_seg_w`), so the total width depends on both
/// the label count and the longest label.
pub fn segmented_intrinsic_size(labels: &[&str], style: SegmentedStyle,
                                theme: &ControlTheme) -> (f32, f32) {
    let seg_w = labels.iter()
        .map(|l| segmented_min_seg_w(l, style))
        .fold(0.0f32, f32::max);
    let part = match style {
        SegmentedStyle::Content => "segmented",
        SegmentedStyle::Large => "segmented_large",
    };
    let (_, h) = intrinsic_size(part, theme);
    (seg_w * labels.len().max(1) as f32, h)
}

pub(crate) fn _unused(_m: &Mask) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{Accent, Mode};

    fn theme(g: Generation) -> ControlTheme {
        ControlTheme::new(g, Mode::Light, Accent::Blue)
    }

    #[test]
    fn intrinsic_sizes_known_parts() {
        assert_eq!(intrinsic_size("checkbox", &theme(Generation::Sequoia)), (14.0, 14.0));
        assert_eq!(intrinsic_size("checkbox", &theme(Generation::Tahoe)), (16.0, 16.0));
        assert_eq!(intrinsic_size("switch_regular", &theme(Generation::GoldenGate)), (54.0, 24.0));
        assert_eq!(intrinsic_size("nope", &theme(Generation::Tahoe)), (0.0, 0.0));
    }

    #[test]
    fn intrinsic_size_count_scales_segmented() {
        let (w, h) = intrinsic_size_count("segmented", 4, &theme(Generation::Tahoe));
        assert_eq!((w, h), (280.0, 24.0));
    }
}
