//! Clima (Tempo) no visual do macOS Tahoe: painel lateral de vidro, faixa de 24 h, grade de cartões
//! (10 dias, qualidade do ar, vento, UV, precipitação, sensação, umidade, nascer/pôr do sol, lua,
//! pressão, visibilidade) e o mapa do tempo expansível.

use super::*;
use comum::windows::core::Interface;

pub(super) const CONTEUDO_Y: f32 = 224.0;
const SB: f32 = 270.0;
const CARD_R: f32 = 16.0;
const PIF: f32 = std::f32::consts::PI;
pub(super) const SWIPE_W: f32 = 84.0;

fn w_(a: f32) -> Cor {
    rgb(255, 255, 255, a)
}
fn accent() -> Cor {
    if semaforo::aqua() {
        rgb(0, 136, 255, 1.0)
    } else {
        rgb(10, 132, 255, 1.0)
    }
}

// ---------------------------------------------------------------- geometria / desenho base

unsafe fn fill_poly(pts: &[Ponto], c: Cor) {
    if pts.len() < 3 {
        return;
    }
    let Ok(f) = rt().GetFactory() else { return };
    let Ok(g) = f.CreatePathGeometry() else { return };
    if let Ok(sk) = g.Open() {
        sk.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
        for p in &pts[1..] {
            sk.AddLine(*p);
        }
        sk.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = sk.Close();
        br().SetColor(&c);
        rt().FillGeometry(&g, br(), None);
    }
}

unsafe fn push_rr_clip(r: RectF, rad: f32) -> bool {
    let Ok(f) = rt().GetFactory() else { return false };
    let Ok(g) = f.CreateRoundedRectangleGeometry(&rr(r, rad, rad)) else { return false };
    let lp = D2D1_LAYER_PARAMETERS {
        contentBounds: rf(-1e9, -1e9, 1e9, 1e9),
        geometricMask: std::mem::ManuallyDrop::new(Some(g.cast().unwrap())),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: comum::mat::ident(),
        opacity: 1.0,
        opacityBrush: std::mem::ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS_NONE,
    };
    rt().PushLayer(&lp, None);
    std::mem::ManuallyDrop::into_inner(lp.geometricMask);
    true
}

/// apaga (deixa transparente) a area do painel na swap chain: ali aparece o vidro da Composicao
unsafe fn furar_painel_pr(r: RectF, rad: f32) {
    if let Ok(dc) = rt().cast::<ID2D1DeviceContext>() {
        let Ok(f) = rt().GetFactory() else { return };
        let Some(g) = comum::squircle::squircle(&f, r, rad) else { return };
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
        br().SetColor(&col(0.0, 0.0, 0.0, 0.0));
        dc.FillGeometry(&g, br(), None);
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
    }
}

/// botão redondo de Liquid Glass (como o "+" do app da Apple): corpo translúcido com gradiente, brilho
/// superior, sombra suave e o aro especular de `vidro::borda`
unsafe fn botao_vidro_liquido(r: RectF, escuro: bool) {
    let rad = (r.bottom - r.top) / 2.0;
    for k in (1..=3).rev() {
        let k = k as f32;
        comum::squircle::fill(
            rt(),
            br(),
            rf(r.left - k * 0.5, r.top + k * 0.6, r.right + k * 0.5, r.bottom + k * 1.1),
            rad + k,
            col(0.0, 0.0, 0.0, if escuro { 0.12 } else { 0.05 }),
        );
    }
    // corpo de vidro: deixa o ceu aparecer por tras (nao e cinza opaco)
    let (top, mid, bot) = if escuro {
        (col(1.0, 1.0, 1.0, 0.18), col(1.0, 1.0, 1.0, 0.06), col(1.0, 1.0, 1.0, 0.10))
    } else {
        (col(1.0, 1.0, 1.0, 0.58), col(1.0, 1.0, 1.0, 0.28), col(1.0, 1.0, 1.0, 0.38))
    };
    if let Some(lg) = linear(rt(), &[(0.0, top), (0.55, mid), (1.0, bot)], pt(r.left, r.top), pt(r.left, r.bottom)) {
        rt().FillRoundedRectangle(&rr(r, rad, rad), &lg);
    } else {
        fill(r, top, rad);
    }
    // brilho de cima (como o reflexo do Liquid Glass)
    if let Some(lg) = linear(
        rt(),
        &[(0.0, col(1.0, 1.0, 1.0, if escuro { 0.24 } else { 0.6 })), (0.5, col(1.0, 1.0, 1.0, 0.0))],
        pt(r.left, r.top),
        pt(r.left, (r.top + r.bottom) / 2.0),
    ) {
        rt().FillRoundedRectangle(&rr(rf(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), rad - 0.5, rad - 0.5), &lg);
    }
    comum::vidro::borda(rt(), r, rad, 1.0, escuro, 1.0, true, 1.0, -1.0, -1.0);
}

fn glass_card(r: RectF) {
    unsafe {
        let top = w_(0.20);
        let bot = w_(0.12);
        if let Some(lg) = linear(rt(), &[(0.0, top), (1.0, bot)], pt(r.left, r.top), pt(r.left, r.bottom)) {
            rt().FillRoundedRectangle(&rr(r, CARD_R, CARD_R), &lg);
        } else {
            fill(r, w_(0.15), CARD_R);
        }
        stroke_rect(rf(r.left + 0.25, r.top + 0.25, r.right - 0.25, r.bottom - 0.25), w_(0.20), CARD_R - 0.25, 0.6);
    }
}

fn grad_bar(r: RectF, rad: f32, stops: &[(f32, Cor)]) {
    unsafe {
        if let Some(lg) = linear(rt(), stops, pt(r.left, r.top), pt(r.right, r.top)) {
            rt().FillRoundedRectangle(&rr(r, rad, rad), &lg);
        }
    }
}

fn marker(p: Ponto, c: Cor) {
    circle(pt(p.x, p.y + 1.0), 5.6, rgb(0, 0, 0, 0.25), true, 0.0);
    circle(p, 5.0, w_(0.98), true, 0.0);
    circle(p, 2.6, c, true, 0.0);
}

// ---------------------------------------------------------------- ícones de cabeçalho

unsafe fn hdr_icon(kind: &str, cx: f32, cy: f32, c: Cor) {
    let col_ = c;
    match kind {
        "clock" => {
            circle(pt(cx, cy), 5.2, col_, false, 1.3);
            strokes(&[(pt(cx, cy), pt(cx, cy - 3.0)), (pt(cx, cy), pt(cx + 2.2, cy + 1.0))], col_, 1.3);
        }
        "cal" => {
            stroke_rect(rf(cx - 5.4, cy - 4.6, cx + 5.4, cy + 5.4), col_, 1.8, 1.2);
            strokes(&[(pt(cx - 5.0, cy - 1.6), pt(cx + 5.0, cy - 1.6)), (pt(cx - 2.6, cy - 6.4), pt(cx - 2.6, cy - 3.8)), (pt(cx + 2.6, cy - 6.4), pt(cx + 2.6, cy - 3.8))], col_, 1.2);
        }
        "wind" => {
            strokes(
                &[
                    (pt(cx - 6.0, cy - 2.6), pt(cx + 2.6, cy - 2.6)),
                    (pt(cx - 6.0, cy + 0.2), pt(cx + 5.6, cy + 0.2)),
                    (pt(cx - 6.0, cy + 3.0), pt(cx + 1.2, cy + 3.0)),
                ],
                col_,
                1.3,
            );
            circle(pt(cx + 3.4, cy - 3.6), 1.5, col_, false, 1.2);
            circle(pt(cx + 2.2, cy + 4.0), 1.4, col_, false, 1.2);
        }
        "uv" => {
            circle(pt(cx, cy), 2.7, col_, true, 0.0);
            let mut segs = Vec::new();
            for k in 0..8 {
                let an = k as f32 * PIF / 4.0;
                let (s_, c_) = (an.sin(), an.cos());
                segs.push((pt(cx + s_ * 4.4, cy + c_ * 4.4), pt(cx + s_ * 6.2, cy + c_ * 6.2)));
            }
            strokes(&segs, col_, 1.3);
        }
        "drop" => {
            let pts = [
                pt(cx, cy - 6.0), pt(cx - 4.0, cy + 0.4), pt(cx - 3.4, cy + 3.6), pt(cx, cy + 5.6),
                pt(cx + 3.4, cy + 3.6), pt(cx + 4.0, cy + 0.4),
            ];
            fill_poly(&pts, col_);
        }
        "feels" => {
            stroke_rect(rf(cx - 1.9, cy - 6.2, cx + 1.9, cy + 1.8), col_, 1.9, 1.2);
            circle(pt(cx, cy + 3.6), 2.9, col_, true, 0.0);
            line(pt(cx, cy - 3.4), pt(cx, cy + 2.4), col_, 1.3);
        }
        "eye" => {
            let mut segs = Vec::new();
            for k in 0..=12 {
                let u = k as f32 / 12.0;
                let x = cx - 6.0 + 12.0 * u;
                segs.push(pt(x, cy - (u * PIF).sin() * 3.6));
            }
            polyline(&segs, col_, 1.2, false);
            let mut segs2 = Vec::new();
            for k in 0..=12 {
                let u = k as f32 / 12.0;
                let x = cx - 6.0 + 12.0 * u;
                segs2.push(pt(x, cy + (u * PIF).sin() * 3.6));
            }
            polyline(&segs2, col_, 1.2, false);
            circle(pt(cx, cy), 1.9, col_, true, 0.0);
        }
        "gauge" => {
            let mut pts = Vec::new();
            for k in 0..=16 {
                let a = PIF + PIF * k as f32 / 16.0;
                pts.push(pt(cx + a.cos() * 5.6, cy + 2.6 + a.sin() * 5.6));
            }
            polyline(&pts, col_, 1.3, false);
            line(pt(cx, cy + 2.6), pt(cx + 3.4, cy - 1.6), col_, 1.3);
            circle(pt(cx, cy + 2.6), 1.2, col_, true, 0.0);
        }
        "sunrise" => {
            let mut pts = Vec::new();
            for k in 0..=12 {
                let a = PIF + PIF * k as f32 / 12.0;
                pts.push(pt(cx + a.cos() * 3.4, cy + 2.6 + a.sin() * 3.4));
            }
            fill_poly(&pts, col_);
            line(pt(cx - 6.0, cy + 3.2), pt(cx + 6.0, cy + 3.2), col_, 1.3);
            strokes(&[(pt(cx, cy - 5.8), pt(cx, cy - 4.0)), (pt(cx - 4.8, cy - 2.6), pt(cx - 3.4, cy - 1.2)), (pt(cx + 4.8, cy - 2.6), pt(cx + 3.4, cy - 1.2))], col_, 1.2);
        }
        "moon" => {
            let pts = crescent(cx, cy, 6.0, 3.0, -1.2, 5.5);
            fill_poly(&pts, col_);
        }
        "air" => {
            let segs: Vec<(Ponto, Ponto)> = (0..3)
                .map(|k| {
                    let y = cy - 3.0 + k as f32 * 3.0;
                    (pt(cx - 5.5 + (k % 2) as f32 * 1.5, y), pt(cx + 5.5 - (k % 2) as f32 * 1.2, y))
                })
                .collect();
            strokes(&segs, col_, 1.3);
        }
        _ => {
            stroke_rect(rf(cx - 5.5, cy - 4.4, cx + 5.5, cy + 4.4), col_, 2.0, 1.2);
            strokes(&[(pt(cx - 3.4, cy), pt(cx + 3.4, cy)), (pt(cx, cy - 3.0), pt(cx, cy + 3.0))], col_, 1.2);
        }
    }
}

fn card_title(r: RectF, icon: &str, title: &str) {
    unsafe {
        hdr_icon(icon, r.left + 20.0, r.top + 17.0, w_(0.72));
    }
    text(title, tf("hdrg"), rf(r.left + 32.0, r.top + 8.0, r.right - 12.0, r.top + 26.0), w_(0.78));
}

// ---------------------------------------------------------------- glifos do tempo (simbolos multicor)
// Formas proprias desenhadas em canvas 24x24 conforme symbol-map.json / symbols-usage.md do pacote de
// porte: nuvem com base em y~15, precipitacao/raio/neve em y15-22, sol/lua no alto a direita, linhas
// com pontas arredondadas. Cores multicor: sol #FFCC00, nuvem/lua/neve/raio #FFFFFF, chuva #55BEF0,
// azul/tint #007AFF, vermelho #FF3B30. Nenhum SVG/path da Apple e usado.

fn col_sun() -> Cor {
    rgb(255, 204, 0, 1.0)
}
fn ic_white() -> Cor {
    rgb(255, 255, 255, 1.0)
}
fn ic_cyan() -> Cor {
    rgb(85, 190, 240, 1.0)
}
#[allow(dead_code)]
fn ic_red() -> Cor {
    rgb(255, 59, 48, 1.0)
}

/// canvas de simbolo: mapeia coordenadas 24x24 (y para baixo) para a tela
#[derive(Clone, Copy)]
struct Ig {
    cx: f32,
    cy: f32,
    u: f32,
}
impl Ig {
    fn new(cx: f32, cy: f32, s: f32) -> Self {
        Self { cx, cy, u: s / 24.0 }
    }
    #[inline]
    fn p(&self, x: f32, y: f32) -> Ponto {
        pt(self.cx + (x - 12.0) * self.u, self.cy + (y - 12.0) * self.u)
    }
    /// sub-canvas cujo ponto (12,12) cai em (tx,ty) do canvas pai, escalado por sc
    fn sub(&self, tx: f32, ty: f32, sc: f32) -> Self {
        Self { cx: self.cx + (tx - 12.0) * self.u, cy: self.cy + (ty - 12.0) * self.u, u: self.u * sc }
    }
    #[inline]
    fn w(&self, w: f32) -> f32 {
        (w * self.u).max(0.8)
    }
}

unsafe fn ic_style() -> Option<ID2D1StrokeStyle> {
    let f = rt().GetFactory().ok()?;
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 10.0,
        ..Default::default()
    };
    f.CreateStrokeStyle(&props, None).ok()
}

