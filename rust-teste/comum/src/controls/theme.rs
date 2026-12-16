//! Theme (generation x mode) + accent color derivation.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Generation {
    Sequoia,
    Tahoe,
    GoldenGate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ControlState {
    Normal,
    Pressed,
    Disabled,
    Inactive,
}

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Accent {
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Graphite,
    Custom(Rgb),
}

impl Accent {
    pub fn base(self) -> Rgb {
        match self {
            Accent::Blue => (0, 122, 255),
            Accent::Purple => (149, 61, 150),
            Accent::Pink => (247, 79, 158),
            Accent::Red => (224, 56, 62),
            Accent::Orange => (247, 130, 27),
            Accent::Yellow => (252, 184, 39),
            Accent::Green => (98, 186, 70),
            Accent::Graphite => (140, 140, 140),
            Accent::Custom(c) => c,
        }
    }
}

/// Drawing style of the parts. `Measured` is the AppKit port look fitted
/// against the reference captures / catalog measurements (the default of
/// `ControlTheme::new`, used by the verification scenes); `Wacos` follows the
/// WacOS/Safari control specification (translucent Tahoe faces, full-height
/// asset gradients, WacOS accent & text colors) and is what real windows use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Measured,
    Wacos,
}

#[derive(Clone, Copy, Debug)]
pub struct ControlTheme {
    pub generation: Generation,
    pub mode: Mode,
    pub accent: Accent,
    pub style: Style,
}

impl ControlTheme {
    pub fn new(generation: Generation, mode: Mode, accent: Accent) -> Self {
        ControlTheme { generation, mode, accent, style: Style::Measured }
    }
    pub fn wacos(generation: Generation, mode: Mode, accent: Accent) -> Self {
        ControlTheme { generation, mode, accent, style: Style::Wacos }
    }
    pub fn is_wacos(&self) -> bool {
        self.style == Style::Wacos
    }
    pub fn dark(&self) -> bool {
        self.mode == Mode::Dark
    }
    /// Base accent for the generation. Tahoe blue is the user-supplied
    /// Tahoe reference value (13,111,255), matching checkbox/radio on and
    /// segmented selected faces. GoldenGate keeps #0088FF/#0091FF.
    pub fn accent_base(&self) -> Rgb {
        match (self.accent, self.generation) {
            (Accent::Blue, Generation::Tahoe) => (13, 111, 255),
            (Accent::Blue, Generation::GoldenGate) => {
                if self.dark() { (0, 145, 255) } else { (0, 136, 255) }
            }
            _ => self.accent.base(),
        }
    }
}

