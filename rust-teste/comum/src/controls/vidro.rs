//! CPU Liquid Glass lens renderer for switches and sliders.
//!
//! Port of the optics pass of the `bilalgursen/liquid-glass` demo
//! (`controls/glass/runtime.ts` + `physics.ts`, MIT): a pill lens whose
//! surface is a rounded-box SDF and a bevel height field, refracting the
//! track/fill layer already painted on the canvas, with chromatic dispersion,
//! top reflection, frost, three inner-shading bands, rim light, caustic and a
//! two-layer drop shadow. Lengths and optics are expressed in design units
//! normalized to a 120-unit-tall held lens; `k` converts them to pt.
//!
//! The real window card behind a control bitmap cannot be sampled, so the
//! shader's uniform `uSurface` is handled by alpha: where the refracted
//! backdrop is transparent the lens stays see-through (the host card shows
//! through), while refracted track/fill, frost, rim and caustic are composited
//! as premultiplied glass. This reproduces `surface*(1-a)` compositing over
//! whatever the control sits on.

use super::canvas::Canvas;

#[derive(Clone, Copy)]
pub(crate) struct LensOptics {
    pub refraction: f32,
    pub rest_refraction: f32,
    pub bevel_width: f32,
    pub corner_radius: f32,
    pub magnification: f32,
    pub dispersion: f32,
    pub blur_center: f32,
    pub blur_edge: f32,
    pub frost_blur: f32,
    pub rim_intensity: f32,
    pub top_reflection: f32,
    pub inner_shading: f32,
    pub caustic_strength: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
}