unsafe fn ic_stroke_segs(segs: &[(Ponto, Ponto)], c: Cor, w: f32) {
    if segs.is_empty() {
        return;
    }
    br().SetColor(&c);
    let st = ic_style();
    comum::draw_strokes(rt(), br(), segs, w, st.as_ref());
}

#[allow(dead_code)]
unsafe fn ic_stroke_poly(pts: &[Ponto], c: Cor, w: f32) {
    if pts.len() < 2 {
        return;
    }
    br().SetColor(&c);
    let st = ic_style();
    comum::draw_polyline(rt(), br(), pts, w, false, st.as_ref());
}

unsafe fn ic_line(v: &Ig, x0: f32, y0: f32, x1: f32, y1: f32, c: Cor, w: f32) {
    ic_stroke_segs(&[(v.p(x0, y0), v.p(x1, y1))], c, v.w(w));
}

#[allow(dead_code)]
fn ic_arc_pts(v: &Ig, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Ponto> {
    let mut pts = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let a = a0 + (a1 - a0) * k as f32 / n as f32;
        pts.push(v.p(cx + a.cos() * r, cy + a.sin() * r));
    }
    pts
}

/// silhueta da nuvem: 3 lobulos + base reta em y=15 (x 2.8..20.6)
unsafe fn ic_cloud(v: &Ig, c: Cor) {
    let fill = |x: f32, y: f32, r: f32| {
        rt().FillEllipse(&ell(v.p(x, y), r * v.u, r * v.u), br());
    };
    br().SetColor(&c);
    fill(6.7, 11.2, 3.8);
    fill(11.9, 8.9, 4.9);
    fill(16.9, 11.5, 3.4);
    let a = v.p(2.9, 10.3);
    let b = v.p(20.4, 15.0);
    rt().FillRoundedRectangle(&rr(rf(a.x, a.y, b.x, b.y), 2.4 * v.u, 2.4 * v.u), br());
}

/// sol.max.fill: disco + 8 raios curtos amarelos
unsafe fn ic_sun(v: &Ig, c: Cor) {
    circle(v.p(12.0, 12.0), 4.2 * v.u, c, true, 0.0);
    let mut segs = Vec::with_capacity(8);
    for k in 0..8 {
        let a = k as f32 * PIF / 4.0;
        let (s_, c_) = (a.sin(), a.cos());
        segs.push((v.p(12.0 + c_ * 6.1, 12.0 + s_ * 6.1), v.p(12.0 + c_ * 8.7, 12.0 + s_ * 8.7)));
    }
    ic_stroke_segs(&segs, c, v.w(1.9));
}

/// estrela de 4 pontas (brilho) usada em moon.stars.fill
unsafe fn ic_star4(v: &Ig, x: f32, y: f32, r: f32, c: Cor) {
    let mut pts = Vec::with_capacity(8);
    for k in 0..8 {
        let a = k as f32 * PIF / 4.0 - PIF / 2.0;
        let rr_ = if k % 2 == 0 { r } else { r * 0.30 };
        pts.push(v.p(x + a.cos() * rr_, y + a.sin() * rr_));
    }
    fill_poly(&pts, c);
}

unsafe fn ic_crescent(v: &Ig, cx: f32, cy: f32, r: f32, dx: f32, dy: f32, rc: f32, c: Cor) {
    let pts = crescent(v.p(cx, cy).x, v.p(cx, cy).y, r * v.u, dx * v.u, dy * v.u, rc * v.u);
    fill_poly(&pts, c);
}

/// lua crescente + estrelas (branco)
unsafe fn ic_moon_stars(v: &Ig) {
    let c = ic_white();
    ic_crescent(v, 11.0, 12.4, 6.0, 3.0, -2.2, 5.2, c);
    ic_star4(v, 17.5, 6.9, 2.5, c);
    ic_star4(v, 19.7, 10.7, 1.4, c);
}

/// crescente do canto superior direito (cloud.moon.*)
unsafe fn ic_moon_back(v: &Ig) {
    let m = v.sub(17.2, 7.3, 0.62);
    ic_crescent(&m, 12.0, 12.0, 6.0, 2.8, -2.2, 5.2, ic_white());
}

/// sol do canto superior direito (cloud.sun.*)
unsafe fn ic_sun_back(v: &Ig) {
    let s = v.sub(17.3, 7.2, 0.62);
    ic_sun(&s, col_sun());
}

fn ic_drop_segs(v: &Ig, xs: &[f32], y0: f32, y1: f32) -> Vec<(Ponto, Ponto)> {
    xs.iter().map(|&x| (v.p(x, y0), v.p(x - 0.95, y1))).collect()
}

/// floco de neve em asterisco de 6 bracos (com raminhos)
unsafe fn ic_snow_arm(v: &Ig, x: f32, y: f32, r: f32, c: Cor, w: f32) {
    let mut segs: Vec<(Ponto, Ponto)> = Vec::with_capacity(18);
    for k in 0..3 {
        let a = k as f32 * PIF / 3.0 + PIF / 2.0;
        let (s_, c_) = (a.sin(), a.cos());
        segs.push((v.p(x - c_ * r, y - s_ * r), v.p(x + c_ * r, y + s_ * r)));
    }
    if r >= 1.7 {
        let br_len = r * 0.34;
        for k in 0..6 {
            let a = k as f32 * PIF / 3.0;
            let (s_, c_) = (a.sin(), a.cos());
            let bx = x + c_ * r * 0.62;
            let by = y + s_ * r * 0.62;
            for sg in [-1.0f32, 1.0] {
                let aa = a + sg * 0.95;
                segs.push((v.p(bx, by), v.p(bx + aa.cos() * br_len, by + aa.sin() * br_len)));
            }
        }
    }
    ic_stroke_segs(&segs, c, v.w(w));
}

/// raio branco (deslocamento vertical opcional em unidades 24)
unsafe fn ic_bolt(v: &Ig, dy: f32) {
    let raw: [(f32, f32); 7] = [
        (13.5, 14.3),
        (10.2, 18.4),
        (12.2, 18.4),
        (10.4, 22.6),
        (15.1, 17.3),
        (12.8, 17.3),
        (14.9, 14.3),
    ];
    let pts: Vec<Ponto> = raw.iter().map(|(x, y)| v.p(*x, *y + dy)).collect();
    fill_poly(&pts, ic_white());
}

/// raio branco menor para as variantes com sol/lua (a nuvem fica menor e mais acima)
#[allow(dead_code)]
unsafe fn ic_bolt_compact(v: &Ig) {
    let raw: [(f32, f32); 7] = [
        (13.2, 13.4),
        (10.6, 17.0),
        (12.3, 17.0),
        (10.8, 21.4),
        (14.7, 16.0),
        (12.8, 16.0),
        (14.5, 13.4),
    ];
    let pts: Vec<Ponto> = raw.iter().map(|(x, y)| v.p(*x, *y)).collect();
    fill_poly(&pts, ic_white());
}

unsafe fn ic_cloud_fill(v: &Ig) {
    ic_cloud(v, ic_white());
}

unsafe fn ic_cloud_sun(v: &Ig) {
    ic_sun_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
}

unsafe fn ic_cloud_moon(v: &Ig) {
    ic_moon_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
}

unsafe fn ic_cloud_rain(v: &Ig) {
    ic_cloud(v, ic_white());
    let segs = ic_drop_segs(v, &[7.6, 11.7, 15.8], 16.3, 20.4);
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.8));
}

unsafe fn ic_cloud_heavyrain(v: &Ig) {
    ic_cloud(&v.sub(12.0, 11.3, 0.92), ic_white());
    let segs = ic_drop_segs(v, &[5.6, 8.8, 12.0, 15.2, 18.4], 16.4, 21.3);
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.8));
}

unsafe fn ic_cloud_drizzle(v: &Ig) {
    ic_cloud(v, ic_white());
    let segs = [
        (v.p(7.4, 16.6), v.p(6.9, 17.7)),
        (v.p(11.5, 16.6), v.p(11.0, 17.7)),
        (v.p(15.6, 16.6), v.p(15.1, 17.7)),
        (v.p(13.4, 19.2), v.p(12.9, 20.3)),
        (v.p(9.4, 19.2), v.p(8.9, 20.3)),
    ];
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.8));
}

unsafe fn ic_cloud_sleet(v: &Ig) {
    ic_cloud(v, ic_white());
    let segs = [
        (v.p(7.2, 16.6), v.p(6.3, 20.2)),
        (v.p(17.4, 16.6), v.p(16.5, 20.2)),
    ];
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.8));
    ic_snow_arm(v, 11.9, 18.6, 2.1, ic_white(), 1.6);
}

unsafe fn ic_cloud_snow(v: &Ig) {
    ic_cloud(v, ic_white());
    ic_snow_arm(v, 7.6, 18.2, 2.0, ic_white(), 1.55);
    ic_snow_arm(v, 12.1, 19.4, 2.2, ic_white(), 1.6);
    ic_snow_arm(v, 16.5, 18.1, 2.0, ic_white(), 1.55);
}

unsafe fn ic_cloud_hail(v: &Ig) {
    ic_cloud(v, ic_white());
    for (x, y) in [(8.1f32, 18.2f32), (12.0, 19.7), (15.9, 18.2)] {
        circle(v.p(x, y), 1.4 * v.u, ic_white(), true, 0.0);
    }
}

unsafe fn ic_cloud_fog(v: &Ig) {
    ic_cloud(&v.sub(12.0, 10.6, 0.86), ic_white());
    let a = ic_white();
    let l1 = rgb(255, 255, 255, 0.72);
    let segs = [
        (v.p(6.5, 16.4), v.p(17.5, 16.4)),
        (v.p(4.2, 18.5), v.p(19.8, 18.5)),
        (v.p(7.6, 20.6), v.p(16.4, 20.6)),
    ];
    let _ = a;
    ic_stroke_segs(&segs, l1, v.w(1.7));
}

#[allow(dead_code)]
unsafe fn ic_sun_haze(v: &Ig) {
    let s = v.sub(12.0, 9.6, 0.80);
    ic_sun(&s, col_sun());
    let segs = [
        (v.p(3.4, 16.0), v.p(20.6, 16.0)),
        (v.p(5.6, 18.2), v.p(18.4, 18.2)),
        (v.p(7.6, 20.4), v.p(16.4, 20.4)),
    ];
    ic_stroke_segs(&segs, ic_white(), v.w(1.75));
}

unsafe fn ic_cloud_sun_rain(v: &Ig) {
    ic_sun_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
    let segs = ic_drop_segs(v, &[8.3, 12.1, 15.9], 16.7, 20.5);
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.75));
}

unsafe fn ic_cloud_moon_rain(v: &Ig) {
    ic_moon_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
    let segs = ic_drop_segs(v, &[8.3, 12.1, 15.9], 16.7, 20.5);
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.75));
}

unsafe fn ic_cloud_bolt(v: &Ig) {
    ic_cloud(&v.sub(12.0, 11.2, 0.90), ic_white());
    ic_bolt(v, -0.6);
}

unsafe fn ic_cloud_bolt_rain(v: &Ig) {
    ic_cloud(&v.sub(12.0, 11.2, 0.90), ic_white());
    let segs = [
        (v.p(6.0, 16.0), v.p(5.1, 19.1)),
        (v.p(8.4, 16.0), v.p(7.5, 19.1)),
        (v.p(16.0, 16.0), v.p(15.1, 19.1)),
        (v.p(18.4, 16.0), v.p(17.5, 19.1)),
    ];
    ic_stroke_segs(&segs, ic_cyan(), v.w(1.75));
    ic_bolt(v, -0.4);
}

#[allow(dead_code)]
unsafe fn ic_cloud_sun_bolt(v: &Ig) {
    ic_sun_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
    ic_bolt_compact(v);
}

#[allow(dead_code)]
unsafe fn ic_cloud_moon_bolt(v: &Ig) {
    ic_moon_back(v);
    ic_cloud(&v.sub(10.4, 13.1, 0.84), ic_white());
    ic_bolt_compact(v);
}

#[allow(dead_code)]
unsafe fn ic_wind(v: &Ig) {
    let c = ic_white();
    // linha de cima com volta espiralada a direita
    let mut p1: Vec<Ponto> = vec![v.p(2.8, 8.6), v.p(14.6, 8.6)];
    p1.extend(ic_arc_pts(v, 14.6, 6.4, 2.2, PIF / 2.0, -PIF * 0.65, 18));
    ic_stroke_poly(&p1, c, v.w(2.0));
    // linha do meio com volta menor
    let mut p2: Vec<Ponto> = vec![v.p(4.4, 12.7), v.p(16.8, 12.7)];
    p2.extend(ic_arc_pts(v, 16.8, 14.5, 1.8, -PIF / 2.0, PIF * 0.62, 16));
    ic_stroke_poly(&p2, c, v.w(2.0));
    // linha de baixo ondulada
    let mut p3 = Vec::new();
    for k in 0..=16 {
        let x = 3.6 + (18.0 - 3.6) * k as f32 / 16.0;
        let y = 17.0 + (k as f32 * 0.55).sin() * 0.85;
        p3.push(v.p(x, y));
    }
    ic_stroke_poly(&p3, c, v.w(2.0));
}

#[allow(dead_code)]
unsafe fn ic_wind_snow(v: &Ig) {
    let c = ic_white();
    let mut p1: Vec<Ponto> = vec![v.p(2.8, 9.4), v.p(13.4, 9.4)];
    p1.extend(ic_arc_pts(v, 13.4, 7.4, 2.0, PIF / 2.0, -PIF * 0.65, 16));
    ic_stroke_poly(&p1, c, v.w(2.0));
    let mut p2: Vec<Ponto> = vec![v.p(4.2, 13.2), v.p(15.2, 13.2)];
    p2.extend(ic_arc_pts(v, 15.2, 14.9, 1.7, -PIF / 2.0, PIF * 0.62, 14));
    ic_stroke_poly(&p2, c, v.w(2.0));
    let mut p3 = Vec::new();
    for k in 0..=14 {
        let x = 3.6 + (14.4 - 3.6) * k as f32 / 14.0;
        let y = 17.4 + (k as f32 * 0.55).sin() * 0.8;
        p3.push(v.p(x, y));
    }
    ic_stroke_poly(&p3, c, v.w(2.0));
    ic_snow_arm(v, 17.6, 5.6, 1.7, c, 1.5);
    ic_snow_arm(v, 19.6, 17.6, 1.5, c, 1.45);
}

