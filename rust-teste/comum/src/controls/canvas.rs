//! Supersampled software canvas. Shapes are evaluated at subpixel centers
//! (extent [x,x+w) x [y,y+h) in pt), shadows are shape masks offset and
//! gaussian-blurred, and the final image is area-average (box) downscaled.
//! This mirrors the reference renderer so measured parameters transfer 1:1.
//!
//! The internal buffer is premultiplied RGBA so the same canvas can serve
//! opaque verification scenes (`new`) and transparent control bitmaps for
//! real windows (`new_transparent`). Opaque drawing stays bit-identical to
//! the original RGB canvas.

use super::theme::Rgb;

/// Straight-alpha color (components 0..=255).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Rgba { r, g, b, a }
    }
    pub const fn opaque(c: Rgb) -> Self {
        Rgba { r: c.0, g: c.1, b: c.2, a: 255 }
    }
    pub fn from_f(r: f32, g: f32, b: f32, a: f32) -> Self {
        Rgba {
            r: (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (b.clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }
    pub fn with_alpha(self, a: u8) -> Self {
        Rgba { a, ..self }
    }
}

pub struct Canvas {
    pub w_pt: usize,
    pub h_pt: usize,
    pub ss: usize,
    /// Downscale block size: output pixels per pt = `ss / grupo`. `grupo == ss`
    /// gives 1 px/pt; `ss = 6, grupo = 4` gives 1.5 px/pt for 150% DPI.
    pub grupo: usize,
    px: Vec<u8>, // premultiplied RGBA, (w_pt*ss) x (h_pt*ss)
}

impl Canvas {
    pub fn new(w_pt: usize, h_pt: usize, ss: usize, bg: Rgb) -> Self {
        let mut px = vec![0u8; w_pt * ss * h_pt * ss * 4];
        for i in (0..px.len()).step_by(4) {
            px[i] = bg.0;
            px[i + 1] = bg.1;
            px[i + 2] = bg.2;
            px[i + 3] = 255;
        }
        Canvas { w_pt, h_pt, ss, grupo: ss, px }
    }
    /// Fully transparent canvas (premultiplied RGBA output), used for real
    /// window bitmaps that are alpha-blended by Direct2D.
    pub fn new_transparent(w_pt: usize, h_pt: usize, ss: usize) -> Self {
        Canvas { w_pt, h_pt, ss, grupo: ss, px: vec![0u8; w_pt * ss * h_pt * ss * 4] }
    }
    /// Transparent canvas whose output resolution is `ss / grupo` px per pt
    /// (`ss` must be a multiple of `grupo`), for DPI-aware window bitmaps.
    pub fn new_transparent_escala(w_pt: usize, h_pt: usize, ss: usize, grupo: usize) -> Self {
        let grupo = grupo.clamp(1, ss.max(1));
        assert!(ss % grupo == 0, "ss deve ser múltiplo de grupo");
        Canvas { w_pt, h_pt, ss, grupo, px: vec![0u8; w_pt * ss * h_pt * ss * 4] }
    }
    pub fn width_px(&self) -> usize { self.w_pt * self.ss }
    pub fn height_px(&self) -> usize { self.h_pt * self.ss }

    pub fn fill_rect_pt(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        let ss = self.ss as f32;
        let (x0, y0) = ((x * ss) as i32, (y * ss) as i32);
        let (x1, y1) = (((x + w) * ss) as i32, ((y + h) * ss) as i32);
        for py in y0.max(0)..y1.min(self.height_px() as i32) {
            for px_ in x0.max(0)..x1.min(self.width_px() as i32) {
                let i = (py as usize * self.width_px() + px_ as usize) * 4;
                self.px[i] = c.0;
                self.px[i + 1] = c.1;
                self.px[i + 2] = c.2;
                self.px[i + 3] = 255;
            }
        }
    }

    /// Blend one straight-alpha color through a coverage value (0..=255)
    /// into the premultiplied RGBA buffer. With an opaque destination and an
    /// opaque color this is exactly `(src*a + dst*(255-a)) / 255`.
    #[inline]
    fn blend(&mut self, idx: usize, mask: u32, c: Rgba) {
        let sa = (mask * c.a as u32 + 127) / 255;
        if sa == 0 {
            return;
        }
        let inv = 255 - sa;
        let i = idx * 4;
        let d = &mut self.px[i..i + 4];
        let r = (c.r as u32 * sa + d[0] as u32 * inv) / 255;
        let g = (c.g as u32 * sa + d[1] as u32 * inv) / 255;
        let b = (c.b as u32 * sa + d[2] as u32 * inv) / 255;
        let a = (sa * 255 + d[3] as u32 * inv) / 255;
        d[0] = r as u8;
        d[1] = g as u8;
        d[2] = b as u8;
        d[3] = a as u8;
    }

    /// Blend a straight-alpha `color` through an alpha mask (0..=255) placed at pixel offset.
    pub fn paste_mask_rgba(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, color: Rgba) {
        let (w, h) = (self.width_px() as i32, self.height_px() as i32);
        for my in 0..mh as i32 {
            let py = oy + my;
            if py < 0 || py >= h { continue; }
            for mx in 0..mw as i32 {
                let px_ = ox + mx;
                if px_ < 0 || px_ >= w { continue; }
                let a = mask[my as usize * mw + mx as usize] as u32;
                if a == 0 { continue; }
                let idx = py as usize * self.width_px() + px_ as usize;
                self.blend(idx, a, color);
            }
        }
    }

    /// Blend `color` through an alpha mask (0..=255) placed at pixel offset.
    pub fn paste_mask(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, color: Rgb) {
        self.paste_mask_rgba(mask, mw, mh, ox, oy, Rgba::opaque(color));
    }

    /// Paste a vertical-gradient image through a mask. Gradient spans the
    /// mask height with t=(i+0.5)/h per row (reference renderer semantics).
    pub fn paste_mask_grad_rgba(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, top: Rgba, bottom: Rgba) {
        let (w, h) = (self.width_px() as i32, self.height_px() as i32);
        for my in 0..mh as i32 {
            let py = oy + my;
            if py < 0 || py >= h { continue; }
            let t = (my as f32 + 0.5) / mh as f32;
            let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8 };
            let col = Rgba { r: lerp(top.r, bottom.r), g: lerp(top.g, bottom.g), b: lerp(top.b, bottom.b), a: lerp(top.a, bottom.a) };
            for mx in 0..mw as i32 {
                let px_ = ox + mx;
                if px_ < 0 || px_ >= w { continue; }
                let a = mask[my as usize * mw + mx as usize] as u32;
                if a == 0 { continue; }
                let idx = py as usize * self.width_px() + px_ as usize;
                self.blend(idx, a, col);
            }
        }
    }

    /// Paste a vertical-gradient image (opaque endpoints) through a mask.
    pub fn paste_mask_grad(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, top: Rgb, bottom: Rgb) {
        self.paste_mask_grad_rgba(mask, mw, mh, ox, oy, Rgba::opaque(top), Rgba::opaque(bottom));
    }

    /// Area-average downscale to 1px/pt, returns RGB bytes w_pt x h_pt.
    /// (For transparent canvases the channels are premultiplied; use
    /// `downscale_premult_bgra` for alpha-blended output.)
    pub fn downscale(&self) -> Vec<u8> {
        let ss = self.ss;
        let mut out = vec![0u8; self.w_pt * self.h_pt * 3];
        let n = (ss * ss) as u32;
        for y in 0..self.h_pt {
            for x in 0..self.w_pt {
                let mut acc = [0u32; 3];
                for dy in 0..ss {
                    for dx in 0..ss {
                        let i = ((y * ss + dy) * self.width_px() + x * ss + dx) * 4;
                        acc[0] += self.px[i] as u32;
                        acc[1] += self.px[i + 1] as u32;
                        acc[2] += self.px[i + 2] as u32;
                    }
                }
                let o = (y * self.w_pt + x) * 3;
                for ch in 0..3 {
                    out[o + ch] = ((acc[ch] + n / 2) / n) as u8;
                }
            }
        }
        out
    }

    /// Width in pixels of `downscale_premult_bgra` output.
    pub fn pixels_w(&self) -> usize {
        self.w_pt * self.ss / self.grupo
    }
    /// Height in pixels of `downscale_premult_bgra` output.
    pub fn pixels_h(&self) -> usize {
        self.h_pt * self.ss / self.grupo
    }

    /// Snapshot of the premultiplied RGBA buffer, used by the Liquid Glass
    /// lens renderer as the refracted backdrop layer.
    pub(crate) fn snapshot_premult(&self) -> Vec<u8> {
        self.px.clone()
    }

    /// Replace the pixel at `idx` with a premultiplied RGBA glass layer
    /// (`r,g,b,a` in 0..=1) at coverage `mask` (0..=1), cross-fading against
    /// the existing pixel. Used by the Liquid Glass lens so the refracted
    /// backdrop replaces the old track/fill instead of blending over it.
    pub(crate) fn compose_idx(&mut self, idx: usize, mask: f32, r: f32, g: f32, b: f32, a: f32) {
        let k = mask.clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let inv = 1.0 - k;
        let i = idx * 4;
        let d = &mut self.px[i..i + 4];
        d[0] = (r * 255.0 * k + d[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        d[1] = (g * 255.0 * k + d[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        d[2] = (b * 255.0 * k + d[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        d[3] = (a * 255.0 * k + d[3] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    }

    /// Draw a black drop-shadow over one supersampled pixel: the premultiplied
    /// pixel is multiplied by `keep = 1 - coverage` and its alpha rises toward
    /// opaque black, matching the `base * keep` shadow of the glass shader.
    pub(crate) fn sombra_idx(&mut self, idx: usize, coverage: f32) {
        let cov = coverage.clamp(0.0, 1.0);
        if cov <= 0.0 {
            return;
        }
        let keep = 1.0 - cov;
        let i = idx * 4;
        self.px[i] = (self.px[i] as f32 * keep).round() as u8;
        self.px[i + 1] = (self.px[i + 1] as f32 * keep).round() as u8;
        self.px[i + 2] = (self.px[i + 2] as f32 * keep).round() as u8;
        self.px[i + 3] = (self.px[i + 3] as f32 * keep + cov * 255.0).round() as u8;
    }

    /// Area-average downscale to BGRA premultiplied bytes, the layout expected
    /// by Direct2D bitmaps. Output size is `pixels_w()` x `pixels_h()`:
    /// `w_pt x h_pt` for the 1 px/pt constructors, or `w_pt*ss/grupo` for
    /// `new_transparent_escala`.
    pub fn downscale_premult_bgra(&self) -> Vec<u8> {
        let ss = self.ss;
        let g = self.grupo.min(ss).max(1);
        let (ow, oh) = (self.pixels_w(), self.pixels_h());
        let mut out = vec![0u8; ow * oh * 4];
        let n = (g * g) as u32;
        for y in 0..oh {
            for x in 0..ow {
                let mut acc = [0u32; 4];
                for dy in 0..g {
                    let sy = y * g + dy;
                    for dx in 0..g {
                        let sx = x * g + dx;
                        let i = (sy * self.width_px() + sx) * 4;
                        acc[0] += self.px[i] as u32;
                        acc[1] += self.px[i + 1] as u32;
                        acc[2] += self.px[i + 2] as u32;
                        acc[3] += self.px[i + 3] as u32;
                    }
                }
                let o = (y * ow + x) * 4;
                out[o] = ((acc[2] + n / 2) / n) as u8;     // B
                out[o + 1] = ((acc[1] + n / 2) / n) as u8; // G
                out[o + 2] = ((acc[0] + n / 2) / n) as u8; // R
                out[o + 3] = ((acc[3] + n / 2) / n) as u8; // A
            }
        }
        out
    }
}

/// A binary shape mask at canvas supersample resolution.
pub struct Mask {
    pub data: Vec<u8>,
    pub w: usize,
    pub h: usize,
    pub ox: i32,
    pub oy: i32,
}

fn bbox(ss: usize, x: f32, y: f32, w: f32, h: f32) -> (usize, usize, i32, i32) {
    let pw = (w * ss as f32).round() as usize;
    let ph = (h * ss as f32).round() as usize;
    (pw, ph, (x * ss as f32) as i32, (y * ss as f32) as i32)
}

pub fn mask_rounded(ss: usize, x: f32, y: f32, w: f32, h: f32, r: f32) -> Mask {
    mask_rounded_n(ss, x, y, w, h, r, 2.0)
}

/// Rounded rect with superellipse corners: |dx/r|^n + |dy/r|^n <= 1 around
/// the clamped center, matching the reference renderer's numpy masks.
pub fn mask_rounded_n(ss: usize, x: f32, y: f32, w: f32, h: f32, r: f32, n: f32) -> Mask {
    let (pw, ph, ox, oy) = bbox(ss, x, y, w, h);
    let mut data = vec![0u8; pw * ph];
    if r <= 0.0 {
        data.iter_mut().for_each(|v| *v = 255);
        return Mask { data, w: pw, h: ph, ox, oy };
    }
    for j in 0..ph {
        let py = y + (j as f32 + 0.5) / ss as f32;
        let cy = if y + r > y + h - r { y + h - r } else { py.clamp(y + r, y + h - r) };
        let dy = ((py - cy) / r).abs();
        for i in 0..pw {
            let px = x + (i as f32 + 0.5) / ss as f32;
            let cx = if x + r > x + w - r { x + w - r } else { px.clamp(x + r, x + w - r) };
            let dx = ((px - cx) / r).abs();
            if dx.powf(n) + dy.powf(n) <= 1.0 {
                data[j * pw + i] = 255;
            }
        }
    }
    Mask { data, w: pw, h: ph, ox, oy }
}

pub fn mask_ellipse(ss: usize, x: f32, y: f32, w: f32, h: f32) -> Mask {
    let (pw, ph, ox, oy) = bbox(ss, x, y, w, h);
    let mut data = vec![0u8; pw * ph];
    for j in 0..ph {
        let py = y + (j as f32 + 0.5) / ss as f32;
        let dy = (py - (y + h / 2.0)) / (h / 2.0);
        for i in 0..pw {
            let px = x + (i as f32 + 0.5) / ss as f32;
            let dx = (px - (x + w / 2.0)) / (w / 2.0);
            if dx * dx + dy * dy <= 1.0 {
                data[j * pw + i] = 255;
            }
        }
    }
    Mask { data, w: pw, h: ph, ox, oy }
}

/// Whole-shape superellipse (checkbox body, n=4.5).
pub fn mask_super(ss: usize, x: f32, y: f32, w: f32, h: f32, n: f32) -> Mask {
    let (pw, ph, ox, oy) = bbox(ss, x, y, w, h);
    let mut data = vec![0u8; pw * ph];
    for j in 0..ph {
        let py = y + (j as f32 + 0.5) / ss as f32;
        let dy = ((py - (y + h / 2.0)) / (h / 2.0)).abs();
        for i in 0..pw {
            let px = x + (i as f32 + 0.5) / ss as f32;
            let dx = ((px - (x + w / 2.0)) / (w / 2.0)).abs();
            if dx.powf(n) + dy.powf(n) <= 1.0 {
                data[j * pw + i] = 255;
            }
        }
    }
    Mask { data, w: pw, h: ph, ox, oy }
}

fn gaussian_blur(data: &mut Vec<u8>, w: usize, h: usize, sigma_px: f32) {
    if sigma_px <= 0.0 { return; }
    let radius = (sigma_px * 3.0).ceil() as i32;
    let mut kernel = Vec::new();
    let mut sum = 0f32;
    for i in -radius..=radius {
        let v = (-(i as f32 * i as f32) / (2.0 * sigma_px * sigma_px)).exp();
        kernel.push(v);
        sum += v;
    }
    for v in kernel.iter_mut() { *v /= sum; }
    let src = data.clone();
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0f32;
            for (ki, kv) in kernel.iter().enumerate() {
                let sx = (x as i32 + ki as i32 - radius).clamp(0, w as i32 - 1) as usize;
                acc += src[y * w + sx] as f32 * kv;
            }
            tmp[y * w + x] = acc;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0f32;
            for (ki, kv) in kernel.iter().enumerate() {
                let sy = (y as i32 + ki as i32 - radius).clamp(0, h as i32 - 1) as usize;
                acc += tmp[sy * w + x] * kv;
            }
            data[y * w + x] = acc.round().clamp(0.0, 255.0) as u8;
        }
    }
}

impl Canvas {
    pub fn fill_mask_rgba(&mut self, m: &Mask, color: Rgba) {
        self.paste_mask_rgba(&m.data, m.w, m.h, m.ox, m.oy, color);
    }
    pub fn fill_mask(&mut self, m: &Mask, color: Rgb) {
        self.paste_mask(&m.data, m.w, m.h, m.ox, m.oy, color);
    }
    pub fn grad_mask_rgba(&mut self, m: &Mask, top: Rgba, bottom: Rgba) {
        self.paste_mask_grad_rgba(&m.data, m.w, m.h, m.ox, m.oy, top, bottom);
    }
    pub fn grad_mask(&mut self, m: &Mask, top: Rgb, bottom: Rgb) {
        self.paste_mask_grad(&m.data, m.w, m.h, m.ox, m.oy, top, bottom);
    }

    /// Shape shadow: mask scaled to alpha, offset (dx,dy) pt, gaussian
    /// sigma pt, optionally intersected with a clip mask.
    pub fn shadow(&mut self, m: &Mask, alpha: u8, dx: f32, dy: f32, sigma: f32, color: Rgb, clip: Option<&Mask>) {
        if alpha == 0 { return; }
        let ss = self.ss;
        let margin = (sigma * 3.0 + 1.0) * ss as f32;
        let margin = margin as i32;
        let mw = m.w + 2 * margin as usize;
        let mh = m.h + 2 * margin as usize;
        let mut data = vec![0u8; mw * mh];
        let offx = margin + (dx * ss as f32) as i32;
        let offy = margin + (dy * ss as f32) as i32;
        for y in 0..m.h {
            for x in 0..m.w {
                let v = m.data[y * m.w + x] as u32 * alpha as u32 / 255;
                if v > 0 {
                    data[(y as i32 + offy) as usize * mw + (x as i32 + offx) as usize] = v as u8;
                }
            }
        }
        gaussian_blur(&mut data, mw, mh, sigma * ss as f32);
        let ox = m.ox - margin;
        let oy = m.oy - margin;
        if let Some(c) = clip {
            for y in 0..mh as i32 {
                for x in 0..mw as i32 {
                    let cx = ox + x - c.ox;
                    let cy = oy + y - c.oy;
                    let cv = if cx >= 0 && cy >= 0 && (cx as usize) < c.w && (cy as usize) < c.h {
                        c.data[cy as usize * c.w + cx as usize] as u32
                    } else { 0 };
                    let i = y as usize * mw + x as usize;
                    data[i] = (data[i] as u32 * cv / 255) as u8;
                }
            }
        }
        self.paste_mask(&data, mw, mh, ox, oy, color);
    }

    /// Horizontal color band clipped to a rounded-rect extent (bezel edges).
    pub fn band_rgba(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, yband: f32, hband: f32, color: Rgba) {
        let m = mask_rounded(self.ss, x, y, w, h, r);
        self.band_mask_rgba(&m, yband, hband, color);
    }
    pub fn band(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, yband: f32, hband: f32, color: Rgb) {
        self.band_rgba(x, y, w, h, r, yband, hband, Rgba::opaque(color));
    }
    pub fn band_mask_rgba(&mut self, m: &Mask, yband: f32, hband: f32, color: Rgba) {
        let ss = self.ss as f32;
        let mut data = m.data.clone();
        let y0 = (yband * ss) as i32 - m.oy;
        let y1 = ((yband + hband) * ss) as i32 - m.oy;
        for y in 0..m.h as i32 {
            if y < y0 || y >= y1 {
                for x in 0..m.w {
                    data[y as usize * m.w + x] = 0;
                }
            }
        }
        self.paste_mask_rgba(&data, m.w, m.h, m.ox, m.oy, color);
    }
    pub fn band_mask(&mut self, m: &Mask, yband: f32, hband: f32, color: Rgb) {
        self.band_mask_rgba(m, yband, hband, Rgba::opaque(color));
    }

    /// Rounded-rect outline (ring at the outer boundary, width pt inward).
    pub fn stroke_rounded_rgba(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 || width <= 0.0 {
            return;
        }
        let outer = mask_rounded(self.ss, x, y, w, h, r);
        let inner = mask_rounded(self.ss, x + width, y + width, (w - 2.0 * width).max(0.0), (h - 2.0 * width).max(0.0), (r - width).max(0.01));
        self.paste_ring_rgba(&outer, &inner, color);
    }

    /// Ellipse outline centered on (cx, cy) with the given radii: stroke
    /// width is centered on the radius (inside + outside).
    pub fn stroke_ellipse_rgba(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, width: f32, color: Rgba) {
        let outer = mask_ellipse(self.ss, cx - rx - width / 2.0, cy - ry - width / 2.0, 2.0 * rx + width, 2.0 * ry + width);
        let inner = mask_ellipse(self.ss, cx - rx + width / 2.0, cy - ry + width / 2.0, (2.0 * rx - width).max(0.0), (2.0 * ry - width).max(0.0));
        self.paste_ring_rgba(&outer, &inner, color);
    }

    /// Fill `outer` minus `inner` (both masks in the same canvas coordinates).
    pub fn paste_ring_rgba(&mut self, outer: &Mask, inner: &Mask, color: Rgba) {
        let mut data = outer.data.clone();
        for j in 0..outer.h {
            for i in 0..outer.w {
                if data[j * outer.w + i] == 0 {
                    continue;
                }
                let ix = outer.ox + i as i32 - inner.ox;
                let iy = outer.oy + j as i32 - inner.oy;
                if ix >= 0 && iy >= 0 && (ix as usize) < inner.w && (iy as usize) < inner.h
                    && inner.data[iy as usize * inner.w + ix as usize] > 0
                {
                    data[j * outer.w + i] = 0;
                }
            }
        }
        self.paste_mask_rgba(&data, outer.w, outer.h, outer.ox, outer.oy, color);
    }

    /// Polyline stroke with round caps/joins (glyphs).
    pub fn stroke_polyline_rgba(&mut self, pts: &[(f32, f32)], width: f32, color: Rgba) {
        self.stroke_polyline_rgba_alpha(pts, width, color, 255);
    }

    /// Polyline stroke at a fixed alpha (glyphs with asset/kit opacity,
    /// e.g. Sequoia disabled checkbox glyph #999 at alpha 160).
    pub fn stroke_polyline_alpha(&mut self, pts: &[(f32, f32)], width: f32, color: Rgb, alpha: u8) {
        self.stroke_polyline_rgba_alpha(pts, width, Rgba::opaque(color), alpha);
    }

    fn stroke_polyline_rgba_alpha(&mut self, pts: &[(f32, f32)], width: f32, color: Rgba, alpha: u8) {
        let ss = self.ss as f32;
        let rad = width / 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in pts {
            x0 = x0.min(x - rad); y0 = y0.min(y - rad);
            x1 = x1.max(x + rad); y1 = y1.max(y + rad);
        }
        let pw = ((x1 - x0) * ss).ceil() as usize;
        let ph = ((y1 - y0) * ss).ceil() as usize;
        let mut data = vec![0u8; pw * ph];
        let dist_seg = |px: f32, py: f32, a: (f32, f32), b: (f32, f32)| -> f32 {
            let (vx, vy) = (b.0 - a.0, b.1 - a.1);
            let t = (((px - a.0) * vx + (py - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
            let (dx, dy) = (px - (a.0 + vx * t), py - (a.1 + vy * t));
            (dx * dx + dy * dy).sqrt()
        };
        for j in 0..ph {
            let py = y0 + (j as f32 + 0.5) / ss;
            for i in 0..pw {
                let px = x0 + (i as f32 + 0.5) / ss;
                let d = pts.windows(2).map(|s| dist_seg(px, py, s[0], s[1])).fold(f32::MAX, f32::min);
                if d <= rad {
                    data[j * pw + i] = alpha;
                }
            }
        }
        self.paste_mask_rgba(&data, pw, ph, (x0 * ss) as i32, (y0 * ss) as i32, color);
    }

    /// Polyline stroke with round caps/joins (opaque glyphs).
    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, color: Rgb) {
        self.stroke_polyline_alpha(pts, width, color, 255);
    }
}