fn rgb_to_hsl(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if (mx - mn).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (if h < 0.0 { h + 360.0 } else { h }, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Shift accent lightness/saturation (derivation formulas measured from
/// Aqua.car asset colors, see RUST_PORT_PREP.md section 1.2).
pub fn accent_shift(base: Rgb, dl: f32, ds: f32) -> Rgb {
    let (h, s, l) = rgb_to_hsl(base);
    hsl_to_rgb(h, (s + ds).clamp(0.0, 1.0), (l + dl).clamp(0.0, 1.0))
}

/// Colors derived from theme+accent. Sequoia blue returns the measured
/// capture endpoints so the verification scene matches truth.png; other
/// accents/generations go through the HSL derivation.
pub struct Palette {
    pub blue_grad: (Rgb, Rgb),   // checkbox/radio/default/chevron, top->bottom
    pub switch_grad: (Rgb, Rgb), // switch on (reversed on Sequoia light)
    pub fill: Rgb,               // slider/progress flat fill
    pub fg: Rgb,
    pub glyph: Rgb,
}

impl ControlTheme {
    pub fn palette(&self) -> Palette {
        let dark = self.dark();
        // Tahoe dark label measured 224 (AppKit catalog button/popup/
        // segmented text and chevron; Settings labels 222-227).
        let fg = if dark && self.generation == Generation::Tahoe {
            (224, 224, 224)
        } else if dark {
            (234, 234, 234)
        } else {
            (38, 38, 38)
        };
        let glyph = if dark { (220, 228, 247) } else { (255, 255, 255) };
        if self.generation == Generation::Sequoia && self.accent == Accent::Blue {
            return Palette {
                blue_grad: if dark { ((58, 97, 223), (49, 83, 195)) } else { ((80, 133, 251), (61, 111, 250)) },
                switch_grad: if dark { ((50, 84, 196), (56, 94, 220)) } else { ((62, 110, 247), (77, 130, 248)) },
                fill: if dark { (56, 94, 222) } else { (66, 118, 250) },
                fg,
                glyph,
            };
        }
        let base = self.accent_base();
        if self.generation != Generation::Sequoia {
            // Tahoe/GG: flat accent fill, no gradient (measured range).
            return Palette { blue_grad: (base, base), switch_grad: (base, base), fill: base, fg, glyph: (255, 255, 255) };
        }
        // Sequoia non-blue accent: HSL derivation from asset colors.
        let (blue_grad, switch_grad, fill) = if dark {
            (
                (accent_shift(base, -0.008, -0.18), accent_shift(base, -0.061, -0.18)),
                (accent_shift(base, -0.061, -0.18), accent_shift(base, -0.008, -0.18)),
                accent_shift(base, -0.008, -0.18),
            )
        } else {
            (
                (accent_shift(base, 0.078, 0.0), base),
                (base, accent_shift(base, 0.078, 0.0)),
                accent_shift(base, 0.020, 0.0),
            )
        };
        Palette { blue_grad, switch_grad, fill, fg, glyph }
    }

    /// WacOS text color (Safari's `texto_c`): dark (236,236,238), light (29,29,31).
    pub fn wacos_fg(&self) -> Rgb {
        if self.dark() { (236, 236, 238) } else { (29, 29, 31) }
    }
    /// WacOS secondary text color (Safari's `cinza_c`).
    pub fn wacos_gray(&self) -> Rgb {
        if self.dark() { (152, 152, 157) } else { (110, 110, 115) }
    }
    /// Flat accent fill used by Tahoe/Golden Gate (the WacOS accent itself).
    pub fn wacos_flat(&self) -> Rgb {
        self.accent.base()
    }
    /// Sequoia checkbox/radio "on" gradient (full-height vertical): asset
    /// endpoints for the blue accent, HSL derivation for the others.
    pub fn wacos_check_grad(&self) -> (Rgb, Rgb) {
        if self.accent == Accent::Blue {
            match self.generation {
                Generation::Sequoia => {
                    if self.dark() { ((23, 122, 228), (20, 109, 204)) } else { ((40, 145, 255), (1, 122, 255)) }
                }
                _ => {
                    let b = if self.dark() { (0, 145, 255) } else { (0, 136, 255) };
                    (b, b)
                }
            }
        } else if self.generation == Generation::Sequoia {
            self.derived_grad()
        } else {
            let b = self.accent.base();
            (b, b)
        }
    }
    /// Sequoia primary/default button and popup blue-segment gradient.
    pub fn wacos_primary_grad(&self) -> (Rgb, Rgb) {
        if self.accent == Accent::Blue {
            match self.generation {
                Generation::Sequoia => {
                    if self.dark() { ((56, 94, 222), (50, 84, 195)) } else { ((79, 133, 251), (62, 112, 250)) }
                }
                _ => {
                    let b = if self.dark() { (0, 145, 255) } else { (0, 136, 255) };
                    (b, b)
                }
            }
        } else if self.generation == Generation::Sequoia {
            self.derived_grad()
        } else {
            let b = self.accent.base();
            (b, b)
        }
    }
    fn derived_grad(&self) -> (Rgb, Rgb) {
        let base = self.accent.base();
        if self.dark() {
            (accent_shift(base, -0.008, -0.18), accent_shift(base, -0.061, -0.18))
        } else {
            (accent_shift(base, 0.078, 0.0), base)
        }
    }
    /// Sequoia switch "on" gradient (reversed relative to check/radio).
    pub fn wacos_switch_grad(&self) -> (Rgb, Rgb) {
        if self.accent == Accent::Blue && self.generation == Generation::Sequoia {
            if self.dark() { ((20, 109, 204), (23, 123, 229)) } else { ((0, 122, 255), (40, 145, 255)) }
        } else if self.generation == Generation::Sequoia {
            let (t, b) = self.derived_grad();
            (b, t)
        } else {
            let b = self.wacos_flat();
            (b, b)
        }
    }
    /// Flat fill of slider/progress in the WacOS style.
    pub fn wacos_fill(&self) -> Rgb {
        if self.accent == Accent::Blue && self.generation == Generation::Sequoia {
            if self.dark() { (23, 123, 229) } else { (10, 130, 255) }
        } else if self.generation == Generation::Sequoia {
            self.derived_grad().0
        } else {
            self.wacos_flat()
        }
    }
    /// Palette used by text-bearing parts (segmented) in the WacOS style.
    pub fn wacos_palette(&self) -> Palette {
        let (c0, c1) = self.wacos_primary_grad();
        let (s0, s1) = self.wacos_switch_grad();
        Palette { blue_grad: (c0, c1), switch_grad: (s0, s1), fill: self.wacos_fill(), fg: self.wacos_fg(), glyph: (255, 255, 255) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_base_by_generation() {
        let t = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        assert_eq!(t.accent_base(), (13, 111, 255));
        let g = ControlTheme::new(Generation::GoldenGate, Mode::Dark, Accent::Blue);
        assert_eq!(g.accent_base(), (0, 145, 255));
        let p = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Purple);
        assert_eq!(p.accent_base(), Accent::Purple.base());
    }

    #[test]
    fn sequoia_blue_palette_is_measured() {
        let t = ControlTheme::new(Generation::Sequoia, Mode::Light, Accent::Blue);
        let pal = t.palette();
        assert_eq!(pal.blue_grad, ((80, 133, 251), (61, 111, 250)));
        assert_eq!(pal.fill, (66, 118, 250));
    }

    #[test]
    fn tahoe_palette_is_flat() {
        let t = ControlTheme::new(Generation::Tahoe, Mode::Dark, Accent::Blue);
        let pal = t.palette();
        assert_eq!(pal.blue_grad.0, pal.blue_grad.1);
        assert_eq!(pal.fg, (224, 224, 224));
    }
}