#[allow(dead_code)]
unsafe fn ic_smoke(v: &Ig) {
    for (i, (x, alpha)) in [(8.0f32, 1.0f32), (12.2, 0.86), (16.3, 0.70)].iter().enumerate() {
        let mut pts = Vec::new();
        for k in 0..=20 {
            let y = 4.6 + 14.8 * k as f32 / 20.0;
            let ph = k as f32 * 0.52 + i as f32 * 0.9;
            let xx = x + ph.sin() * 1.35;
            pts.push(v.p(xx, y));
        }
        ic_stroke_poly(&pts, rgb(255, 255, 255, *alpha), v.w(1.9));
    }
}

#[allow(dead_code)]
unsafe fn ic_sun_dust(v: &Ig) {
    let s = v.sub(12.0, 9.4, 0.82);
    ic_sun(&s, col_sun());
    // pontinhos de poeira (deterministicos)
    for k in 0..16u32 {
        let x = 3.4 + h2_ic(k, 11) * 17.2;
        let y = 14.6 + h2_ic(k, 23) * 6.6;
        circle(v.p(x, y), (0.42 + 0.22 * h2_ic(k, 37)) * v.u, ic_white(), true, 0.0);
    }
}

#[allow(dead_code)]
unsafe fn ic_moon_haze(v: &Ig) {
    let m = v.sub(12.0, 9.2, 0.80);
    ic_crescent(&m, 12.0, 12.0, 6.0, 2.8, -2.2, 5.2, ic_white());
    let segs = [
        (v.p(3.8, 16.2), v.p(20.2, 16.2)),
        (v.p(6.0, 18.3), v.p(18.0, 18.3)),
        (v.p(8.0, 20.4), v.p(16.0, 20.4)),
    ];
    ic_stroke_segs(&segs, ic_white(), v.w(1.75));
}

#[allow(dead_code)]
fn h2_ic(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b1) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}

/// termometro (corpo branco em contorno, liquido na cor dada) + opcional floco de neve ou sol
unsafe fn ic_thermometer(v: &Ig, fluid: Cor, extra: u8) {
    let white = ic_white();
    let tube = rf(v.p(7.2, 3.6).x, v.p(7.2, 3.6).y, v.p(10.8, 16.6).x, v.p(10.8, 16.6).y);
    br().SetColor(&white);
    rt().DrawRoundedRectangle(&rr(tube, 1.8 * v.u, 1.8 * v.u), br(), v.w(1.55), None);
    let bc = pt(v.p(9.0, 18.5).x, v.p(9.0, 18.5).y);
    br().SetColor(&white);
    rt().DrawEllipse(&ell(bc, 2.95 * v.u, 2.95 * v.u), br(), v.w(1.55), None);
    // liquido
    br().SetColor(&fluid);
    let liq = rf(v.p(8.15, 6.8).x, v.p(8.15, 6.8).y, v.p(9.85, 18.4).x, v.p(9.85, 18.4).y);
    rt().FillRoundedRectangle(&rr(liq, 0.85 * v.u, 0.85 * v.u), br());
    rt().FillEllipse(&ell(bc, 1.8 * v.u, 1.8 * v.u), br());
    match extra {
        1 => ic_snow_arm(v, 17.3, 7.6, 2.9, white, 1.55),
        2 => {
            let s = v.sub(17.2, 7.4, 0.54);
            ic_sun(&s, col_sun());
        }
        _ => {}
    }
}

/// sunrise.fill / sunset.fill: meia-sol amarelo + linha do horizonte branca + seta branca
unsafe fn ic_sunrise_sunset(v: &Ig, rising: bool) {
    let yel = col_sun();
    let white = ic_white();
    let hy = 19.3f32;
    let r = 4.5f32;
    // meia-sol acima da linha
    let mut pts = Vec::with_capacity(24);
    for k in 0..=22 {
        let a = PIF + PIF * k as f32 / 22.0;
        pts.push(v.p(12.0 + a.cos() * r, hy + a.sin() * r));
    }
    fill_poly(&pts, yel);
    // raios superiores
    let mut segs = Vec::new();
    for k in 0..5 {
        let a = PIF + 0.32 + (PIF - 0.64) * k as f32 / 4.0;
        let (s_, c_) = (a.sin(), a.cos());
        segs.push((v.p(12.0 + c_ * 6.3, hy + s_ * 6.3), v.p(12.0 + c_ * 8.9, hy + s_ * 8.9)));
    }
    ic_stroke_segs(&segs, yel, v.w(1.85));
    // horizonte
    ic_line(v, 2.8, hy + 1.05, 21.2, hy + 1.05, white, 2.0);
    // seta
    if rising {
        ic_line(v, 12.0, 11.4, 12.0, 6.2, white, 2.2);
        let tri = [v.p(12.0, 3.4), v.p(8.4, 7.7), v.p(15.6, 7.7)];
        fill_poly(&tri, white);
    } else {
        ic_line(v, 12.0, 3.8, 12.0, 9.0, white, 2.2);
        let tri = [v.p(12.0, 11.8), v.p(8.4, 7.5), v.p(15.6, 7.5)];
        fill_poly(&tri, white);
    }
}

/// snowflake isolado
#[allow(dead_code)]
unsafe fn ic_snowflake(v: &Ig) {
    ic_snow_arm(v, 12.0, 12.0, 7.6, ic_white(), 1.9);
}

/// simbolo de condicao a partir do codigo WMO (e dia/noite)
pub(super) unsafe fn weather_glyph(code: i32, day: bool, cx: f32, cy: f32, s: f32) {
    let v = Ig::new(cx, cy, s);
    match code {
        0 | 1 => {
            if day {
                ic_sun(&v, col_sun());
            } else {
                ic_moon_stars(&v);
            }
        }
        2 => {
            if day {
                ic_cloud_sun(&v);
            } else {
                ic_cloud_moon(&v);
            }
        }
        3 => ic_cloud_fill(&v),
        45 | 48 => ic_cloud_fog(&v),
        51 | 53 | 55 => ic_cloud_drizzle(&v),
        56 | 57 => ic_cloud_sleet(&v),
        61 | 80 => ic_cloud_rain(&v),
        63 | 81 => ic_cloud_heavyrain(&v),
        65 | 82 => {
            if day {
                ic_cloud_sun_rain(&v);
            } else {
                ic_cloud_moon_rain(&v);
            }
        }
        66 | 67 => ic_thermometer(&v, ic_cyan(), 1),
        68 | 69 => ic_cloud_hail(&v),
        71 | 73 | 75 | 77 | 85 | 86 => ic_cloud_snow(&v),
        95 => ic_cloud_bolt(&v),
        96 | 99 => ic_cloud_bolt_rain(&v),
        _ => ic_cloud_fill(&v),
    }
}

/// simbolo do marcador de nascer/por do sol na faixa por hora
unsafe fn sunrise_glyph(cx: f32, cy: f32, s: f32) {
    ic_sunrise_sunset(&Ig::new(cx, cy, s), true);
}

unsafe fn sunset_glyph(cx: f32, cy: f32, s: f32) {
    ic_sunrise_sunset(&Ig::new(cx, cy, s), false);
}

unsafe fn moon_phase_glyph(cx: f32, cy: f32, r: f32, phase: f32) {
    let p = phase.rem_euclid(1.0);
    let cosw = (std::f32::consts::TAU * p).cos();
    circle(pt(cx, cy), r, rgb(44, 52, 74, 0.72), true, 0.0);
    let n = 30;
    let mut pts = Vec::new();
    if p <= 0.5 {
        for k in 0..=n {
            let t = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / n as f32;
            pts.push(pt(cx + r * t.cos(), cy + r * t.sin()));
        }
        for k in (0..=n).rev() {
            let t = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / n as f32;
            pts.push(pt(cx + cosw * r * t.cos(), cy + r * t.sin()));
        }
    } else {
        for k in 0..=n {
            let t = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * k as f32 / n as f32;
            pts.push(pt(cx - r * t.cos(), cy + r * t.sin()));
        }
        for k in (0..=n).rev() {
            let t = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * k as f32 / n as f32;
            pts.push(pt(cx - cosw * r * t.cos(), cy + r * t.sin()));
        }
    }
    fill_poly(&pts, rgb(255, 255, 255, 1.0));
    circle(pt(cx, cy), r, w_(0.16), false, 1.0);
}

fn crescent(cx: f32, cy: f32, r: f32, dx: f32, dy: f32, rc: f32) -> Vec<Ponto> {
    use std::f32::consts::TAU;
    let mut pts = Vec::new();
    let d = (dx * dx + dy * dy).sqrt();
    if d <= 1e-3 || d >= r + rc || d <= (r - rc).abs() {
        for k in 0..32 {
            let a = k as f32 * TAU / 32.0;
            pts.push(pt(cx + a.cos() * r, cy + a.sin() * r));
        }
        return pts;
    }
    let a = (r * r - rc * rc + d * d) / (2.0 * d);
    let h = (r * r - a * a).max(0.0).sqrt();
    let (ux, uy) = (dx / d, dy / d);
    let p1 = pt(cx + a * ux - h * uy, cy + a * uy + h * ux);
    let p2 = pt(cx + a * ux + h * uy, cy + a * uy - h * ux);
    let phi = dy.atan2(dx);
    let delta = (h / a).atan();
    let n = 22;
    // arco maior do círculo grande, de P1 (phi+delta) até P2 (phi-delta+2PI), passando pelo lado oposto ao corte
    let start_big = phi + delta;
    let span_big = TAU - 2.0 * delta;
    for k in 0..=n {
        let ang = start_big + span_big * k as f32 / n as f32;
        pts.push(pt(cx + ang.cos() * r, cy + ang.sin() * r));
    }
    // arco do círculo do corte, de P2 de volta a P1, passando pelo lado voltado ao centro grande
    let a1 = (p1.y - (cy + dy)).atan2(p1.x - (cx + dx));
    let a2 = (p2.y - (cy + dy)).atan2(p2.x - (cx + dx));
    let amid = (-dy).atan2(-dx);
    let norm = |v: f32| v.rem_euclid(TAU);
    let start = norm(a2);
    let end_inc = {
        let e = norm(a1);
        if e <= start { e + TAU } else { e }
    };
    let mid_inc = {
        let m = norm(amid);
        if m < start { m + TAU } else { m }
    };
    let span = if mid_inc >= start && mid_inc <= end_inc {
        end_inc - start
    } else {
        let e = norm(a1);
        let end_dec = if e >= start { e - TAU } else { e };
        end_dec - start
    };
    for k in 1..n {
        let ang = start + span * k as f32 / n as f32;
        pts.push(pt(cx + dx + ang.cos() * rc, cy + dy + ang.sin() * rc));
    }
    pts
}

// ---------------------------------------------------------------- utilidades

fn temp_color(tc: f32) -> Cor {
    // limiares observados no app da Apple: <0 azul escuro, 0-15 azul claro, 15-20 verde, 20-25 amarelo, 25-30 laranja, 30+ vermelho
    let stops: [(f32, (i32, i32, i32)); 8] = [
        (-15.0, (48, 110, 208)),
        (0.0, (92, 192, 238)),
        (10.0, (108, 206, 218)),
        (15.0, (128, 214, 166)),
        (20.0, (232, 222, 96)),
        (25.0, (255, 170, 60)),
        (30.0, (255, 86, 66)),
        (40.0, (214, 55, 50)),
    ];
    let cf = tc.clamp(stops[0].0, stops[7].0);
    let mut i = 0;
    while i < stops.len() - 2 && cf > stops[i + 1].0 {
        i += 1;
    }
    let (t0, c0) = stops[i];
    let (t1, c1) = stops[i + 1];
    let k = ((cf - t0) / (t1 - t0)).clamp(0.0, 1.0);
    let mix = |a: i32, b: i32| (a as f32 + (b as f32 - a as f32) * k).round() as i32;
    rgb(mix(c0.0, c1.0), mix(c0.1, c1.1), mix(c0.2, c1.2), 1.0)
}

fn compass_dir16(deg: f32) -> String {
    let idx = (((deg.rem_euclid(360.0) + 11.25) / 22.5).floor() as usize) % 16;
    let keys = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    tr(keys[idx])
}

#[allow(dead_code)]
fn compass_dir(deg: f32) -> String {
    let idx = (((deg.rem_euclid(360.0) + 22.5) / 45.0).floor() as usize) % 8;
    let card = |k: usize| idioma::compass(k);
    match idx {
        0 => card(0).to_string(),
        1 => format!("{}{}", card(0), card(1)),
        2 => card(1).to_string(),
        3 => format!("{}{}", card(1), card(2)),
        4 => card(2).to_string(),
        5 => format!("{}{}", card(2), card(3)),
        6 => card(3).to_string(),
        _ => format!("{}{}", card(3), card(0)),
    }
}

fn aqi_cat(v: f32) -> String {
    let key = if v <= 50.0 {
        "Boa"
    } else if v <= 100.0 {
        "Moderada"
    } else if v <= 150.0 {
        "Insalubre para grupos sensíveis"
    } else if v <= 200.0 {
        "Insalubre"
    } else if v <= 300.0 {
        "Muito insalubre"
    } else {
        "Perigosa"
    };
    tr(key)
}

fn aqi_color(v: f32) -> Cor {
    if v <= 50.0 {
        rgb(52, 199, 89, 1.0)
    } else if v <= 100.0 {
        rgb(255, 204, 0, 1.0)
    } else if v <= 150.0 {
        rgb(255, 149, 0, 1.0)
    } else if v <= 200.0 {
        rgb(255, 59, 48, 1.0)
    } else if v <= 300.0 {
        rgb(175, 82, 222, 1.0)
    } else {
        rgb(165, 42, 60, 1.0)
    }
}

fn aqi_desc(v: f32) -> String {
    let key = if v <= 50.0 {
        "A qualidade do ar está boa para a maioria das pessoas."
    } else if v <= 100.0 {
        "A qualidade do ar está aceitável para a maioria das pessoas."
    } else if v <= 150.0 {
        "Grupos sensíveis podem sentir efeitos leves. Reduza o esforço ao ar livre."
    } else if v <= 200.0 {
        "Algumas pessoas podem sentir efeitos na saúde. Evite esforço prolongado ao ar livre."
    } else if v <= 300.0 {
        "Alerta de saúde: todos podem sentir efeitos mais sérios."
    } else {
        "Alerta de saúde: evite atividades ao ar livre."
    };
    tr(key)
}