impl LensOptics {
    fn base() -> Self {
        LensOptics {
            refraction: 37.0,
            rest_refraction: 6.0,
            bevel_width: 62.0,
            corner_radius: 126.0,
            magnification: 0.0,
            dispersion: 0.12,
            blur_center: 0.35,
            blur_edge: 2.2,
            frost_blur: 4.0,
            rim_intensity: 0.55,
            top_reflection: 0.3,
            inner_shading: 0.1,
            caustic_strength: 0.08,
            shadow_opacity: 0.12,
            shadow_softness: 34.0,
            shadow_offset: 22.0,
        }
    }
    pub(crate) fn slider() -> Self {
        Self { refraction: 37.0, ..Self::base() }
    }
    /// Switch optics (`Switch.tsx`): the demo runs the slider optics through
    /// `scaleOptics(sliderOptics, k)` with k = KNOB.h * lensScale / 120 =
    /// 51 * 1.55 / 120 = 0.65875, overrides refraction with 26 and
    /// cornerRadius with 999 (both in switch design units). Expressed in the
    /// normalized 120-unit lens space used here, every length scales by 1/k.
    pub(crate) fn switch_lens() -> Self {
        let k = 51.0 * 1.55 / 120.0;
        Self {
            refraction: 26.0 / k,
            rest_refraction: 6.0 / k,
            bevel_width: 62.0 / k,
            corner_radius: 999.0 / k,
            shadow_softness: 34.0 / k,
            shadow_offset: 22.0 / k,
            ..Self::base()
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LensState {
    pub hx: f32,
    pub hy: f32,
    pub radius: f32,
    pub bevel: f32,
    pub refract: f32,
    pub mag: f32,
    pub disp: f32,
    pub blur_center: f32,
    pub blur_edge: f32,
    pub frost: f32,
    pub rim: f32,
    pub caustic: f32,
    pub inner: f32,
    pub top_refl: f32,
    pub shadow_opacity: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
    pub stretch_x: f32,
    pub stretch_y: f32,
    pub shift_x: f32,
}

/// Morph between the resting pill (frosted) and the held clear lens
/// (`pressedLens` in `physics.ts`). `press` may overshoot 0..=1 with the press
/// spring. `rest_w/rest_h/lens_w/lens_h` are full extents in design units.
pub(crate) fn pressed_lens(
    press: f32,
    rest_w: f32,
    rest_h: f32,
    lens_w: f32,
    lens_h: f32,
    frost_at_rest: f32,
    o: &LensOptics,
) -> LensState {
    let p = press.clamp(-0.12, 1.15);
    let pc = press.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let hx = lerp(rest_w / 2.0, lens_w / 2.0, p);
    let hy = lerp(rest_h / 2.0, lens_h / 2.0, p);
    let frost = (frost_at_rest * (1.0 - pc)).clamp(0.0, 1.0);
    let clear = 1.0 - frost;
    LensState {
        hx,
        hy,
        radius: lerp(rest_h / 2.0, o.corner_radius, pc).min(hx.min(hy) - 1.0).max(0.5),
        bevel: lerp(rest_h * 0.42, o.bevel_width, pc).max(2.0),
        refract: lerp(o.rest_refraction, o.refraction, pc) * lerp(0.06, 1.0, clear),
        mag: o.magnification * pc,
        disp: o.dispersion * clear,
        blur_center: lerp(o.blur_center, o.frost_blur, frost),
        blur_edge: lerp(o.blur_edge, o.frost_blur, frost),
        frost,
        rim: o.rim_intensity * lerp(0.04, 1.0, clear),
        caustic: o.caustic_strength * clear,
        inner: o.inner_shading * clear,
        top_refl: o.top_reflection * clear,
        shadow_opacity: o.shadow_opacity * lerp(0.55, 1.0, pc) * clear,
        shadow_softness: o.shadow_softness * lerp(0.6, 1.0, pc),
        shadow_offset: o.shadow_offset * lerp(0.5, 1.0, pc),
        stretch_x: 1.0,
        stretch_y: 1.0,
        shift_x: 0.0,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LensDraw {
    /// Lens centre in canvas pt.
    pub center: (f32, f32),
    /// Canvas pt per design unit (held lens height / 120).
    pub k: f32,
    pub state: LensState,
    /// Resting frosted pill colours (RGB 0..=1 top/bottom).
    pub frost_center: (f32, f32, f32),
    pub frost_edge: (f32, f32, f32),
    /// Overall opacity multiplier for disabled controls.
    pub alpha_mul: f32,
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let d = e1 - e0;
    if d.abs() < 1e-9 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / d).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sdf_at(lx: f32, ly: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = lx.abs() - hx + r;
    let qy = ly.abs() - hy + r;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    ox.hypot(oy) + qx.max(qy).min(0.0) - r
}

#[inline]
fn height_at(lx: f32, ly: f32, hx: f32, hy: f32, r: f32, bevel: f32) -> f32 {
    let t = (-sdf_at(lx, ly, hx, hy, r) / bevel).clamp(0.0, 1.0);
    let u = 1.0 - t.powf(0.714_285_7);
    (1.0 - u * u).max(0.0).sqrt()
}

/// Bilinear sample of the premultiplied backdrop snapshot (channels 0..=1).
fn sample_bg(snap: &[u8], w: usize, h: usize, ss: usize, x_pt: f32, y_pt: f32) -> [f32; 4] {
    let fx = x_pt * ss as f32 - 0.5;
    let fy = y_pt * ss as f32 - 0.5;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let mut acc = [0.0f32; 4];
    let mut pux = 0i32;
    while pux < 2 {
        let ix = (x0 + pux).clamp(0, w as i32 - 1) as usize;
        let wx = if pux == 0 { 1.0 - tx } else { tx };
        let mut puy = 0i32;
        while puy < 2 {
            let iy = (y0 + puy).clamp(0, h as i32 - 1) as usize;
            let wy = if puy == 0 { 1.0 - ty } else { ty };
            let wgt = wx * wy;
            let i = (iy * w + ix) * 4;
            acc[0] += snap[i] as f32 / 255.0 * wgt;
            acc[1] += snap[i + 1] as f32 / 255.0 * wgt;
            acc[2] += snap[i + 2] as f32 / 255.0 * wgt;
            acc[3] += snap[i + 3] as f32 / 255.0 * wgt;
            puy += 1;
        }
        pux += 1;
    }
    acc
}

/// Blurred backdrop sample (5-tap cross, only when the shader's LOD asks for
/// a visible blur).
fn sample_layer(snap: &[u8], w: usize, h: usize, ss: usize, x_pt: f32, y_pt: f32, blur_pt: f32) -> [f32; 4] {
    if blur_pt <= 0.08 {
        return sample_bg(snap, w, h, ss, x_pt, y_pt);
    }
    let r = blur_pt;
    let c = sample_bg(snap, w, h, ss, x_pt, y_pt);
    let mut acc = [c[0] * 0.4, c[1] * 0.4, c[2] * 0.4, c[3] * 0.4];
    for (ox, oy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r)] {
        let s = sample_bg(snap, w, h, ss, x_pt + ox, y_pt + oy);
        for ch in 0..4 {
            acc[ch] += s[ch] * 0.15;
        }
    }
    acc
}

/// Render one glass lens over the control's already-painted track/fill layer.
pub(crate) fn draw_lens(c: &mut Canvas, d: &LensDraw) {
    let st = d.state;
    let k = d.k.max(1e-4);
    let ss = c.ss;
    let pw = c.width_px();
    let ph = c.height_px();
    if pw == 0 || ph == 0 {
        return;
    }
    let snap = c.snapshot_premult();
    let (cx, cy) = d.center;
    let sx = st.stretch_x.max(0.05);
    let sy = st.stretch_y.max(0.05);
    let hx = st.hx.max(0.5);
    let hy = st.hy.max(0.5);
    let radius = st.radius.clamp(0.0, hx.min(hy));
    let bevel = st.bevel.max(1.0);

    // Bounding box in pt: lens plus drop shadow plus card-border fade room.
    let ext_x = (hx * sx + st.shift_x.abs() + st.shadow_offset * 1.6 + st.shadow_softness * 1.5 + 8.0) * k;
    let ext_top = (hy * sy + 8.0) * k;
    let ext_bot = (hy * sy + st.shadow_offset * 1.6 + st.shadow_softness * 1.5 + 8.0) * k;
    let pw_i = pw as i32;
    let ph_i = ph as i32;
    let x0 = (((cx - ext_x) * ss as f32).floor() as i32).clamp(0, pw_i - 1);
    let x1 = (((cx + ext_x) * ss as f32).ceil() as i32).clamp(0, pw_i - 1);
    let y0 = (((cy - ext_top) * ss as f32).floor() as i32).clamp(0, ph_i - 1);
    let y1 = (((cy + ext_bot) * ss as f32).ceil() as i32).clamp(0, ph_i - 1);

    let aa = 1.0 / (k * ss as f32);
    let _ = ss;
    let w_pt = c.w_pt as f32;
    let h_pt = c.h_pt as f32;
    // Device pixels per design unit (for rim width and blur LOD), matching
    // the shader's `uDevicePx` / `uBlurShift`.
    let escala = (ss as f32 / c.grupo.max(1) as f32).max(0.5);
    let device_px = 1.0 / (k * escala);
    let blur_shift = ((k * escala) / 2.27).max(1e-3).log2();
    let rim_w = (device_px * 1.1).max(1.0);

    // Shader constants derived once per lens.
    let inv_2_2 = 0.454_545_45f32;
    let refract = st.refract;
    let disp = st.disp * 0.35;
    let has_shadow = st.shadow_opacity > 1e-4;
    let ft = st.frost;
    let clear_f = 1.0 - ft;
    let sh_off = st.shadow_offset;
    let sh_soft = st.shadow_softness.max(0.5);
    let sh_op = st.shadow_opacity;
    let (fc, fe) = (d.frost_center, d.frost_edge);
    let alpha_mul = d.alpha_mul.clamp(0.0, 1.0);

    let mut iy = y0;
    while iy <= y1 {
        let py_pt = (iy as f32 + 0.5) / ss as f32;
        let mut ix = x0;
        while ix <= x1 {
            let px_pt = (ix as f32 + 0.5) / ss as f32;
            let lx = (px_pt - cx) / (k * sx);
            let ly = (py_pt - cy) / (k * sy);
            let dist = sdf_at(lx, ly, hx, hy, radius);
            let mask = if dist < -aa {
                1.0
            } else if dist > aa {
                0.0
            } else {
                smoothstep(aa, -aa, dist)
            };
            let idx = iy as usize * pw + ix as usize;

            // Drop shadow (darkens the backdrop outside the lens, and the
            // remaining border inside a soft mask edge).
            if has_shadow && mask < 0.999 {
                let d_near = sdf_at(lx, ly - sh_off, hx, hy, radius);
                let d_far = sdf_at(lx, ly - sh_off * 1.6, hx, hy, radius);
                let tri_near = 1.0 - smoothstep(-6.0, sh_soft, d_near);
                let tri_far = 1.0 - smoothstep(-10.0, sh_soft * 1.5, d_far);
                let vgrad = smoothstep(-0.1, 0.9, ly / hy) * 0.92 + 0.08;
                let prox = smoothstep(-4.0, 14.0, dist);
                let dark = ((tri_near * sh_op + tri_far * sh_op) * vgrad * prox).clamp(0.0, 0.85);
                let border = px_pt.min(py_pt).min(w_pt - px_pt).min(h_pt - py_pt);
                let bfade = smoothstep(0.0, 4.0, border);
                let cov = (1.0 - (1.0 - dark * bfade).powf(inv_2_2)) * (1.0 - mask);
                if cov > 0.0005 {
                    c.sombra_idx(idx, cov);
                }
            }

            if mask > 0.0 {
                // ---- Lens optics ----
                let h = height_at(lx, ly, hx, hy, radius, bevel);
                let hxp = height_at(lx + 1.25, ly, hx, hy, radius, bevel);
                let hyp = height_at(lx, ly + 1.25, hx, hy, radius, bevel);
                let gx = -((hxp - h) / 1.25) * 42.0;
                let gy = -((hyp - h) / 1.25) * 42.0;
                let glen = (gx * gx + gy * gy + 1.0).sqrt();
                let nz = 1.0 / glen;
                let depth = (1.0 - h).clamp(0.0, 1.0);
                let edge = smoothstep(bevel * 0.35, 0.0, -dist);

                let qdx = sdf_at(lx + 1.25, ly, hx, hy, radius) - dist;
                let qdy = sdf_at(lx, ly + 1.25, hx, hy, radius) - dist;
                let qlen2 = qdx * qdx + qdy * qdy;
                let (sdx, sdy) = if qlen2 > 0.0 {
                    let l = qlen2.sqrt();
                    (qdx / l, qdy / l)
                } else {
                    (0.0, 0.0)
                };

                // Refraction with chromatic dispersion.
                let rs = -refract * edge.powf(1.6);
                let rx = sdx * rs;
                let ry = sdy * rs;
                let magden = 1.0 + st.mag * h;
                let mx = if magden > 0.0 { lx / magden } else { lx };
                let my = if magden > 0.0 { ly / magden } else { ly };
                let ox = st.shift_x + mx;
                let oy = my;

                let lod = (st.blur_center + (st.blur_edge - st.blur_center) * edge.powf(1.3) + blur_shift).max(0.0);
                let blur_pt = if lod > 0.05 { ((2.0f32.powf(lod) - 1.0) * 0.5 * k).min(2.0) } else { 0.0 };

                let tr = sample_layer(&snap, pw, ph, ss, cx + (ox + rx * (1.0 + disp)) * k, cy + (oy + ry * (1.0 + disp)) * k, blur_pt);
                let tg = sample_layer(&snap, pw, ph, ss, cx + (ox + rx) * k, cy + (oy + ry) * k, blur_pt);
                let tb = sample_layer(&snap, pw, ph, ss, cx + (ox + rx * (1.0 - disp)) * k, cy + (oy + ry * (1.0 - disp)) * k, blur_pt);

                let base_r = tr[0];
                let base_g = tg[1];
                let base_b = tb[2];
                let t_avg = ((1.0 - tr[3]) + (1.0 - tg[3]) + (1.0 - tb[3])) / 3.0;

                // Top reflection (multiplicative, after sampling).
                let nxx = lx / hx;
                let top_t = smoothstep(0.75, -0.05, ly / hy) * (nxx * -0.12 + 1.0);
                let ktop = top_t * st.top_refl * 0.6 + 0.02;
                let top_r = (1.0 - ktop).clamp(0.0, 1.0).powf(inv_2_2);
                let top_g = top_r;
                let top_b = (1.0 - 0.72 * ktop).clamp(0.0, 1.0).powf(inv_2_2);

                // Frost mix (before inner shading, as in the shader).
                let ftw = depth.powf(1.6);
                let fr = fc.0 + (fe.0 - fc.0) * ftw;
                let fg_ = fc.1 + (fe.1 - fc.1) * ftw;
                let fb = fc.2 + (fe.2 - fc.2) * ftw;
                let g0r = base_r * top_r * clear_f + fr * ft;
                let g0g = base_g * top_g * clear_f + fg_ * ft;
                let g0b = base_b * top_b * clear_f + fb * ft;

                // Inner shading: three darkening bands near the bevel.
                let up = (-sdy).clamp(0.0, 1.0);
                let left = (-sdx).clamp(0.0, 1.0);
                let right = sdx.clamp(0.0, 1.0);
                let down = sdy.clamp(0.0, 1.0);
                let inner = st.inner;
                let b1 = (1.0
                    - (smoothstep(bevel * -0.19, bevel * -0.024, dist)
                        * ((up + left * 0.6) + right * 0.3 + down * 0.15)
                        * inner
                        * 2.2))
                    .clamp(0.0, 1.0)
                    .powf(inv_2_2);
                let b2 = (1.0
                    - (smoothstep(bevel * -0.73, bevel * -0.13, dist) * left * inner * 2.0))
                    .clamp(0.0, 1.0)
                    .powf(inv_2_2);
                let z = (dist + bevel * 0.45) / (bevel * 0.26);
                let b3 = (1.0
                    - ((-z * z).exp()
                        * (right * 0.9 + up * 0.5 + left * 0.4 + down * 0.3)
                        * inner
                        * 1.5))
                    .clamp(0.0, 1.0)
                    .powf(inv_2_2);
                let inner_pow = b1 * b2 * b3;

                // Rim light + fresnel (fixed studio light, no cursor lean).
                let sw = smoothstep(0.1, -0.5, nxx);
                let cool = (0.82f32, 0.90f32, 1.08f32);
                let warm = (1.20f32, 0.95f32, 0.78f32);
                let sr_ = cool.0 + (warm.0 - cool.0) * sw;
                let sg_ = cool.1 + (warm.1 - cool.1) * sw;
                let sb_ = cool.2 + (warm.2 - cool.2) * sw;
                let dm = down * 0.6;
                let mut rim_r = 1.0 + (sr_ - 1.0) * dm;
                let mut rim_g = 1.0 + (sg_ - 1.0) * dm;
                let mut rim_b = 1.0 + (sb_ - 1.0) * dm;
                let lean_mix = left * 0.85;
                rim_r += (0.12 - rim_r) * lean_mix;
                rim_g += (0.60 - rim_g) * lean_mix;
                rim_b += (1.20 - rim_b) * lean_mix;
                let rim_band = smoothstep(rim_w * 1.6, 0.0, (dist + rim_w * 1.8).abs());
                let side_term = right * right * (-(ly / 30.0) * (ly / 30.0)).exp() * 0.9
                    + down * down * 0.2
                    + left * left * 0.55;
                let fres = (1.0 - nz).clamp(0.0, 1.0).powf(6.0) * right * 0.02;
                let rim_term = rim_band * side_term * st.rim + fres;
                let caustic = smoothstep(0.72, 0.98, depth) * down * st.caustic;

                let glass_r = (g0r * inner_pow + rim_r * rim_term + caustic).clamp(0.0, 1.0);
                let glass_g = (g0g * inner_pow + rim_g * rim_term + 0.92 * caustic).clamp(0.0, 1.0);
                let glass_b = (g0b * inner_pow + rim_b * rim_term + 0.86 * caustic).clamp(0.0, 1.0);

                // Surface transparency: where the refracted backdrop is
                // transparent, the host card shows through the glass. The
                // premultiplied glass layer is (glass, 1 - trans); inside the
                // lens it replaces the old backdrop pixel (the shader's
                // `mix(base * keep, glass, mask)`), it does not blend over it.
                let trans = (t_avg * top_r * clear_f * inner_pow).clamp(0.0, 1.0);
                let a_src = 1.0 - trans;
                let a_max = glass_r.max(glass_g).max(glass_b);
                let a_out = a_src.max(a_max).clamp(0.0, 1.0);
                if a_out > 0.0 && alpha_mul > 0.0 {
                    // Disabled controls fade the whole lens layer over the
                    // backdrop; enabled ones replace it at full strength.
                    let m = if alpha_mul >= 0.999 { mask } else { mask * alpha_mul };
                    c.compose_idx(idx, m, glass_r, glass_g, glass_b, a_out);
                }
            }
            ix += 1;
        }
        iy += 1;
    }
}
