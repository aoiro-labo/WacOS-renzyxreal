//! Supersampled software canvas. Shapes are evaluated at subpixel centers
//! (extent [x,x+w) x [y,y+h) in pt), shadows are shape masks offset and
//! gaussian-blurred, and the final image is area-average (box) downscaled.
//! This mirrors the reference renderer so measured parameters transfer 1:1.

use super::theme::Rgb;

pub struct Canvas {
    pub w_pt: usize,
    pub h_pt: usize,
    pub ss: usize,
    px: Vec<u8>, // RGB, (w_pt*ss) x (h_pt*ss)
}

impl Canvas {
    pub fn new(w_pt: usize, h_pt: usize, ss: usize, bg: Rgb) -> Self {
        let mut px = vec![0u8; w_pt * ss * h_pt * ss * 3];
        for i in (0..px.len()).step_by(3) {
            px[i] = bg.0;
            px[i + 1] = bg.1;
            px[i + 2] = bg.2;
        }
        Canvas { w_pt, h_pt, ss, px }
    }
    pub fn width_px(&self) -> usize { self.w_pt * self.ss }
    pub fn height_px(&self) -> usize { self.h_pt * self.ss }

    pub fn fill_rect_pt(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        let ss = self.ss as f32;
        let (x0, y0) = ((x * ss) as i32, (y * ss) as i32);
        let (x1, y1) = (((x + w) * ss) as i32, ((y + h) * ss) as i32);
        for py in y0.max(0)..y1.min(self.height_px() as i32) {
            for px_ in x0.max(0)..x1.min(self.width_px() as i32) {
                let i = (py as usize * self.width_px() + px_ as usize) * 3;
                self.px[i] = c.0;
                self.px[i + 1] = c.1;
                self.px[i + 2] = c.2;
            }
        }
    }

    /// Blend `color` through an alpha mask (0..=255) placed at pixel offset.
    pub fn paste_mask(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, color: Rgb) {
        let (w, h) = (self.width_px() as i32, self.height_px() as i32);
        for my in 0..mh as i32 {
            let py = oy + my;
            if py < 0 || py >= h { continue; }
            for mx in 0..mw as i32 {
                let px_ = ox + mx;
                if px_ < 0 || px_ >= w { continue; }
                let a = mask[my as usize * mw + mx as usize] as u32;
                if a == 0 { continue; }
                let i = (py as usize * self.width_px() + px_ as usize) * 3;
                for (ch, src) in [(0, color.0), (1, color.1), (2, color.2)] {
                    let dst = self.px[i + ch] as u32;
                    self.px[i + ch] = ((src as u32 * a + dst * (255 - a)) / 255) as u8;
                }
            }
        }
    }

    /// Paste a vertical-gradient image through a mask. Gradient spans the
    /// mask height with t=(i+0.5)/h per row (reference renderer semantics).
    pub fn paste_mask_grad(&mut self, mask: &[u8], mw: usize, mh: usize, ox: i32, oy: i32, top: Rgb, bottom: Rgb) {
        let (w, h) = (self.width_px() as i32, self.height_px() as i32);
        for my in 0..mh as i32 {
            let py = oy + my;
            if py < 0 || py >= h { continue; }
            let t = (my as f32 + 0.5) / mh as f32;
            let col = (
                (top.0 as f32 + (bottom.0 as f32 - top.0 as f32) * t).round() as u8,
                (top.1 as f32 + (bottom.1 as f32 - top.1 as f32) * t).round() as u8,
                (top.2 as f32 + (bottom.2 as f32 - top.2 as f32) * t).round() as u8,
            );
            for mx in 0..mw as i32 {
                let px_ = ox + mx;
                if px_ < 0 || px_ >= w { continue; }
                let a = mask[my as usize * mw + mx as usize] as u32;
                if a == 0 { continue; }
                let i = (py as usize * self.width_px() + px_ as usize) * 3;
                for (ch, src) in [(0, col.0), (1, col.1), (2, col.2)] {
                    let dst = self.px[i + ch] as u32;
                    self.px[i + ch] = ((src as u32 * a + dst * (255 - a)) / 255) as u8;
                }
            }
        }
    }

    /// Area-average downscale to 1px/pt, returns RGB bytes w_pt x h_pt.
    pub fn downscale(&self) -> Vec<u8> {
        let ss = self.ss;
        let mut out = vec![0u8; self.w_pt * self.h_pt * 3];
        let n = (ss * ss) as u32;
        for y in 0..self.h_pt {
            for x in 0..self.w_pt {
                let mut acc = [0u32; 3];
                for dy in 0..ss {
                    for dx in 0..ss {
                        let i = ((y * ss + dy) * self.width_px() + x * ss + dx) * 3;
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
    pub fn fill_mask(&mut self, m: &Mask, color: Rgb) {
        self.paste_mask(&m.data, m.w, m.h, m.ox, m.oy, color);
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
    pub fn band(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, yband: f32, hband: f32, color: Rgb) {
        let m = mask_rounded(self.ss, x, y, w, h, r);
        self.band_mask(&m, yband, hband, color);
    }
    pub fn band_mask(&mut self, m: &Mask, yband: f32, hband: f32, color: Rgb) {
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
        self.paste_mask(&data, m.w, m.h, m.ox, m.oy, color);
    }

    /// Polyline stroke with round caps/joins (glyphs).
    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, color: Rgb) {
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
                    data[j * pw + i] = 255;
                }
            }
        }
        self.paste_mask(&data, pw, ph, (x0 * ss) as i32, (y0 * ss) as i32, color);
    }
}