fn uv_cat(v: f32) -> String {
    let key = if v < 3.0 {
        "Baixo"
    } else if v < 6.0 {
        "Moderado"
    } else if v < 8.0 {
        "Alto"
    } else if v < 11.0 {
        "Muito alto"
    } else {
        "Extremo"
    };
    tr(key)
}

fn moon_phase(unix: f64) -> f32 {
    const REF: f64 = 947182440.0; // 2000-01-06 18:14 UTC (lua nova)
    const SYN: f64 = 29.530588853;
    ((unix - REF) / (SYN * 86400.0)).rem_euclid(1.0) as f32
}

fn moon_name(p: f32) -> String {
    let names = [
        "Lua nova",
        "Lua crescente",
        "Quarto crescente",
        "Gibosa crescente",
        "Lua cheia",
        "Gibosa minguante",
        "Quarto minguante",
        "Lua minguante",
    ];
    let i = (((p * 8.0 + 0.5).floor() as i32).rem_euclid(8)) as usize;
    tr(names[i])
}

fn fmt_mm(v: f32) -> String {
    if v <= 0.0 {
        "0".to_string()
    } else if v < 10.0 {
        format!("{:.1}", v)
    } else {
        format!("{:.0}", v)
    }
}

fn hour_now(w: &Wx, now: f64) -> Option<&HourW> {
    if w.hours.is_empty() {
        return None;
    }
    let i = w.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
    w.hours.get(i)
}

fn resumo(w: &Wx, now: f64) -> String {
    let chuva_agora = matches!(w.code, 51..=99);
    // nowcast de 15 min (minutely_15): quando a chuva comeca nas proximas 24 h
    let base = if !w.mins.is_empty() {
        let prox = w.mins.iter().find(|m| m.t + 900.0 >= now && m.t <= now + 86400.0 && m.precip >= 0.1).map(|m| m.t);
        let chove_ja = w.mins.iter().find(|m| m.t + 900.0 >= now).is_some_and(|m| m.precip >= 0.1);
        if let Some(t0) = prox {
            if chove_ja && chuva_agora {
                tr("Chuva agora. Deve diminuir nas próximas horas.")
            } else if t0 <= now + 1200.0 {
                tr("Chuva prevista nos próximos minutos.")
            } else {
                cf!(tr("Chuva prevista por volta das %s."), hm_of(t0, w.off))
            }
        } else {
            cf!(tr("%s agora. Sem chuva nas próximas 24 horas."), cond_text_dia(w.code, w.day))
        }
    } else {
        let start = w.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
        let chuva = w.hours.iter().skip(start).take(24).find(|h| h.prob >= 40.0 || h.precip > 0.15 || h.code >= 51).map(|h| h.t);
        if chuva_agora && chuva.is_some_and(|t| t <= now + 3600.0) {
            tr("Chuva agora. Deve diminuir nas próximas horas.")
        } else if let Some(t) = chuva {
            cf!(tr("Chuva prevista por volta das %s."), hm_of(t, w.off))
        } else {
            cf!(tr("%s agora. Sem chuva nas próximas 24 horas."), cond_text_dia(w.code, w.day))
        }
    };
    if w.gust >= w.wind + 8.0 || w.gust >= 22.0 {
        format!("{} {}", base, cf!(tr("Rajadas de até %d km/h."), w.gust.round() as i32))
    } else {
        base
    }
}

/// chuva acumulada nas ultimas 24 h (o pedido traz past_hours=24)
fn chuva_24h(w: &Wx, now: f64) -> f32 {
    w.hours.iter().filter(|h| h.t >= now - 86400.0 && h.t <= now).map(|h| h.precip).sum()
}

/// proximas n amostras de 15 min (a partir de agora)
fn proximos_min(w: &Wx, now: f64, n: usize) -> Vec<(f64, f32)> {
    w.mins.iter().filter(|m| m.t + 900.0 >= now).take(n).map(|m| (m.t, m.precip)).collect()
}

// ---------------------------------------------------------------- lateral

unsafe fn draw_trash(c: Ponto) {
    let wcol = rgb(255, 255, 255, 1.0);
    br().SetColor(&wcol);
    let b: ID2D1Brush = br().cast().unwrap();
    if comum::simbolo::draw(rt(), "trash", rf(c.x - 11.0, c.y - 11.0, c.x + 11.0, c.y + 11.0), &b) {
        return;
    }
    strokes(
        &[
            (pt(c.x - 7.0, c.y - 5.5), pt(c.x + 7.0, c.y - 5.5)),
            (pt(c.x - 2.5, c.y - 8.0), pt(c.x + 2.5, c.y - 8.0)),
            (pt(c.x - 5.5, c.y - 5.5), pt(c.x - 4.5, c.y + 8.0)),
            (pt(c.x + 5.5, c.y - 5.5), pt(c.x + 4.5, c.y + 8.0)),
            (pt(c.x - 4.5, c.y + 8.0), pt(c.x + 4.5, c.y + 8.0)),
            (pt(c.x - 2.0, c.y - 2.5), pt(c.x - 1.6, c.y + 5.0)),
            (pt(c.x, c.y - 2.5), pt(c.x, c.y + 5.0)),
            (pt(c.x + 2.0, c.y - 2.5), pt(c.x + 1.6, c.y + 5.0)),
        ],
        wcol,
        1.6,
    );
}

fn measure_utf16(fmt: &IDWriteTextFormat, txt: &[u16]) -> f32 {
    unsafe {
        let Ok(l) = dw().CreateTextLayout(txt, fmt, 10000.0, 100.0) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = l.GetMetrics(&mut m);
        m.widthIncludingTrailingWhitespace
    }
}

/// desenha o texto em composicao do IME (ainda nao confirmado) dentro do campo: texto + sublinhado + cursor
unsafe fn draw_comp(trr: RectF, fmt: &IDWriteTextFormat, text_c: Cor, ac: Cor) {
    let comp = a().search_comp.clone();
    if comp.is_empty() {
        return;
    }
    let off = a().search.last_offset;
    let full: Vec<u16> = a().search.string().encode_utf16().collect();
    let caret = a().search.caret.clamp(0, full.len() as i32) as usize;
    let prefix_w = if caret > 0 { measure_utf16(fmt, &full[..caret]) } else { 0.0 };
    let x = trr.left + off + prefix_w;
    push_clip(trr);
    if let Ok(lay) = dw().CreateTextLayout(&comp, fmt, 10000.0, trr.bottom - trr.top) {
        let mut tm = DWRITE_TEXT_METRICS::default();
        let _ = lay.GetMetrics(&mut tm);
        if let Ok(tb) = rt().CreateSolidColorBrush(&text_c, None) {
            let b: ID2D1Brush = tb.cast().unwrap();
            rt().DrawTextLayout(pt(x, trr.top), &lay, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        let w = tm.widthIncludingTrailingWhitespace;
        line(pt(x, trr.bottom - 4.0), pt(x + w, trr.bottom - 4.0), col(text_c.r, text_c.g, text_c.b, 0.9), 1.4);
        let cp = a().search_comp_caret.min(comp.len());
        let pre = if cp > 0 { measure_utf16(fmt, &comp[..cp]) } else { 0.0 };
        line(pt(x + pre, trr.top + 2.5), pt(x + pre, trr.bottom - 2.0), ac, 1.5);
    }
    pop_clip();
}

fn sidebar_card(i: usize, r: RectF, dark: bool, text_c: Cor, gray: Cor, photo: &mut SkyPhotos) {
    let p = a().places[i].clone();
    let white = rgb(255, 255, 255, 1.0);
    let dim = rgb(255, 255, 255, 0.82);
    let rad = 14.0;
    if p.wx.ok {
        // cada cidade com a sua propria cena de ceu (foto/gradiente + particulas: estrelas, nuvens, chuva, neve)
        let scene = Sky::from_code(p.wx.code);
        let secs = a().sky_started.map_or(0.0, |s| s.elapsed().as_secs_f32());
        unsafe {
            let ok = push_rr_clip(r, rad);
            photo.draw(rt(), r, scene, p.wx.day, secs, p.wx.wind);
            if ok {
                rt().PopLayer();
            }
        }
        // veu leve para o texto continuar legivel sobre qualquer ceu
        fill(r, rgb(0, 0, 0, if p.wx.day { 0.10 } else { 0.07 }), rad);
    } else {
        fill(r, if dark { rgb(255, 255, 255, 0.08) } else { rgb(0, 0, 0, 0.05) }, rad);
    }
    if i as i32 == a().sel {
        stroke_rect(rf(r.left + 1.0, r.top + 1.0, r.right - 1.0, r.bottom - 1.0), accent(), rad - 1.0, 2.0);
    }
    let tc = if p.wx.ok { white } else { text_c };
    let td = if p.wx.ok { dim } else { gray };
    let title = if i == 0 { tr("Meu Local") } else { p.name.clone() };
    text(&title, tf("side"), rf(r.left + 12.0, r.top + 7.0, r.right - 86.0, r.top + 26.0), tc);
    let sub = if i == 0 {
        p.name.clone()
    } else if p.wx.ok {
        hm_of(now_unix(), p.wx.off)
    } else {
        String::new()
    };
    if !sub.is_empty() {
        text(&sub, tf("sidesub"), rf(r.left + 12.0, r.top + 26.0, r.right - 86.0, r.top + 42.0), td);
    }
    if p.wx.ok {
        text(&graus(p.wx.temp), tf("sidetemp2"), rf(r.right - 86.0, r.top + 2.0, r.right - 12.0, r.top + 42.0), white);
        text(&cond_text_dia(p.wx.code, p.wx.day), tf("small"), rf(r.left + 12.0, r.bottom - 24.0, r.right - 108.0, r.bottom - 6.0), dim);
        if let Some(d0) = p.wx.days.first() {
            let hl = cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32);
            text(&hl, tf("smallr"), rf(r.right - 112.0, r.bottom - 24.0, r.right - 12.0, r.bottom - 6.0), dim);
        }
    }
    hit(1, i as i32, r);
}

// ---------------------------------------------------------------- cabeçalho, faixa por hora

fn header(l: f32, larg: f32, pl: &Place, sel: i32) {
    let wcol = rgb(255, 255, 255, 1.0);
    let meu = sel == 0;
    if meu {
        text(&tr("Meu Local").to_uppercase(), tf("labelg"), rf(l, 64.0, l + larg, 80.0), w_(0.82));
    }
    let cy = if meu { 76.0 } else { 88.0 };
    text(&pl.name, tf("cityg"), rf(l, cy, l + larg, cy + 26.0), wcol);
    text(&format!(" {}", graus(pl.wx.temp)), tf("tempg"), rf(l, 98.0, l + larg, 164.0), wcol);
    let wy = &pl.wx;
    text(&cond_text_dia(wy.code, wy.day), tf("condg"), rf(l, 156.0, l + larg, 176.0), wcol);
    if let Some(d0) = wy.days.first() {
        text(
            &cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32),
            tf("condg"),
            rf(l, 174.0, l + larg, 192.0),
            wcol,
        );
    }
}

fn hourly_card(hc: RectF, wy: &Wx, now: f64) {
    glass_card(hc);
    let hx = hc.left + 14.0;
    unsafe {
        hdr_icon("clock", hx + 5.0, hc.top + 17.0, w_(0.72));
    }
    text(&tr("PREVISÃO POR HORA"), tf("hdrg"), rf(hx + 15.0, hc.top + 8.0, hc.right - 14.0, hc.top + 26.0), w_(0.78));
    text(&resumo(wy, now), tf("summary"), rf(hx, hc.top + 28.0, hc.right - 14.0, hc.top + 46.0), w_(0.96));
    fill(rf(hx, hc.top + 53.0, hc.right - 14.0, hc.top + 53.6), w_(0.20), 0.0);

    let view_l = hc.left + 10.0;
    let view_r = hc.right - 10.0;
    let view = (view_r - view_l).max(60.0);
    let cw = 54.0;
    let start = wy.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
    // (t, idx da hora, marcador 0=nenhum 1=por do sol 2=nascer do sol)
    let mut cols: Vec<(f64, Option<usize>, u8)> = Vec::new();
    for k in 0..24 {
        if let Some(h) = wy.hours.get(start + k) {
            cols.push((h.t, Some(start + k), 0));
        }
    }
    // nascer e pôr do sol dentro da janela de 24 h, inseridos na coluna certa
    let limite = now + 24.0 * 3600.0;
    if let Some(sp) = wy.days.iter().find(|d| d.set > now).map(|d| d.set) {
        if sp <= limite {
            cols.push((sp, None, 1));
        }
    }
    if let Some(sr) = wy.days.iter().find(|d| d.rise > now).map(|d| d.rise) {
        if sr <= limite {
            cols.push((sr, None, 2));
        }
    }
    cols.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = cols.len() as f32 * cw + 12.0;
    let max_scroll = (total - view).max(0.0);
    if a().h_scroll > max_scroll {
        a().h_scroll = max_scroll;
    }
    a().g_hourly = Some(hc);
    a().g_hourly_max = max_scroll;
    let off = a().h_scroll;
    push_clip(rf(view_l, hc.top + 58.0, view_r, hc.bottom - 4.0));
    let mut visto_hora = false;
    for (k, (t, idx, marker)) in cols.iter().enumerate() {
        let x = view_l + 6.0 - off + k as f32 * cw;
        if x + cw < view_l - 16.0 || x > view_r + 16.0 {
            continue;
        }
        let ccx = x + cw / 2.0;
        if let Some(hi) = idx {
            let first = !visto_hora;
            visto_hora = true;
            let h = &wy.hours[*hi];
            let label = if first { tr("Agora") } else { hour_of(h.t, wy.off) };
            text(&label, tf("hourt"), rf(x, hc.top + 62.0, x + cw, hc.top + 82.0), w_(0.96));
            unsafe {
                weather_glyph(h.code, h.day, ccx, hc.top + 99.0, 27.0);
            }
            text(&graus(h.temp), tf("hourv"), rf(x, hc.top + 117.0, x + cw, hc.top + 137.0), rgb(255, 255, 255, 1.0));
            if h.prob >= 10.0 {
                text(&format!("{}%", h.prob.round() as i32), tf("hourp"), rf(x, hc.top + 136.0, x + cw, hc.top + 151.0), rgb(126, 216, 255, 1.0));
            }
        } else {
            text(&hm_of(*t, wy.off), tf("hourt"), rf(x, hc.top + 62.0, x + cw, hc.top + 82.0), w_(0.96));
            unsafe {
                if *marker == 2 {
                    sunrise_glyph(ccx, hc.top + 99.0, 27.0);
                } else {
                    sunset_glyph(ccx, hc.top + 99.0, 27.0);
                }
            }
            let lab = if *marker == 2 { tr("Nascer do sol") } else { tr("Pôr do sol") };
            text(&lab, tf("hourp"), rf(x - 8.0, hc.top + 117.0, x + cw + 8.0, hc.top + 136.0), w_(0.86));
        }
    }
    pop_clip();
}

// ---------------------------------------------------------------- cartões

fn altura_diaria(wy: &Wx) -> f32 {
    let mut h = 34.0;
    for (k, _) in wy.days.iter().take(10).enumerate() {
        let exp = a().dia_aberto == Some(k as i32);
        h += if exp { 100.0 } else { 36.0 };
    }
    h + 8.0
}

fn card_diario(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "cal", &tr("PREVISÃO PARA 10 DIAS"));
    if wy.days.is_empty() {
        return;
    }
    let lo = wy.days.iter().map(|d| d.lo).fold(999.0f32, f32::min);
    let hi = wy.days.iter().map(|d| d.hi).fold(-999.0f32, f32::max);
    let span = (hi - lo).max(1.0);
    let icon_cx = r.left + 80.0;
    let lo_x1 = icon_cx + 42.0;
    let bx0 = lo_x1 + 8.0;
    let hi_x0 = r.right - 56.0;
    let bx1 = (hi_x0 - 8.0).max(bx0 + 12.0);
    let mut yy = r.top + 30.0;
    for (k, d) in wy.days.iter().take(10).enumerate() {
        let exp = a().dia_aberto == Some(k as i32);
        let rh = if exp { 100.0 } else { 36.0 };
        let row = rf(r.left + 4.0, yy, r.right - 4.0, yy + rh);
        if k > 0 {
            fill(rf(r.left + 14.0, yy, r.right - 14.0, yy + 0.5), w_(0.18), 0.0);
        }
        let nome = if k == 0 { tr("Hoje") } else { weekday_short(wday_of(d.t + 12.0 * 3600.0, wy.off)) };
        text(&nome, tf("dayname"), rf(r.left + 14.0, yy, icon_cx - 14.0, yy + 36.0), rgb(255, 255, 255, 1.0));
        unsafe {
            weather_glyph(d.code, true, icon_cx, yy + 15.0, 22.0);
        }
        if d.prob >= 10.0 {
            text(&format!("{}%", d.prob.round() as i32), tf("tiny"), rf(icon_cx - 18.0, yy + 22.0, icon_cx + 18.0, yy + 35.0), rgb(126, 216, 255, 1.0));
        }
        text(&graus(d.lo), tf("rowr"), rf(lo_x1 - 42.0, yy, lo_x1, yy + 36.0), w_(0.66));
        let by = yy + 15.0;
        let a_ = bx0 + (d.lo - lo) / span * (bx1 - bx0);
        let b_ = bx0 + (d.hi - lo) / span * (bx1 - bx0);
        let e = (a_ + 5.0).max(b_);
        fill(rf(bx0, by - 2.5, bx1, by + 2.5), rgb(0, 0, 0, 0.16), 2.5);
        grad_fill(rf(a_, by - 2.5, e, by + 2.5), temp_color(d.lo), temp_color(d.hi), pt(a_, by), pt(e, by), 2.5);
        if k == 0 && wy.temp >= lo && wy.temp <= hi {
            let px = bx0 + (wy.temp - lo) / span * (bx1 - bx0);
            circle(pt(px, by), 3.6, rgb(0, 0, 0, 0.28), true, 0.0);
            circle(pt(px, by), 2.7, rgb(255, 255, 255, 0.98), true, 0.0);
        }
        text(&graus(d.hi), tf("rowr"), rf(hi_x0, yy, r.right - 10.0, yy + 36.0), rgb(255, 255, 255, 1.0));
        if exp {
            let top = yy + 40.0;
            fill(rf(r.left + 14.0, top - 4.0, r.right - 14.0, top - 3.4), w_(0.14), 0.0);
            let n = 4usize;
            let iw = (r.right - r.left - 28.0) / n as f32;
            let items: [(&str, String); 4] = [
                ("Chuva", format!("{}%", d.prob.round() as i32)),
                ("Vento", format!("{} km/h", d.wind_max.round() as i32)),
                ("Rajadas", format!("{} km/h", d.gust_max.round() as i32)),
                ("Índice UV", format!("{}", d.uv.round() as i32)),
            ];
            for (i, (lab, val)) in items.iter().enumerate() {
                let x = r.left + 14.0 + i as f32 * iw;
                text(&tr(lab), tf("tiny_l"), rf(x, top, x + iw - 4.0, top + 16.0), w_(0.62));
                text(val, tf("metric_sb"), rf(x, top + 16.0, x + iw - 4.0, top + 36.0), rgb(255, 255, 255, 1.0));
            }
            text(&cf!(tr("Total de %s mm de chuva e neve."), fmt_mm(d.precip)), tf("small"), rf(r.left + 14.0, top + 38.0, r.right - 14.0, top + 54.0), w_(0.8));
        }
        if row.top >= CONTEUDO_Y - 1.0 && row.bottom <= size().height && !exp {
            hit(5, k as i32, row);
        } else if exp && row.top >= CONTEUDO_Y - 1.0 {
            hit(5, k as i32, rf(row.left, row.top, row.right, row.top + 44.0));
        }
        yy += rh;
    }
    let _ = now;
}

fn card_ar(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "air", &tr("QUALIDADE DO AR"));
    if !wy.aqi_ok {
        text("—", tf("bigval"), rf(r.left + 14.0, r.top + 26.0, r.right - 14.0, r.top + 58.0), w_(1.0));
        text(&tr("Sem dados de qualidade do ar agora."), tf("desc"), rf(r.left + 14.0, r.top + 68.0, r.right - 14.0, r.bottom - 8.0), w_(0.85));
        return;
    }
    let v = wy.aqi;
    let cat = aqi_color(v);
    text(&format!("{}", v.round() as i32), tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    text(&aqi_cat(v), tf("sub"), rf(r.left + 14.0, r.top + 54.0, r.right - 14.0, r.top + 74.0), rgb(255, 255, 255, 1.0));
    let bar = rf(r.left + 14.0, r.top + 82.0, r.right - 14.0, r.top + 90.0);
    grad_bar(
        bar,
        4.0,
        &[
            (0.0, rgb(52, 199, 89, 1.0)),
            (0.17, rgb(255, 214, 10, 1.0)),
            (0.34, rgb(255, 149, 0, 1.0)),
            (0.52, rgb(255, 59, 48, 1.0)),
            (0.72, rgb(191, 90, 242, 1.0)),
            (1.0, rgb(136, 38, 62, 1.0)),
        ],
    );
    let px = bar.left + (bar.right - bar.left) * (v / 300.0).clamp(0.0, 1.0);
    marker(pt(px, (bar.top + bar.bottom) / 2.0), cat);
    text(&aqi_desc(v), tf("desc"), rf(r.left + 14.0, r.top + 100.0, r.right - 14.0, r.top + 138.0), w_(0.9));
    if wy.pm25 > 0.0 {
        text(&format!("PM2.5: {:.1} µg/m³", wy.pm25), tf("metric"), rf(r.left + 14.0, r.top + 140.0, r.right - 14.0, r.top + 158.0), w_(0.68));
    }
}

fn card_vento(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "wind", &tr("VENTO"));
    let lx = r.left + 14.0;
    let rows: [(&str, String); 3] = [
        ("Vento", format!("{} km/h", wy.wind.round() as i32)),
        ("Rajadas", format!("{} km/h", wy.gust.round() as i32)),
        ("Direção", format!("{} {}°", compass_dir16(wy.dir), wy.dir.round() as i32)),
    ];
    for (i, (lab, val)) in rows.iter().enumerate() {
        let y = r.top + 38.0 + i as f32 * 42.0;
        if i > 0 {
            fill(rf(lx, y - 6.0, r.right - 120.0, y - 5.5), w_(0.16), 0.0);
        }
        text(&tr(lab), tf("metric"), rf(lx, y, r.right - 112.0, y + 16.0), w_(0.66));
        text(val, tf("metric_sb_l"), rf(lx, y + 15.0, r.right - 110.0, y + 35.0), rgb(255, 255, 255, 1.0));
    }
    // bússola
    let c = pt(r.right - 62.0, r.top + 100.0);
    let rad = 42.0;
    let mut segs = Vec::new();
    for k in 0..36 {
        let an = k as f32 * PIF / 18.0;
        let r0 = if k % 9 == 0 { rad - 8.0 } else if k % 3 == 0 { rad - 5.0 } else { rad - 3.0 };
        let (s_, co) = (an.sin(), an.cos());
        segs.push((pt(c.x + s_ * r0, c.y - co * rad), pt(c.x + s_ * rad, c.y - co * rad)));
    }
    strokes(&segs, w_(0.38), 0.9);
    circle(c, rad, w_(0.20), false, 0.8);
    for k in 0..4 {
        let an = k as f32 * PIF / 2.0;
        let (s_, co) = (an.sin(), an.cos());
        let lp = pt(c.x + s_ * (rad - 18.0), c.y - co * (rad - 18.0));
        text(idioma::compass(k), tf("tiny"), rf(lp.x - 12.0, lp.y - 9.0, lp.x + 12.0, lp.y + 9.0), rgb(255, 255, 255, 0.95));
    }
    let an = wy.dir.to_radians();
    let (s_, co) = (an.sin(), an.cos());
    let tip = pt(c.x + s_ * (rad - 12.0), c.y - co * (rad - 12.0));
    let base = pt(c.x - s_ * 9.0, c.y + co * 9.0);
    let perp = pt(co * 2.6, s_ * 2.6);
    let tri = [tip, pt(base.x + perp.x, base.y + perp.y), pt(base.x - perp.x, base.y - perp.y)];
    unsafe {
        fill_poly(&tri, rgb(255, 255, 255, 0.95));
    }
    circle(c, 2.6, rgb(255, 255, 255, 0.98), true, 0.0);
}

fn card_uv(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "uv", &tr("ÍNDICE UV"));
    let cur = hour_now(wy, now).map(|h| h.uv).unwrap_or(0.0);
    let peak = wy.days.first().map(|d| d.uv).unwrap_or(cur);
    let v = if cur > 0.05 { cur } else { peak };
    text(&format!("{}", v.round() as i32), tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    text(&uv_cat(v), tf("sub"), rf(r.left + 14.0, r.top + 54.0, r.right - 14.0, r.top + 74.0), rgb(255, 255, 255, 1.0));
    let bar = rf(r.left + 14.0, r.top + 82.0, r.right - 14.0, r.top + 90.0);
    grad_bar(
        bar,
        4.0,
        &[
            (0.0, rgb(52, 199, 89, 1.0)),
            (0.03, rgb(190, 220, 60, 1.0)),
            (0.04, rgb(255, 214, 10, 1.0)),
            (0.54, rgb(255, 149, 0, 1.0)),
            (0.55, rgb(255, 105, 60, 1.0)),
            (0.72, rgb(255, 59, 48, 1.0)),
            (0.73, rgb(200, 90, 240, 1.0)),
            (1.0, rgb(140, 90, 250, 1.0)),
        ],
    );
    let px = bar.left + (bar.right - bar.left) * (v / 11.0).clamp(0.0, 1.0);
    marker(pt(px, (bar.top + bar.bottom) / 2.0), rgb(255, 214, 10, 1.0));
    let desc = uv_text(wy, now);
    text(&desc, tf("desc"), rf(r.left + 14.0, r.top + 100.0, r.right - 14.0, r.bottom - 8.0), w_(0.9));
}

/// texto do bloco UV como no app da Apple (WHO: Moderado comeca em 3)
fn uv_text(wy: &Wx, now: f64) -> String {
    let cur = hour_now(wy, now).map(|h| h.uv).unwrap_or(0.0);
    let pico = wy.days.first().map(|d| d.uv).unwrap_or(cur);
    let hor = |t: f64| -> String {
        let (h, m, _) = gm(t, wy.off);
        if m == 0 { format!("{}:00", h) } else { format!("{}:{:02}", h, m) }
    };
    let futuros: Vec<(f64, f32)> = wy.hours.iter().filter(|h| h.t + 1800.0 >= now && h.t <= now + 14.0 * 3600.0).map(|h| (h.t, h.uv)).collect();
    let altos: Vec<(f64, f32)> = futuros.iter().copied().filter(|(_, u)| *u >= 3.0).collect();
    if let (Some((t0, _)), Some((t1, _))) = (altos.first(), altos.last()) {
        cf!(tr("Sun protection recommended from %s to %s."), hor(*t0), hor(*t1))
    } else if cur >= 3.0 {
        tr("Use proteção solar.")
    } else if pico < 3.0 {
        tr("Low levels all day.")
    } else {
        tr("Low for the rest of the day.")
    }
}

fn card_precip(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "drop", &tr("PRECIPITAÇÃO"));
    let l = r.left + 14.0;
    let rr = r.right - 14.0;
    // como no app da Apple: total das ultimas 24 h em destaque + proximas 24 h
    let p24 = chuva_24h(wy, now);
    let n24: f32 = wy.hours.iter().filter(|h| h.t >= now && h.t <= now + 86400.0).map(|h| h.precip).sum();
    text(&format!("{} mm", fmt_mm(p24)), tf("bigval"), rf(l, r.top + 22.0, rr, r.top + 52.0), rgb(255, 255, 255, 1.0));
    text(&tr("Últimas 24 horas"), tf("metric"), rf(l, r.top + 50.0, rr, r.top + 64.0), w_(0.68));
    text(&cf!(tr("Próximas 24 horas: %s mm"), fmt_mm(n24)), tf("small"), rf(l, r.top + 64.0, rr, r.top + 80.0), w_(0.82));
    // proxima hora em barras de 15 min (minutely_15 do Open-Meteo)
    let prox = proximos_min(wy, now, 8);
    let soma1h: f32 = prox.iter().take(4).map(|x| x.1).sum();
    let soma2h: f32 = prox.iter().map(|x| x.1).sum();
    text(&tr("Próxima hora"), tf("metric"), rf(l, r.top + 86.0, rr, r.top + 100.0), w_(0.62));
    let txtr = if soma1h >= 0.05 { format!("{} mm", fmt_mm(soma1h)) } else { "0 mm".to_string() };
    text(&txtr, tf("smallr"), rf(l, r.top + 86.0, rr, r.top + 100.0), w_(0.72));
    let (bx0, bx1) = (l, rr);
    let base = r.top + 134.0;
    let top = r.top + 104.0;
    let n = 8usize;
    let slot = (bx1 - bx0) / n as f32;
    let bw = (slot - 4.0).max(3.0);
    fill(rf(bx0, base, bx1, base + 0.8), w_(0.20), 0.0);
    let maxv = prox.iter().map(|x| x.1).fold(0.12f32, f32::max);
    for k in 0..n {
        let v = prox.get(k).map(|x| x.1).unwrap_or(0.0);
        let x = bx0 + k as f32 * slot + (slot - bw) / 2.0;
        if v > 0.005 {
            let bh = ((v / maxv) * (base - top)).max(2.5);
            grad_fill(rf(x, base - bh, x + bw, base), rgb(110, 200, 255, 0.55), rgb(120, 215, 255, 0.95), pt(x, base - bh), pt(x, base), (bw / 2.0).min(3.0));
        } else {
            fill(rf(x, base - 1.5, x + bw, base), w_(0.18), 1.0);
        }
    }
    let nowcast_txt = if prox.is_empty() {
        tr("Sem dados de precipitação por minuto.")
    } else if soma1h >= 0.05 {
        let primeira = prox.iter().find(|x| x.1 >= 0.05).map(|x| x.0).unwrap_or(now);
        if primeira <= now + 900.0 {
            tr("Chuva nos próximos minutos.")
        } else {
            cf!(tr("Chuva prevista por volta das %s."), hm_of(primeira, wy.off))
        }
    } else if soma2h >= 0.05 {
        tr("Chuva prevista em menos de 2 horas.")
    } else {
        tr("Sem chuva nas próximas 2 horas.")
    };
    text(&nowcast_txt, tf("desc"), rf(l, r.top + 138.0, rr, r.top + 164.0), w_(0.9));
    let total: f32 = wy.days.iter().map(|d| d.precip).sum();
    let desc = if total < 0.05 {
        tr("Nenhuma precipitação esperada nos próximos 10 dias.")
    } else {
        cf!(tr("Total de %s mm nos próximos 10 dias."), fmt_mm(total))
    };
    text(&desc, tf("desc"), rf(l, r.top + 162.0, rr, r.top + 188.0), w_(0.86));
    // mini gráfico de 10 dias
    let gx0 = r.left + 16.0;
    let gx1 = r.right - 16.0;
    let gbase = r.bottom - 14.0;
    let gtop = r.top + 192.0;
    let hmax = (gbase - gtop).max(10.0);
    let nd = 10usize;
    let gslot = (gx1 - gx0) / nd as f32;
    let gbw = (gslot - 6.0).max(4.0);
    let maxv = wy.days.iter().map(|d| d.precip).fold(0.2f32, f32::max);
    fill(rf(gx0, gbase, gx1, gbase + 0.8), w_(0.22), 0.0);
    for k in 0..nd {
        let d = wy.days.get(k);
        let v = d.map(|d| d.precip).unwrap_or(0.0);
        let x = gx0 + k as f32 * gslot + (gslot - gbw) / 2.0;
        if v > 0.01 {
            let bh = ((v / maxv) * hmax).max(3.0);
            let c = if k == 0 { rgb(130, 220, 255, 1.0) } else { rgb(96, 190, 255, 0.9) };
            grad_fill(rf(x, gbase - bh, x + gbw, gbase), col(c.r, c.g, c.b, 0.55), c, pt(x, gbase - bh), pt(x, gbase), (gbw / 2.0).min(4.0));
        }
    }
}
fn card_sensacao(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "feels", &tr("SENSAÇÃO"));
    text(&graus(wy.feels), tf("bigval"), rf(r.left + 14.0, r.top + 26.0, r.right - 14.0, r.top + 60.0), rgb(255, 255, 255, 1.0));
    text(&sensacao(wy), tf("desc"), rf(r.left + 14.0, r.top + 64.0, r.right - 14.0, r.bottom - 8.0), w_(0.9));
}

fn card_umidade(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "hum", &tr("UMIDADE"));
    text(&format!("{}%", wy.hum.round() as i32), tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    let bar = rf(r.left + 14.0, r.top + 72.0, r.right - 14.0, r.top + 78.0);
    grad_bar(
        bar,
        3.0,
        &[
            (0.0, rgb(255, 210, 120, 1.0)),
            (0.5, rgb(120, 220, 255, 1.0)),
            (1.0, rgb(40, 110, 255, 1.0)),
        ],
    );
    let px = bar.left + (bar.right - bar.left) * (wy.hum / 100.0).clamp(0.0, 1.0);
    circle(pt(px, (bar.top + bar.bottom) / 2.0), 4.6, rgb(0, 0, 0, 0.2), true, 0.0);
    circle(pt(px, (bar.top + bar.bottom) / 2.0), 4.0, rgb(255, 255, 255, 1.0), true, 0.0);
    let dew = hour_now(wy, now).map(|h| h.dew).unwrap_or_else(|| wy.temp - (100.0 - wy.hum) / 5.0);
    let s = if wy.hum >= 70.0 {
        tr("O ar está úmido agora.")
    } else if wy.hum <= 35.0 {
        tr("O ar está seco agora.")
    } else {
        tr("Umidade confortável agora.")
    };
    let desc = format!("{} {}", cf!(tr("O ponto de orvalho é de %d° agora."), tf_(dew).round() as i32), s);
    text(&desc, tf("desc"), rf(r.left + 14.0, r.top + 86.0, r.right - 14.0, r.bottom - 8.0), w_(0.9));
}

#[allow(unused_unsafe)]
fn card_sol(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "sunrise", &tr("NASCER E PÔR DO SOL"));
    let Some(d0) = wy.days.first() else { return };
    let l = r.left + 14.0;
    let rr = r.right - 14.0;
    // proximo evento solar (nascer ou por do sol) em destaque; o outro fica no rodape
    let (grande, rotulo, rodape_rot, rodape_hora, frac, aceso) = if now < d0.rise {
        (hm_of(d0.rise, wy.off), tr("Nascer do sol"), tr("Pôr do sol: "), hm_of(d0.set, wy.off), 0.0f32, false)
    } else if now < d0.set {
        let dur = (d0.set - d0.rise).max(1.0);
        let f = ((now - d0.rise) / dur).clamp(0.0, 1.0) as f32;
        (hm_of(d0.set, wy.off), tr("Pôr do sol"), tr("Nascer do sol: "), hm_of(d0.rise, wy.off), f, true)
    } else if let Some(d1) = wy.days.get(1) {
        (hm_of(d1.rise, wy.off), tr("Nascer do sol"), tr("Pôr do sol: "), hm_of(d1.set, wy.off), 0.0f32, false)
    } else {
        (hm_of(d0.set, wy.off), tr("Pôr do sol"), tr("Nascer do sol: "), hm_of(d0.rise, wy.off), 1.0f32, false)
    };
    text(&rotulo, tf("metric"), rf(l, r.top + 24.0, rr, r.top + 38.0), w_(0.66));
    text(&grande, tf("bigval"), rf(l, r.top + 36.0, rr, r.top + 66.0), rgb(255, 255, 255, 1.0));
    let bx0 = r.left + 18.0;
    let bx1 = r.right - 18.0;
    let base = r.top + 108.0;
    let amp = 24.0;
    let points = |u0: f32, u1: f32| -> Vec<Ponto> {
        let n = 28;
        (0..=n)
            .map(|k| {
                let u = u0 + (u1 - u0) * k as f32 / n as f32;
                pt(bx0 + (bx1 - bx0) * u, base - (u * PIF).sin() * amp)
            })
            .collect()
    };
    unsafe {
        polyline(&points(0.0, 1.0), w_(0.28), 1.8, false);
        if aceso {
            if frac > 0.01 {
                polyline(&points(0.0, frac), rgb(255, 204, 0, 0.95), 2.4, false);
            }
            let sx = bx0 + (bx1 - bx0) * frac;
            let sy = base - (frac * PIF).sin() * amp;
            circle(pt(sx, sy), 5.0, rgb(0, 0, 0, 0.22), true, 0.0);
            circle(pt(sx, sy), 4.0, rgb(255, 214, 60, 1.0), true, 0.0);
        } else {
            let sx = if now < d0.rise || (now >= d0.set && wy.days.get(1).is_some()) { bx0 } else { bx1 };
            circle(pt(sx, base), 3.6, w_(0.75), false, 1.6);
        }
    }
    line(pt(bx0 - 4.0, base + 1.0), pt(bx1 + 4.0, base + 1.0), w_(0.32), 1.2);
    text(&format!("{}{}", rodape_rot, rodape_hora), tf("smallc"), rf(l, r.top + 118.0, rr, r.bottom - 10.0), w_(0.72));
}
fn card_lua(r: RectF, _wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "moon", &tr("LUA"));
    let p = moon_phase(now);
    unsafe {
        moon_phase_glyph(r.left + 46.0, r.top + 88.0, 27.0, p);
    }
    let illum = (1.0 - (std::f32::consts::TAU * p).cos()) / 2.0;
    let tx = r.left + 88.0;
    text(&moon_name(p), tf("sub"), rf(tx, r.top + 40.0, r.right - 12.0, r.top + 60.0), rgb(255, 255, 255, 1.0));
    text(&cf!(tr("Iluminada: %d%%"), (illum * 100.0).round() as i32), tf("metric"), rf(tx, r.top + 60.0, r.right - 12.0, r.top + 78.0), w_(0.74));
    let dias = (((0.5 - p).rem_euclid(1.0)) * 29.530588853).round() as i32;
    let frase = if dias <= 0 { tr("A lua está cheia hoje.") } else { cf!(tr("Próxima lua cheia em %d dias."), dias) };
    text(&frase, tf("desc"), rf(tx, r.top + 78.0, r.right - 12.0, r.top + 116.0), w_(0.8));
}

fn card_pressao(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "gauge", &tr("PRESSÃO"));
    let p = wy.pressure;
    text(&format!("{} hPa", p.round() as i32), tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    let (lab, _) = if p >= 1023.0 {
        ("Pressão alta", "A pressão atmosférica está alta agora.")
    } else if p <= 1009.0 {
        ("Pressão baixa", "A pressão atmosférica está baixa agora.")
    } else {
        ("Pressão normal", "A pressão atmosférica está normal agora.")
    };
    text(&tr(lab), tf("sub"), rf(r.left + 14.0, r.top + 56.0, r.right - 14.0, r.top + 76.0), rgb(255, 255, 255, 1.0));
    // tendencia nas ultimas 3 h (hourly pressure_msl)
    let tend = if let Some(h) = wy.hours.iter().rev().find(|h| h.t <= now - 3.0 * 3600.0 + 900.0 && h.press > 0.0) {
        let d = wy.pressure - h.press;
        if d >= 1.0 {
            "A pressão está subindo."
        } else if d <= -1.0 {
            "A pressão está caindo."
        } else {
            "A pressão está estável."
        }
    } else {
        "A pressão está estável."
    };
    let desc = format!("{} {}", cf!(tr("A pressão atmosférica está em %d hPa."), p.round() as i32), tr(tend));
    text(&desc, tf("desc"), rf(r.left + 14.0, r.top + 78.0, r.right - 14.0, r.bottom - 8.0), w_(0.9));
}
fn card_visibilidade(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "eye", &tr("VISIBILIDADE"));
    let vis_m = hour_now(wy, now).map(|h| h.vis).unwrap_or(0.0);
    if vis_m <= 0.0 {
        text("—", tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), w_(1.0));
        return;
    }
    let km = vis_m / 1000.0;
    let s = if km >= 10.0 { format!("{:.0} km", km) } else { format!("{:.1} km", km) };
    text(&s, tf("bigval"), rf(r.left + 14.0, r.top + 24.0, r.right - 14.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    let desc = if km >= 10.0 {
        tr("Visibilidade perfeita.")
    } else if km >= 5.0 {
        tr("Boa visibilidade.")
    } else {
        tr("Visibilidade reduzida.")
    };
    text(&desc, tf("desc"), rf(r.left + 14.0, r.top + 62.0, r.right - 14.0, r.bottom - 8.0), w_(0.86));
}

// ---------------------------------------------------------------- mapa

fn mapa_key(pl: &Place) -> String {
    format!("{},{}", pl.lat, pl.lon)
}

fn iniciar_mapa(pl: &Place) {
    let key = mapa_key(pl);
    if a().mapa.as_ref().is_some_and(|m| m.key == key) {
        return;
    }
    a().mapa = Some(Mapa { key: key.clone(), loading: true, ..Default::default() });
    a().mapa_bmps.clear();
    let la = pl.lat.parse::<f64>().unwrap_or(0.0);
    let lo = pl.lon.parse::<f64>().unwrap_or(0.0);
    let h = wnd().0 as usize;
    std::thread::spawn(move || {
        let z = 8u32;
        let n = (1u32 << z) as f64;
        let latr = la.to_radians();
        let xf = (lo + 180.0) / 360.0 * n;
        let yf = (1.0 - ((latr.tan() + 1.0 / latr.cos()).ln()) / std::f64::consts::PI) / 2.0 * n;
        let (cx, cy) = (xf.floor() as i32, yf.floor() as i32);
        let mut tiles = Vec::new();
        for dy in -1..=1 {
            for dx in -2..=2 {
                let (tx, ty) = (cx + dx, cy + dy);
                let path = format!("/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{z}/{ty}/{tx}");
                if let Some(png) = rede::get("server.arcgisonline.com", &path, "WacOSWeather/1.0 (WacOS; weather map)", 256 * 1024) {
                    if png.len() > 512 {
                        tiles.push(MapaTile { tx, ty, png });
                    }
                }
            }
        }
        let mut radar = Vec::new();
        if let Some(j) = rede::get("api.rainviewer.com", "/public/weather-maps.json", "WacOSWeather/1.0", 512 * 1024) {
            let txt = String::from_utf8_lossy(&j);
            let host = rede::json_field(&txt, "host");
            if let Some(rp) = txt.find("\"radar\":{") {
                let sec = &txt[rp..];
                let sec = match sec.find("\"satellite\"") {
                    Some(e) => &sec[..e],
                    None => sec,
                };
                if let Some(pp) = sec.rfind("\"path\":\"") {
                    let rest = &sec[pp + 8..];
                    if let Some(pe) = rest.find('"') {
                        let path = &rest[..pe];
                        let hostname = host.trim_start_matches("https://").trim_end_matches('/');
                        let hostname = if hostname.is_empty() { "tilecache.rainviewer.com" } else { hostname };
                        // o radar do RainViewer vai ate o zoom 7: cada tela cobre 2x2 telas do mapa (zoom 8)
                        let rz = 7u32;
                        let mut feitos: Vec<(i32, i32)> = Vec::new();
                        for dy in -1..=1 {
                            for dx in -2..=2 {
                                let (rtx, rty) = ((cx + dx) >> 1, (cy + dy) >> 1);
                                if feitos.contains(&(rtx, rty)) {
                                    continue;
                                }
                                feitos.push((rtx, rty));
                                let rp = format!("{path}/256/{rz}/{rtx}/{rty}/2/1_1.png");
                                if let Some(png) = rede::get(hostname, &rp, "WacOSWeather/1.0", 256 * 1024) {
                                    if png.len() > 512 && png.starts_with(&[0x89, b'P', b'N', b'G']) {
                                        radar.push(MapaTile { tx: rtx, ty: rty, png });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let m = Mapa { key, cx, cy, fx: xf as f32, fy: yf as f32, tiles, radar, loading: false };
        postar(h, WM_MAPA, 0, m);
    });
}

unsafe fn mapa_decodificar() {
    if !a().mapa_bmps.is_empty() {
        return;
    }
    let Some(m) = a().mapa.as_ref() else { return };
    if m.tiles.is_empty() {
        return;
    }
    let target = rt().clone();
    let mut v = Vec::new();
    for t in &m.tiles {
        if let Some(bmp) = load_bitmap_bytes(&target, &t.png) {
            let radar = m.radar.iter().find(|r| r.tx == t.tx >> 1 && r.ty == t.ty >> 1).and_then(|r| load_bitmap_bytes(&target, &r.png));
            v.push(BmpTile { tx: t.tx, ty: t.ty, bmp, radar });
        }
    }
    a().mapa_bmps = v;
}

/// Desenha as telas do mapa (3x5 telas z=8, 1280x768 px) com a cidade em `city_at` dentro de `dest`.
#[allow(clippy::too_many_arguments)]
unsafe fn mapa_tiles(dest: RectF, cx: i32, cy: i32, fx: f32, fy: f32, bmps: &[BmpTile], scale: f32, city_at: Ponto) {
    let px = (fx - (cx - 2) as f32) * 256.0;
    let py = (fy - (cy - 1) as f32) * 256.0;
    let src = rf(0.0, 0.0, 256.0, 256.0);
    push_clip(dest);
    for t in bmps {
        let ox = (t.tx - (cx - 2)) as f32 * 256.0 - px;
        let oy = (t.ty - (cy - 1)) as f32 * 256.0 - py;
        let r = rf(city_at.x + ox * scale, city_at.y + oy * scale, city_at.x + (ox + 256.0) * scale, city_at.y + (oy + 256.0) * scale);
        if r.right < dest.left || r.left > dest.right || r.bottom < dest.top || r.top > dest.bottom {
            continue;
        }
        rt().DrawBitmap(&t.bmp, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
        if let Some(rad) = &t.radar {
            // tela do radar (zoom 7) cobre 2x2 telas do mapa: usa o quarto certo
            let sx = (t.tx & 1) as f32 * 128.0;
            let sy = (t.ty & 1) as f32 * 128.0;
            let rsrc = rf(sx, sy, sx + 128.0, sy + 128.0);
            rt().DrawBitmap(rad, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&rsrc));
        }
    }
    pop_clip();
}

unsafe fn mapa_pin(cx: f32, cy: f32, temp: &str, nome: &str, dark_text: bool) {
    // sombra + pino
    circle(pt(cx, cy + 1.6), 17.5, rgb(0, 0, 0, 0.25), true, 0.0);
    let tri = [pt(cx - 6.5, cy + 13.0), pt(cx + 6.5, cy + 13.0), pt(cx, cy + 21.5)];
    fill_poly(&tri, rgb(250, 250, 252, 1.0));
    circle(pt(cx, cy), 17.0, rgb(250, 250, 252, 1.0), true, 0.0);
    circle(pt(cx, cy), 17.0, rgb(0, 0, 0, 0.12), false, 0.8);
    let tc = if dark_text { rgb(28, 28, 30, 1.0) } else { rgb(28, 28, 30, 1.0) };
    text(temp, tf("pin"), rf(cx - 17.0, cy - 12.0, cx + 17.0, cy + 12.0), tc);
    let tw = text_w(tf("maplbl"), nome) + 16.0;
    let pr = rf(cx - tw / 2.0, cy + 24.0, cx + tw / 2.0, cy + 43.0);
    fill(rf(pr.left, pr.top + 1.0, pr.right, pr.bottom + 1.0), rgb(0, 0, 0, 0.18), 9.5);
    fill(pr, rgb(250, 250, 252, 0.95), 9.5);
    text(nome, tf("maplbl"), pr, tc);
}

fn card_mapa(r: RectF, pl: &Place) {
    glass_card(r);
    card_title(r, "map", &tr("MAPA"));
    let mr = rf(r.left + 10.0, r.top + 30.0, r.right - 10.0, r.bottom - 10.0);
    let loaded = a().mapa.as_ref().is_some_and(|m| !m.tiles.is_empty());
    unsafe {
        if loaded {
            mapa_decodificar();
            let ok = push_rr_clip(mr, 12.0);
            fill(mr, rgb(232, 236, 242, 1.0), 0.0);
            let (mcx, mcy, mfx, mfy) = a().mapa.as_ref().map(|m| (m.cx, m.cy, m.fx, m.fy)).unwrap_or((0, 0, 0.0, 0.0));
            let cxp = (mr.left + mr.right) / 2.0;
            let cyp = (mr.top + mr.bottom) / 2.0 + 4.0;
            {
                let bmps = &a().mapa_bmps;
                mapa_tiles(mr, mcx, mcy, mfx, mfy, bmps, 0.72, pt(cxp, cyp));
            }
            if ok {
                rt().PopLayer();
            }
            stroke_rect(mr, rgb(0, 0, 0, 0.12), 12.0, 0.8);
            mapa_pin(cxp, cyp, &graus(pl.wx.temp), &pl.name, true);
            // atribuição
            let at = "© Esri, HERE, Garmin";
            let aw = text_w(tf("attr"), at);
            let ar = rf(mr.right - aw - 16.0, mr.bottom - 18.0, mr.right - 4.0, mr.bottom - 2.0);
            fill(ar, rgb(255, 255, 255, 0.72), 4.0);
            text(at, tf("attr"), ar, rgb(40, 40, 44, 0.95));
        } else {
            grad_fill(mr, rgb(120, 150, 190, 0.55), rgb(80, 108, 150, 0.55), pt(mr.left, mr.top), pt(mr.right, mr.bottom), 12.0);
            let msg = if a().mapa.as_ref().is_some_and(|m| m.loading) { tr("Carregando mapa…") } else { tr("Mapa indisponível.") };
            text(&msg, tf("smallc"), rf(mr.left, mr.top, mr.right, mr.bottom), w_(0.9));
        }
    }
    hit(8, 0, r);
}

#[allow(unused_unsafe)]
fn mapa_overlay(sz: D2D_SIZE_F, pl: &Place) {
    let ow = (sz.width - 180.0).clamp(520.0, 940.0);
    let oh = (sz.height - 120.0).clamp(360.0, 600.0);
    let r = rf((sz.width - ow) / 2.0, (sz.height - oh) / 2.0 + 4.0, (sz.width + ow) / 2.0, (sz.height + oh) / 2.0 + 4.0);
    for i in (1..=8).rev() {
        let k = i as f32;
        fill(inflate(r, k * 0.9), rgb(0, 0, 0, if dark() { 0.12 } else { 0.05 }), 20.0 + k);
    }
    fill(r, rgb(232, 236, 242, 1.0), 20.0);
    let loaded = a().mapa.as_ref().is_some_and(|m| !m.tiles.is_empty());
    let (mcx, mcy, mfx, mfy) = a().mapa.as_ref().map(|m| (m.cx, m.cy, m.fx, m.fy)).unwrap_or((0, 0, 0.0, 0.0));
    let ok = unsafe {
        mapa_decodificar();
        let ok = push_rr_clip(r, 20.0);
        if loaded {
            let scale = (ow / 1280.0).max(oh / 768.0);
            // centro da região (640, 384) no centro do painel; a cidade fica no lugar certo do mapa
            let px = (mfx - (mcx - 2) as f32) * 256.0;
            let py = (mfy - (mcy - 1) as f32) * 256.0;
            let cx = r.left + ow / 2.0;
            let cy = r.top + oh / 2.0;
            let city_at = pt(cx + (px - 640.0) * scale, cy + (py - 384.0) * scale);
            {
                let bmps = &a().mapa_bmps;
                mapa_tiles(r, mcx, mcy, mfx, mfy, bmps, scale, city_at);
            }
        } else {
            grad_fill(r, rgb(120, 150, 190, 0.6), rgb(80, 108, 150, 0.6), pt(r.left, r.top), pt(r.right, r.bottom), 20.0);
            text(&tr("Carregando mapa…"), tf("sub"), rf(r.left, r.top, r.right, r.bottom), w_(0.9));
        }
        ok
    };
    // pino no lugar certo
    unsafe {
        let pin_at = if loaded {
            let scale = (ow / 1280.0).max(oh / 768.0);
            let px = (mfx - (mcx - 2) as f32) * 256.0;
            let py = (mfy - (mcy - 1) as f32) * 256.0;
            pt((r.left + ow / 2.0) + (px - 640.0) * scale, (r.top + oh / 2.0) + (py - 384.0) * scale)
        } else {
            pt((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
        };
        mapa_pin(pin_at.x, pin_at.y, &graus(pl.wx.temp), &pl.name, true);
        // botão fechar (canto superior esquerdo, como no macOS 26)
        let bc = pt(r.left + 16.0 + 15.0, r.top + 16.0 + 15.0);
        circle(pt(bc.x, bc.y + 1.2), 16.0, rgb(0, 0, 0, 0.22), true, 0.0);
        circle(bc, 15.0, rgb(250, 250, 252, 0.96), true, 0.0);
        strokes(&[(pt(bc.x - 4.4, bc.y - 4.4), pt(bc.x + 4.4, bc.y + 4.4)), (pt(bc.x - 4.4, bc.y + 4.4), pt(bc.x + 4.4, bc.y - 4.4))], rgb(30, 30, 32, 1.0), 1.8);
        a().g_overlay_close = Some(rf(bc.x - 18.0, bc.y - 18.0, bc.x + 18.0, bc.y + 18.0));
        // legenda
        let lg = rf(r.left + 16.0, r.bottom - 16.0 - 62.0, r.left + 16.0 + 156.0, r.bottom - 16.0);
        fill(rf(lg.left, lg.top + 1.0, lg.right, lg.bottom + 1.5), rgb(0, 0, 0, 0.16), 12.0);
        fill(lg, rgb(250, 250, 252, 0.94), 12.0);
        hdr_icon("drop", lg.left + 17.0, lg.top + 18.0, rgb(40, 40, 46, 0.82));
        text(&tr("Precipitação"), tf("legend"), rf(lg.left + 28.0, lg.top + 8.0, lg.right - 8.0, lg.top + 28.0), rgb(28, 28, 32, 1.0));
        let bar = rf(lg.left + 14.0, lg.top + 32.0, lg.right - 14.0, lg.top + 40.0);
        grad_bar(
            bar,
            4.0,
            &[
                (0.0, rgb(140, 204, 255, 0.95)),
                (0.35, rgb(70, 130, 250, 0.95)),
                (0.65, rgb(160, 100, 235, 0.95)),
                (1.0, rgb(255, 120, 190, 0.95)),
            ],
        );
        text(&tr("Fraco"), tf("tiny_l"), rf(lg.left + 14.0, lg.top + 42.0, lg.left + 70.0, lg.bottom - 2.0), rgb(40, 40, 44, 0.82));
        text(&tr("Forte"), tf("tiny_r"), rf(lg.right - 70.0, lg.top + 42.0, lg.right - 14.0, lg.bottom - 2.0), rgb(40, 40, 44, 0.82));
    }
    if ok {
        unsafe {
            rt().PopLayer();
        }
    }
    stroke_rect(rf(r.left + 0.25, r.top + 0.25, r.right - 0.25, r.bottom - 0.25), rgb(0, 0, 0, 0.22), 19.8, 1.0);
    unsafe {
        let at = "© Esri, HERE, Garmin · RainViewer";
        let aw = text_w(tf("attr"), at);
        let ar = rf(r.right - aw - 22.0, r.bottom - 22.0, r.right - 8.0, r.bottom - 6.0);
        fill(ar, rgb(255, 255, 255, 0.78), 4.0);
        text(at, tf("attr"), ar, rgb(40, 40, 44, 0.95));
    }
    a().g_overlay_rect = Some(r);
}

// ---------------------------------------------------------------- rolagem / pintura geral

pub(super) fn on_wheel(h: HWND, l: LPARAM, w_: WPARAM) {
    if bar() <= 0.0 || a().mapa_aberto {
        return;
    }
    let delta = wheel_delta(w_);
    let p = screen_to_client(h, l);
    let (x, y) = (p.x as f32 / sc(), p.y as f32 / sc());
    if let Some(hc) = a().g_hourly {
        if in_rect(&hc, x, y) && a().g_hourly_max > 0.0 {
            let passo = if key_down(VK_SHIFT.0) { 150.0 } else { delta / 120.0 * 110.0 };
            a().h_scroll = (a().h_scroll - passo).clamp(0.0, a().g_hourly_max);
            return;
        }
    }
    let mx = (a().g_total - (size().height - CONTEUDO_Y)).max(0.0);
    a().g_scroll = (a().g_scroll - delta / 120.0 * 64.0).clamp(0.0, mx);
}

#[allow(unused_unsafe)]
pub(super) fn paint_golden() {
    unsafe {
        a().hits.clear();
        a().g_hourly = None;
        a().g_hourly_max = 0.0;
        let sz = size();
        let white1 = rgb(255, 255, 255, 1.0);
        let escuro = dark();
        clear(if escuro { rgb(30, 30, 30, 1.0) } else { rgb(255, 255, 255, 1.0) });
        let th = side_tahoe();
        // Tahoe: o painel desliza como no Safari (side_anim 0..1); nos outros temas troca direto
        let anim = if th {
            a().side_anim.clamp(0.0, 1.0)
        } else if a().side {
            1.0
        } else {
            0.0
        };
        let painel = anim > 0.001;
        let fora = (1.0 - anim) * (SB + 16.0);
        let pr_painel = rf(8.0 - fora, 8.0, 8.0 + (SB - 12.0) - fora, sz.height - 8.0);
        let sbg = if th {
            if painel { (pr_painel.right + 4.0 * anim).max(0.0) } else { 0.0 }
        } else if painel {
            SB
        } else {
            0.0
        };
        let sel = a().sel;
        let have = sel >= 0 && (sel as usize) < a().places.len();
        let pl = if have { a().places[sel as usize].clone() } else { Place::default() };
        sky_fill(rf(sbg, 0.0, sz.width, sz.height), &pl.wx);

        let text_c = if escuro { rgb(245, 245, 247, 1.0) } else { rgb(29, 29, 31, 1.0) };
        let gray = if escuro { rgb(152, 152, 157, 1.0) } else { rgb(134, 134, 139, 1.0) };
        if painel {
            let pr: RectF;
            if th {
                pr = pr_painel;
                let ativo = app2d::ativo();
                for i in (1..=4).rev() {
                    let i = i as f32;
                    comum::squircle::fill(
                        rt(),
                        br(),
                        rf(pr.left - i * 0.5, pr.top + i * 0.6, pr.right + i * 0.5, pr.bottom + i * 1.2),
                        18.0 + i,
                        col(0.0, 0.0, 0.0, if escuro { 0.10 } else { 0.03 }),
                    );
                }
                if ativo {
                    comum::tahoe::set_panel(wnd(), pr, 18.0);
                    furar_painel_pr(pr, 18.0);
                    comum::tahoe::panel(rt(), br(), pr, 18.0, escuro);
                } else {
                    comum::tahoe::set_panel(wnd(), rf(0.0, 0.0, 0.0, 0.0), 0.0);
                    comum::squircle::fill(rt(), br(), pr, 18.0, app2d::sidebar_inativa(escuro));
                    comum::squircle::stroke(
                        rt(),
                        br(),
                        rf(pr.left + 0.25, pr.top + 0.25, pr.right - 0.25, pr.bottom - 0.25),
                        17.75,
                        if escuro { rgb(255, 255, 255, 0.12) } else { rgb(0, 0, 0, 0.07) },
                        0.5,
                    );
                }
            } else {
                pr = side_backdrop(SB, sz.height, escuro);
            }
            let sy = if th { 8.0 } else { 0.0 };
            let sx0 = if th { pr.left + 9.0 } else { 9.0 };
            let sx1 = if th { pr.right - 8.0 } else { 262.0 };
            let clip_p = if th { rf(pr.left + 2.0, 0.0, pr.right - 2.0, sz.height) } else { rf(0.0, 0.0, SB, sz.height) };
            push_clip(clip_p);
            // busca (texto desenhado pelo app, sem o EDIT nativo); o botão + fica FORA do painel, ao lado do
            // botão da barra lateral, e só aparece quando um resultado da busca está em prévia
            let sr = rf(sx0, 63.0 + sy, sx1, 97.0 + sy);
            if a().side {
                a().g_search = Some(sr);
            }
            glass_field(sr, escuro);
            let foco = a().search_foco;
            let rad_sr = (sr.bottom - sr.top) / 2.0;
            if foco {
                fill(sr, if escuro { w_(0.06) } else { rgb(255, 255, 255, 0.35) }, rad_sr);
                let ac = accent();
                stroke_rect(inflate(sr, 1.5), col(ac.r, ac.g, ac.b, 0.55), rad_sr + 1.5, 2.5);
            }
            icon_search(pt(sr.left + 18.0, sr.top + 17.0), gray, 0.9);
            if foco || !a().search.is_empty() {
                let trr = rf(sr.left + 30.0, sr.top + 7.0, sr.right - if a().search.is_empty() { 10.0 } else { 30.0 }, sr.bottom - 7.0);
                let ac = accent();
                let fmt: IDWriteTextFormat = tf("searchg").clone();
                if let (Ok(tb), Ok(sb2), Ok(cb)) = (
                    rt().CreateSolidColorBrush(&text_c, None),
                    rt().CreateSolidColorBrush(&col(ac.r, ac.g, ac.b, 0.38), None),
                    rt().CreateSolidColorBrush(&ac, None),
                ) {
                    let tem_comp = !a().search_comp.is_empty();
                    let mostra = foco && a().caret_vis && app2d::ativo() && !tem_comp;
                    a().search.draw(rt(), dw(), &fmt, trr, &tb.cast().unwrap(), &sb2.cast().unwrap(), &cb.cast().unwrap(), mostra, false);
                    if tem_comp {
                        draw_comp(trr, &fmt, text_c, ac);
                    }
                }
            } else if app2d::s().field.h.0.is_null() {
                text(&tr("Buscar"), tf("searchg"), rf(sr.left + 31.0, sr.top, sr.right - 8.0, sr.bottom), gray);
            }
            if !a().search.is_empty() {
                // botao de limpar (x) dentro do campo, como no app do iPhone
                let (bcx, bcy) = (sr.right - 17.0, (sr.top + sr.bottom) / 2.0);
                circle(pt(bcx, bcy), 8.5, if escuro { w_(0.22) } else { rgb(0, 0, 0, 0.16) }, true, 0.0);
                strokes(
                    &[(pt(bcx - 3.2, bcy - 3.2), pt(bcx + 3.2, bcy + 3.2)), (pt(bcx - 3.2, bcy + 3.2), pt(bcx + 3.2, bcy - 3.2))],
                    if escuro { rgb(245, 245, 247, 0.95) } else { rgb(29, 29, 31, 0.9) },
                    1.5,
                );
                hit(12, 0, rf(bcx - 14.0, sr.top, sr.right, sr.bottom));
            }
            hit(2, 0, sr);
            let mut y = 108.0 + sy;
            push_clip(rf(pr.left + 4.0, 104.0 + sy, pr.right - 4.0, sz.height));
            if a().achados.is_empty() {
                for i in 0..a().places.len() {
                    let base = rf(sx0, y, sx1, y + 72.0);
                    let aberto = a().swipe_aberto == Some(i as i32);
                    let arrastando = a().swipe_arrasto.as_ref().is_some_and(|p| p.0 == i as i32);
                    let off = if (aberto || arrastando) && a().places.len() > 1 { a().swipe_dx.clamp(-SWIPE_W, 0.0) } else { 0.0 };
                    if off < -2.0 {
                        // botao vermelho de apagar atras do cartao (como no deslize do Mac)
                        let bx = sx1 - 32.0;
                        let by = y + 36.0;
                        let raio = 27.0;
                        circle(pt(bx, by), raio, rgb(255, 59, 48, 1.0), true, 0.0);
                        draw_trash(pt(bx, by));
                        if a().side {
                            hit(9, i as i32, rf(bx - raio - 2.0, by - raio - 2.0, bx + raio + 2.0, by + raio + 2.0));
                        }
                    }
                    if a().side_photos.len() <= i {
                        a().side_photos.resize_with(i + 1, SkyPhotos::default);
                    }
                    let mut ph = std::mem::take(&mut a().side_photos[i]);
                    sidebar_card(i, rf(base.left + off, base.top, base.right + off, base.bottom), escuro, text_c, gray, &mut ph);
                    a().side_photos[i] = ph;
                    y += 78.0;
                }
            } else {
                lista(y, sx0, sx1, text_c, gray);
            }
            pop_clip();
            if !a().status.is_empty() {
                text(&a().status.clone(), tf("small"), rf(pr.left + 12.0, sz.height - 30.0 - sy, pr.right - 10.0, sz.height - 8.0 - sy), gray);
            }
            pop_clip();
        } else {
            a().g_search = None;
            if th {
                comum::tahoe::set_panel(wnd(), rf(0.0, 0.0, 0.0, 0.0), 0.0);
            }
        }
        // botao da barra lateral na barra unificada: sempre com o glifo em y=26 (mesma altura de antes);
        // aberto fica no canto superior direito do painel e sem base de vidro (como no Safari)
        let fechado_cx = comum::semaforo::faixa_esq() + 5.0 + 18.0;
        let (tb_cx, sobre_painel) = if !th {
            if painel { (244.0, true) } else { (fechado_cx, false) }
        } else if painel {
            let sobre = pr_painel.right >= fechado_cx;
            let cx = if sobre { fechado_cx.max(pr_painel.right - 26.0) } else { fechado_cx };
            (cx, sobre)
        } else {
            (fechado_cx, false)
        };
        let tb = rf(tb_cx - 18.0, 8.0, tb_cx + 18.0, 44.0);
        if sobre_painel {
            glass_button_sobre_vidro(tb, escuro, false);
            icon_sidebar(pt(tb_cx, 26.0), text_c);
        } else {
            glass_button(tb, true, false);
            icon_sidebar(pt(tb_cx, 26.0), white1);
        }
        bar_button(tb);
        hit(3, 0, tb);
        // botão + fora do painel (ao lado do botão da barra lateral) quando um resultado da busca está em prévia
        if painel && a().previa.is_some() && !a().achados.is_empty() {
            let px0 = if th { pr_painel.right + 8.0 } else { SB + 8.0 };
            let pb = rf(px0, 8.0, px0 + 36.0, 44.0);
            botao_vidro_liquido(pb, escuro);
            icon_plus(pt(px0 + 18.0, 26.0), if escuro { white1 } else { text_c }, 7.0);
            bar_button(pb);
            hit(11, 0, pb);
        }

        let x0c = sbg;
        if !have {
            a().g_overlay_rect = None;
            a().g_overlay_close = None;
            if a().mapa_aberto {
                a().mapa_aberto = false;
            }
            return;
        }
        if !pl.wx.ok {
            a().g_overlay_rect = None;
            a().g_overlay_close = None;
            let msg = if pl.loading { tr("Carregando…") } else { tr("Sem conexão com o serviço do tempo.") };
            text(&msg, tf("condg"), rf(x0c, 0.0, sz.width, sz.height), white1);
            return;
        }

        header(x0c, sz.width - sbg, &pl, sel);

        let now = now_unix();
        let wy = &pl.wx;
        let oy = -a().g_scroll;
        let area_l = sbg + 14.0;
        let area_r = sz.width - 14.0;
        let avail = (area_r - area_l).max(120.0);
        let gw = avail.min(980.0);
        let gx0 = (((sbg + sz.width) / 2.0) - gw / 2.0).max(area_l);

        push_clip(rf(sbg, CONTEUDO_Y, sz.width, sz.height));
        let hc = rf(gx0, CONTEUDO_Y + oy, gx0 + gw, CONTEUDO_Y + oy + 168.0);
        hourly_card(hc, wy, now);

        let gy = hc.bottom + 12.0;
        let cols_n: usize = if gw >= 700.0 {
            3
        } else if gw >= 470.0 {
            2
        } else {
            1
        };
        let gap = 12.0;
        let colw = ((gw - gap * (cols_n as f32 - 1.0)) / cols_n as f32).max(120.0);
        let mut heights = [0.0f32; 3];
        let mut place = |h: f32| -> RectF {
            let mut c = 0usize;
            for k in 1..cols_n {
                if heights[k] < heights[c] {
                    c = k;
                }
            }
            let x = gx0 + c as f32 * (colw + gap);
            let r = rf(x, gy + heights[c], x + colw, gy + heights[c] + h);
            heights[c] += h + gap;
            r
        };

        // ordem de prioridade (o alocador escolhe sempre a coluna mais baixa)
        let r = place(altura_diaria(wy));
        card_diario(r, wy, now);
        let r = place(168.0);
        card_ar(r, wy);
        let r = place(244.0);
        card_precip(r, wy, now);
        let r = place(182.0);
        card_vento(r, wy);
        let r = place(150.0);
        card_uv(r, wy, now);
        let r = place(206.0);
        iniciar_mapa(&pl);
        card_mapa(r, &pl);
        let r = place(128.0);
        card_sensacao(r, wy);
        let r = place(152.0);
        card_umidade(r, wy, now);
        let r = place(186.0);
        card_sol(r, wy, now);
        let r = place(150.0);
        card_lua(r, wy, now);
        let r = place(132.0);
        card_pressao(r, wy, now);
        let r = place(124.0);
        card_visibilidade(r, wy, now);
        pop_clip();

        // altura total do conteudo abaixo do cabecalho (independente da rolagem atual: gy ja inclui o -g_scroll)
        let total = 180.0 + heights.iter().cloned().fold(0.0, f32::max) + 24.0;
        a().g_total = total;
        let mx = (total - (sz.height - CONTEUDO_Y)).max(0.0);
        if a().g_scroll > mx {
            a().g_scroll = mx;
        }
        if a().mapa_aberto {
            mapa_overlay(sz, &pl);
        } else {
            a().g_overlay_rect = None;
            a().g_overlay_close = None;
        }
    }
}
