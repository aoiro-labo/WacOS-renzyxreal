//! Clima (Tempo) no visual do macOS Tahoe: painel lateral de vidro, faixa de 24 h, grade de cartões
//! (10 dias, qualidade do ar, vento, UV, precipitação, sensação, umidade, nascer/pôr do sol, lua,
//! pressão, visibilidade) e o mapa do tempo expansível.

use super::*;
use comum::windows::core::Interface;

pub(super) const CONTEUDO_Y: f32 = 224.0;
static CARD_CLARO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn tema_atual() -> comum::tema::Tema {
    comum::tema::atual()
}
fn pop_azul() -> bool {
    matches!(tema_atual(), comum::tema::Tema::Tahoe | comum::tema::Tema::GoldenGate)
}
fn is_seq() -> bool { tema_atual() == comum::tema::Tema::Sequoia }
fn is_leopard() -> bool { tema_atual() == comum::tema::Tema::Leopard }
/// tinta do popover: escuro = branco, claro = quase-preto (modo claro do sistema)
fn pop_ink(a: f32) -> Cor {
    if dark() { rgb(255, 255, 255, a) } else { rgb(29, 29, 31, a) }
}
/// Largura da barra lateral por geracao (ideal; min/max constantes de cada sistema).
fn sb_w() -> f32 {
    match tema_atual() {
        comum::tema::Tema::Leopard => 200.0,     // Ventura medido
        comum::tema::Tema::Sequoia => 240.0,     // min 160 / ideal 240 / max 320
        comum::tema::Tema::Tahoe => 272.0,       // Solarium ativo: 248 / 272 / 360
        comum::tema::Tema::GoldenGate => 272.0,  // 248 / 272 / 360
    }
}
/// Raio dos tiles: Ventura medido r=8; Tahoe/Golden Gate (vidro) constante candidata 18.
fn card_r() -> f32 {
    // GG tile radius 18 (GridGeometry constant); Tahoe measured ~14; Sequoia/Ventura 8
    match tema_atual() {
        comum::tema::Tema::GoldenGate => 18.0,
        comum::tema::Tema::Tahoe => 14.0,
        _ => 8.0,
    }
}
fn is_gg() -> bool { tema_atual() == comum::tema::Tema::GoldenGate }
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

/// Temperatura com a unidade (18°C), como no cabecalho e nos cartoes laterais do Tahoe
fn graus_u(v: f32) -> String {
    format!("{}{}", graus(v), if unidade_f() { "F" } else { "C" })
}

/// Maxima/minima do Tahoe: rotulo pequeno empilhado (最高/最低 na vertical) + numero grande, sem dois-pontos.
/// Devolve a largura total; desenha centrado em cx (ou encostado a direita se cx for a borda direita e right=true).
fn hilo_stacked(cx: f32, y_top: f32, hi: f32, lo: f32, num: &str, lab: &str, col: Cor, right: bool) -> f32 {
    let (hl, ll) = if is_ja_ui() {
        ("最高", "最低")
    } else if comum::idioma::en() {
        ("H", "L")
    } else {
        ("Máx", "Mín")
    };
    let nh = format!("{}", tf_(hi).round() as i32);
    let nl = format!("{}", tf_(lo).round() as i32);
    let lab_w = 13.0f32;
    let gap_lab = 3.0f32;
    let gap_grp = 14.0f32;
    let wh = lab_w + gap_lab + text_w(tf(num), &nh);
    let wl = lab_w + gap_lab + text_w(tf(num), &nl);
    let total = wh + gap_grp + wl;
    let mut x = if right { cx - total } else { cx - total * 0.5 };
    for (label, n, wgrp) in [(hl, &nh, wh), (ll, &nl, wl)] {
        // rotulo empilhado: um caractere por linha (ja), centrado na altura do numero
        let chars: Vec<char> = label.chars().collect();
        let lh = if num == "hilonum" { 13.0 } else { 10.5 };
        let lab_h = lh * chars.len() as f32;
        let num_h = if num == "hilonum" { 40.0 } else { 26.0 };
        let ly = y_top + (num_h - lab_h) * 0.5;
        for (i, ch) in chars.iter().enumerate() {
            text(&ch.to_string(), tf(lab), rf(x, ly + i as f32 * lh, x + lab_w, ly + (i + 1) as f32 * lh + 2.0), col);
        }
        text(n, tf(num), rf(x + lab_w + gap_lab, y_top, x + wgrp + 4.0, y_top + num_h + 6.0), col);
        x += wgrp + gap_grp;
    }
    total
}

/// Altura/passo dos cartoes de cidade por geracao (Tahoe 90/103 medido; Ventura 60)
fn side_card_h() -> (f32, f32) {
    match tema_atual() {
        comum::tema::Tema::Tahoe => (90.0, 103.0),
        // GG: row = content + 3/4pt padding (GG-023), no fixed card; 76/82 derived, unmeasured
        comum::tema::Tema::GoldenGate => (76.0, 82.0),
        comum::tema::Tema::Leopard => (60.0, 68.0),
        // Sequoia measured (umimi 1x): list row pitch 60, separators every 60pt
        comum::tema::Tema::Sequoia => (60.0, 60.0),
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

/// Material dos tiles (receita weather-material: blur 15, saturação 2.0 → chroma efetiva 1.85,
/// cinza 46 a 30%). Aplicado sobre a cor efetiva do céu atrás do tile (gradiente + halo solar),
/// preservando o gradiente vertical do fundo (não é cor única).
fn calib_tile(c: [f32; 3]) -> Cor {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let g = 46.0 / 255.0;
    let mut o = [0f32; 3];
    for k in 0..3 {
        let s = (l + (c[k] - l) * 1.85).clamp(0.0, 1.0);
        o[k] = (0.70 * s + 0.30 * g).clamp(0.0, 1.0);
    }
    rgb((o[0] * 255.0).round() as i32, (o[1] * 255.0).round() as i32, (o[2] * 255.0).round() as i32, 1.0)
}

fn tile_surface(r: RectF) -> (Cor, Cor, Cor) {
    // medido (Ventura): dia #2268AC–#2E72B0 / noite #1A1E2A sobre #121720
    let fallback = |day: bool| {
        if day {
            (rgb(46, 112, 176, 1.0), rgb(47, 116, 181, 1.0), rgb(48, 120, 186, 1.0))
        } else {
            (rgb(41, 46, 76, 1.0), rgb(43, 51, 82, 1.0), rgb(46, 56, 88, 1.0))
        }
    };
    let sel = a().sel;
    let Some(area) = a().sky_area else { return fallback(false) };
    let Some(pl) = (if sel >= 0 { a().places.get(sel as usize) } else { None }) else { return fallback(false) };
    if !pl.wx.ok {
        return fallback(false);
    }
    let day = pl.wx.day;
    let aw = (area.right - area.left).max(1.0);
    let ah = (area.bottom - area.top).max(1.0);
    let scene = Sky::from_code(pl.wx.code);
    let s = if ah < 240.0 || aw < 420.0 { (aw / 640.0).max(0.02) } else { 1.0 };
    let x0rel = if aw <= 640.0 * s { 0.0 } else { (aw - 640.0 * s) * 0.5 };
    // sol em coordenadas de projeto (xc=110, y de baixo=1078 -> y do topo=58)
    let sun = (110.0, 1136.0 - 1078.0);
    let cx = (r.left + r.right) * 0.5 - area.left;
    let xd = (cx - x0rel) / s;
    let sample = |yy: f32| -> Cor {
        let c = calib_tile(scene.backdrop_at(day, xd, (yy - area.top) / s, sun));
        // medido (part-tile-color-clear-night-20261220au): a receita Ventura subestima
        // o tile 26-geracao de dia (R+11..16, G+7..10) e o noturno (R+5..7, G+6..9);
        // escurecer (0.95/0.97) ia na direcao contraria
        if pop_azul() && day {
            col((c.r * 1.22 + 0.02).min(1.0), (c.g * 1.06).min(1.0), c.b, 1.0)
        } else if !day {
            col((c.r * 1.14 + 0.01).min(1.0), (c.g * 1.11).min(1.0), (c.b * 1.03).min(1.0), 1.0)
        } else {
            c
        }
    };
    (sample(r.top), sample((r.top + r.bottom) * 0.5), sample(r.bottom))
}

fn glass_card(r: RectF) {
    let (top, mid, bot) = tile_surface(r);
    let rad = card_r();
    unsafe {
        if let Some(lg) = linear(rt(), &[(0.0, top), (0.5, mid), (1.0, bot)], pt(r.left, r.top), pt(r.left, r.bottom)) {
            rt().FillRoundedRectangle(&rr(r, rad, rad), &lg);
        } else {
            fill(r, top, rad);
        }
        // profundidade: topo um pouco mais fundo, base mais clara (como no app do iPhone)
        if let Some(lg) = linear(
            rt(),
            &[
                (0.0, rgb(10, 22, 48, 0.035)),
                (0.35, rgb(10, 22, 48, 0.01)),
                (0.55, rgb(255, 255, 255, 0.0)),
                (1.0, rgb(255, 255, 255, 0.018)),
            ],
            pt(r.left, r.top),
            pt(r.left, r.bottom),
        ) {
            rt().FillRoundedRectangle(&rr(r, rad, rad), &lg);
        }
        stroke_rect(rf(r.left + 0.25, r.top + 0.25, r.right - 0.25, r.bottom - 0.25), w_(0.10), rad - 0.25, 0.6);
    }
    card_droplets(r);
}

/// Gotas no topo do cartao (camada UI, so em condicoes de chuva):
/// probabilidade 0.8 por cartao, raio lognormal mediana ~1.7px,
/// realce superior + ponto especular + base escura refratante.
fn card_droplets(r: RectF) {
    let sel = a().sel;
    let Some(pl) = (if sel >= 0 { a().places.get(sel as usize) } else { None }) else { return };
    if !matches!(pl.wx.code, 51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 | 95 | 96 | 99) {
        return;
    }
    let seed = ((r.left * 7.0 + r.top * 13.0) as u32).wrapping_mul(0x9e37_79b1);
    let h = |i: u32, salt: u32| -> f32 {
        let mut x = seed ^ i.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
        x ^= x >> 13;
        x = x.wrapping_mul(0x27d4_eb2f);
        x ^= x >> 15;
        (x >> 8) as f32 / 16_777_216.0
    };
    let w = (r.right - r.left).max(1.0);
    let hh = (r.bottom - r.top).max(1.0);
    // 3層のうち裏側: タイル面の水滴（Tahoe quiet_sea実測 2026-12-20）
    // 密度4.53個/1000pt2、半径対数正規 中央値1.50pt sigma0.50、縦分布ほぼ一様 p=1.15
    let secs = a().sky_started.map_or(0.0, |st| st.elapsed().as_secs_f32());
    let n = ((w * hh) * 4.53 / 1000.0).clamp(8.0, 450.0) as u32;
    // 正規乱数近似（Box-Muller）
    let gauss = |i: u32| -> f32 {
        let u1 = h(i, 21).max(1e-4);
        let u2 = h(i, 22);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f32::consts::PI * u2).cos()
    };
    for i in 0..n {
        let cx = r.left + 4.0 + h(i, 3) * (w - 8.0).max(1.0);
        let u = h(i, 7);
        let mut cy = r.top + 3.0 + u.powf(1.15) * (hh - 8.0).max(1.0);
        let rad = (1.50 * (0.50 * gauss(i)).exp()).clamp(0.5, 4.2);
        // 垂れる粒: 大きい粒の一部が周期的にゆっくり垂れ、跡を残す
        let drip = rad > 2.8 && h(i, 5) < 0.05; // video 76s: 0 moving droplets (7x10s pairs); keep very rare
        if drip && secs > 0.0 && !a().reduce_motion {
            let ciclo = 24.0 + h(i, 6) * 24.0;
            let fase = ((secs / ciclo) + h(i, 8) * 11.0).fract();
            // 前半は静止して膨らみ、後半で加速して垂れる
            let run = if fase < 0.55 { 0.0 } else { ((fase - 0.55) / 0.45).powf(1.7) };
            let dist = run * ((hh - (cy - r.top) - 8.0).max(0.0) * 0.85).min(28.0);
            if dist > 2.0 {
                // 垂れた跡: 細い縦線、上ほど薄い
                let seg = 6;
                for k in 0..seg {
                    let y0 = cy + dist * k as f32 / seg as f32;
                    let y1 = cy + dist * (k + 1) as f32 / seg as f32;
                    let al = 0.05 + 0.13 * (k as f32 / seg as f32);
                    line(pt(cx, y0), pt(cx, y1), rgb(210, 232, 248, al), rad * 0.55);
                }
            }
            cy += dist;
            if cy > r.bottom - 4.0 { continue; }
        }
        circle(pt(cx, cy + rad * 0.35), rad, rgb(0, 0, 0, 0.16), true, 0.0);
        circle(pt(cx, cy), rad, rgb(210, 232, 248, 0.26), true, 0.0);
        circle(pt(cx - rad * 0.32, cy - rad * 0.38), (rad * 0.34).max(0.45), rgb(255, 255, 255, 0.7), true, 0.0);
    }
    // 3層のうち上の辺: 雨粒が落ちて跳ねる（gongoz動画）。幅比例の発生数
    if secs > 0.0 && !a().reduce_motion {
        let m = ((w / 110.0).round() as u32).clamp(1, 6); // measured 0.80/s per 100pt top width
        for i in 0..m {
            let cx = r.left + 10.0 + h(i, 11) * (w - 20.0).max(1.0);
            let ciclo = 1.05 + h(i, 12) * 0.40; // mean1.25s: 304pt tile m=3 -> 2.4 events/s (measured 2.43)
            let fase = ((secs / ciclo) + h(i, 13) * 7.0).fract();
            if fase < 0.12 {
                let fy = r.top - 16.0 + (fase / 0.12).powf(1.4) * 16.0;
                line(pt(cx, fy - 7.0), pt(cx, fy), rgb(215, 235, 250, 0.6), 1.1);
                circle(pt(cx, fy), 1.1, rgb(225, 240, 252, 0.7), true, 0.0);
            } else if fase < 0.21 { // measured splash dur med0.10s
                // 冠状スプラッシュ: 扁平な冠＋左右へ飛ぶ粒
                let k = (fase - 0.12) / 0.09;
                let rw = 1.5 + k * 3.0; // crown dia med8pt p90 10pt
                let alpha = 0.65 * (1.0 - k);
                for a in 0..7 {
                    let ang = std::f32::consts::PI * (0.08 + 0.14 * a as f32);
                    let px = cx + ang.cos() * rw;
                    let py = r.top - ang.sin() * (1.5 + k * 2.5) + k * k * 2.0; // crown height med4pt
                    circle(pt(px, py), 1.0 - k * 0.4, rgb(225, 240, 252, alpha), true, 0.0);
                }
                // 着水点の波紋
                line(pt(cx - rw * 0.8, r.top + 0.5), pt(cx + rw * 0.8, r.top + 0.5), rgb(225, 240, 252, alpha * 0.6), 0.8);
            }
        }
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
    // icones SF Symbols (caminhos SVG do peso Regular, ver icons_sf.rs)
    unsafe { crate::icons_sf::draw(kind, cx, cy, c) }
}

fn card_title(r: RectF, icon: &str, title: &str) {
    // titulo secundario bem apagado (medido #748396 sobre o tile Tahoe; antes #DBDFE2)
    // heading alpha measured Sequoia (umimi): glyph peak/bg -> 0.58-0.74; Tahoe dimmer measured
    // Ventura (Leopard) heading ink is pale blue, measured #5E9AD6-#6EAFEB, not white alpha
    let ha = if is_seq() { 0.66 } else if is_gg() { 0.55 } else { 0.40 };
    let (ic, tc) = if is_leopard() {
        (rgb(140, 190, 235, 1.0), rgb(140, 190, 235, 1.0))
    } else {
        (w_(ha - 0.02), w_(ha))
    };
    let (icx, tx) = if is_seq() {
        (16.5, 28.5)
    } else if is_leopard() {
        (16.0, 26.0)
    } else {
        (18.0, 30.5) // Tahoe measured; GG estimated same
    };
    unsafe {
        hdr_icon(icon, r.left + icx, r.top + 18.0, ic);
    }
    text(title, tf("hdrg"), rf(r.left + tx, r.top + 8.0, r.right - 10.0, r.top + 26.0), tc);
}

// ---------------------------------------------------------------- glifos do tempo (simbolos multicor)
// Caminhos reais SF Symbols (Regular-S, CoreGlyphs) com as cores multicolor de cada camada:
// ver WEATHER/draw_weather em icons_sf.rs. O codigo WMO + dia/noite escolhe o nome do simbolo.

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

/// estilo tracejado com padrao em pt (dash/gap), para eixos [2,2] e series [6,10]
unsafe fn dash_style(dash: f32, gap: f32, w: f32) -> Option<ID2D1StrokeStyle> {
    let f = rt().GetFactory().ok()?;
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 10.0,
        dashStyle: D2D1_DASH_STYLE_CUSTOM,
        dashOffset: 0.0,
    };
    f.CreateStrokeStyle(&props, Some(&[dash / w, gap / w])).ok()
}

unsafe fn ic_stroke_segs(segs: &[(Ponto, Ponto)], c: Cor, w: f32) {
    if segs.is_empty() {
        return;
    }
    br().SetColor(&c);
    let st = ic_style();
    comum::draw_strokes(rt(), br(), segs, w, st.as_ref());
}

unsafe fn ic_stroke_poly(pts: &[Ponto], c: Cor, w: f32) {
    if pts.len() < 2 {
        return;
    }
    br().SetColor(&c);
    let st = ic_style();
    comum::draw_polyline(rt(), br(), pts, w, false, st.as_ref());
}

/// simbolo de condicao a partir do codigo WMO (e dia/noite)
pub(super) unsafe fn weather_glyph(code: i32, day: bool, cx: f32, cy: f32, s: f32) {
    let name = match code {
        0 | 1 => if day { "sun.max.fill" } else { "moon.stars.fill" },
        2 => if day { "cloud.sun.fill" } else { "cloud.moon.fill" },
        3 => "cloud.fill",
        45 | 48 => "cloud.fog.fill",
        51 | 53 | 55 => "cloud.drizzle.fill",
        56 | 57 => "cloud.sleet.fill",
        61 | 80 => "cloud.rain.fill",
        63 | 81 => "cloud.heavyrain.fill",
        65 | 82 => if day { "cloud.sun.rain.fill" } else { "cloud.moon.rain.fill" },
        66 | 67 => "thermometer.snowflake",
        68 | 69 => "cloud.hail.fill",
        71 | 73 | 75 | 77 | 85 | 86 => "cloud.snow.fill",
        95 => "cloud.bolt.fill",
        96 | 99 => "cloud.bolt.rain.fill",
        _ => "cloud.fill",
    };
    crate::icons_sf::draw_weather(name, cx, cy, s);
}

/// simbolo do marcador de nascer/por do sol na faixa por hora
unsafe fn sunrise_glyph(cx: f32, cy: f32, s: f32) {
    crate::icons_sf::draw_weather("sunrise.fill", cx, cy, s);
}

unsafe fn sunset_glyph(cx: f32, cy: f32, s: f32) {
    crate::icons_sf::draw_weather("sunset.fill", cx, cy, s);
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
    let lit = if a().pop_drawing && !dark() { rgb(168, 172, 180, 1.0) } else { rgb(255, 255, 255, 1.0) };
    fill_poly(&pts, lit);
    circle(pt(cx, cy), r, if a().pop_drawing { pop_ink(0.16) } else { w_(0.16) }, false, 1.0);
}

fn temp_color(tc: f32) -> Cor {
    // limiares observados no app da Apple: <0 azul escuro, 0-15 azul claro, 15-20 verde, 20-25 amarelo, 25-30 laranja, 30+ vermelho
    // cold stops measured Tahoe allinthecards bars: 4-5C (120,210,234), 12-15C mint (140,205,200)
    let stops: [(f32, (i32, i32, i32)); 10] = [
        (-15.0, (70, 130, 220)),
        (0.0, (95, 195, 240)),
        (5.0, (120, 210, 234)),
        (10.0, (135, 212, 205)),
        (15.0, (150, 208, 180)),
        (20.0, (236, 196, 88)),
        (25.0, (238, 180, 80)),
        (30.0, (228, 138, 72)),
        (35.0, (218, 102, 68)),
        (40.0, (205, 72, 62)),
    ];
    let cf = tc.clamp(stops[0].0, stops[9].0);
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

#[allow(dead_code)]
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
    let uvk = format!("UV {key}");
    let s = tr(&uvk);
    if s == uvk {
        tr(key)
    } else {
        s
    }
}

/// elongacao media corrigida (graus, 0=nova 180=cheia): angulo de fase i de
/// Meeus cap.48; a idade sinodica media erra a iluminacao em ate ~9 pontos
fn moon_elong(unix: f64) -> f64 {
    let t = (unix / 86400.0 + 2440587.5 - 2451545.0) / 36525.0;
    let d = 297.8501921 + 445267.1114034 * t;
    let m = 357.5291092 + 35999.0502909 * t;
    let mp = 134.9633964 + 477198.8675055 * t;
    let i = 180.0 - d - 6.289 * mp.to_radians().sin() + 2.100 * m.to_radians().sin()
        - 1.274 * (2.0 * d - mp).to_radians().sin() - 0.658 * (2.0 * d).to_radians().sin()
        - 0.214 * (2.0 * mp).to_radians().sin() - 0.110 * d.to_radians().sin();
    (180.0 - i).rem_euclid(360.0)
}

fn moon_phase(unix: f64) -> f32 {
    (moon_elong(unix) / 360.0) as f32
}

/// fracao iluminada do disco: k = (1 + cos i) / 2, i = 180 - elongacao
fn moon_illum(unix: f64) -> f32 {
    ((1.0 - moon_elong(unix).to_radians().cos()) / 2.0) as f32
}

/// proximo instante em que a elongacao cruza o alvo (180=cheia, 0/360=nova)
fn moon_next_elong(unix: f64, alvo: f64) -> f64 {
    let dif = |t: f64| (moon_elong(t) - alvo + 540.0).rem_euclid(360.0) - 180.0;
    let mut t0 = unix;
    let mut v0 = dif(t0);
    for _ in 0..24 * 32 {
        let t1 = t0 + 3600.0;
        let v1 = dif(t1);
        if v0 < 0.0 && v1 >= 0.0 {
            let (mut lo, mut hi) = (t0, t1);
            for _ in 0..40 {
                let mid = (lo + hi) / 2.0;
                if dif(mid) < 0.0 { lo = mid; } else { hi = mid; }
            }
            return (lo + hi) / 2.0;
        }
        t0 = t1;
        v0 = v1;
    }
    unix
}

/// distancia geocentrica (km): Meeus tabela 47.A, 60 termos cos de Sigma-r
/// (conferido no exemplo do livro: 1992-04-12 0h TD = 368409.7 km)
fn moon_distance_km(unix: f64) -> f64 {
    const R_TERMS: [(f64, f64, f64, f64, f64); 60] = [
        (0.,0.,1.,0.,-20905355.),(2.,0.,-1.,0.,-3699111.),(2.,0.,0.,0.,-2955968.),(0.,0.,2.,0.,-569925.),
        (0.,1.,0.,0.,48888.),(0.,0.,0.,2.,-3149.),(2.,0.,-2.,0.,246158.),(2.,-1.,-1.,0.,-152138.),
        (2.,0.,1.,0.,-170733.),(2.,-1.,0.,0.,-204586.),(0.,1.,-1.,0.,-129620.),(1.,0.,0.,0.,108743.),
        (0.,1.,1.,0.,104755.),(2.,0.,0.,-2.,10321.),(0.,0.,1.,2.,0.),(0.,0.,1.,-2.,79661.),
        (4.,0.,-1.,0.,-34782.),(0.,0.,3.,0.,-23210.),(4.,0.,-2.,0.,-21636.),(2.,1.,-1.,0.,24208.),
        (2.,1.,0.,0.,30824.),(1.,0.,-1.,0.,-8379.),(1.,1.,0.,0.,-16675.),(2.,-1.,1.,0.,-12831.),
        (2.,0.,2.,0.,-10445.),(4.,0.,0.,0.,-11650.),(2.,0.,-3.,0.,14403.),(0.,1.,-2.,0.,-7003.),
        (2.,0.,-1.,2.,0.),(2.,-1.,-2.,0.,10056.),(1.,0.,1.,0.,6322.),(2.,-2.,0.,0.,-9884.),
        (0.,1.,2.,0.,5751.),(0.,2.,0.,0.,0.),(2.,-2.,-1.,0.,-4950.),(2.,0.,1.,-2.,4130.),
        (2.,0.,0.,2.,0.),(4.,-1.,-1.,0.,-3958.),(0.,0.,2.,2.,0.),(3.,0.,-1.,0.,3258.),
        (2.,1.,1.,0.,2616.),(4.,-1.,-2.,0.,-1897.),(0.,2.,-1.,0.,-2117.),(2.,2.,-1.,0.,2354.),
        (2.,1.,-2.,0.,0.),(2.,-1.,0.,-2.,0.),(4.,0.,1.,0.,-1423.),(0.,0.,4.,0.,-1117.),
        (4.,-1.,0.,0.,-1571.),(1.,0.,-2.,0.,-1739.),(2.,1.,0.,-2.,0.),(0.,0.,2.,-2.,-4421.),
        (1.,1.,1.,0.,0.),(3.,0.,-2.,0.,0.),(4.,0.,-3.,0.,0.),(2.,-1.,2.,0.,0.),
        (0.,2.,1.,0.,1165.),(1.,1.,-1.,0.,0.),(2.,0.,3.,0.,0.),(2.,0.,-1.,-2.,8752.),
    ];
    let t = (unix / 86400.0 + 2440587.5 - 2451545.0) / 36525.0;
    let d = 297.8501921 + 445267.1114034 * t;
    let m = 357.5291092 + 35999.0502909 * t;
    let mp = 134.9633964 + 477198.8675055 * t;
    let f = 93.2720950 + 483202.0175233 * t;
    let e = 1.0 - 0.002516 * t - 0.0000074 * t * t;
    let soma: f64 = R_TERMS.iter().map(|&(a, b, c, g, k)| {
        k * e.powi(b.abs() as i32) * (a * d + b * m + c * mp + g * f).to_radians().cos()
    }).sum();
    385000.56 + soma / 1000.0
}

/// altitude geocentrica da lua em graus (Meeus, termos principais da tabela 47;
/// precisao de poucos minutos de arco, suficiente para o horario do por da lua)
fn moon_altitude(unix: f64, lat: f64, lon: f64) -> f64 {
    const L_TERMS: [(f64, f64, f64, f64, f64); 59] = [
        (0.,0.,1.,0.,6288774.),(2.,0.,-1.,0.,1274027.),(2.,0.,0.,0.,658314.),(0.,0.,2.,0.,213618.),
        (0.,1.,0.,0.,-185116.),(0.,0.,0.,2.,-114332.),(2.,0.,-2.,0.,58793.),(2.,-1.,-1.,0.,57066.),
        (2.,0.,1.,0.,53322.),(2.,-1.,0.,0.,45758.),(0.,1.,-1.,0.,-40923.),(1.,0.,0.,0.,-34720.),
        (0.,1.,1.,0.,-30383.),(2.,0.,0.,-2.,15327.),(0.,0.,1.,2.,-12528.),(0.,0.,1.,-2.,10980.),
        (4.,0.,-1.,0.,10675.),(0.,0.,3.,0.,10034.),(4.,0.,-2.,0.,8548.),(2.,1.,-1.,0.,-7888.),
        (2.,1.,0.,0.,-6766.),(1.,0.,-1.,0.,-5163.),(1.,1.,0.,0.,4987.),(2.,-1.,1.,0.,4036.),
        (2.,0.,2.,0.,3994.),(4.,0.,0.,0.,3861.),(2.,0.,-3.,0.,3665.),(0.,1.,-2.,0.,-2689.),
        (2.,0.,-1.,2.,-2602.),(2.,-1.,-2.,0.,2390.),(1.,0.,1.,0.,-2348.),(2.,-2.,0.,0.,2236.),
        (0.,1.,2.,0.,-2120.),(0.,2.,0.,0.,-2069.),(2.,-2.,-1.,0.,2048.),(2.,0.,1.,-2.,-1773.),
        (2.,0.,0.,2.,-1595.),(4.,-1.,-1.,0.,1215.),(0.,0.,2.,2.,-1110.),(3.,0.,-1.,0.,-892.),
        (2.,1.,1.,0.,-810.),(4.,-1.,-2.,0.,759.),(0.,2.,-1.,0.,-713.),(2.,2.,-1.,0.,-700.),
        (2.,1.,-2.,0.,691.),(2.,-1.,0.,-2.,596.),(4.,0.,1.,0.,549.),(0.,0.,4.,0.,537.),
        (4.,-1.,0.,0.,520.),(1.,0.,-2.,0.,-487.),(2.,1.,0.,-2.,-399.),(0.,0.,2.,-2.,-381.),
        (1.,1.,1.,0.,351.),(3.,-2.,-1.,0.,-340.),(4.,0.,-3.,0.,330.),(2.,-1.,2.,0.,327.),
        (0.,2.,1.,0.,-323.),(1.,1.,-1.,0.,299.),(2.,0.,3.,0.,294.),
    ];
    const B_TERMS: [(f64, f64, f64, f64, f64); 58] = [
        (0.,0.,0.,1.,5128122.),(0.,0.,1.,1.,280602.),(0.,0.,1.,-1.,277693.),(2.,0.,0.,-1.,173237.),
        (2.,0.,-1.,1.,55413.),(2.,0.,-1.,-1.,46271.),(2.,0.,0.,1.,32573.),(0.,0.,2.,1.,17198.),
        (2.,0.,1.,-1.,9266.),(0.,0.,2.,-1.,8822.),(2.,-1.,0.,-1.,8216.),(2.,0.,-2.,-1.,4324.),
        (2.,0.,-2.,1.,4200.),(2.,1.,-1.,-1.,-3359.),(2.,-1.,-1.,1.,2463.),(2.,-1.,0.,1.,2211.),
        (2.,-1.,-1.,-1.,2065.),(0.,1.,-1.,-1.,-1870.),(4.,0.,-1.,-1.,1828.),(0.,1.,0.,1.,-1794.),
        (0.,0.,0.,3.,-1749.),(0.,1.,-1.,1.,-1491.),(1.,0.,0.,1.,-1410.),(0.,1.,1.,1.,-1344.),
        (0.,1.,1.,-1.,-1335.),(1.,0.,0.,-1.,1107.),(4.,0.,0.,-1.,1021.),(0.,0.,3.,-1.,833.),
        (4.,0.,-1.,1.,777.),(4.,0.,1.,-1.,671.),(2.,0.,-3.,1.,-607.),(2.,0.,2.,1.,596.),
        (2.,-1.,1.,-1.,491.),(2.,0.,1.,1.,-451.),(0.,0.,3.,1.,439.),(2.,0.,2.,-1.,422.),
        (2.,0.,-3.,-1.,421.),(2.,1.,-1.,1.,-366.),(2.,1.,0.,-1.,-351.),(4.,0.,0.,1.,331.),
        (2.,-1.,1.,1.,315.),(2.,-2.,0.,-1.,302.),(0.,0.,1.,3.,-283.),(2.,1.,1.,-1.,-229.),
        (1.,1.,0.,-1.,223.),(1.,1.,0.,1.,223.),(0.,1.,-2.,-1.,-220.),(2.,1.,-1.,1.,-220.),
        (1.,0.,1.,1.,-185.),(2.,-1.,-2.,-1.,181.),(0.,1.,2.,1.,-177.),(4.,0.,-2.,-1.,176.),
        (4.,-1.,-1.,-1.,166.),(1.,0.,1.,-1.,-164.),(4.,0.,1.,1.,132.),(1.,0.,-1.,-1.,-119.),
        (4.,-1.,0.,-1.,115.),(2.,-2.,0.,1.,107.),
    ];
    let jd = unix / 86400.0 + 2440587.5;
    let t = (jd - 2451545.0) / 36525.0;
    let lp = 218.3164477 + 481267.88123421 * t;
    let d = 297.8501921 + 445267.1114034 * t;
    let m = 357.5291092 + 35999.0502909 * t;
    let mp = 134.9633964 + 477198.8675055 * t;
    let f = 93.2720950 + 483202.0175233 * t;
    let soma = |terms: &[(f64, f64, f64, f64, f64)]| -> f64 {
        terms.iter().map(|&(a, b, c, e, k)| k * (a * d + b * m + c * mp + e * f).to_radians().sin()).sum::<f64>() / 1e6
    };
    let lam = (lp + soma(&L_TERMS)).to_radians();
    let beta = soma(&B_TERMS).to_radians();
    let eps = (23.4392911 - 0.0130042 * t).to_radians();
    let ra = (lam.sin() * eps.cos() - beta.tan() * eps.sin()).atan2(lam.cos());
    let dec = (beta.sin() * eps.cos() + beta.cos() * eps.sin() * lam.sin()).asin();
    let gmst = 280.46061837 + 360.98564736629 * (jd - 2451545.0);
    let ha = (gmst + lon).to_radians() - ra;
    let lat_r = lat.to_radians();
    (lat_r.sin() * dec.sin() + lat_r.cos() * dec.cos() * ha.cos()).asin().to_degrees()
}

/// por da lua do dia local (como no app: pode ja ter passado); sem por no dia,
/// o proximo, marcado para o rotulo virar "proximo por da lua"
fn moonset(now: f64, off: i64, lat: f64, lon: f64) -> Option<(f64, bool)> {
    const H0: f64 = 0.125; // limbo superior + refracao (Meeus)
    let dia0 = (((now as i64 + off).div_euclid(86400)) * 86400 - off) as f64;
    for (base, proximo) in [(dia0, false), (dia0 + 86400.0, true)] {
        let mut t0 = base;
        let mut v0 = moon_altitude(t0, lat, lon) - H0;
        let mut t = base + 600.0;
        while t <= base + 86400.0 {
            let v = moon_altitude(t, lat, lon) - H0;
            if v0 > 0.0 && v <= 0.0 {
                let (mut lo, mut hi) = (t0, t);
                for _ in 0..40 {
                    let mid = (lo + hi) / 2.0;
                    if moon_altitude(mid, lat, lon) - H0 > 0.0 { lo = mid; } else { hi = mid; }
                }
                return Some(((lo + hi) / 2.0, proximo));
            }
            t0 = t;
            v0 = v;
            t += 600.0;
        }
    }
    None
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
            cf!(tr("Vai continuar %s o dia todo."), cond_text_dia(w.code, w.day))
        }
    } else {
        let start = w.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
        let chuva = w.hours.iter().skip(start).take(24).find(|h| h.prob >= 40.0 || h.precip > 0.15 || h.code >= 51).map(|h| h.t);
        if chuva_agora && chuva.is_some_and(|t| t <= now + 3600.0) {
            tr("Chuva agora. Deve diminuir nas próximas horas.")
        } else if let Some(t) = chuva {
            cf!(tr("Chuva prevista por volta das %s."), hm_of(t, w.off))
        } else {
            cf!(tr("Vai continuar %s o dia todo."), cond_text_dia(w.code, w.day))
        }
    };
    if is_ja_ui() {
        format!("{} {}", base, cf!(tr("Velocidade máxima do vento de %d m/s."), (w.gust / 3.6).round() as i32))
    } else {
        format!("{} {}", base, cf!(tr("Velocidade máxima do vento de %d km/h."), w.gust.round() as i32))
    }
}

/// chuva acumulada nas ultimas 24 h (o pedido traz past_hours=24)
fn chuva_24h(w: &Wx, now: f64) -> f32 {
    w.hours.iter().filter(|h| h.t >= now - 86400.0 && h.t <= now).map(|h| h.precip).sum()
}

/// proximas n amostras de 15 min (a partir de agora)
#[allow(dead_code)]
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
    if is_seq() {
        // Sequoia measured (umimi): flat list rows on slate ground (77,90,99), selected
        // light-grey fill (143,150,157) inset, no sky photo card, no blue stroke
        if i as i32 == a().sel {
            fill(rf(r.left - 1.0, r.top + 2.0, r.right + 1.0, r.bottom - 2.0), if dark { rgb(143, 150, 157, 1.0) } else { rgb(210, 214, 220, 1.0) }, 6.0);
        }
        fill(rf(r.left, r.bottom - 0.5, r.right, r.bottom), w_(0.14), 0.0);
        let sel = i as i32 == a().sel;
        let (tc2, td2) = if sel && dark { (rgb(255, 255, 255, 1.0), rgb(255, 255, 255, 0.85)) } else { (text_c, gray) };
        let title = if i == 0 { tr("Meu Local") } else { p.name.clone() };
        text(&title, tf("side"), rf(r.left + 4.0, r.top + 5.0, r.right - 92.0, r.top + 23.0), tc2);
        let sub = if i == 0 { p.name.clone() } else if p.wx.ok { hm_of(now_unix(), p.wx.off) } else { String::new() };
        if !sub.is_empty() {
            text(&sub, tf("sidesub"), rf(r.left + 4.0, r.top + 21.0, r.right - 92.0, r.top + 37.0), td2);
        }
        if p.wx.ok {
            text(&graus_u(p.wx.temp), tf("sidetemp2"), rf(r.right - 96.0, r.top + 4.0, r.right - 4.0, r.top + 42.0), tc2);
            text(&cond_text_dia(p.wx.code, p.wx.day), tf("sidecond"), rf(r.left + 4.0, r.bottom - 20.0, r.right - 118.0, r.bottom - 4.0), td2);
            if let Some(d0) = p.wx.days.first() {
                let hl = cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32);
                text(&hl, tf("sidehl"), rf(r.right - 112.0, r.bottom - 20.0, r.right - 4.0, r.bottom - 4.0), td2);
            }
        }
        hit(1, i as i32, r);
        return;
    }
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
        if is_gg() {
            // GG-024: List(selection:) system default, no dedicated selection bg/stroke
            fill(r, w_(if dark { 0.16 } else { 0.10 }), rad);
        } else {
            stroke_rect(rf(r.left + 1.0, r.top + 1.0, r.right - 1.0, r.bottom - 1.0), accent(), rad - 1.0, 2.0);
        }
    }
    let tc = if p.wx.ok { white } else { text_c };
    let td = if p.wx.ok { dim } else { gray };
    let title = if i == 0 { tr("Meu Local") } else { p.name.clone() };
    let azul = pop_azul();
    text(&title, tf("side"), rf(r.left + 12.0, r.top + 9.0, r.right - 92.0, r.top + 27.0), tc);
    let sub = if i == 0 {
        p.name.clone()
    } else if p.wx.ok {
        hm_of(now_unix(), p.wx.off)
    } else {
        String::new()
    };
    if !sub.is_empty() {
        text(&sub, tf("sidesub"), rf(r.left + 12.0, r.top + 27.0, r.right - 92.0, r.top + 43.0), td);
    }
    if p.wx.ok {
        let temp = if azul { graus_u(p.wx.temp) } else { graus(p.wx.temp) };
        text(&temp, tf("sidetemp2"), rf(r.right - 96.0, r.top + 6.0, r.right - 12.0, r.top + 44.0), white);
        text(&cond_text_dia(p.wx.code, p.wx.day), tf("sidecond"), rf(r.left + 12.0, r.bottom - 24.0, r.right - 118.0, r.bottom - 7.0), dim);
        if let Some(d0) = p.wx.days.first() {
            if azul {
                // Tahoe: rotulo empilhado + numero grande (sem dois-pontos), encostado a direita
                hilo_stacked(r.right - 12.0, r.bottom - 38.0, d0.hi, d0.lo, "sidehilonum", "sidehilolab", white, true);
            } else {
                let hl = cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32);
                text(&hl, tf("sidehl"), rf(r.right - 112.0, r.bottom - 24.0, r.right - 12.0, r.bottom - 7.0), dim);
            }
        }
    }
    hit(1, i as i32, r);
}

// ---------------------------------------------------------------- cabeçalho, faixa por hora

/// Titulos dos tiles: em ingles a fonte pt e maiuscula; o guia usa Title Case ("Air Quality",
/// "UV Index", "10 Day Forecast", "Sunrise and Sunset"...). Em GG+jp o diario vira "1日ごとの天気予報".
fn heading(key: &str) -> String {
    if comum::idioma::en() {
        return match key {
            "PREVISÃO PARA 10 DIAS" => "10 Day Forecast",
            "QUALIDADE DO AR" => "Air Quality",
            "ÍNDICE UV" => "UV Index",
            "NASCER E PÔR DO SOL" => "Sunrise and Sunset",
            "VENTO" => "Wind",
            "PRECIPITAÇÃO" => "Precipitation",
            "SENSAÇÃO" => "Feels Like",
            "UMIDADE" => "Humidity",
            "LUA" => "Moon",
            "PRESSÃO" => "Pressure",
            "VISIBILIDADE" => "Visibility",
            "MAPA" => "Precipitation",
            "ALERTA" => "Severe Weather",
            "MEDIAS" => "Averages",
            "HORARIO" => "Hourly Forecast",
            _ => return tr(key),
        }
        .to_string();
    }
    if key == "HORARIO" {
        return if is_ja_ui() { "1時間ごとの天気予報".to_string() } else { tr("Previsão por hora") };
    }
    if key == "MEDIAS" {
        return if is_ja_ui() { "平均".to_string() } else { tr(key) };
    }
    if key == "ALERTA" {
        // Severe Weather: Ventura 重大な気象 / Sequoia以降 警戒レベルの気象
        return if is_ja_ui() {
            if is_leopard() { "重大な気象".to_string() } else { "警戒レベルの気象".to_string() }
        } else {
            tr(key)
        };
    }
    if key == "PRECIPITAÇÃO" && is_ja_ui() {
        // Precipitation: Ventura 降水量 / Sequoia以降 降水
        return if is_leopard() { "降水量".to_string() } else { "降水".to_string() };
    }
    if key == "MAPA" {
        // map_component_title_precipitation: Ventura 降水量 / Sequoia以降 降水 (en Precipitation)
        return if is_ja_ui() {
            if is_leopard() { "降水量".to_string() } else { "降水".to_string() }
        } else {
            tr("PRECIPITAÇÃO")
        };
    }
    // 10 Day Forecast is 10日間天気予報 in every generation; the Golden Gate
    // change 日別天気予報 -> 1日ごとの天気予報 is the separate Daily Forecast key
    tr(key)
}

fn header(l: f32, larg: f32, pl: &Place, sel: i32) {
    let wcol = rgb(255, 255, 255, 1.0);
    let meu = sel == 0;
    let wy = &pl.wx;
    if pop_azul() || is_seq() {
        // Tahoe/Sequoia medido: cidade (glifo 78-100) -> temperatura com unidade (110-153) ->
        // maxima/minima empilhadas com numero grande (168-198) -> condicao (202-214)
        if meu {
            text(&tr("Meu Local"), tf("labelg"), rf(l, 50.0, l + larg, 68.0), w_(0.82));
        }
        text(&pl.name, tf("cityg"), rf(l, 70.0, l + larg, 102.0), wcol);
        text(&format!(" {}", graus_u(wy.temp)), tf("tempg"), rf(l, 100.0, l + larg, 162.0), wcol);
        if let Some(d0) = wy.days.first() {
            hilo_stacked(l + larg * 0.5, 162.0, d0.hi, d0.lo, "hilonum", "hilolab", wcol, false);
        }
        text(&cond_text_dia(wy.code, wy.day), tf("condg"), rf(l, 200.0, l + larg, 220.0), wcol);
        return;
    }
    // Ventura medido: nome y77-97, temperatura y106-148, condicao y160-170, max/min y184-195,
    // tile horario em y=252. As caixas de texto tem ~4-11 px de folga de linha acima do glifo.
    if meu {
        text(&tr("Meu Local").to_uppercase(), tf("labelg"), rf(l, 48.0, l + larg, 64.0), w_(0.82));
    }
    let cy = if meu { 64.0 } else { 72.0 };
    text(&pl.name, tf("cityg"), rf(l, cy, l + larg, cy + 30.0), wcol);
    text(&format!(" {}", graus(wy.temp)), tf("tempg"), rf(l, 96.0, l + larg, 168.0), wcol);
    text(&cond_text_dia(wy.code, wy.day), tf("condg"), rf(l, 154.0, l + larg, 174.0), wcol);
    if let Some(d0) = wy.days.first() {
        text(
            &cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32),
            tf("condg"),
            rf(l, 178.0, l + larg, 198.0),
            wcol,
        );
    }
}

fn hourly_card(hc: RectF, wy: &Wx, now: f64) {
    glass_card(hc);
    let azul = pop_azul();
    let compacto = hc.bottom - hc.top < 120.0; // coluna do meio com o mapa pinned (Ventura: 82 px, sem resumo)
    if compacto {
        // sem titulo/resumo: rotulo, icone e temperatura compactos
    } else if azul {
        // Tahoe: titulo "1時間ごとの天気予報"; o resumo nao vai dentro do tile horario
        // (fica no tile de precipitacao/alerta, como no app real)
        card_title(hc, "clock", &heading("HORARIO"));
    } else {
        let hx = hc.left + 20.0;
        text(&resumo(wy, now), tf("summary"), rf(hx, hc.top + 8.0, hc.right - 20.0, hc.top + 28.0), w_(0.96));
        fill(rf(hx, hc.top + 36.0, hc.right - 20.0, hc.top + 36.6), w_(0.20), 0.0);
    }
    // faixas verticais medidas: Tahoe rotulo glifo +38..49, icone centro +80, % +97..107, temp +114..125
    // Sequoia measured (umimi, tile h144): label glyph +35, icon centre +77, temp glyph +127..133
    let (y_lab, y_ic, y_temp) = if compacto { (6.0, 40.0, 58.0) } else if azul { (34.0, 80.0, 110.0) } else if is_seq() { (38.0, 77.0, 122.0) } else { (43.0, 79.0, 96.0) };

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
    push_clip(rf(view_l, hc.top + if compacto { 2.0 } else { 30.0 }, view_r, hc.bottom - 3.0));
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
            text(&label, tf("hourt"), rf(x, hc.top + y_lab, x + cw, hc.top + y_lab + 18.0), w_(0.96));
            unsafe {
                weather_glyph(h.code, h.day, ccx, hc.top + y_ic, 26.0);
            }
            if (azul || is_seq()) && h.prob >= 10.0 {
                text(&format!("{}%", h.prob.round() as i32), tf("tiny"), rf(x, hc.top + 94.0, x + cw, hc.top + 108.0), rgb(69, 210, 255, 1.0));
            }
            text(&graus(h.temp), tf("hourv"), rf(x, hc.top + y_temp, x + cw, hc.top + y_temp + 20.0), rgb(255, 255, 255, 1.0));
        } else {
            text(&hm_of(*t, wy.off), tf("hourt"), rf(x, hc.top + y_lab, x + cw, hc.top + y_lab + 18.0), w_(0.96));
            unsafe {
                if *marker == 2 {
                    sunrise_glyph(ccx, hc.top + y_ic, 26.0);
                } else {
                    sunset_glyph(ccx, hc.top + y_ic, 26.0);
                }
            }
            let lab = if *marker == 2 { tr("Nascer do sol") } else { tr("Pôr do sol") };
            text(&lab, tf("hourp"), rf(x - 8.0, hc.top + y_temp + 1.0, x + cw + 8.0, hc.top + y_temp + 20.0), w_(0.86));
        }
    }
    pop_clip();
    hit(31, 0, hc); // clique no cartao horario abre o detalhe de temperatura
}

// ---------------------------------------------------------------- cartões

fn card_diario(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "cal", &heading("PREVISÃO PARA 10 DIAS"));
    if wy.days.is_empty() {
        return;
    }
    let n = wy.days.len().min(10);
    let lo = wy.days.iter().map(|d| d.lo).fold(999.0f32, f32::min);
    let hi = wy.days.iter().map(|d| d.hi).fold(-999.0f32, f32::max);
    let span = (hi - lo).max(1.0);
    let icon_cx = r.left + 80.0;
    let lo_x1 = icon_cx + 42.0;
    let bx0 = lo_x1 + 8.0;
    let hi_x0 = r.right - 54.0;
    // trilho medido: largura 100-110, altura 4 (antes 114x5)
    let bx1 = (bx0 + 100.0).min(hi_x0 - 8.0).max(bx0 + 12.0);
    let top0 = r.top + 32.0;
    let rh = ((r.bottom - top0 - 4.0) / n as f32).max(26.0);
    for (k, d) in wy.days.iter().take(10).enumerate() {
        let yy = top0 + k as f32 * rh;
        let row = rf(r.left + 4.0, yy, r.right - 4.0, yy + rh);
        if k > 0 {
            fill(rf(r.left + 10.0, yy, r.right - 10.0, yy + 0.5), w_(0.16), 0.0);
        }
        let cy = yy + rh * 0.5;
        let nome = if k == 0 { tr("Hoje") } else { weekday_short(wday_of(d.t + 12.0 * 3600.0, wy.off)) };
        text(&nome, tf("dayname"), rf(r.left + 10.0, cy - 14.0, icon_cx - 14.0, cy + 14.0), rgb(255, 255, 255, 1.0));
        unsafe {
            weather_glyph(d.code, true, icon_cx, cy - 2.0, 21.0);
        }
        if d.prob >= 10.0 {
            text(&format!("{}%", d.prob.round() as i32), tf("tiny"), rf(icon_cx - 18.0, cy + 8.0, icon_cx + 18.0, cy + 22.0), rgb(69, 210, 255, 1.0));
        }
        text(&graus(d.lo), tf("rowlo"), rf(lo_x1 - 42.0, cy - 14.0, lo_x1, cy + 14.0), w_(0.66));
        let a_ = bx0 + (d.lo - lo) / span * (bx1 - bx0);
        let b_ = bx0 + (d.hi - lo) / span * (bx1 - bx0);
        let e = (a_ + 5.0).max(b_);
        let bh = if is_gg() { 3.0 } else { 2.0 }; // GG barHeight 6, Sequoia/Tahoe 4
        fill(rf(bx0, cy - bh, bx1, cy + bh), rgb(0, 0, 0, 0.16), bh);
        grad_fill(rf(a_, cy - bh, e, cy + bh), temp_color(d.lo), temp_color(d.hi), pt(a_, cy), pt(e, cy), bh);
        if k == 0 && wy.temp >= lo && wy.temp <= hi {
            let px = bx0 + (wy.temp - lo) / span * (bx1 - bx0);
            circle(pt(px, cy), 4.0, rgb(0, 0, 0, 0.28), true, 0.0);
            circle(pt(px, cy), 2.0, rgb(255, 255, 255, 0.98), true, 0.0);
        }
        text(&graus(d.hi), tf("rowhi"), rf(hi_x0, cy - 14.0, r.right - 10.0, cy + 14.0), rgb(255, 255, 255, 1.0));
        hit(5, k as i32, row);
    }
    let _ = now;
}

#[allow(dead_code)]
/// Golden Gate: cartao "Condições" (substitui a faixa por hora nesse tema)
fn card_condicoes(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "clock", &tr("Condições"));
    let uni = if unidade_f() { "°F" } else { "°C" };
    let sub = if is_ja_ui() {
        format!("気温（{uni}）")
    } else if comum::idioma::en() {
        format!("Temperature ({uni})")
    } else {
        format!("Temperatura ({uni})")
    };
    text(&sub, tf("metric"), rf(r.left + 30.0, r.top + 24.0, r.right - 150.0, r.top + 40.0), w_(0.68));
    // GG segmented control: preferred 42pt/segment x3, height 36 (GG-044), icons only
    // (labelsHidden), Conditions/Precipitation/Wind (GG-043); selected = first
    let px = r.right - 138.0;
    fill(rf(px, r.top + 6.0, px + 126.0, r.top + 42.0), w_(0.16), 18.0);
    fill(rf(px + 3.0, r.top + 9.0, px + 45.0, r.top + 39.0), w_(0.24), 15.0);
    unsafe {
        weather_glyph(wy.code, wy.day, px + 24.0, r.top + 24.0, 20.0);
        weather_glyph(61, true, px + 66.0, r.top + 24.0, 20.0);
        hdr_icon("wind", px + 108.0, r.top + 24.0, w_(0.85));
    }
    // hora atual e proximas 5 horas
    let start = wy.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
    let n = 6usize;
    let x0 = r.left + 10.0;
    let x1 = r.right - 10.0;
    let cw = (x1 - x0) / n as f32;
    for k in 0..n {
        let cx = x0 + cw * (k as f32 + 0.5);
        if let Some(h) = wy.hours.get(start + k) {
            let lab = if k == 0 { tr("Agora") } else { hour_of(h.t, wy.off) };
            text(&lab, tf("metric_sb"), rf(cx - cw * 0.5, r.top + 46.0, cx + cw * 0.5, r.top + 62.0), w_(0.94));
            unsafe {
                weather_glyph(h.code, h.day, cx, r.top + 78.0, 24.0);
            }
            text(&graus(h.temp), tf("hourv"), rf(cx - cw * 0.5, r.top + 96.0, cx + cw * 0.5, r.top + 118.0), rgb(255, 255, 255, 1.0));
        }
    }
    hit(31, 0, r);
}

/// Golden Gate: cartao da lua 1x1 (fase atual e iluminacao)
fn card_lua_gg(r: RectF, now: f64) {
    glass_card(r);
    let p = moon_phase(now);
    let nome = moon_name(p);
    let titulo = if is_ja_ui() { nome.clone() } else { nome.to_uppercase() };
card_title(r, "moon", &titulo);
    let cx = (r.left + r.right) * 0.5;
    let cy = r.top + 34.0 + ((r.bottom - r.top - 62.0) * 0.5).max(18.0);
    let rr = ((r.bottom - r.top - 66.0) * 0.5).clamp(18.0, 40.0).min((r.right - r.left) * 0.5 - 16.0);
    unsafe {
        moon_phase_glyph(cx, cy, rr, p);
    }
    let illum = moon_illum(now);
    text(&cf!(tr("Iluminada: %d%%"), (illum * 100.0).round() as i32), tf("tiny"), rf(r.left + 8.0, r.bottom - 24.0, r.right - 8.0, r.bottom - 8.0), w_(0.78));
    hit(38, 0, r);
}

#[allow(unused_unsafe, dead_code)]
fn card_temperatura(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "temp", &tr("Temperatura"));
    let _ = now;
    text(&graus(wy.temp), tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 62.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    unsafe {
        weather_glyph(wy.code, wy.day, r.right - 34.0, r.top + 46.0, 44.0);
    }
    if let Some(d0) = wy.days.first() {
        let hl = cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32);
        text(&hl, tf("metric"), rf(r.left + 10.0, r.top + 56.0, r.right - 10.0, r.top + 74.0), w_(0.78));
    }
    let vals = temp_vals(wy, 0);
    let dense = catmull_dense(&vals);
    let lo = vals.iter().cloned().fold(f32::INFINITY, f32::min);
    let hi = vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(1.0);
    let (x0, x1) = (r.left + 10.0, r.right - 10.0);
    let (y0, y1) = (r.top + 84.0, r.bottom - 10.0);
    let pts: Vec<Ponto> = dense
        .iter()
        .map(|&(h, v)| pt(x0 + (h / 24.0) * (x1 - x0), y1 - ((v - lo) / span) * (y1 - y0 - 4.0) - 2.0))
        .collect();
    if pts.len() > 2 {
        let mut poly = pts.clone();
        poly.push(pt(pts[pts.len() - 1].x, y1 + 2.0));
        poly.push(pt(pts[0].x, y1 + 2.0));
        unsafe {
            fill_poly(&poly, rgb(110, 200, 235, 0.13));
            polyline(&pts, rgb(118, 206, 238, 0.95), 2.0, false);
        }
    }
    hit(31, 0, r);
}

fn card_ar(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "air", &heading("QUALIDADE DO AR"));
    let white = rgb(255, 255, 255, 1.0);
    if !wy.aqi_ok {
        text("—", tf("aqival"), rf(r.left + 10.0, r.top + 30.0, r.right - 10.0, r.top + 52.0), white);
        text(&tr("Sem dados de qualidade do ar agora."), tf("aqidesc"), rf(r.left + 10.0, r.top + 74.0, r.right - 10.0, r.bottom - 8.0), w_(0.85));
        hit(32, 0, r);
        return;
    }
    let v = wy.aqi;
    // medido (Ventura): "58 - 中程度" numa linha; barra 284x4; ponto branco 3 px em AQI/500
    text(&format!("{} - {}", v.round() as i32, aqi_cat(v)), tf("aqival"), rf(r.left + 10.0, r.top + 34.0, r.right - 10.0, r.top + 56.0), white);
    let bar = rf(r.left + 10.0, r.top + 64.0, r.right - 10.0, r.top + 68.0);
    grad_bar(
        bar,
        2.0,
        &[
            (0.0, rgb(0x73, 0xD4, 0x6B, 1.0)),
            (0.2, rgb(0xF4, 0xE2, 0x38, 1.0)),
            (0.4, rgb(0xD9, 0x60, 0x29, 1.0)),
            (0.6, rgb(0xA8, 0x2D, 0xA3, 1.0)),
            (0.8, rgb(0x7A, 0x24, 0xA7, 1.0)),
            (1.0, rgb(0x63, 0x20, 0x27, 1.0)),
        ],
    );
    let px = bar.left + (bar.right - bar.left) * (v / 500.0).clamp(0.0, 1.0);
    circle(pt(px, (bar.top + bar.bottom) / 2.0), 1.7, white, true, 0.0);
    let mut desc = aqi_desc(v);
    if wy.pm25 > 0.0 {
        desc.push_str(&format!("\nPM2.5: {:.1} µg/m³", wy.pm25));
    }
    text(&desc, tf("aqidesc"), rf(r.left + 10.0, r.top + 74.0, r.right - 10.0, r.bottom - 4.0), w_(0.9));
    hit(32, 0, r);
}

fn vel_parts(kmh: f32) -> (String, String) {
    // unidade do vento nos Ajustes (ventoUnidade: ms|kmh|mph); sem ajuste, ja=m/s e resto=km/h
    // relido no maximo a cada 2 s: trocar a unidade nos Ajustes vale sem reiniciar o app
    static U: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);
    let u = {
        let mut g = U.lock().unwrap();
        if g.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 2) {
            *g = Some((std::time::Instant::now(), ajustes::ler_padrao().get("ventoUnidade").cloned().unwrap_or_default()));
        }
        g.as_ref().unwrap().1.clone()
    };
    match u.as_str() {
        "ms" => (format!("{}", (kmh / 3.6).round() as i32), "m/s".to_string()),
        "mph" => (format!("{}", (kmh * 0.621371).round() as i32), "mph".to_string()),
        "kmh" => (format!("{}", kmh.round() as i32), "km/h".to_string()),
        _ if is_ja_ui() => (format!("{}", (kmh / 3.6).round() as i32), "m/s".to_string()),
        _ => (format!("{}", kmh.round() as i32), "km/h".to_string()),
    }
}

fn card_vento(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "wind", &heading("VENTO"));
    let s = ((r.right - r.left).min(r.bottom - r.top) / 144.0).max(0.5);
    let cx = (r.left + r.right) * 0.5;
    let cy = r.top + 72.0 * s;
    let rad = 41.1 * s;
    let c = pt(cx, cy);
    // anel de marcas fino e denso (60 posicoes de 6 graus; vao de +-9.5 graus nos pontos cardeais)
    let mut graus: Vec<(Ponto, Ponto)> = Vec::new();
    for k in 0..60 {
        let deg = k as f32 * 6.0;
        let d_card = (deg % 90.0).min(90.0 - (deg % 90.0));
        if d_card < 9.5 {
            continue;
        }
        let an = deg.to_radians();
        let (s_, co) = (an.sin(), an.cos());
        let r0 = rad - 7.8 * s;
        graus.push((pt(c.x + s_ * r0, c.y - co * r0), pt(c.x + s_ * rad, c.y - co * rad)));
    }
    unsafe { ic_stroke_segs(&graus, w_(0.24), 1.3 * s); }
    // ponteiro: ponto cheio na origem do vento e seta no sentido em que sopra
    let an = (wy.dir + 180.0).to_radians();
    let (vx, vy) = (an.sin(), -an.cos());
    let r_in = rad * 0.55;
    let tail = pt(c.x - vx * rad * 0.92, c.y - vy * rad * 0.92);
    let tip = pt(c.x + vx * rad * 0.998, c.y + vy * rad * 0.998);
    let head_len = 11.0 * s;
    let head_hw = 5.2 * s;
    let base = pt(tip.x - vx * head_len, tip.y - vy * head_len);
    let notch = pt(tip.x - vx * head_len * 0.64, tip.y - vy * head_len * 0.64);
    let perp = pt(-vy, vx);
    let tri = [
        tip,
        pt(base.x + perp.x * head_hw, base.y + perp.y * head_hw),
        notch,
        pt(base.x - perp.x * head_hw, base.y - perp.y * head_hw),
    ];
    unsafe {
        fill_poly(&tri, rgb(255, 255, 255, 0.97));
    }
    let haste = [
        (
            pt(tail.x + vx * 3.4 * s, tail.y + vy * 3.4 * s),
            pt(c.x - vx * (r_in + 1.0 * s), c.y - vy * (r_in + 1.0 * s)),
        ),
        (
            pt(c.x + vx * (r_in + 1.0 * s), c.y + vy * (r_in + 1.0 * s)),
            pt(notch.x + vx * 1.5 * s, notch.y + vy * 1.5 * s),
        ),
    ];
    unsafe { ic_stroke_segs(&haste, rgb(255, 255, 255, 0.97), 2.3 * s); }
    circle(tail, 4.0 * s, rgb(255, 255, 255, 0.97), true, 0.0);
    // disco central bem sutil: esconde o eixo atras dos valores
    circle(c, r_in, col(0.02, 0.08, 0.18, 0.07), true, 0.0);
    circle(c, r_in, w_(0.03), false, 0.8 * s);
    // direcoes cardeais sobre o anel de marcas
    let lr = rad * 0.91;
    for k in 0..4 {
        let an = k as f32 * PIF / 2.0;
        let (s_, co) = (an.sin(), an.cos());
        let lp = pt(c.x + s_ * lr, c.y - co * lr);
        let ls = idioma::compass(k);
        text(&ls, tf("cmpdir"), rf(lp.x - 20.0 * s, lp.y - 7.0 * s, lp.x + 20.0 * s, lp.y + 8.0 * s), rgb(255, 255, 255, 0.78));
    }
    // valores centrais
    let (val, uni) = vel_parts(wy.wind);
    text(&val, tf("cmpval"), rf(cx - 42.0 * s, cy - 19.6 * s, cx + 42.0 * s, cy + 4.4 * s), rgb(255, 255, 255, 1.0));
    text(&uni, tf("cmpunit"), rf(cx - 42.0 * s, cy + 0.4 * s, cx + 42.0 * s, cy + 15.4 * s), rgb(255, 255, 255, 0.90));
    // rajada na base, como no app do iPhone
    let (gv, gu) = vel_parts(wy.gust);
    text(&format!("{}: {} {}", tr("Rajadas"), gv, gu), tf("gustlbl"), rf(r.left + 13.0 * s, r.top + 119.0 * s, r.right - 8.0 * s, r.top + 135.0 * s), rgb(255, 255, 255, 0.92));
    hit(34, 0, r);
}

fn card_uv(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "uv", &heading("ÍNDICE UV"));
    let cur = hour_now(wy, now).map(|h| h.uv).unwrap_or(0.0);
    let peak = wy.days.first().map(|d| d.uv).unwrap_or(cur);
    let v = if wy.hours.is_empty() { peak } else { cur };
    text(&format!("{}", v.round() as i32), tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 10.0, r.top + 52.0), rgb(255, 255, 255, 1.0));
    text(&uv_cat(v), tf("sub"), rf(r.left + 10.0, r.top + 50.0, r.right - 10.0, r.top + 68.0), rgb(255, 255, 255, 1.0));
    // medido (Ventura, tile 144): barra 123x4, 4 cores; ponto branco 3 px em UV/10 (UV1 ~ 10%)
    let bar = rf(r.left + 10.0, r.top + 72.0, r.left + 133.0, r.top + 76.0);
    grad_bar(
        bar,
        2.0,
        &[
            (0.0, rgb(0x79, 0xCC, 0x48, 1.0)),
            (0.33, rgb(0xEC, 0xBC, 0x2B, 1.0)),
            (0.66, rgb(0xDB, 0x5E, 0x3F, 1.0)),
            (1.0, rgb(0xA3, 0x59, 0xE4, 1.0)),
        ],
    );
    let px = bar.left + (bar.right - bar.left) * (v / 10.0).clamp(0.0, 1.0);
    circle(pt(px, (bar.top + bar.bottom) / 2.0), 1.7, rgb(255, 255, 255, 1.0), true, 0.0);
    let cur = hour_now(wy, now).map(|h| h.uv).unwrap_or(0.0);
    let pico = wy.days.first().map(|d| d.uv).unwrap_or(cur);
    let ultima = wy.hours.iter().filter(|h| h.t + 1800.0 >= now && h.t <= now + 14.0 * 3600.0 && h.uv >= 3.0).last().map(|h| h.t);
    let desc = if pico < 3.0 {
        tr("Low levels all day.")
    } else if let Some(tfim) = ultima {
        cf!(tr("Use proteção solar até %s."), hm_of(tfim, wy.off))
    } else if cur >= 3.0 {
        tr("Use proteção solar.")
    } else {
        tr("Low for the rest of the day.")
    };
    text(&desc, tf("desc"), rf(r.left + 10.0, r.top + 86.0, r.right - 10.0, r.bottom - 4.0), w_(0.9));
    hit(30, 0, r);
}

/// texto do bloco UV como no app da Apple (WHO: Moderado comeca em 3)
#[allow(dead_code)]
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
    card_title(r, "drop", &heading("PRECIPITAÇÃO"));
    let l = r.left + 10.0;
    let rr = r.right - 10.0;
    let p24 = chuva_24h(wy, now);
    let n24: f32 = wy.hours.iter().filter(|h| h.t >= now && h.t <= now + 86400.0).map(|h| h.precip).sum();
    text(&format!("{} mm", fmt_mm(p24)), tf("bigval"), rf(l, r.top + 18.0, rr, r.top + 48.0), rgb(255, 255, 255, 1.0));
    text(&tr("Últimas 24 horas"), tf("metric_sb"), rf(l, r.top + 46.0, rr, r.top + 60.0), w_(0.86));
    let _ = n24;
    let prox_chuva = (1..wy.days.len()).find(|&k| wy.days[k].precip >= 0.8);
    let msg = match prox_chuva {
        Some(k) => cf!(tr("A próxima chuva será em %s, com %s mm previstos."), day_label(wy, k), fmt_mm(wy.days[k].precip)),
        None => tr("Nenhuma precipitação esperada nos próximos 10 dias."),
    };
    text(&msg, tf("desc"), rf(l, r.top + 66.0, rr, r.bottom - 2.0), w_(0.84));
    hit(33, 0, r);
}

fn card_sensacao(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "feels", &heading("SENSAÇÃO"));
    text(&graus(wy.feels), tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 10.0, r.top + 54.0), rgb(255, 255, 255, 1.0));
    text(&sensacao(wy), tf("desc"), rf(r.left + 10.0, r.top + 78.0, r.right - 10.0, r.bottom - 6.0), w_(0.9));
    hit(35, 0, r);
}

fn card_umidade(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "hum", &heading("UMIDADE"));
    text(&format!("{}%", wy.hum.round() as i32), tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 10.0, r.top + 56.0), rgb(255, 255, 255, 1.0));
    let dew = hour_now(wy, now).map(|h| h.dew).unwrap_or_else(|| wy.temp - (100.0 - wy.hum) / 5.0);
    let desc = cf!(tr("O ponto de orvalho é de %d° agora."), tf_(dew).round() as i32);
    text(&desc, tf("desc"), rf(r.left + 10.0, r.top + 80.0, r.right - 10.0, r.bottom - 6.0), w_(0.88));
    hit(36, 0, r);
}
#[allow(unused_unsafe)]
fn card_sol(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    hit(37, 0, r);
    let Some(d0) = wy.days.first() else {
        card_title(r, "sunrise", &heading("NASCER E PÔR DO SOL"));
        return;
    };
    let s = ((r.right - r.left).min(r.bottom - r.top) / 144.0).max(0.5);
    let l = r.left + 14.0 * s;
    let rr = r.right - 10.0 * s;
    let subindo = if now < d0.rise { true } else if now < d0.set { false } else { wy.days.get(1).is_some() };
    let titulo_sol = if subindo { tr("Nascer do sol") } else { tr("Pôr do sol") };
    card_title(r, if subindo { "sunrise" } else { "sunset" }, &titulo_sol);
    let (grande, rodape_rot, rodape_hora, frac, aceso) = if now < d0.rise {
        (hm_of(d0.rise, wy.off), tr("Pôr do sol: "), hm_of(d0.set, wy.off), 0.0f32, false)
    } else if now < d0.set {
        let dur = (d0.set - d0.rise).max(1.0);
        let f = ((now - d0.rise) / dur).clamp(0.0, 1.0) as f32;
        (hm_of(d0.set, wy.off), tr("Nascer do sol: "), hm_of(d0.rise, wy.off), f, true)
    } else if let Some(d1) = wy.days.get(1) {
        (hm_of(d1.rise, wy.off), tr("Pôr do sol: "), hm_of(d1.set, wy.off), 0.0f32, false)
    } else {
        (hm_of(d0.set, wy.off), tr("Nascer do sol: "), hm_of(d0.rise, wy.off), 1.0f32, false)
    };
    // hora grande (29 px, regular)
    text(&grande, tf("solbig"), rf(l, r.top + 31.4 * s, rr, r.top + 66.0 * s), rgb(255, 255, 255, 1.0));
    // ceu: arco circular claro acima do horizonte (cruzamentos a 27.5% e 72.5% da largura)
    let cx_sol = (r.left + r.right) * 0.5;
    let bx0 = r.left;
    let bx1 = r.right;
    let base = r.top + 87.3 * s;
    let h_half = 31.5 * s;
    let sag = 16.9 * s;
    let r_arc = (h_half * h_half + sag * sag) / (2.0 * sag);
    let cy_arc = base - sag + r_arc;
    let a0 = ((r_arc - sag) / r_arc).acos();
    let n = 40;
    let arco_leve: Vec<Ponto> = (0..=n)
        .map(|k| {
            let a = -a0 + 2.0 * a0 * k as f32 / n as f32;
            pt(cx_sol + r_arc * a.sin(), cy_arc - r_arc * a.cos())
        })
        .collect();
    // partes abaixo do horizonte: mais escuras e mais fundas (26.4 no bordo do cartao)
    let edge_len = (r.right - r.left) * 0.5 - h_half;
    let depth = 26.4 * s;
    let escuro = |lado: f32| -> Vec<Ponto> {
        (0..=24)
            .map(|k| {
                let w = edge_len * k as f32 / 24.0;
                pt(cx_sol + lado * (h_half + w), base + depth * ((PIF * 0.5) * w / edge_len).sin())
            })
            .collect()
    };
    unsafe {
        ic_stroke_poly(&escuro(-1.0), rgb(8, 24, 48, 0.33), 2.4 * s);
        ic_stroke_poly(&escuro(1.0), rgb(8, 24, 48, 0.33), 2.4 * s);
        ic_stroke_poly(&arco_leve, rgb(255, 255, 255, 0.36), 3.0 * s);
    }
    // linha do horizonte
    fill(rf(bx0, base - 0.5 * s, bx1, base + 0.5 * s), rgb(255, 255, 255, 0.36), 0.0);
    // sol: ponto branco com brilho suave sobre o arco
    let a_sol = -a0 + 2.0 * a0 * frac;
    let px = cx_sol + r_arc * a_sol.sin();
    let py = cy_arc - r_arc * a_sol.cos();
    if aceso {
        let sc = pt(px, py - 1.8 * s);
        for (rad_g, al) in [(11.5f32, 0.035f32), (10.0, 0.05), (8.6, 0.07), (7.3, 0.10), (6.0, 0.14), (5.0, 0.20)] {
            circle(sc, rad_g * s, rgb(255, 255, 255, al), true, 0.0);
        }
        circle(sc, 4.3 * s, rgb(255, 255, 255, 1.0), true, 0.0);
    } else {
        let f = if frac >= 0.99 { 1.0 } else { 0.0 };
        let a_ = -a0 + 2.0 * a0 * f;
        let sc = pt(cx_sol + r_arc * a_.sin(), cy_arc - r_arc * a_.cos());
        circle(sc, 3.6 * s, rgb(255, 255, 255, 0.75), false, 1.6 * s);
    }
    // rodape alinhado a esquerda, como no app
    text(&format!("{}{}", rodape_rot, rodape_hora), tf("small"), rf(l, r.bottom - 27.0 * s, rr, r.bottom - 7.0 * s), w_(0.84));
}

/// cartao da lua 2x1 como no app (Ventura/Tahoe): nome da fase no cabecalho,
/// tres linhas rotulo/valor a esquerda (iluminacao, por da lua, proxima lua
/// cheia) e o disco da lua a direita
fn card_lua(r: RectF, wy: &Wx, now: f64, lat: f64, lon: f64) {
    glass_card(r);
    let p = moon_phase(now);
    let nome = moon_name(p);
    let titulo = if is_ja_ui() { nome.clone() } else { nome.to_uppercase() };
card_title(r, "moon", &titulo);
    let h = r.bottom - r.top;
    let rr = (h * 0.31).min(52.0);
    let cx = r.right - rr - 14.0;
    let cy = r.top + h * 0.58;
    unsafe {
        moon_phase_glyph(cx, cy, rr, p);
    }
    let illum = moon_illum(now);
    let dias = (((0.5 - p).rem_euclid(1.0)) * 29.530588853).round() as i32;
    let (por_rot, por_val) = match moonset(now, wy.off, lat, lon) {
        Some((t, false)) => (tr("Pôr da lua"), hm_of(t, wy.off)),
        Some((t, true)) => (tr("Próximo pôr da lua"), hm_of(t, wy.off)),
        None => (tr("Pôr da lua"), "-".to_string()),
    };
    let linhas: [(String, String); 3] = [
        (tr("Iluminação"), format!("{}%", (illum * 100.0).round() as i32)),
        (por_rot, por_val),
        (tr("Próxima lua cheia"), cf!(tr("em %d dias"), dias)),
    ];
    let lx = r.left + 16.0;
    let rx = (cx - rr - 14.0).max(lx + 80.0);
    for (i, (rot, val)) in linhas.iter().enumerate() {
        let y = r.top + 50.0 + i as f32 * 28.0;
        text(rot, tf("metric"), rf(lx, y, rx, y + 18.0), rgb(255, 255, 255, 1.0));
        text(val, tf("metricr"), rf(lx, y, rx, y + 18.0), w_(0.72));
        if i < 2 {
            line(pt(lx, y + 23.0), pt(rx, y + 23.0), rgb(255, 255, 255, 0.14), 0.7);
        }
    }
    hit(38, 0, r);
}

fn card_pressao(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "gauge", &heading("PRESSÃO"));
    let p = wy.pressure;
    let s = ((r.right - r.left).min(r.bottom - r.top) / 144.0).max(0.5);
    let cx = (r.left + r.right) * 0.5;
    let cy = r.top + 84.0 * s;
    let rad = 49.9 * s;
    let c = pt(cx, cy);
    // 950..1075 hPa no arco de -126 a +126 graus (43 marcas a cada 6 graus)
    let frac = ((p - 950.0) / 125.0).clamp(0.0, 1.0);
    let ang = |f: f32| (-126.0 + 252.0 * f).to_radians();
    let a_agulha = ang(frac);
    let mut marcas: Vec<(Ponto, Ponto)> = Vec::new();
    for k in 0..=42 {
        let a = ang(k as f32 / 42.0);
        let (s_, co) = (a.sin(), a.cos());
        let r1 = rad;
        let r0 = rad - 8.9 * s;
        marcas.push((pt(c.x + s_ * r0, c.y - co * r0), pt(c.x + s_ * r1, c.y - co * r1)));
    }
    unsafe { ic_stroke_segs(&marcas, w_(0.26), 1.9 * s); }
    // agulha: de 0.75R a 1.05R (pontinha para fora do anel)
    let (sn, cn) = (a_agulha.sin(), a_agulha.cos());
    let agulha = [(
        pt(c.x + sn * rad * 0.80, c.y - cn * rad * 0.80),
        pt(c.x + sn * rad * 1.035, c.y - cn * rad * 1.035),
    )];
    unsafe { ic_stroke_segs(&agulha, rgb(255, 255, 255, 0.97), 5.0 * s); }
    // tendencia (ultimas 3 h): seta acima do valor; estavel = "=" (como no app do iPhone)
    let tend: i32 = if let Some(h) = wy.hours.iter().rev().find(|h| h.t <= now - 3.0 * 3600.0 + 900.0 && h.press > 0.0) {
        let d = p - h.press;
        if d >= 1.0 { 1 } else if d <= -1.0 { -1 } else { 0 }
    } else if let (Some(a), Some(b)) = (wy.hours.first(), wy.hours.last()) {
        let d = b.press - a.press;
        if d >= 1.0 { 1 } else if d <= -1.0 { -1 } else { 0 }
    } else {
        0
    };
    let ya = cy - 19.9 * s;
    if tend != 0 {
        let hh = 6.0 * s;
        let hw = 5.0 * s;
        let tip = pt(cx, ya - tend as f32 * hh);
        let segs = [
            (pt(cx, ya + tend as f32 * hh), pt(cx, ya - tend as f32 * (hh - 1.2 * s))),
            (tip, pt(cx - hw, ya - tend as f32 * (hh - 4.6 * s))),
            (tip, pt(cx + hw, ya - tend as f32 * (hh - 4.6 * s))),
        ];
        unsafe { ic_stroke_segs(&segs, rgb(255, 255, 255, 0.95), 2.1 * s); }
    } else {
        let hw = 5.0 * s;
        let segs = [
            (pt(cx - hw, ya - 2.85 * s), pt(cx + hw, ya - 2.85 * s)),
            (pt(cx - hw, ya + 2.85 * s), pt(cx + hw, ya + 2.85 * s)),
        ];
        unsafe { ic_stroke_segs(&segs, rgb(255, 255, 255, 0.95), 2.3 * s); }
    }
    // numero + unidade + rotulos
    let ds = (p.round() as i32).to_string();
    let mut txt = String::new();
    for (i, ch) in ds.chars().enumerate() {
        if i > 0 && (ds.len() - i) % 3 == 0 {
            txt.push(',');
        }
        txt.push(ch);
    }
    text(&txt, tf("pressval"), rf(cx - 48.0 * s, cy - 16.0 * s, cx + 48.0 * s, cy + 8.0 * s), rgb(255, 255, 255, 1.0));
    text("hPa", tf("pressunit"), rf(cx - 40.0 * s, cy + 7.0 * s, cx + 40.0 * s, cy + 21.0 * s), rgb(255, 255, 255, 0.88));
    text(&tr("Baixa"), tf("presslbl"), rf(cx - 39.3 * s, cy + 36.2 * s, cx - 3.3 * s, cy + 50.5 * s), rgb(255, 255, 255, 0.88));
    text(&tr("Alta"), tf("presslbl"), rf(cx + 4.0 * s, cy + 34.7 * s, cx + 40.0 * s, cy + 49.0 * s), rgb(255, 255, 255, 0.88));
    hit(39, 0, r);
}

fn card_visibilidade(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    card_title(r, "eye", &heading("VISIBILIDADE"));
    hit(40, 0, r);
    let vis_m = hour_now(wy, now).map(|h| h.vis).unwrap_or(0.0);
    if vis_m <= 0.0 {
        text("—", tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 10.0, r.top + 54.0), w_(1.0));
        return;
    }
    let km = vis_m / 1000.0;
    let s = if km >= 10.0 { format!("{:.0} km", km) } else { format!("{:.1} km", km) };
    text(&s, tf("bigval"), rf(r.left + 10.0, r.top + 22.0, r.right - 10.0, r.top + 54.0), rgb(255, 255, 255, 1.0));
    let base = if km >= 10.0 {
        tr("Visibilidade perfeita.")
    } else if km >= 5.0 {
        tr("Boa visibilidade.")
    } else {
        tr("Visibilidade reduzida.")
    };
    let desc = if is_ja_ui() && !base.starts_with("現在") { format!("現在、{base}") } else { base };
    text(&desc, tf("desc"), rf(r.left + 10.0, r.top + 80.0, r.right - 10.0, r.bottom - 6.0), w_(0.86));
}

// ---------------------------------------------------------------- mapa

fn mapa_key(pl: &Place) -> String {
    format!("{},{}", pl.lat, pl.lon)
}

fn mapa_cache_dir() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let dir = std::path::PathBuf::from(base).join("WacOS").join("weather-map");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

/// Tile com cache em disco: (bytes, veio do cache). Sem cache, cada abertura
/// refazia 15 + 6 requisicoes HTTPS em serie (medido ~9 s ate o mapa aparecer).
fn tile_cached(name: &str, host: &str, path: &str, ua: &str, max_age_days: u64) -> Option<(Vec<u8>, bool)> {
    let file = mapa_cache_dir().map(|d| d.join(name));
    if let Some(f) = &file {
        let fresh = std::fs::metadata(f)
            .and_then(|m| m.modified())
            .map(|t| t.elapsed().map(|e| e.as_secs() < max_age_days * 86400).unwrap_or(false))
            .unwrap_or(false);
        if fresh {
            if let Ok(b) = std::fs::read(f) {
                if b.len() > 64 {
                    return Some((b, true));
                }
            }
        }
    }
    let b = rede::get(host, path, ua, 256 * 1024)?;
    // telas escuras uniformes (oceano) tem PNG bem pequeno; 512 descartava o mapa
    if b.len() <= 64 {
        return None;
    }
    if let Some(f) = &file {
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, &b).is_ok() {
            let _ = std::fs::rename(&tmp, f);
        }
    }
    Some((b, false))
}

fn mapa_log(line: String) {
    if let Some(d) = mapa_cache_dir() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("timing.log")) {
            let _ = writeln!(f, "{line}");
        }
    }
}

pub(super) fn iniciar_mapa(pl: &Place) {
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
        let t0 = std::time::Instant::now();
        // z=6: a vista Ventura (zoom 4) mostra 6,7x8,8 telas; +-6 telas cobre
        // pan e zoom-out ate 0,5x. Base cinza-escura (land/sea ~#4a4b4f, costa
        // clara, sem rotulos; os rotulos japoneses sao desenhados por cima).
        let z = 6u32;
        let n = (1u32 << z) as f64;
        let latr = la.to_radians();
        let xf = (lo + 180.0) / 360.0 * n;
        let yf = (1.0 - ((latr.tan() + 1.0 / latr.cos()).ln()) / std::f64::consts::PI) / 2.0 * n;
        let (cx, cy) = (xf.floor() as i32, yf.floor() as i32);
        // 1) mapa base: 15 telas em paralelo, com cache em disco; posta assim
        // que chega, sem esperar radar e grade (que levam segundos a mais)
        let coords: Vec<(i32, i32)> = (-6..=6).flat_map(|dy| (-6..=6).map(move |dx| (cx + dx, cy + dy))).collect();
        // em lotes de 32: 169 telas de uma vez saturava ligacoes/threads
        let mut fetched: Vec<Option<(Vec<u8>, bool)>> = Vec::with_capacity(coords.len());
        for lote in coords.chunks(32) {
            let parte: Vec<Option<(Vec<u8>, bool)>> = std::thread::scope(|sc| {
                let handles: Vec<_> = lote
                    .iter()
                    .map(|&(tx, ty)| {
                        sc.spawn(move || {
                            let path = format!("/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{z}/{ty}/{tx}");
                            tile_cached(&format!("darkgray-{z}-{ty}-{tx}.tile"), "server.arcgisonline.com", &path, "WacOSWeather/1.0 (WacOS; weather map)", 30)
                        })
                    })
                    .collect();
                handles.into_iter().map(|j| j.join().ok().flatten()).collect()
            });
            fetched.extend(parte);
        }
        let hits = fetched.iter().filter(|f| f.as_ref().is_some_and(|(_, hit)| *hit)).count();
        let tiles: Vec<MapaTile> = coords
            .iter()
            .zip(fetched)
            .filter_map(|(&(tx, ty), f)| f.map(|(png, _)| MapaTile { tx, ty, png }))
            .collect();
        mapa_log(format!("base {}ms tiles={} cache_hits={hits}", t0.elapsed().as_millis(), tiles.len()));
        postar(h, WM_MAPA, 0, Mapa { key: key.clone(), grid: Vec::new(), cx, cy, fx: xf as f32, fy: yf as f32, tiles: tiles.clone(), radar: Vec::new(), loading: true });
        // 2) radar e grade em paralelo entre si (e com as telas do radar em paralelo)
        let (radar, grid) = std::thread::scope(|sc| {
            let radar_job = sc.spawn(|| {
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
                                // radar z=5: cada tela cobre 2x2 telas da base z=6
                                let rz = 5u32;
                                let mut rcoords: Vec<(i32, i32)> = Vec::new();
                                for dy in -6..=6 {
                                    for dx in -6..=6 {
                                        let c = ((cx + dx) >> 1, (cy + dy) >> 1);
                                        if !rcoords.contains(&c) {
                                            rcoords.push(c);
                                        }
                                    }
                                }
                                let tag = path.replace('/', "_");
                                let mut fetched: Vec<Option<(Vec<u8>, bool)>> = Vec::with_capacity(rcoords.len());
                                for lote in rcoords.chunks(24) {
                                    let parte: Vec<Option<(Vec<u8>, bool)>> = std::thread::scope(|sc2| {
                                        let handles: Vec<_> = lote
                                            .iter()
                                            .map(|&(rtx, rty)| {
                                                let rp = format!("{path}/256/{rz}/{rtx}/{rty}/7/1_1.png"); // Rainbow: roxo/azul/amarelo como a referencia
                                                let name = format!("radar7{tag}-{rz}-{rtx}-{rty}.png");
                                                sc2.spawn(move || tile_cached(&name, hostname, &rp, "WacOSWeather/1.0", 1))
                                            })
                                            .collect();
                                        handles.into_iter().map(|j| j.join().ok().flatten()).collect()
                                    });
                                    fetched.extend(parte);
                                }
                                for (&(rtx, rty), f) in rcoords.iter().zip(fetched) {
                                    if let Some((png, _)) = f {
                                        if png.starts_with(&[0x89, b'P', b'N', b'G']) {
                                            radar.push(MapaTile { tx: rtx, ty: rty, png });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                radar
            });
            let grid_job = sc.spawn(|| {
                // grade 5x3 para camadas de temperatura/vento/ar (Open-Meteo, varios lugares numa chamada)
                let mut lats = Vec::new();
                let mut lons = Vec::new();
                let mut offs = Vec::new();
                // grade larga: na vista zoom 4 os pinos distam ~51x70 px
                for dy in [-6.0f64, 0.0, 6.0] {
                    for dx in [-9.0f64, -4.5, 0.0, 4.5, 9.0] {
                        lats.push(format!("{:.3}", la + dy));
                        lons.push(format!("{:.3}", lo + dx));
                        offs.push((dx as f32, dy as f32));
                    }
                }
                let gp = format!("/v1/forecast?latitude={}&longitude={}&hourly=temperature_2m,wind_speed_10m&forecast_days=2&timezone=auto", lats.join(","), lons.join(","));
                let ap = format!("/v1/air-quality?latitude={}&longitude={}&hourly=us_aqi&forecast_days=2&timezone=auto", lats.join(","), lons.join(","));
                let (fc, aq) = std::thread::scope(|sc2| {
                    let a = sc2.spawn(|| rede::get("api.open-meteo.com", &gp, "WacOSWeather/1.0", 1024 * 1024));
                    let b = sc2.spawn(|| rede::get("air-quality-api.open-meteo.com", &ap, "WacOSWeather/1.0", 1024 * 1024));
                    (a.join().ok().flatten(), b.join().ok().flatten())
                });
                let mut temps: Vec<Vec<f32>> = Vec::new();
                let mut winds: Vec<Vec<f32>> = Vec::new();
                if let Some(b) = fc {
                    let j = String::from_utf8_lossy(&b);
                    for part in j.split("\"hourly\":{").skip(1) {
                        temps.push(array(part, "temperature_2m").iter().map(|v| *v as f32).collect());
                        winds.push(array(part, "wind_speed_10m").iter().map(|v| *v as f32).collect());
                    }
                }
                let mut aqis: Vec<Vec<f32>> = Vec::new();
                if let Some(b) = aq {
                    let j = String::from_utf8_lossy(&b);
                    for part in j.split("\"hourly\":{").skip(1) {
                        aqis.push(array(part, "us_aqi").iter().map(|v| *v as f32).collect());
                    }
                }
                offs.into_iter()
                    .enumerate()
                    .map(|(i, (dx, dy))| GridPt {
                        dx,
                        dy,
                        temp: temps.get(i).cloned().unwrap_or_default(),
                        wind: winds.get(i).cloned().unwrap_or_default(),
                        aqi: aqis.get(i).cloned().unwrap_or_default(),
                    })
                    .collect::<Vec<GridPt>>()
            });
            (radar_job.join().unwrap_or_default(), grid_job.join().unwrap_or_default())
        });
        mapa_log(format!("full {}ms radar={} grid={}", t0.elapsed().as_millis(), radar.len(), grid.len()));
        let m = Mapa { key, grid, cx, cy, fx: xf as f32, fy: yf as f32, tiles, radar, loading: false };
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
        if let Some(bmp) = base_bitmap(&target, &t.png) {
            let radar = m.radar.iter().find(|r| r.tx == t.tx >> 1 && r.ty == t.ty >> 1).and_then(|r| radar_bitmap(&target, &r.png));
            v.push(BmpTile { tx: t.tx, ty: t.ty, bmp, radar });
        }
    }
    a().mapa_bmps = v;
}

/// Base Esri dark gray remapeada para o mapa da referencia: mar/terra
/// quase uniformes em ~(74,75,79), fronteiras e rotulos preservados.
unsafe fn base_bitmap(target: &ID2D1RenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use comum::windows::Win32::Graphics::Imaging::*;
    use comum::windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use comum::windows::Win32::UI::Shell::SHCreateMemStream;
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    let stream = SHCreateMemStream(Some(bytes))?;
    let dec = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
    let fr = dec.GetFrame(0).ok()?;
    let (mut w, mut h) = (0u32, 0u32);
    fr.GetSize(&mut w, &mut h).ok()?;
    let cv = wic.CreateFormatConverter().ok()?;
    cv.Initialize(&fr, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    let stride = w * 4;
    let mut px = vec![0u8; (stride * h) as usize];
    cv.CopyPixels(std::ptr::null(), stride, &mut px).ok()?;
    for p in px.chunks_exact_mut(4) {
        for c in 0..3 {
            let v = p[c] as f32;
            let out = if v < 34.0 {
                74.0 - (34.0 - v) * 0.5
            } else if v <= 90.0 {
                74.0 + (v - 34.0) * 0.08
            } else {
                78.5 + (v - 90.0) * 0.85
            };
            let off = [0.0, 1.0, 5.0][c];
            p[c] = (out + off).clamp(0.0, 255.0) as u8;
        }
        p[3] = 255;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), stride, &props).ok()
}

/// Radar RainViewer (escala azul) recolorido para a escala da referencia
/// (fraco roxo/azul, forte amarelo/vermelho) pixel a pixel via WIC.
unsafe fn radar_bitmap(target: &ID2D1RenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    use comum::windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN};
    use comum::windows::Win32::Graphics::Imaging::*;
    use comum::windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use comum::windows::Win32::UI::Shell::SHCreateMemStream;
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    let stream = SHCreateMemStream(Some(bytes))?;
    let dec = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
    let fr = dec.GetFrame(0).ok()?;
    let (mut w, mut h) = (0u32, 0u32);
    fr.GetSize(&mut w, &mut h).ok()?;
    let cv = wic.CreateFormatConverter().ok()?;
    cv.Initialize(&fr, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    let stride = w * 4;
    let mut px = vec![0u8; (stride * h) as usize];
    cv.CopyPixels(std::ptr::null(), stride, &mut px).ok()?;
    // paradas (intensidade, R, G, B): roxo -> azul -> ciano -> verde -> amarelo -> vermelho
    const STOPS: [(f32, f32, f32, f32); 7] = [
        (0.00, 128.0, 96.0, 216.0),
        (0.22, 72.0, 110.0, 249.0),
        (0.42, 40.0, 170.0, 235.0),
        (0.58, 52.0, 205.0, 140.0),
        (0.74, 238.0, 220.0, 60.0),
        (0.88, 245.0, 140.0, 40.0),
        (1.00, 235.0, 50.0, 45.0),
    ];
    for p in px.chunks_exact_mut(4) {
        let (b, g, r, a) = (p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32);
        if a < 8.0 {
            p[0] = 0; p[1] = 0; p[2] = 0; p[3] = 0;
            continue;
        }
        // escala azul do RainViewer: claro = fraco, azul escuro = forte;
        // neve (quase branca) fica no roxo claro
        let lum = (0.30 * r + 0.59 * g + 0.11 * b) / 255.0;
        let t = ((0.92 - lum) / 0.62).clamp(0.0, 1.0);
        let mut col = (STOPS[6].1, STOPS[6].2, STOPS[6].3);
        for i in 0..6 {
            let (t0, r0, g0, b0) = STOPS[i];
            let (t1, r1, g1, b1) = STOPS[i + 1];
            if t <= t1 {
                let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
                col = (r0 + (r1 - r0) * f, g0 + (g1 - g0) * f, b0 + (b1 - b0) * f);
                break;
            }
        }
        let af = a / 255.0;
        p[0] = (col.2 * af) as u8;
        p[1] = (col.1 * af) as u8;
        p[2] = (col.0 * af) as u8;
        p[3] = a as u8;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let _ = DXGI_FORMAT_UNKNOWN;
    target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), stride, &props).ok()
}

/// Desenha as telas z=6 com a cidade em `city_at` dentro de `dest`.
/// `scale` = px de tela por px z=6 (0,25 na vista Ventura zoom 4).
#[allow(clippy::too_many_arguments)]
unsafe fn mapa_tiles(dest: RectF, _cx: i32, _cy: i32, fx: f32, fy: f32, bmps: &[BmpTile], scale: f32, city_at: Ponto, radar_on: bool) {
    let src = rf(0.0, 0.0, 256.0, 256.0);
    push_clip(dest);
    // fundo enquanto as telas nao chegam / fora da cobertura: cinza do mapa escuro
    fill(dest, rgb(74, 75, 79, 1.0), 0.0);
    for t in bmps {
        let ox = (t.tx as f32 - fx) * 256.0;
        let oy = (t.ty as f32 - fy) * 256.0;
        let r = rf(city_at.x + ox * scale, city_at.y + oy * scale, city_at.x + (ox + 256.0) * scale, city_at.y + (oy + 256.0) * scale);
        if r.right < dest.left || r.left > dest.right || r.bottom < dest.top || r.top > dest.bottom {
            continue;
        }
        rt().DrawBitmap(&t.bmp, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
    }
    // a base Esri dark gray e mais escura que o mapa da referencia
    // (terra/mar ~#4a4b4f): vela cinza por cima da base, sob o radar
    // base ja remapeada em base_bitmap para o cinza da referencia
    for t in bmps {
        let ox = (t.tx as f32 - fx) * 256.0;
        let oy = (t.ty as f32 - fy) * 256.0;
        let r = rf(city_at.x + ox * scale, city_at.y + oy * scale, city_at.x + (ox + 256.0) * scale, city_at.y + (oy + 256.0) * scale);
        if r.right < dest.left || r.left > dest.right || r.bottom < dest.top || r.top > dest.bottom {
            continue;
        }
        if radar_on {
            if let Some(rad) = &t.radar {
                // tela do radar (z=5) cobre 2x2 telas da base: usa o quarto certo.
                // Sobre o fundo escuro o radar entra quase opaco (azul/roxo/amarelo).
                let sx = (t.tx & 1) as f32 * 128.0;
                let sy = (t.ty & 1) as f32 * 128.0;
                let rsrc = rf(sx, sy, sx + 128.0, sy + 128.0);
                rt().DrawBitmap(rad, Some(&r), 0.9, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&rsrc));
            }
        }
    }
    pop_clip();
}

fn merc_y(lat: f64) -> f64 {
    let r = lat.clamp(-85.0, 85.0).to_radians();
    (1.0 - ((r.tan() + 1.0 / r.cos()).ln()) / std::f64::consts::PI) / 2.0
}

/// Rotulos de lugar em japones sobre a base sem rotulos (Ventura: ponto pequeno
/// + nome branco). `min_mult` = multiplicador de zoom a partir do qual aparece.
unsafe fn mapa_labels(dest: RectF, city_at: Ponto, scale: f32, pl: &Place, mult: f32) {
    let la0 = pl.lat.parse::<f64>().unwrap_or(0.0);
    let lo0 = pl.lon.parse::<f64>().unwrap_or(0.0);
    // (nome, lat, lon, mult minimo, ancora: 0 direita, 1 abaixo, 2 esquerda)
    let lugares: &[(&str, f64, f64, f32, i32)] = &[
        ("ハルビン", 45.80, 126.53, 0.5, 0),
        ("ウラジオストク", 43.12, 131.89, 0.5, 0),
        ("札幌", 43.06, 141.35, 1.0, 0),
        ("大連市", 38.91, 121.61, 0.5, 0),
        ("北京", 39.90, 116.40, 0.5, 0),
        ("平壌", 39.03, 125.75, 1.4, 0),
        ("ソウル", 37.57, 126.98, 0.5, 0),
        ("青島市", 36.07, 120.38, 0.5, 0),
        ("東京", 35.68, 139.69, 0.5, 0),
        ("名古屋", 35.18, 136.91, 2.0, 0),
        ("大阪", 34.69, 135.50, 2.0, 0),
        ("光州", 35.16, 126.85, 0.5, 0),
        ("釜山", 35.18, 129.08, 0.5, 0),
        ("福岡", 33.59, 130.40, 2.0, 0),
        ("南京市", 32.06, 118.80, 0.5, 0),
        ("上海", 31.23, 121.47, 0.5, 0),
        ("那覇", 26.21, 127.68, 1.4, 0),
        ("福州", 26.08, 119.30, 0.5, 0),
        ("台北市", 25.03, 121.56, 0.5, 0),
        ("台湾", 23.70, 120.96, 0.5, 1),
        ("香港", 22.32, 114.17, 1.0, 0),
        ("グアム", 13.44, 144.79, 0.5, 1),
        ("マニラ", 14.60, 120.98, 1.0, 0),
        ("ウランバートル", 47.92, 106.92, 0.5, 0),
        ("仙台", 38.27, 140.87, 2.8, 0),
        ("広島", 34.39, 132.46, 2.8, 0),
        ("鹿児島", 31.56, 130.56, 2.8, 0),
        ("大連", 38.91, 121.61, 99.0, 0),
    ];
    let mut ocupados: Vec<RectF> = Vec::new();
    for &(nome, la, lo, min_mult, ancora) in lugares {
        if mult < min_mult {
            continue;
        }
        let x = city_at.x + ((lo - lo0) / 360.0 * 16384.0) as f32 * scale;
        let y = city_at.y + ((merc_y(la) - merc_y(la0)) * 16384.0) as f32 * scale;
        if x < dest.left + 4.0 || x > dest.right - 4.0 || y < dest.top + 6.0 || y > dest.bottom - 6.0 {
            continue;
        }
        // nao sob o balao do lugar selecionado (disco r30 a 45 px acima do ponto)
        let (dx, dy) = (x - city_at.x, y - (city_at.y - 45.0));
        if dx * dx + dy * dy < 44.0 * 44.0 {
            continue;
        }
        let tw = text_w(tf("mapname"), nome);
        let lr = match ancora {
            1 => rf(x - tw / 2.0, y + 4.0, x + tw / 2.0, y + 19.0),
            2 => rf(x - tw - 5.0, y - 7.0, x - 5.0, y + 8.0),
            _ => rf(x + 5.0, y - 7.0, x + 5.0 + tw, y + 8.0),
        };
        if lr.left < dest.left + 2.0 || lr.right > dest.right - 2.0 {
            continue;
        }
        // legenda (esq.+8..+96, topo+46..+214), controles (dir.-38) e scrubber (base-112)
        let na_legenda = lr.left < dest.left + 100.0 && lr.top < dest.top + 218.0 && lr.bottom > dest.top + 42.0;
        let nos_controles = lr.right > dest.right - 42.0 && lr.top < dest.top + 146.0;
        let no_scrubber = lr.bottom > dest.bottom - 116.0 && lr.left < dest.left + 420.0;
        if na_legenda || nos_controles || no_scrubber {
            continue;
        }
        if ocupados.iter().any(|o: &RectF| lr.left < o.right + 4.0 && lr.right > o.left - 4.0 && lr.top < o.bottom + 2.0 && lr.bottom > o.top - 2.0) {
            continue;
        }
        ocupados.push(lr);
        circle(pt(x, y), 1.8, rgb(255, 255, 255, 0.85), true, 0.0);
        for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            text(nome, tf("mapname"), rf(lr.left + ox, lr.top + oy, lr.right + ox, lr.bottom + oy), rgb(20, 20, 24, 0.55));
        }
        text(nome, tf("mapname"), lr, rgb(255, 255, 255, 0.92));
    }
}

/// Clip do mapa: Sequoia matchedTransitionSource cornerSize(10,10);
/// Golden Gate (18,18) continuous; Ventura tile r=8 medido.
fn mapa_clip() -> f32 {
    if is_leopard() {
        8.0
    } else if is_seq() {
        10.0
    } else {
        18.0
    }
}

/// ZoomLevelCategory: zoom < 4 farOut, 4 <= zoom < 16 normal, >= 16 farIn.
/// Pin: selecionado 8, farOut 12, normal/farIn 28 (tabela [8,12,28]).
fn mapa_pin_d(selected: bool) -> f32 {
    if selected {
        return 8.0;
    }
    let z = if a().mapa_zoom <= 0.0 { 1.0 } else { a().mapa_zoom };
    let zoom = 4.0 + z.log2(); // multiplicador 1 = zoom 4 (Ventura)
    if zoom < 4.0 {
        12.0
    } else {
        28.0
    }
}

/// Rotulo do lugar: fonte footnote medium base 9.5, inset round(9.5*0.2)=2,
/// spacing pin->rotulo 1 (normal) / 2 (selecionado) / 0 (farOut).
unsafe fn mapa_label(cx: f32, pin_bottom: f32, nome: &str, spacing: f32) {
    let tw = text_w(tf("mapname"), nome) + 4.0;
    let r = rf(cx - tw / 2.0, pin_bottom + spacing, cx + tw / 2.0, pin_bottom + spacing + 15.5);
    // strokeWidth 20% do LocationLabel: halo escuro, texto branco (mapa escuro)
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        text(nome, tf("mapname"), rf(r.left + dx, r.top + dy, r.right + dx, r.bottom + dy), rgb(20, 20, 24, 0.6));
    }
    text(nome, tf("mapname"), r, rgb(255, 255, 255, 0.95));
}

unsafe fn mapa_pin(cx: f32, cy: f32, temp: &str, nome: &str) {
    let d = mapa_pin_d(false);
    let rad = d / 2.0;
    circle(pt(cx, cy + 1.0), rad, rgb(0, 0, 0, 0.22), true, 0.0);
    circle(pt(cx, cy), rad, rgb(28, 28, 32, 0.92), true, 0.0);
    circle(pt(cx, cy), rad, rgb(255, 255, 255, 0.9), false, 1.0);
    if d >= 28.0 {
        // titleLabel largura maxima = bounds - 4
        text(temp, tf("pin"), rf(cx - rad + 2.0, cy - 11.0, cx + rad - 2.0, cy + 11.0), rgb(255, 255, 255, 1.0));
    }
    let spacing = if d <= 12.0 { 0.0 } else { 1.0 };
    mapa_label(cx, cy + rad, nome, spacing);
}

/// Balao do lugar selecionado (Ventura medido: disco d60, centro 45 px acima
/// do ponto, cauda ate o ponto d8, rotulo "現在地" abaixo do ponto).
unsafe fn mapa_callout(cx: f32, cy: f32, temp: &str, code: i32, day: bool, rotulo: &str) {
    let cc = pt(cx, cy - 45.0);
    let tail = [pt(cx - 9.0, cc.y + 25.0), pt(cx + 9.0, cc.y + 25.0), pt(cx, cy - 5.0)];
    fill_poly(&tail, rgb(32, 35, 52, 0.96));
    circle(pt(cc.x, cc.y + 1.5), 30.0, rgb(0, 0, 0, 0.25), true, 0.0);
    circle(cc, 30.0, rgb(32, 35, 52, 0.96), true, 0.0);
    circle(cc, 30.0, rgb(255, 255, 255, 0.35), false, 1.0);
    text(temp, tf("pinbig"), rf(cc.x - 28.0, cc.y - 27.0, cc.x + 28.0, cc.y + 3.0), rgb(255, 255, 255, 1.0));
    weather_glyph(code, day, cc.x, cc.y + 16.0, 24.0);
    circle(pt(cx, cy), 4.0, rgb(28, 28, 32, 0.95), true, 0.0);
    circle(pt(cx, cy), 4.0, rgb(255, 255, 255, 0.95), false, 1.2);
    if !rotulo.is_empty() {
        let tw = text_w(tf("mapname"), rotulo) + 4.0;
        let lr = rf(cx - tw / 2.0, cy + 9.0, cx + tw / 2.0, cy + 24.0);
        for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            text(rotulo, tf("mapname"), rf(lr.left + ox, lr.top + oy, lr.right + ox, lr.bottom + oy), rgb(20, 20, 24, 0.6));
        }
        text(rotulo, tf("mapname"), lr, rgb(255, 255, 255, 0.95));
    }
}

fn card_alerta(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "alert", &heading("ALERTA"));
    let titulo = if wy.alerta_titulo.is_empty() { wy.alerta.clone() } else { wy.alerta_titulo.clone() };
    text(&titulo, tf("bigval"), rf(r.left + 10.0, r.top + 30.0, r.right - 10.0, r.top + 60.0), rgb(255, 255, 255, 1.0));
    let corpo = if is_ja_ui() && !wy.alerta_titulo.is_empty() {
        format!("警報発令中: {}。", wy.alerta_titulo)
    } else {
        wy.alerta.clone()
    };
    text(&corpo, tf("desc"), rf(r.left + 10.0, r.top + 62.0, r.right - 10.0, r.bottom - 26.0), w_(0.92));
    if is_ja_ui() {
        text("気象庁", tf("desc"), rf(r.left + 10.0, r.bottom - 24.0, r.right - 10.0, r.bottom - 6.0), w_(0.66));
    }
}

fn card_medias(r: RectF, wy: &Wx) {
    glass_card(r);
    card_title(r, "temp", &heading("MEDIAS"));
    let white = rgb(255, 255, 255, 1.0);
    let (hoje, media) = match (wy.days.first(), wy.avg_hi) {
        (Some(d0), m) if m != 0.0 => (d0.hi, m),
        _ => {
            text("—", tf("bigval"), rf(r.left + 10.0, r.top + 30.0, r.right - 10.0, r.top + 62.0), white);
            hit(41, 0, r);
            return;
        }
    };
    let dif = (tf_(hoje) - tf_(media)).round() as i32;
    let sinal = if dif > 0 { "+" } else { "" };
    let uni = if unidade_f() { "°F" } else { "°C" };
    text(&format!("{sinal}{dif}{uni}"), tf("bigval"), rf(r.left + 10.0, r.top + 30.0, r.right - 10.0, r.top + 62.0), white);
    let sub = if is_ja_ui() {
        if dif > 0 { "平均最高気温より高い".to_string() } else { "平均最高気温と比較".to_string() }
    } else if comum::idioma::en() {
        "Compared to the average high".to_string()
    } else {
        "Comparado a maxima media".to_string()
    };
    text(&sub, tf("desc"), rf(r.left + 10.0, r.top + 64.0, r.right - 10.0, r.top + 84.0), w_(0.9));
    let (l1, l2) = if is_ja_ui() {
        (format!("今日\t最高: {}", tf_(hoje).round() as i32), format!("平均\t最高: {}", tf_(media).round() as i32))
    } else {
        (format!("Hoje\tMax: {}", tf_(hoje).round() as i32), format!("Media\tMax: {}", tf_(media).round() as i32))
    };
    text(&l1, tf("desc"), rf(r.left + 10.0, r.bottom - 40.0, r.right - 10.0, r.bottom - 22.0), w_(0.8));
    text(&l2, tf("desc"), rf(r.left + 10.0, r.bottom - 22.0, r.right - 10.0, r.bottom - 4.0), w_(0.8));
    hit(41, 0, r);
}

/// Next-Hour Precipitation (2x1): condition sentence title, no heading icon,
/// minute bars (Tahoe measured: title ink 12.5pt left 10.5 top 18, bars
/// x11..292.5 y88.5..116 in 304-wide tile, labels now/10/20/30/40/50).
fn card_nhp(r: RectF, wy: &Wx, now: f64) {
    glass_card(r);
    let white = rgb(255, 255, 255, 1.0);
    let raining = wy.precip > 0.0 || wy.mins.iter().any(|m| m.t >= now - 900.0 && m.t < now + 3600.0 && m.precip > 0.0);
    let title = if is_ja_ui() {
        if raining { "雨の予想です" } else { "今後1時間、雨の予想はありません" }
    } else if comum::idioma::en() {
        if raining { "Rain forecasted" } else { "No rain in the next hour" }
    } else if raining { "Previsao de chuva" } else { "Sem chuva na proxima hora" };
    text(title, tf("bigval"), rf(r.left + 10.5, r.top + 10.0, r.right - 10.0, r.top + 40.0), white);
    let sub = if is_ja_ui() {
        if raining { "今後1時間、雨が続くでしょう。" } else { "今後1時間、降水の予想はありません。" }
    } else if comum::idioma::en() {
        if raining { "Rain is expected to continue for the next hour." } else { "No precipitation expected in the next hour." }
    } else { "" };
    text(sub, tf("desc"), rf(r.left + 10.5, r.top + 40.0, r.right - 10.0, r.top + 58.0), w_(0.9));
    // bars: 60 minutes interpolated from minutely_15 (mm per 15min -> mm/h)
    let bx0 = r.left + 11.0;
    let bx1 = r.right - 11.0;
    let by1 = r.bottom - 28.0;
    let by0 = by1 - 27.5;
    let mut vals = [0.0f32; 60];
    for (i, v) in vals.iter_mut().enumerate() {
        let t = now + i as f64 * 60.0;
        let mut best: Option<(f64, f32)> = None;
        for m in &wy.mins {
            let d = (m.t - t).abs();
            if best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, m.precip));
            }
        }
        *v = best.map_or(0.0, |(_, p)| p * 4.0);
    }
    let vmax = vals.iter().cloned().fold(2.5f32, f32::max);
    let bw = (bx1 - bx0) / 60.0;
    for (i, v) in vals.iter().enumerate() {
        let h = (v / vmax * (by1 - by0)).max(if *v > 0.0 { 2.0 } else { 0.0 });
        if h > 0.0 {
            fill(rf(bx0 + i as f32 * bw, by1 - h, bx0 + (i + 1) as f32 * bw - 0.5, by1), rgb(69, 210, 255, 0.95), 0.0);
        }
    }
    fill(rf(bx0, by1, bx1, by1 + 1.0), w_(0.35), 0.0);
    let labels: [&str; 6] = if is_ja_ui() { ["現在", "10分", "20分", "30分", "40分", "50分"] } else { ["Now", "10m", "20m", "30m", "40m", "50m"] };
    for (i, l) in labels.iter().enumerate() {
        let cx = bx0 + (bx1 - bx0) * i as f32 / 6.0;
        text(l, tf("pop_axisc"), rf(cx - 14.0, by1 + 4.0, cx + 14.0, by1 + 20.0), w_(0.75));
    }
    hit(42, 0, r);
}

/// Report an Issue tip (2x1, before footer): image frame 33pt, HStack spacing
/// 18, padding h13 v11, title headline medium, subtitle subheadline.
fn card_report(r: RectF) {
    glass_card(r);
    let white = rgb(255, 255, 255, 1.0);
    unsafe {
        hdr_icon("alert", r.left + 13.0 + 16.5, r.top + 11.0 + 16.5, w_(0.9));
    }
    let tx = r.left + 13.0 + 33.0 + 18.0;
    let title = if is_ja_ui() { "問題を報告" } else if comum::idioma::en() { "Report an Issue" } else { "Reportar um problema" };
    text(title, tf("bigval"), rf(tx, r.top + 14.0, r.right - 13.0, r.top + 44.0), white);
    let sub = if is_ja_ui() {
        "現在の天気と予報が合わない場合は、\nこちらからお知らせください。"
    } else if comum::idioma::en() {
        "Let us know if the current conditions\ndon't match the forecast."
    } else {
        ""
    };
    text(sub, tf("desc"), rf(tx, r.top + 48.0, r.right - 13.0, r.bottom - 11.0), w_(0.8));
    hit(43, 0, r);
}

/// Highlights (GG only, US English only per public material): 2x1,
/// heading without icon in prominent form, statement from next 5 days.
fn card_highlights(r: RectF, wy: &Wx) {
    glass_card(r);
    let white = rgb(255, 255, 255, 1.0);
    text("Highlights", tf("bigval"), rf(r.left + 10.0, r.top + 10.0, r.right - 10.0, r.top + 40.0), white);
    let mut stmt = String::from("Based on the next 5 days");
    if let Some(d) = wy.days.iter().take(5).max_by(|a, b| a.precip.partial_cmp(&b.precip).unwrap_or(std::cmp::Ordering::Equal)) {
        if d.precip >= 5.0 {
            stmt = format!("Rain expected, up to {:.0} mm in a day over the next 5 days.", d.precip);
        }
    }
    text(&stmt, tf("desc"), rf(r.left + 10.0, r.top + 46.0, r.right - 10.0, r.bottom - 10.0), w_(0.9));
    hit(44, 0, r);
}

fn card_mapa(r: RectF, pl: &Place) {
    glass_card(r);
    // map_component_title_*: precipitation 降水 / temperature 気温 /
    // wind 風の地図 / air quality 空気質マップ (Ventura: 降水量・気温マップ)
    let (micon, mtitle) = match a().mapa_camada {
        1 => ("temp", if is_ja_ui() { if is_leopard() { "気温マップ".to_string() } else { "気温".to_string() } } else if comum::idioma::en() { "Temperature".to_string() } else { tr("Temperatura") }),
        2 => ("wind", if is_ja_ui() { "風の地図".to_string() } else if comum::idioma::en() { "Wind Map".to_string() } else { tr("VENTO") }),
        3 => ("air", if is_ja_ui() { "空気質マップ".to_string() } else if comum::idioma::en() { "Air Quality Map".to_string() } else { heading("QUALIDADE DO AR") }),
        _ => ("umbrella", heading("MAPA")),
    };
    card_title(r, micon, &mtitle);
    // padding horizontal compact 12 / normal 10; faixa do titulo 32,
    // mapa ate 10 da base (Ventura 03: imagem tile+10..+293, y+31..-10)
    let pad = if r.right - r.left < 304.0 { 12.0 } else { 10.0 };
    let mr = rf(r.left + pad, r.top + 31.0, r.right - pad, r.bottom - 10.0);
    let clip = mapa_clip();
    let loaded = a().mapa.as_ref().is_some_and(|m| !m.tiles.is_empty());
    unsafe {
        if loaded {
            mapa_decodificar();
            let ok = push_rr_clip(mr, clip);
            fill(mr, rgb(74, 75, 79, 1.0), 0.0);
            let (mcx, mcy, mfx, mfy) = a().mapa.as_ref().map(|m| (m.cx, m.cy, m.fx, m.fy)).unwrap_or((0, 0, 0.0, 0.0));
            let cxp = (mr.left + mr.right) / 2.0;
            let cyp = (mr.top + mr.bottom) / 2.0;
            {
                let bmps = &a().mapa_bmps;
                // mesma vista de antes (z=8 a 0,72) em px z=6: 0,72 x 4 = 2,88
                mapa_tiles(mr, mcx, mcy, mfx, mfy, bmps, 2.88, pt(cxp, cyp), true);
            }
            mapa_labels(mr, pt(cxp, cyp), 2.88, pl, 11.5);
            if ok {
                rt().PopLayer();
            }
            stroke_rect(mr, rgb(0, 0, 0, 0.12), clip, 0.8);
            mapa_pin(cxp, cyp, &graus(pl.wx.temp), &pl.name);
            let at = if is_ja_ui() { "マップデータ" } else { "Map data" };
            text(at, tf("tiny_l"), rf(mr.left + 6.0, mr.bottom - 16.0, mr.left + 90.0, mr.bottom - 2.0), rgb(255, 255, 255, 0.65));
        } else {
            grad_fill(mr, rgb(120, 150, 190, 0.55), rgb(80, 108, 150, 0.55), pt(mr.left, mr.top), pt(mr.right, mr.bottom), clip);
            let msg = if a().mapa.as_ref().is_some_and(|m| m.loading) { tr("Carregando mapa…") } else { tr("Mapa indisponível.") };
            text(&msg, tf("smallc"), rf(mr.left, mr.top, mr.right, mr.bottom), w_(0.9));
        }
    }
    hit(8, 0, r);
    a().g_map_tile = Some(r);
}

fn mapa_tip() {
    // TipKit MapTip (Tahoe shf_spica): abaixo do tile, seta para cima,
    // icone de mapa, titulo/subtitulo, X para dispensar (persistente)
    if a().mapa_tip_off || a().mapa_aberto || !(is_ja_ui() || comum::idioma::en()) {
        return;
    }
    let Some(r) = a().g_map_tile else { return };
    {
        let tw = (r.right - r.left).clamp(260.0, 340.0);
        let trr = rf(r.left, r.bottom + 10.0, r.left + tw, r.bottom + 74.0);
        let ax = r.left + tw * 0.72;
        unsafe {
            fill_poly(&[pt(ax - 9.0, trr.top + 1.0), pt(ax + 9.0, trr.top + 1.0), pt(ax, trr.top - 9.0)], rgb(242, 242, 247, 0.97));
        }
        fill(rf(trr.left, trr.top + 1.5, trr.right, trr.bottom + 1.5), rgb(0, 0, 0, 0.18), 12.0);
        fill(trr, rgb(242, 242, 247, 0.97), 12.0);
        unsafe {
            hdr_icon("map", trr.left + 30.0, (trr.top + trr.bottom) / 2.0, rgb(60, 60, 67, 0.9));
        }
        let (titulo, sub) = if is_ja_ui() {
            ("天気図を詳しく見る", "気温、風の情報などを表示します。")
        } else {
            ("Explore Weather Maps", "See temperature, wind, and more.")
        };
        text(titulo, tf("maptip_t"), rf(trr.left + 56.0, trr.top + 10.0, trr.right - 34.0, trr.top + 32.0), rgb(28, 28, 32, 1.0));
        text(sub, tf("maptip_s"), rf(trr.left + 56.0, trr.top + 34.0, trr.right - 12.0, trr.bottom - 8.0), rgb(60, 60, 67, 0.85));
        let xc = pt(trr.right - 18.0, trr.top + 18.0);
        strokes(
            &[(pt(xc.x - 4.0, xc.y - 4.0), pt(xc.x + 4.0, xc.y + 4.0)), (pt(xc.x - 4.0, xc.y + 4.0), pt(xc.x + 4.0, xc.y - 4.0))],
            rgb(60, 60, 67, 0.8),
            1.6,
        );
        hit(56, 0, trr);
        hit(55, 0, rf(trr.right - 34.0, trr.top, trr.right, trr.top + 36.0));
    }
}

#[allow(unused_unsafe)]
pub(super) fn mapa_overlay(sz: D2D_SIZE_F, pl: &Place) {
    // Ventura pinned: painel direito 427 de largura, margem direita 12,
    // topo 62, base 12 (984x640 -> x545..972, y62..628 = 427x566 medido).
    // Outras geracoes mantem o painel amplo anterior.
    let full = if !pop_azul() { // Ventura/Sequoia pinned
        let ow = 427.0f32.min((sz.width - 224.0).max(280.0));
        rf(sz.width - 12.0 - ow, 62.0, sz.width - 12.0, sz.height - 12.0)
    } else {
        let ow = (sz.width - 32.0).clamp(320.0, 970.0);
        let oh = (sz.height - 68.0).clamp(320.0, 760.0);
        rf((sz.width - ow) / 2.0, 52.0, (sz.width + ow) / 2.0, 52.0 + oh)
    };
    // animacao de expansao a partir do tile (matched geometry)
    let t = a().mapa_anim.clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    let r = match a().mapa_tile {
        Some(tr0) if t < 1.0 => rf(
            tr0.left + (full.left - tr0.left) * e,
            tr0.top + (full.top - tr0.top) * e,
            tr0.right + (full.right - tr0.right) * e,
            tr0.bottom + (full.bottom - tr0.bottom) * e,
        ),
        _ => full,
    };
    let ow = r.right - r.left;
    let oh = r.bottom - r.top;
    let clip = mapa_clip();
    for i in (1..=8).rev() {
        let k = i as f32;
        fill(inflate(r, k * 0.9), rgb(0, 0, 0, if dark() { 0.12 } else { 0.05 }), clip + k);
    }
    fill(r, rgb(74, 75, 79, 1.0), clip);
    let loaded = a().mapa.as_ref().is_some_and(|m| !m.tiles.is_empty());
    let (mcx, mcy, mfx, mfy) = a().mapa.as_ref().map(|m| (m.cx, m.cy, m.fx, m.fy)).unwrap_or((0, 0, 0.0, 0.0));
    let mult = if a().mapa_zoom <= 0.0 { 1.0 } else { a().mapa_zoom };
    // multiplicador 1 = zoom 4: 0,25 px de tela por px z=6 (427x566 cobre
    // ~37 graus de longitude e Harbin..Taiwan/Guam na vertical, como o Ventura)
    let scale = 0.25 * mult;
    let city_at = pt(r.left + ow / 2.0 + a().mapa_pan_x, r.top + oh / 2.0 + a().mapa_pan_y);
    let ok = unsafe {
        mapa_decodificar();
        let ok = push_rr_clip(r, clip);
        if loaded {
            let bmps = &a().mapa_bmps;
            mapa_tiles(r, mcx, mcy, mfx, mfy, bmps, scale, city_at, a().mapa_camada == 0);
        } else {
            fill(r, rgb(74, 75, 79, 1.0), clip);
            text(&tr("Carregando mapa…"), tf("sub"), rf(r.left, r.top, r.right, r.bottom), w_(0.9));
        }
        ok
    };
    unsafe {
        let camada = a().mapa_camada;
        let hora = a().mapa_hora.clamp(-2, 10);
        let now = now_unix();
        // rotulos japoneses (a base escura nao traz rotulos)
        if loaded {
            mapa_labels(r, city_at, scale, pl, mult);
        }
        // grade de valores (camadas 1-3): indice a partir da hora local atual
        if camada > 0 {
            if let Some(m) = a().mapa.as_ref() {
                let local_h = (((now + pl.wx.off as f64).rem_euclid(86400.0)) / 3600.0).floor() as i32;
                let idx = (local_h + hora).clamp(0, 47) as usize;
                let la0 = pl.lat.parse::<f64>().unwrap_or(0.0);
                for g in &m.grid {
                    if g.dx == 0.0 && g.dy == 0.0 {
                        continue;
                    }
                    let v = match camada {
                        1 => g.temp.get(idx).copied(),
                        2 => g.wind.get(idx).map(|w| w / 3.6),
                        _ => g.aqi.get(idx).copied(),
                    };
                    let Some(v) = v.filter(|v| v.is_finite()) else { continue };
                    let gx = city_at.x + (g.dx as f64 / 360.0 * 16384.0) as f32 * scale;
                    let gy = city_at.y + ((merc_y(la0 + g.dy as f64) - merc_y(la0)) * 16384.0) as f32 * scale;
                    if gx < r.left + 16.0 || gx > r.right - 16.0 || gy < r.top + 16.0 || gy > r.bottom - 116.0 {
                        continue;
                    }
                    let cor = match camada {
                        1 => if v < 0.0 { rgb(70, 120, 230, 0.9) } else if v < 10.0 { rgb(80, 180, 220, 0.9) } else if v < 20.0 { rgb(90, 200, 120, 0.9) } else if v < 28.0 { rgb(245, 190, 70, 0.92) } else { rgb(235, 90, 70, 0.92) },
                        2 => if v < 3.0 { rgb(120, 200, 160, 0.9) } else if v < 7.0 { rgb(245, 200, 80, 0.92) } else { rgb(235, 110, 70, 0.92) },
                        _ => if v < 50.0 { rgb(115, 212, 107, 0.92) } else if v < 100.0 { rgb(244, 226, 56, 0.92) } else if v < 150.0 { rgb(217, 96, 41, 0.92) } else { rgb(168, 80, 163, 0.92) },
                    };
                    let d = mapa_pin_d(false);
                    circle(pt(gx, gy + 1.0), d / 2.0, rgb(0, 0, 0, 0.2), true, 0.0);
                    circle(pt(gx, gy), d / 2.0, cor, true, 0.0);
                    circle(pt(gx, gy), d / 2.0, rgb(255, 255, 255, 0.9), false, 1.0);
                    if d >= 28.0 {
                        let lbl = if camada == 1 { graus(v) } else { format!("{}", v.round() as i32) };
                        text(&lbl, tf("pin"), rf(gx - 12.0, gy - 11.0, gx + 12.0, gy + 11.0), rgb(20, 20, 24, 1.0));
                    }
                }
            }
        }
        // balao com a previsao da hora selecionada no scrubber
        let alvo_t = now + hora as f64 * 3600.0;
        let hora_wx = pl.wx.hours.iter().min_by(|x, y| (x.t - alvo_t).abs().total_cmp(&(y.t - alvo_t).abs()));
        let (temp_sel, code_sel, day_sel) = match hora_wx {
            Some(hw) if (hw.t - alvo_t).abs() < 5400.0 => (hw.temp, hw.code, hw.day),
            _ => (pl.wx.temp, pl.wx.code, pl.wx.day),
        };
        let rotulo = if a().sel == 0 {
            if is_ja_ui() { "現在地".to_string() } else { "My Location".to_string() }
        } else {
            pl.name.clone()
        };
        mapa_callout(city_at.x, city_at.y, &graus(temp_sel), code_sel, day_sel, &rotulo);
        // fechar: disco d20, centro a 21,5 px do canto (Ventura medido)
        let bc = pt(r.left + 21.5, r.top + 21.5);
        circle(pt(bc.x, bc.y + 1.0), 10.0, rgb(0, 0, 0, 0.25), true, 0.0);
        circle(bc, 10.0, rgb(161, 161, 161, 0.92), true, 0.0);
        strokes(&[(pt(bc.x - 3.6, bc.y - 3.6), pt(bc.x + 3.6, bc.y + 3.6)), (pt(bc.x - 3.6, bc.y + 3.6), pt(bc.x + 3.6, bc.y - 3.6))], rgb(30, 30, 32, 1.0), 1.6);
        a().g_overlay_close = Some(rf(bc.x - 18.0, bc.y - 18.0, bc.x + 18.0, bc.y + 18.0));
        // controles a direita, caixas de 28 px, margem 10, vao 10 (Ventura):
        // localizar (topo+8), camadas (+46), +/- (+84, altura 56)
        let ctl_x = r.right - 38.0;
        let caixa = rgb(42, 42, 46, 0.85);
        let icone = rgb(255, 255, 255, 0.95);
        let loc_r = rf(ctl_x, r.top + 8.0, ctl_x + 28.0, r.top + 36.0);
        fill(loc_r, caixa, 7.0);
        strokes(
            &[
                (pt(loc_r.left + 7.0, loc_r.top + 21.0), pt(loc_r.left + 21.0, loc_r.top + 7.0)),
                (pt(loc_r.left + 21.0, loc_r.top + 7.0), pt(loc_r.left + 15.5, loc_r.top + 21.0)),
                (pt(loc_r.left + 15.5, loc_r.top + 21.0), pt(loc_r.left + 12.5, loc_r.top + 15.5)),
                (pt(loc_r.left + 12.5, loc_r.top + 15.5), pt(loc_r.left + 7.0, loc_r.top + 21.0)),
            ],
            icone,
            1.6,
        );
        hit(54, 0, loc_r);
        // camadas: botao de icone (losangos empilhados), menu ao clicar
        let lay_r = rf(ctl_x, r.top + 46.0, ctl_x + 28.0, r.top + 74.0);
        fill(lay_r, caixa, 7.0);
        {
            let (cx, cy) = (lay_r.left + 14.0, lay_r.top + 14.0);
            for k in 0..3 {
                let yy = cy - 6.0 + k as f32 * 6.0;
                strokes(
                    &[
                        (pt(cx - 8.0, yy), pt(cx, yy - 4.0)),
                        (pt(cx, yy - 4.0), pt(cx + 8.0, yy)),
                        (pt(cx + 8.0, yy), pt(cx, yy + 4.0)),
                        (pt(cx, yy + 4.0), pt(cx - 8.0, yy)),
                    ],
                    icone,
                    1.4,
                );
            }
        }
        hit(58, 0, lay_r);
        let zp = rf(ctl_x, r.top + 84.0, ctl_x + 28.0, r.top + 112.0);
        let zm = rf(ctl_x, r.top + 112.0, ctl_x + 28.0, r.top + 140.0);
        fill(rf(zp.left, zp.top, zm.right, zm.bottom), caixa, 7.0);
        line(pt(zp.left + 5.0, zp.bottom), pt(zp.right - 5.0, zp.bottom), rgb(255, 255, 255, 0.18), 1.0);
        strokes(
            &[
                (pt(zp.left + 8.0, zp.top + 14.0), pt(zp.left + 20.0, zp.top + 14.0)),
                (pt(zp.left + 14.0, zp.top + 8.0), pt(zp.left + 14.0, zp.top + 20.0)),
                (pt(zm.left + 8.0, zm.top + 14.0), pt(zm.left + 20.0, zm.top + 14.0)),
            ],
            icone,
            1.8,
        );
        hit(53, 1, zp);
        hit(53, -1, zm);
        // legenda escura 88x168 a esq.+8/topo+46: faixa de titulo 35,
        // gradiente largura 4 em +12, rotulos a cada ~34 px
        {
            let (titulo, rotulos, paradas): (&str, [&str; 4], [(f32, Cor); 5]) = match (camada, is_ja_ui()) {
                (1, true) => ("気温", ["30°", "20°", "10°", "0°"], [(0.0, rgb(235, 90, 70, 0.95)), (0.35, rgb(245, 190, 70, 0.95)), (0.6, rgb(90, 200, 120, 0.95)), (0.85, rgb(80, 180, 220, 0.95)), (1.0, rgb(70, 120, 230, 0.95))]),
                (2, true) => ("風", ["10 m/s", "7 m/s", "3 m/s", "0 m/s"], [(0.0, rgb(235, 110, 70, 0.95)), (0.4, rgb(245, 200, 80, 0.95)), (0.65, rgb(120, 200, 160, 0.95)), (0.85, rgb(140, 204, 255, 0.95)), (1.0, rgb(100, 160, 240, 0.95))]),
                (3, true) => ("大気質", ["150", "100", "50", "0"], [(0.0, rgb(168, 80, 163, 0.95)), (0.35, rgb(217, 96, 41, 0.95)), (0.6, rgb(244, 226, 56, 0.95)), (0.85, rgb(160, 220, 110, 0.95)), (1.0, rgb(115, 212, 107, 0.95))]),
                (_, true) => ("降水量", ["極端に多い", "多い", "中程度", "少ない"], [(0.0, rgb(255, 255, 213, 0.98)), (0.22, rgb(254, 254, 82, 0.98)), (0.42, rgb(239, 232, 53, 0.98)), (0.68, rgb(153, 147, 193, 0.98)), (1.0, rgb(61, 111, 249, 0.98))]),
                (1, false) => ("Temperature", ["30°", "20°", "10°", "0°"], [(0.0, rgb(235, 90, 70, 0.95)), (0.35, rgb(245, 190, 70, 0.95)), (0.6, rgb(90, 200, 120, 0.95)), (0.85, rgb(80, 180, 220, 0.95)), (1.0, rgb(70, 120, 230, 0.95))]),
                (2, false) => ("Wind", ["10 m/s", "7 m/s", "3 m/s", "0 m/s"], [(0.0, rgb(235, 110, 70, 0.95)), (0.4, rgb(245, 200, 80, 0.95)), (0.65, rgb(120, 200, 160, 0.95)), (0.85, rgb(140, 204, 255, 0.95)), (1.0, rgb(100, 160, 240, 0.95))]),
                (3, false) => ("Air Quality", ["150", "100", "50", "0"], [(0.0, rgb(168, 80, 163, 0.95)), (0.35, rgb(217, 96, 41, 0.95)), (0.6, rgb(244, 226, 56, 0.95)), (0.85, rgb(160, 220, 110, 0.95)), (1.0, rgb(115, 212, 107, 0.95))]),
                _ => ("Precipitation", ["Extreme", "Heavy", "Moderate", "Light"], [(0.0, rgb(255, 255, 213, 0.98)), (0.22, rgb(254, 254, 82, 0.98)), (0.42, rgb(239, 232, 53, 0.98)), (0.68, rgb(153, 147, 193, 0.98)), (1.0, rgb(61, 111, 249, 0.98))]),
            };
            let lg = rf(r.left + 8.0, r.top + 46.0, r.left + 96.0, r.top + 214.0);
            if lg.bottom < r.bottom - 116.0 {
                fill(rf(lg.left, lg.top + 1.0, lg.right, lg.bottom + 1.5), rgb(0, 0, 0, 0.25), 10.0);
                fill(lg, rgb(62, 61, 64, 0.94), 10.0);
                fill(rf(lg.left, lg.top, lg.right, lg.top + 35.0), rgb(55, 54, 57, 0.94), 10.0);
                fill(rf(lg.left, lg.top + 25.0, lg.right, lg.top + 35.0), rgb(55, 54, 57, 0.94), 0.0);
                text(titulo, tf("legend"), rf(lg.left + 10.0, lg.top + 8.0, lg.right - 4.0, lg.top + 32.0), rgb(255, 255, 255, 1.0));
                line(pt(lg.left, lg.top + 35.0), pt(lg.right, lg.top + 35.0), rgb(255, 255, 255, 0.14), 1.0);
                let gb = rf(lg.left + 12.0, lg.top + 51.0, lg.left + 16.0, lg.bottom - 11.0);
                if let Some(lg2) = linear(rt(), &paradas, pt(gb.left, gb.top), pt(gb.left, gb.bottom)) {
                    rt().FillRoundedRectangle(&rr(gb, 2.0, 2.0), &lg2);
                }
                for (i, nome) in rotulos.iter().enumerate() {
                    // inicios medidos: legenda+47, +82, +114, +148 (passo ~34)
                    let yy = lg.top + 45.0 + i as f32 * 34.0;
                    text(nome, tf("tiny_l"), rf(gb.right + 8.0, yy, lg.right - 2.0, yy + 18.0), rgb(255, 255, 255, 0.78));
                }
            }
        }
        // scrubber de 12 h (todas as camadas, incl. precipitacao): caixa
        // 407x87 a esq.+10/base-25, fundo escuro, titulo, data, pausa/play,
        // trilho 386x4, 7 rotulos de 2 em 2 h (janela -2..+10, "現在" o 2o)
        {
            let sw = (ow - 20.0).min(407.0);
            let trr = rf(r.left + 10.0, r.bottom - 25.0 - 87.0, r.left + 10.0 + sw, r.bottom - 25.0);
            fill(rf(trr.left, trr.top + 1.0, trr.right, trr.bottom + 1.5), rgb(0, 0, 0, 0.28), 10.0);
            fill(trr, rgb(52, 50, 53, 0.95), 10.0);
            // botao pausa/play: disco d30 a +15..+45
            let pc = pt(trr.left + 30.0, trr.top + 30.0);
            circle(pc, 15.0, rgb(255, 255, 255, 0.14), true, 0.0);
            if a().mapa_play {
                fill(rf(pc.x - 5.0, pc.y - 6.0, pc.x - 1.5, pc.y + 6.0), rgb(255, 255, 255, 0.95), 1.0);
                fill(rf(pc.x + 1.5, pc.y - 6.0, pc.x + 5.0, pc.y + 6.0), rgb(255, 255, 255, 0.95), 1.0);
            } else {
                fill_poly(&[pt(pc.x - 4.0, pc.y - 6.5), pt(pc.x - 4.0, pc.y + 6.5), pt(pc.x + 6.5, pc.y)], rgb(255, 255, 255, 0.95));
            }
            hit(57, 0, rf(pc.x - 17.0, pc.y - 17.0, pc.x + 17.0, pc.y + 17.0));
            let titulo = if is_ja_ui() { "これから12時間の天気予報" } else if comum::idioma::en() { "Next 12 Hours" } else { "Próximas 12 horas" };
            text(titulo, tf("legend"), rf(trr.left + 54.0, trr.top + 13.0, trr.right - 10.0, trr.top + 33.0), rgb(255, 255, 255, 1.0));
            // chevron de abrir/fechar ao fim do titulo
            let chw = text_w(tf("legend"), titulo);
            let chx = trr.left + 54.0 + chw + 10.0;
            let chy = trr.top + 23.0;
            strokes(
                &[(pt(chx - 4.0, chy - 2.5), pt(chx, chy + 1.5)), (pt(chx, chy + 1.5), pt(chx + 4.0, chy - 2.5)), (pt(chx - 4.0, chy + 3.5), pt(chx, chy - 0.5)), (pt(chx, chy - 0.5), pt(chx + 4.0, chy + 3.5))],
                rgb(255, 255, 255, 0.75),
                1.4,
            );
            // janela: comeca 2 h antes da hora atual cheia; data = dia do inicio
            let off = pl.wx.off;
            let local_h = ((now + off as f64) / 3600.0).floor();
            let inicio = local_h * 3600.0 - 7200.0 - off as f64;
            let (yy, mm, dd, wd) = local_ymd(inicio, off);
            let data = if is_ja_ui() {
                let nomes = ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"];
                format!("{yy}年{mm}月{dd}日 {}", nomes[wd.clamp(0, 6) as usize])
            } else {
                format!("{mm}/{dd}/{yy}")
            };
            text(&data, tf("tiny_l"), rf(trr.left + 54.0, trr.top + 32.0, trr.right - 10.0, trr.top + 48.0), rgb(255, 255, 255, 0.62));
            // trilho: x+11, largura sw-21 (386 em 407), y+57, altura 4
            let bx0 = trr.left + 11.0;
            let bx1 = trr.right - 10.0;
            let by = trr.top + 57.0;
            let xh = |h: f32| bx0 + 47.0 + (bx1 - bx0 - 94.0) * (h + 2.0) / 12.0;
            line(pt(bx0, by), pt(bx1, by), rgb(65, 65, 70, 1.0), 4.0);
            let sel_x = xh(a().mapa_hora_f.clamp(-2.0, 10.0));
            line(pt(bx0, by), pt(sel_x, by), rgb(226, 226, 228, 1.0), 4.0);
            // corte na posicao "現在"
            line(pt(xh(0.0), by - 3.0), pt(xh(0.0), by + 3.0), rgb(52, 50, 53, 1.0), 2.0);
            circle(pt(sel_x, by), 4.0, rgb(255, 255, 255, 1.0), true, 0.0);
            for i in 0..7 {
                let h = -2.0 + i as f32 * 2.0;
                let x = xh(h);
                let lab = if i == 1 {
                    if is_ja_ui() { "現在".to_string() } else { tr("Agora") }
                } else {
                    hour_of(inicio + i as f64 * 7200.0, off)
                };
                let cor = if i == 1 { rgb(255, 255, 255, 1.0) } else { rgb(255, 255, 255, 0.55) };
                text(&lab, tf("tiny"), rf(x - 24.0, by + 8.0, x + 24.0, by + 24.0), cor);
            }
            a().g_map_scrub = Some(rf(bx0, trr.top, bx1, trr.bottom));
            for h in -2..=10 {
                let x = xh(h as f32);
                let meia = (bx1 - bx0 - 94.0) / 24.0;
                hit(52, h, rf(x - meia, trr.top + 44.0, x + meia, trr.bottom));
            }
        }
        // menu de camadas (sobre os controles, a esquerda do botao)
        if a().mapa_menu {
            let nomes: [&str; 4] = if is_ja_ui() {
                ["降水", "気温", "風", "大気質"]
            } else if comum::idioma::en() {
                ["Precipitation", "Temperature", "Wind", "Air Quality"]
            } else {
                ["Precipitação", "Temperatura", "Vento", "Ar"]
            };
            let mw = 132.0f32;
            let mr = rf(ctl_x - mw - 8.0, r.top + 46.0, ctl_x - 8.0, r.top + 46.0 + 4.0 * 32.0 + 8.0);
            fill(rf(mr.left, mr.top + 1.0, mr.right, mr.bottom + 1.5), rgb(0, 0, 0, 0.3), 10.0);
            fill(mr, rgb(52, 50, 53, 0.97), 10.0);
            for (i, nome) in nomes.iter().enumerate() {
                let row = rf(mr.left + 4.0, mr.top + 4.0 + i as f32 * 32.0, mr.right - 4.0, mr.top + 36.0 + i as f32 * 32.0);
                if camada == i as i32 {
                    fill(row, rgb(255, 255, 255, 0.14), 7.0);
                    strokes(
                        &[(pt(row.left + 10.0, (row.top + row.bottom) / 2.0), pt(row.left + 14.0, (row.top + row.bottom) / 2.0 + 4.0)), (pt(row.left + 14.0, (row.top + row.bottom) / 2.0 + 4.0), pt(row.left + 21.0, (row.top + row.bottom) / 2.0 - 5.0))],
                        rgb(255, 255, 255, 0.95),
                        1.8,
                    );
                }
                text(nome, tf("pill"), rf(row.left + 28.0, row.top, row.right - 6.0, row.bottom), rgb(255, 255, 255, 0.95));
                hit(50, i as i32, row);
            }
        }
    }
    if ok {
        unsafe {
            rt().PopLayer();
        }
    }
    stroke_rect(rf(r.left + 0.25, r.top + 0.25, r.right - 0.25, r.bottom - 0.25), rgb(0, 0, 0, 0.22), clip - 0.2, 1.0);
    unsafe {
        // atribuicao no canto inferior esquerdo, sob o scrubber (Ventura)
        let at = if is_ja_ui() { "マップデータ" } else { "Map data" };
        text(at, tf("tiny_l"), rf(r.left + 10.0, r.bottom - 20.0, r.left + 110.0, r.bottom - 4.0), rgb(255, 255, 255, 0.6));
    }
    a().g_overlay_rect = Some(r);
}

// ---------------------------------------------------------------- popovers de detalhe (modelo Ventura)
// Medidas tiradas da referencia do app Tempo do macOS Ventura (1 px = 1 pt):
// largura 320, raio 14, cabecalho no topo+18, faixa de 7 dias (centros x=esq+30.5+45.6*i,
// letras em topo+43, numeros em topo+70.5 com circulo r=15), linha de data em topo+98.5
// (botoes 26x22 em esq+68.5 / dir-68.5), divisor em topo+119, area de conteudo em topo+122.
// O bico (\("boca"\)) fica sempre no MEIO da aresta escolhida (13 de comprimento, 10 de meia-base):
// o popover e posicionado ao lado do cartao (ou acima/abaixo quando nao cabe ao lado).

const POP_W: f32 = 320.0;
/// Raio do balao: Tahoe/GG r=20 continuo (ipsw AppKit), Ventura/Sequoia r=10.
fn pop_r() -> f32 {
    if pop_azul() { 20.0 } else { 10.0 }
}
const POP_MAX_H: f32 = 640.0;
const POP_MARGIN: f32 = 22.0; // margem transparente (sombra) em volta do corpo, pt // maximo 320x640pt (Tahoe/GG container; Ventura idem)
/// DetailChartStyle.height=240 / smallChartHeight=180 (getter Tahoe/Sequoia).
/// Grafico unico: placa 240 = rotulo superior 29 + plot 188 + rotulo X 23.
/// Dois graficos (precipitacao Tahoe): placa 180 cada (medido abs 208-388 e 440-620,
/// plot de intensidade 215-355=140, plot de chance 453-571=118).
const POP_CHART_H: f32 = 240.0;
const POP_CHART_SMALL_H: f32 = 180.0;
const POP_PLOT_H: f32 = POP_CHART_H - 52.0; // 188
/// margem interna: Ventura 20pt medido; Sequoia leadingPadding=10 (SEQ-140/151),
/// Tahoe 10 medido, GG padding10 (GG-219). Nao e substituicao: sao constantes por geracao.
fn pop_in() -> f32 {
    if is_leopard() { 20.0 } else { 10.0 }
}
/// largura atual do balao: 320 normal, 260 estreito (medido Ventura; interno escala)
fn pop_w_cur() -> f32 {
    let w = a().pop_w;
    if w > 200.0 { w } else { POP_W }
}
fn pop_k() -> f32 { pop_w_cur() / POP_W }
/// margem do corpo (Daily Summary): Ventura 16 (260pt -> 13 = 16*260/320, medido),
/// Sequoia 20 (platter10 + inset10, SEQ-170), Tahoe 10 medido, GG 10 (inset nao fechado)
fn pop_body_in() -> f32 {
    if is_leopard() { 16.0 * pop_k() } else if is_seq() { 20.0 } else { 10.0 }
}
fn pop_body_w() -> f32 { pop_w_cur() - 2.0 * pop_body_in() }
/// deslocamento vertical do conteudo: o cabecalho Tahoe e 41pt mais alto (divisor 160 vs 119);
/// sem faixa de dias, so o titulo desce 12pt (25.5 vs 13)
fn pop_dy_of(with_strip: bool) -> f32 {
    if is_leopard() {
        0.0
    } else if with_strip {
        41.0
    } else {
        12.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PopSide {
    Left,
    Right,
    Top,
    Bottom,
}

struct PopInfo {
    r: RectF,
}

fn local_ymd(unix: f64, off: i64) -> (i32, i32, i32, i32) {
    let days = ((unix + off as f64) / 86400.0).floor() as i64;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = if m <= 2 { y + 1 } else { y };
    let wd = (days + 4).rem_euclid(7) as i32;
    (y as i32, m as i32, d as i32, wd)
}

fn is_ja_ui() -> bool {
    idioma::month_name(1, false).ends_with('月')
}

fn hm_h(t: f32) -> String {
    let mins = (t * 60.0).round() as i32;
    format!("{}:{:02}", (mins / 60).rem_euclid(24), mins % 60)
}

fn hour_axis_labels() -> [&'static str; 4] {
    if is_ja_ui() {
        ["0時", "6時", "12時", "18時"]
    } else {
        ["12AM", "6AM", "12PM", "6PM"]
    }
}

/// cor da escala do indice UV (verde -> amarelo -> laranja -> vermelho -> magenta -> roxo)
fn uv_scale_color(v: f32) -> Cor {
    let stops: [(f32, [f32; 3]); 9] = [
        (0.0, [52.0, 199.0, 89.0]),
        (2.9, [190.0, 220.0, 60.0]),
        (3.0, [255.0, 214.0, 10.0]),
        (5.0, [255.0, 196.0, 10.0]),
        (6.0, [255.0, 159.0, 10.0]),
        (7.0, [255.0, 115.0, 45.0]),
        (8.0, [255.0, 69.0, 58.0]),
        (10.0, [224.0, 64.0, 170.0]),
        (12.0, [176.0, 90.0, 250.0]),
    ];
    let x = v.clamp(0.0, 12.0);
    let mut i = 0usize;
    while i + 2 < stops.len() && x > stops[i + 1].0 {
        i += 1;
    }
    let (x0, c0) = stops[i];
    let (x1, c1) = stops[i + 1];
    let t = ((x - x0) / (x1 - x0).max(1e-4)).clamp(0.0, 1.0);
    rgb(
        (c0[0] + (c1[0] - c0[0]) * t).round() as i32,
        (c0[1] + (c1[1] - c0[1]) * t).round() as i32,
        (c0[2] + (c1[2] - c0[2]) * t).round() as i32,
        1.0,
    )
}

fn uv_day_key(wy: &Wx, k: usize) -> i64 {
    let base = wy.days.first().map(|d| d.t).unwrap_or_else(now_unix);
    ((base + k as f64 * 86400.0 + wy.off as f64) / 86400.0).floor() as i64
}

/// indices em wy.hours para cada hora local (0..23) do dia k
fn hours_of_day(wy: &Wx, k: usize) -> [Option<usize>; 24] {
    let key = uv_day_key(wy, k);
    let mut out = [None; 24];
    for (i, h) in wy.hours.iter().enumerate() {
        let days = ((h.t + wy.off as f64) / 86400.0).floor() as i64;
        if days == key {
            let hr = (((h.t + wy.off as f64).rem_euclid(86400.0)) / 3600.0).round() as i32;
            if (0..24).contains(&hr) && out[hr as usize].is_none() {
                out[hr as usize] = Some(i);
            }
        }
    }
    out
}

/// valores horarios do dia (0..23) + hora 24 (0h do dia seguinte); usa fallback onde nao ha hora
fn vals_for(wy: &Wx, k: usize, get: impl Fn(&HourW) -> f32, fb: impl Fn(f32) -> f32) -> [f32; 25] {
    let s = hours_of_day(wy, k);
    let mut v = [0f32; 25];
    for h in 0..24 {
        v[h] = match s[h] {
            Some(i) => get(&wy.hours[i]),
            None => fb(h as f32),
        };
    }
    let ns = hours_of_day(wy, k + 1);
    v[24] = match ns[0] {
        Some(i) => get(&wy.hours[i]),
        None => {
            let d = v[23] - v[22];
            v[23] + d * 0.4
        }
    };
    v
}

fn bell_temp(lo: f32, hi: f32, h: f32) -> f32 {
    // senoide assimetrica: minimo por volta das 5h, maximo por volta das 15h (suave, sem patamar)
    let h = h.rem_euclid(24.0);
    let w = if (5.0..=15.0).contains(&h) {
        0.5 - 0.5 * (PIF * (h - 5.0) / 10.0).cos()
    } else {
        let since = if h > 15.0 { h - 15.0 } else { h + 9.0 };
        0.5 + 0.5 * (PIF * (since / 14.0).min(1.0)).cos()
    };
    lo + (hi - lo) * w
}

fn temp_vals(wy: &Wx, k: usize) -> [f32; 25] {
    let d = wy.days.get(k).cloned().unwrap_or_default();
    let (lo, hi) = (d.lo, d.hi);
    vals_for(wy, k, |h| h.temp, move |h| bell_temp(lo, hi, h))
}

/// curva suave (Catmull-Rom) sobre os 25 pontos horarios -> 145 pontos (hora, valor)
fn catmull_dense(vals: &[f32; 25]) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(24 * 6 + 1);
    for i in 0..24usize {
        let p0 = vals[i.saturating_sub(1)];
        let p1 = vals[i];
        let p2 = vals[i + 1];
        let p3 = vals[(i + 2).min(24)];
        for j in 0..6 {
            let t = j as f32 / 6.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let v = 0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            out.push((i as f32 + t, v));
        }
    }
    out.push((24.0, vals[24]));
    out
}

fn val_at_hour(vals: &[f32; 25], h: f32) -> f32 {
    let h = h.clamp(0.0, 24.0);
    let i = (h.floor() as usize).min(23);
    let f = h - i as f32;
    vals[i] + (vals[i + 1] - vals[i]) * f
}

fn wrap_lines(fmt: &IDWriteTextFormat, txt: &str, max_w: f32) -> Vec<String> {
    // quebra japonesa: nao comecar linha com pontuacao de fecho nem kana pequeno
    // (kinsoku) e preferir quebrar apos particula/pontuacao a partir a palavra
    // (ex. 260pt: "12 km/h\u{3067}\u{3059}\u{3002}" nao vira "...\u{3067} / \u{3059}\u{3002}...")
    let no_start = |c: char| "。、！？：；）」』】ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮー・".contains(c);
    let good_after = |c: char| "。、！？：；）」』】 はがをにへとでもやの".contains(c);
    let mut lines: Vec<String> = Vec::new();
    for para in txt.split('\n') {
        let mut cur = String::new();
        for ch in para.chars() {
            let mut test = cur.clone();
            test.push(ch);
            if !cur.is_empty() && text_w(fmt, &test) > max_w {
                // melhor ponto de quebra dentro dos ultimos 14 caracteres:
                // apos pontuacao/particula, com a cauda cabendo na linha nova
                let chars: Vec<(usize, char)> = cur.char_indices().collect();
                let mut best: Option<usize> = None;
                for (idx, (pos, c)) in chars.iter().enumerate() {
                    if idx == 0 || chars.len() - idx > 14 {
                        continue;
                    }
                    if !good_after(*c) {
                        continue;
                    }
                    let cut = pos + c.len_utf8();
                    if cut >= cur.len() {
                        continue;
                    }
                    let tail = format!("{}{}", &cur[cut..], ch);
                    if tail.chars().next().is_some_and(no_start) {
                        continue;
                    }
                    if text_w(fmt, &tail) <= max_w {
                        best = Some(cut);
                    }
                }
                if let Some(cut) = best {
                    lines.push(cur[..cut].trim_end().to_string());
                    cur = format!("{}{}", &cur[cut..], ch);
                    continue;
                }
                if no_start(ch) {
                    // kinsoku: leva o caractere anterior junto (2 se for kana,
                    // para nao partir "desu" em "de / su.")
                    let mut tail: Vec<char> = cur.chars().rev().take(2).collect();
                    tail.reverse();
                    let take = if tail.len() == 2 && tail.iter().all(|c| ('\u{3041}'..='\u{3096}').contains(c)) { 2 } else { 1 };
                    let cut = cur.len() - tail[tail.len() - take..].iter().map(|c| c.len_utf8()).sum::<usize>();
                    if cut > 0 {
                        lines.push(cur[..cut].to_string());
                        cur = format!("{}{}", &cur[cut..], ch);
                        continue;
                    }
                }
                if let Some(pos) = cur.rfind(' ') {
                    if pos > 0 && (ch.is_ascii_alphanumeric() || ch == '.' || ch == ',' || ch == '(') {
                        let tail = cur[pos + 1..].to_string();
                        lines.push(cur[..pos].to_string());
                        cur = tail;
                        cur.push(ch);
                        continue;
                    }
                }
                lines.push(cur);
                cur = String::new();
                cur.push(ch);
            } else {
                cur = test;
            }
        }
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

unsafe fn fill_poly_b(pts: &[Ponto], b: &ID2D1Brush) {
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
        let _ = rt().FillGeometry(&g, b, None);
    }
}

/// contorno unico do balao: retangulo arredondado + bico (protrusao al, base 2*ar) numa so path
fn pop_contour(r: RectF, rad: f32, side: PopSide, ax: f32, ay: f32, ar: f32, al: f32) -> Vec<Ponto> {
    // contorno comum (comum::popover): bico CoreUI 3 addArc, 4 lados
    let s = match side {
        PopSide::Left => comum::popover::Side::Left,
        PopSide::Right => comum::popover::Side::Right,
        PopSide::Top => comum::popover::Side::Top,
        PopSide::Bottom => comum::popover::Side::Bottom,
    };
    comum::popover::contour((r.left, r.top, r.right, r.bottom), rad, s, ax, ay, ar, al, al >= 12.0)
        .into_iter()
        .map(|(x, y)| pt(x, y))
        .collect()
}

/// desenha a moldura do popover (sombra, vidro, bico no meio da aresta, cabecalho, faixa de 7 dias,
/// navegacao de data e divisor) e devolve o retangulo e o intervalo de dias mostrado
#[allow(clippy::too_many_arguments)]
fn pop_begin(_sz: D2D_SIZE_F, wy: &Wx, ph: f32, icon: &str, title: &str, dk: i32, with_strip: bool) -> PopInfo {
    let n = wy.days.len().max(1);
    let sel = dk.clamp(0, n as i32 - 1) as usize;
    let mut pw = POP_W;
    let dy = pop_dy_of(with_strip);
    a().pop_dy = dy;
    let ph_full = (ph + dy).max(140.0);
    let ph = ph_full.min(POP_MAX_H);
    a().pop_full_h = ph_full;
    a().pop_vis_h = ph;
    let maxs = (ph_full - ph).max(0.0);
    a().pop_scroll = a().pop_scroll.clamp(0.0, maxs);
    let tile = a().g_pop_tile.unwrap_or_else(|| rf(120.0, 120.0, 240.0, 180.0));
    // area util do monitor (em coordenadas logicas do cliente da janela principal): o balao pode
    // sair da janela do Tempo, como um NSPopover; so nao pode esconder o item clicado
    let main_h = wnd();
    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(main_h, &mut origin);
    }
    let dpi_scale = sc().max(0.5);
    let mut work = rf(-origin.x as f32 / dpi_scale, -origin.y as f32 / dpi_scale, 1920.0, 1080.0);
    unsafe {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(main_h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            work = rf(
                (mi.rcWork.left - origin.x) as f32 / dpi_scale,
                (mi.rcWork.top - origin.y) as f32 / dpi_scale,
                (mi.rcWork.right - origin.x) as f32 / dpi_scale,
                (mi.rcWork.bottom - origin.y) as f32 / dpi_scale,
            );
        }
    }
    // estreito 260pt quando nao cabe 320 ao lado mas cabe 260 (interno escala por pop_k)
    {
        let sr0 = work.right - tile.right;
        let sl0 = tile.left - work.left;
        let side_max = sr0.max(sl0);
        if (side_max < POP_W + 14.0 && side_max >= 260.0 + 14.0) || (work.right - work.left) < 360.0 {
            pw = 260.0;
        }
    }
    if a().pop_forcar_w > 0.0 {
        pw = a().pop_forcar_w; // teste: --pop-w (ver main)
    }
    a().pop_w = pw;
    let (tcx, tcy) = ((tile.left + tile.right) * 0.5, (tile.top + tile.bottom) * 0.5);
    let gap = if pop_azul() { 14.0f32 } else { 12.5 }; // borda do item -> balao (ponta do bico a 1pt do item)
    let need_h = pw + gap;
    let need_v = ph + gap;
    let sa = tile.top - work.top;
    let sb = work.bottom - tile.bottom;
    let sr = work.right - tile.right;
    let sl = tile.left - work.left;
    let max_l = (work.right - pw).max(work.left);
    let max_t = (work.bottom - ph).max(work.top);
    let side;
    let left;
    let top;
    // teste --pop-side: forca bico no topo (balao abaixo) ou embaixo (balao acima);
    // so o clamp na area util segura o balao na tela, sem trocar de lado
    if a().pop_forcar_side == 1 {
        side = PopSide::Top;
        top = (tile.bottom + gap).clamp(work.top, max_t);
        left = (tcx - pw * 0.5).clamp(work.left, max_l);
    } else if a().pop_forcar_side == 2 {
        side = PopSide::Bottom;
        top = (tile.top - gap - ph).clamp(work.top, max_t);
        left = (tcx - pw * 0.5).clamp(work.left, max_l);
    } else if sr >= need_h {
        side = PopSide::Left;
        left = tile.right + gap;
        top = (tcy - ph * 0.5).clamp(work.top, max_t);
    } else if sl >= need_h {
        side = PopSide::Right;
        left = tile.left - gap - pw;
        top = (tcy - ph * 0.5).clamp(work.top, max_t);
    } else if sb >= need_v {
        side = PopSide::Top;
        top = tile.bottom + gap;
        left = (tcx - pw * 0.5).clamp(work.left, max_l);
    } else if sa >= need_v {
        side = PopSide::Bottom;
        top = tile.top - gap - ph;
        left = (tcx - pw * 0.5).clamp(work.left, max_l);
    } else {
        let m = sa.max(sb).max(sr).max(sl);
        if m == sa {
            side = PopSide::Bottom;
            top = (tile.top - gap - ph).clamp(work.top, max_t);
            left = (tcx - pw * 0.5).clamp(work.left, max_l);
        } else if m == sb {
            side = PopSide::Top;
            top = (tile.bottom + gap).clamp(work.top, max_t);
            left = (tcx - pw * 0.5).clamp(work.left, max_l);
        } else if m == sr {
            side = PopSide::Left;
            left = (tile.right + gap).clamp(work.left, max_l);
            top = (tcy - ph * 0.5).clamp(work.top, max_t);
        } else {
            side = PopSide::Right;
            left = (tile.left - gap - pw).clamp(work.left, max_l);
            top = (tcy - ph * 0.5).clamp(work.top, max_t);
        }
    }
    let r = rf(left, top, left + pw, top + ph);
    // alvo offscreen do balao (janela propria em camadas, pode ficar fora da janela principal)
    let margin = POP_MARGIN;
    let wpx = (((pw + 2.0 * margin) * dpi_scale).round() as u32).max(8);
    let hpx = (((ph + 2.0 * margin) * dpi_scale).round() as u32).max(8);
    let dst_x = origin.x + ((r.left - margin) * dpi_scale).round() as i32;
    let dst_y = origin.y + ((r.top - margin) * dpi_scale).round() as i32;
    a().pop_tx = margin - r.left;
    a().pop_ty = margin - r.top;
    if let Some(off) = app2d::offscreen_begin(wpx, hpx, 96.0 * dpi_scale, margin - r.left, margin - r.top) {
        a().pop_off = Some(off);
        a().pop_dst = Some((dst_x, dst_y));
    }
    a().pop_drawing = true;
    let white = pop_ink(1.0);
    // bico: Tahoe protrusao 13 base 27.5 (ipsw); Ventura protrusao 11.5 base 28
    let (ar, al) = if pop_azul() { (13.75f32, 13.0f32) } else { (14.0, 11.5) };
    // o bico aponta para o centro do cartao ancorado (limitado pelos cantos)
    let inset = pop_r() + ar;
    let (ax, ay) = match side {
        PopSide::Left => (r.left, tcy.clamp(r.top + inset, r.bottom - inset)),
        PopSide::Right => (r.right, tcy.clamp(r.top + inset, r.bottom - inset)),
        PopSide::Top => (tcx.clamp(r.left + inset, r.right - inset), r.top),
        PopSide::Bottom => (tcx.clamp(r.left + inset, r.right - inset), r.bottom),
    };
    let contour = pop_contour(r, pop_r(), side, ax, ay, ar, al);
    // sombra suave dentro da margem transparente de 22 (corpo 320 legivel, margem nao e corpo)
    for k in [12.0f32, 9.0, 6.0, 3.0] {
        let sr = inflate(rf(r.left, r.top + 1.5, r.right, r.bottom + 1.5), k);
        let sc = pop_contour(sr, pop_r() + k, side, ax, ay + 1.5, ar + k * 0.5, al + k);
        unsafe {
            br().SetColor(&rgb(0, 0, 0, 0.045));
            fill_poly_b(&sc, br());
        }
    }
    // corpo: mesmo material do menu de contexto (comum::popover::material,
    // tinta do backdrop + frontal do menu; menu_vidro = vidro claro)
    unsafe {
        // veu so com o vidro do Shell confirmado atras (pop_ext); sem ele, material regular
        let clear = a().pop_ext;
        let (f, _b) = comum::popover::material(dark(), clear);
        br().SetColor(&col(f.0, f.1, f.2, f.3));
        fill_poly_b(&contour, br());
        if clear {
            // bico fora do vidro do Shell: material regular so no bico,
            // para nao ficar transparente sem backdrop (blur segue pendente)
            let beak: Vec<Ponto> = contour
                .iter()
                .cloned()
                .filter(|q| q.x < r.left - 0.5 || q.x > r.right + 0.5 || q.y < r.top - 0.5 || q.y > r.bottom + 0.5)
                .collect();
            if beak.len() >= 3 {
                let (bf, _bb) = comum::popover::material(dark(), false);
                br().SetColor(&col(bf.0, bf.1, bf.2, bf.3));
                fill_poly_b(&beak, br());
            }
        }
    }
    // contorno unico (corpo + bico) com filete claro
    let mut segs: Vec<(Ponto, Ponto)> = contour.windows(2).map(|w| (w[0], w[1])).collect();
    if let (Some(f), Some(l)) = (contour.first(), contour.last()) {
        segs.push((*l, *f));
    }
    {
        // veu so com o vidro do Shell confirmado atras (pop_ext); sem ele, material regular
        let clear = a().pop_ext;
        let (_f, bd) = comum::popover::material(dark(), clear);
        strokes(&segs, col(bd.0, bd.1, bd.2, bd.3), 0.9);
    }
    a().g_pop_rect = Some(r);

    // cabecalho: icone + titulo centralizados
    // titulo: glifo Tahoe y25.5-36.4, Ventura y13-25; icone-texto 6-7pt
    let tw = text_w(tf("pop_header_l"), title);
    let cx = r.left + pw * 0.5;
    let ix = cx - (tw + 16.0) * 0.5;
    let tx = ix + 16.0;
    let (icy, tty) = if is_leopard() { (19.0f32, 8.0f32) } else { (31.0, 20.5) };
    unsafe {
        hdr_icon(icon, ix, r.top + icy, pop_ink(0.95));
    }
    text(title, tf("pop_header_l"), rf(tx, r.top + tty, tx + tw + 4.0, r.top + tty + 21.0), white);

    if with_strip {
        // faixa de dias: Tahoe 8 colunas passo 40 (centros 23.6..303.6), Ventura 7 passo 45 (31..301)
        let azul = pop_azul();
        let k = pop_k();
        // Sequoia: passo 40, centros 25+40i (SEQ-142); Tahoe 40/23.6 medido; Ventura 45/31
        let n_show = n.min(if is_leopard() { 7 } else { 8 });
        let start = sel.saturating_sub(n_show / 2).min(n.saturating_sub(n_show));
        let (step, base_x) = if is_seq() {
            (40.0 * k, r.left + 25.0 * k)
        } else if azul {
            (40.0 * k, r.left + 23.6 * k)
        } else {
            (45.0 * k, r.left + 31.0 * k)
        };
        let (week_y, circ_y) = if is_leopard() { (36.0f32, 71.0f32) } else { (72.0, 107.3) };
        for i in 0..n_show {
            let k = start + i;
            let bt = wy.days.get(k).map(|d| d.t).unwrap_or_else(|| wy.days.first().map(|d| d.t).unwrap_or(0.0) + k as f64 * 86400.0);
            let (_, _, dnum, wd) = local_ymd(bt, wy.off);
            let cx = base_x + step * i as f32;
            let letter: String = idioma::day_name(wd, 1).chars().next().map(|c| c.to_string()).unwrap_or_default();
            text(&letter, tf("pop_week"), rf(cx - step * 0.5, r.top + week_y, cx + step * 0.5, r.top + week_y + 15.0), pop_ink(0.78));
            let cc = pt(cx, r.top + circ_y);
            if k == sel {
                let c = if k == 0 { rgb(100, 190, 250, 1.0) } else if dark() { pop_ink(0.96) } else { rgb(0, 0, 0, 0.16) };
                circle(cc, 15.0, c, true, 0.0);
            }
            let tc = if k == sel {
                rgb(26, 28, 34, 1.0)
            } else if k == 0 {
                rgb(92, 196, 242, 1.0)
            } else {
                pop_ink(0.94)
            };
            text(&format!("{dnum}"), tf("pop_wdnum"), rf(cx - step * 0.5, cc.y - 10.0, cx + step * 0.5, cc.y + 11.0), tc);
            hit(22, k as i32, rf(cx - step * 0.5, r.top + week_y - 3.0, cx + step * 0.5, cc.y + 17.0));
        }
        // linha de data: botoes Tahoe 34.5x24.5 y125.5-149 margem 10; Ventura 26x20 x36-62/258-284 y89-109
        let cy = r.top + if is_leopard() { 99.0 } else { 137.25 };
        let bt = wy.days.get(sel).map(|d| d.t).unwrap_or_else(|| wy.days.first().map(|d| d.t).unwrap_or(0.0) + sel as f64 * 86400.0);
        let (yy, mm, dd, wd) = local_ymd(bt, wy.off);
        let mn = idioma::month_name(mm, false);
        let date_s = if mn.ends_with('月') {
            format!("{}年{}月{}日 {}", yy, mm, dd, idioma::day_name(wd, 0))
        } else {
            format!("{}, {} {}, {}", idioma::day_name(wd, 0), mn, dd, yy)
        };
        text(&date_s, tf("pop_date"), rf(r.left + 52.0, cy - 12.0, r.right - 52.0, cy + 12.0), white);
        for (lado, en, kind) in [(0i32, sel > 0, 20i32), (1, sel + 1 < n, 21)] {
            let k = pop_k();
            let (bx, bw2, bh2, chv) = if azul {
                (if lado == 0 { r.left + 27.25 * k } else { r.right - 27.25 * k }, 17.25 * k, 12.25f32, 6.35f32)
            } else if is_seq() {
                // botao bordered do sistema, padding horizontal 10 (SEQ-146)
                (if lado == 0 { r.left + 25.0 * k } else { r.right - 25.0 * k }, 15.0 * k, 11.0, 5.0)
            } else {
                (if lado == 0 { r.left + 49.0 * k } else { r.right - 49.0 * k }, 13.0 * k, 10.0, 4.4)
            };
            let br = rf(bx - bw2, cy - bh2, bx + bw2, cy + bh2);
            fill(br, pop_ink(if en { 0.13 } else { 0.05 }), if azul { 8.0 } else { 6.0 });
            let c = pop_ink(if en { 0.92 } else { 0.26 });
            let segs = if lado == 0 {
                vec![(pt(bx + chv * 0.5, cy - chv), pt(bx - chv * 0.6, cy)), (pt(bx - chv * 0.6, cy), pt(bx + chv * 0.5, cy + chv))]
            } else {
                vec![(pt(bx - chv * 0.5, cy - chv), pt(bx + chv * 0.6, cy)), (pt(bx + chv * 0.6, cy), pt(bx - chv * 0.5, cy + chv))]
            };
            strokes(&segs, c, 1.6);
            if en {
                hit(kind, 0, inflate(br, 5.0));
            }
        }
        // divisor: Tahoe y160 margem 16; Ventura y119
        // divisor: Tahoe/GG margem 16 (GG-219), Sequoia margem 0 (SEQ-149), Ventura y119
        let (div_y, div_m) = if azul { (160.0f32, 16.0f32) } else if is_seq() { (160.0, 0.0) } else { (119.0, 0.0) };
        line(pt(r.left + div_m, r.top + div_y), pt(r.right - div_m, r.top + div_y), pop_ink(0.16), 0.7);
    }
    let content_top = if with_strip { 122.0 } else { 44.0 } + dy;
    a().pop_content_top = content_top;
    // recorte arredondado + regiao de conteudo rolavel (roda do mouse)
    a().pop_clip = false;
    a().pop_layer = false;
    if a().pop_off.is_some() {
        let lay = unsafe { push_rr_clip(r, pop_r()) };
        let clip_rect = rf(r.left, r.top + content_top, r.right, r.bottom);
        unsafe {
            let _ = rt().PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_ALIASED);
            rt().SetTransform(&comum::mat::trans(a().pop_tx, a().pop_ty - a().pop_scroll + dy));
        }
        a().pop_clip = true;
        a().pop_layer = lay;
    }
    PopInfo { r }
}

/// desenha texto quebrado em linhas a partir de body_y (relativo ao topo do popover)
fn pop_body_lines(r: RectF, body_y: f32, lines: &[String], alpha: f32) {
    for (i, ln) in lines.iter().enumerate() {
        let y = r.top + body_y + i as f32 * 16.4;
        text(ln, tf("pop_body"), rf(r.left + pop_body_in(), y - 1.0, r.right - pop_body_in(), y + 20.0), pop_ink(alpha));
    }
}

fn pop_heading(r: RectF, body_y: f32, heading: &str) {
    text(heading, tf("pop_sect"), rf(r.left + pop_body_in(), r.top + body_y - 30.0, r.right - pop_body_in(), r.top + body_y - 4.0), pop_ink(1.0));
}

/// no eixo de temperatura (como na referencia Ventura): passo 3, topo 18, base -3; estende se preciso
fn temp_axis(lo: f32, hi: f32) -> (f32, f32, f32) {
    let mut top = 18.0f32;
    while top < hi + 1.2 {
        top += 3.0;
    }
    let mut bot = -3.0f32;
    while bot > lo - 1.2 {
        bot -= 3.0;
    }
    let step = if (top - bot) / 3.0 > 8.5 { 6.0 } else { 3.0 };
    (bot, top, step)
}

fn nice_axis(lo: f32, hi: f32, target_ticks: f32) -> (f32, f32, f32) {
    let span = (hi - lo).max(1e-3);
    let raw = span / target_ticks.max(1.0);
    let mag = 10f32.powf(raw.log10().floor());
    let norm = raw / mag;
    let step0 = if norm <= 1.0 { 1.0 } else if norm <= 2.0 { 2.0 } else if norm <= 5.0 { 5.0 } else { 10.0 };
    let step = (step0 * mag).max(1e-3);
    let bot = (lo / step).floor() * step;
    let top = (hi / step).ceil() * step;
    (bot, top.max(bot + step), step)
}

#[allow(clippy::too_many_arguments)]
fn draw_pop_chart(
    r: RectF,
    _wy: &Wx,
    _sel: usize,
    vals: &[f32; 25],
    vmin: f32,
    vmax: f32,
    tick: f32,
    line_c: Cor,
    fill_top: Cor,
    fill_bot: Cor,
    y_top_off: f32,
    past_hour: Option<f32>,
    now_dot: Option<f32>,
    sel_hour: Option<f32>,
    marks: &[(f32, String)],
    yfmt: &dyn Fn(f32) -> String,
    hour_clickable: bool,
    extra_vals: Option<&[f32; 25]>,
    extra_c: Cor,
    dashed: bool,
) {
    // plot: Tahoe x10..282, Ventura x20..260; plot 188 dentro da placa de 240
    let azul = pop_azul();
    let (x0, x1) = if azul { (r.left + 10.0, r.right - 38.0) } else if is_seq() { (r.left + 10.0, r.right - 58.0) } else { (r.left + 20.0, r.right - 60.0) };
    let ytop = r.top + y_top_off + if azul { 5.0 } else { 0.0 };
    let ybot = ytop + POP_PLOT_H;
    if azul {
        // placa do grafico: raio 8, margem horizontal 10, topo = rotulo superior 26 + margem 3
        fill(rf(r.left + 10.0, ytop - 29.0, r.right - 10.0, ybot + 23.0), pop_ink(0.07), 8.0);
    }
    let xu = |h: f32| -> f32 { x0 + (h / 24.0).clamp(0.0, 1.0) * (x1 - x0) };
    let yv = |v: f32| -> f32 { ybot - ((v - vmin) / (vmax - vmin).max(1e-4)).clamp(0.0, 1.0) * (ybot - ytop) };
    // grade: linhas de eixo 1pt tracejadas [2,2]; rotulos Y a direita, margem 6, alinhados a esquerda
    unsafe {
        if let Some(ds) = dash_style(2.0, 2.0, 1.0) {
            br().SetColor(&pop_ink(0.14));
            let mut v = vmax;
            let mut guard = 0;
            while v >= vmin - tick * 0.01 && guard < 30 {
                guard += 1;
                let y = yv(v);
                let _ = rt().DrawLine(pt(x0, y), pt(x1, y), br(), 1.0, &ds);
                v -= tick;
            }
            for i in 0..=4 {
                let x = xu(i as f32 * 6.0);
                let _ = rt().DrawLine(pt(x, ytop), pt(x, ybot), br(), 1.0, &ds);
            }
        }
    }
    let mut v = vmax;
    let mut guard = 0;
    while v >= vmin - tick * 0.01 && guard < 30 {
        guard += 1;
        let y = yv(v);
        text(&yfmt(v), tf("pop_axisr"), rf(x1 + 6.0, y - 7.0, r.right - 2.0, y + 7.0), pop_ink(0.70));
        v -= tick;
    }
    // rotulos do eixo X (caixa contida na placa)
    let xl = hour_axis_labels();
    for (i, lab) in xl.iter().enumerate() {
        let x = xu(i as f32 * 6.0);
        let bx = (x - 26.0).clamp(r.left + 2.0, r.right - 54.0);
        text(lab, tf("pop_axisc"), rf(bx, ybot + 5.0, bx + 52.0, ybot + 19.0), pop_ink(0.64));
    }
    let dense = catmull_dense(vals);
    // divide em passado (esmaecido) e futuro quando ha hora atual
    let split = past_hour.map(|ph| ph.clamp(0.0, 24.0));
    let mut past_pts: Vec<(f32, f32)> = Vec::new();
    let mut fut_pts: Vec<(f32, f32)> = Vec::new();
    for &(h, val) in &dense {
        if let Some(ph) = split {
            if h < ph - 0.001 {
                past_pts.push((h, val));
            } else if fut_pts.is_empty() {
                let bv = val_at_hour(vals, ph);
                past_pts.push((ph, bv));
                fut_pts.push((ph, bv));
                if h > ph + 0.001 {
                    fut_pts.push((h, val));
                }
            } else {
                fut_pts.push((h, val));
            }
        } else {
            fut_pts.push((h, val));
        }
    }
    unsafe {
        // preenchimentos
        let draw_fill = |pts: &[(f32, f32)], ctop: Cor, cbot: Cor, gtop: f32, gbot: f32| {
            if pts.len() < 2 {
                return;
            }
            let mut poly: Vec<Ponto> = pts.iter().map(|&(h, val)| pt(xu(h), yv(val))).collect();
            poly.push(pt(xu(pts[pts.len() - 1].0), ybot));
            poly.push(pt(xu(pts[0].0), ybot));
            if let Some(g) = linear(rt(), &[(0.0, ctop), (1.0, cbot)], pt(0.0, gtop), pt(0.0, gbot)) {
                fill_poly_b(&poly, &g);
            }
        };
        if !past_pts.is_empty() {
            // passado esmaecido pelo fator 0.65 (constante)
            let pt_ = val_of_pts(&past_pts);
            let dtop = col(fill_top.r, fill_top.g, fill_top.b, fill_top.a * 0.65);
            let dbot = col(fill_bot.r, fill_bot.g, fill_bot.b, fill_bot.a * 0.65);
            draw_fill(&past_pts, dtop, dbot, yv(pt_), ybot);
        }
        if !fut_pts.is_empty() {
            let ft_ = val_of_pts(&fut_pts);
            draw_fill(&fut_pts, fill_top, fill_bot, yv(ft_), ybot);
        }
        // linhas
        let st = if dashed { dash_style(6.0, 10.0, 5.0) } else { ic_style() };
        let stroke_pts = |pts: &[(f32, f32)], c: Cor, w_: f32| {
            if pts.len() < 2 {
                return;
            }
            let vp: Vec<Ponto> = pts.iter().map(|&(h, val)| pt(xu(h), yv(val))).collect();
            br().SetColor(&c);
            comum::draw_polyline(rt(), br(), &vp, w_, false, st.as_ref());
        };
        if !past_pts.is_empty() {
            let dp = col(line_c.r, line_c.g, line_c.b, line_c.a * 0.65);
            stroke_pts(&past_pts, dp, 5.0);
        }
        if !fut_pts.is_empty() {
            stroke_pts(&fut_pts, line_c, 5.0); // v30 line thickness 5pt
        }
        if let Some(ev) = extra_vals {
            let d2 = catmull_dense(ev);
            let vp: Vec<Ponto> = d2.iter().map(|&(h, val)| pt(xu(h), yv(val))).collect();
            br().SetColor(&extra_c);
            let st2 = ic_style();
            common_polyline(rt(), br(), &vp, 5.0, st2.as_ref());
        }
    }
    // marcas (maxima/minima) com bolinha branca e legenda
    for (h, lab) in marks {
        let px = xu(*h);
        let py = yv(val_at_hour(vals, *h));
        circle(pt(px, py), 3.0, rgb(0, 0, 0, 0.30), true, 0.0);
        circle(pt(px, py), 2.0, rgb(255, 255, 255, 0.98), true, 0.0);
        let half = 26.0f32;
        let lx = px.clamp(r.left + half + 2.0, r.right - half - 2.0);
        text(lab, tf("pop_mark"), rf(lx - half, py - 20.0, lx + half, py - 6.0), pop_ink(0.80));
    }
    // ponto da hora atual (hoje)
    if let Some(nd) = now_dot {
        let px = xu(nd.clamp(0.0, 24.0));
        let py = yv(val_at_hour(vals, nd));
        circle(pt(px, py), 4.8, col(0.10, 0.13, 0.22, 0.55), true, 0.0);
        circle(pt(px, py), 3.0, rgb(255, 255, 255, 0.98), true, 0.0);
    }
    // hora selecionada (arrasto/clique): linha vertical branca + marcador maior
    if let Some(sh) = sel_hour {
        let px = xu(sh.clamp(0.0, 24.0));
        let py = yv(val_at_hour(vals, sh));
        line(pt(px, ytop - 28.0), pt(px, ybot + 1.0), pop_ink(0.88), 1.0);
        circle(pt(px, py), 6.0, rgb(255, 255, 255, 0.98), true, 0.0);
        circle(pt(px, py), 2.6, col(0.72, 0.80, 0.90, 0.95), true, 0.0);
    }
    if hour_clickable {
        let scv = a().pop_scroll;
        a().g_pop_plot = Some(rf(x0, ytop - 18.0 + a().pop_dy - scv, x1, ybot + 4.0 + a().pop_dy - scv));
    }
}

fn val_of_pts(pts: &[(f32, f32)]) -> f32 {
    pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max)
}

unsafe fn common_polyline(rt_: &ID2D1RenderTarget, b: &ID2D1Brush, pts: &[Ponto], w_: f32, style: Option<&ID2D1StrokeStyle>) {
    comum::draw_polyline(rt_, b, pts, w_, false, style);
}

fn extrema_marks(vals: &[f32; 25], hi_label: &str, lo_label: &str) -> Vec<(f32, String)> {
    let mut imin = 0usize;
    let mut imax = 0usize;
    for i in 1..25 {
        if vals[i] < vals[imin] {
            imin = i;
        }
        if vals[i] > vals[imax] {
            imax = i;
        }
    }
    if imin == imax {
        return vec![(imax as f32, hi_label.to_string())];
    }
    vec![(imin as f32, lo_label.to_string()), (imax as f32, hi_label.to_string())]
}

fn hour_dir(wy: &Wx, sel: usize, hr: f32) -> f32 {
    let slots = hours_of_day(wy, sel);
    let idx = (hr.round() as usize).min(23);
    match slots[idx] {
        Some(i) => wy.hours[i].dir,
        None => wy.dir,
    }
}

fn now_hour_local(wy: &Wx, now: f64) -> f32 {
    (((now + wy.off as f64).rem_euclid(86400.0)) / 3600.0) as f32
}

fn day_label(wy: &Wx, k: usize) -> String {
    let bt = wy.days.get(k).map(|d| d.t).unwrap_or_else(|| wy.days.first().map(|d| d.t).unwrap_or(0.0) + k as f64 * 86400.0);
    let (_, _, _, wd) = local_ymd(bt, wy.off);
    idioma::day_name(wd, 0)
}

// ---------------------------------------------------------------- 31: temperatura / detalhe do dia

fn pop_temp(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let vals = temp_vals(wy, sel);
    let lo = vals.iter().cloned().fold(f32::INFINITY, f32::min);
    let hi = vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    let is_ja = is_ja_ui();
    // textos do rodape (e numero de linhas para calcular a altura)
    let body_w = pop_body_w();
    let (heading, paragraph) = if sel == 0 && hora.is_none() {
        let cond = cond_text_dia(wy.code, wy.day);
        let p1 = cf!(tr("Agora %d° e %s."), tf_(wy.temp).round() as i32, cond);
        let wmax = day.wind_max.max(wy.wind);
        let p2 = cf!(tr("Velocidade máxima do vento de %d km/h."), wmax.round() as i32);
        let p3 = cf!(tr("A temperatura hoje varia de %d° a %d°."), tf_(day.lo).round() as i32, tf_(day.hi).round() as i32);
        (tr("Previsão").to_string(), format!("{p1} {p2} {p3}"))
    } else {
        // resumo diario: faixa de horas do minimo e do maximo
        let denses = catmull_dense(&vals);
        // faixa contigua em torno do minimo e do maximo (ex.: 5:00-6:00), como na referencia
        let mut imin = 0usize;
        let mut imax = 0usize;
        for (i, &(_, v)) in denses.iter().enumerate() {
            if v < denses[imin].1 {
                imin = i;
            }
            if v > denses[imax].1 {
                imax = i;
            }
        }
        let faixa = |idx: usize, v_alvo: f32, tol: f32, subindo: bool| -> (f32, f32) {
            let mut a = idx;
            while a > 0 && if subindo { denses[a - 1].1 >= v_alvo - tol } else { denses[a - 1].1 <= v_alvo + tol } {
                a -= 1;
            }
            let mut b = idx;
            while b + 1 < denses.len() && if subindo { denses[b + 1].1 >= v_alvo - tol } else { denses[b + 1].1 <= v_alvo + tol } {
                b += 1;
            }
            let s = denses[a].0.floor();
            let e = (denses[b].0.ceil()).max(s + 1.0);
            (s, e)
        };
        let (ls, le) = faixa(imin, lo, 0.45, false);
        let (hs, he) = faixa(imax, hi, 0.45, true);
        let txt = if is_ja {
            format!(
                "{}の最低気温は{}から{}に{}°、最高気温は{}から{}に{}°の予想です。",
                day_label(wy, sel),
                hm_h(ls),
                hm_h(le),
                tf_(lo).round() as i32,
                hm_h(hs),
                hm_h(he),
                tf_(hi).round() as i32
            )
        } else {
            cf!(
                tr("%s: mínima de %d° entre %s e %s, máxima de %d° entre %s e %s."),
                day_label(wy, sel),
                tf_(lo).round() as i32,
                hm_h(ls),
                hm_h(le),
                tf_(hi).round() as i32,
                hm_h(hs),
                hm_h(he)
            )
        };
        (tr("Resumo diário").to_string(), txt)
    };
    let lines = wrap_lines(tf("pop_body"), &paragraph, body_w);
    let body_y = 474.0f32 + if pop_azul() { 34.0 } else { 0.0 }; // Tahoe: seletor actual/feels abaixo do grafico
    let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
    let pi = pop_begin(sz, wy, ph, "temp", &tr("Temperatura"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let mut past_hour: Option<f32> = None;
    let mut now_dot: Option<f32> = None;
    let mut sel_hour: Option<f32> = None;

    if sel == 0 && hora.is_none() {
        // hoje: temperatura atual + icone + "Max:.. Min:.."
        let big = graus(wy.temp);
        text(&big, tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 126.0, r.left + 180.0, r.top + 164.0), white);
        let tw = text_w(tf("pop_bigleft"), &big);
        let ix = (r.left + pop_in() + tw + 22.0).min(r.right - 26.0);
        unsafe {
            weather_glyph(wy.code, wy.day, ix, r.top + 146.0, 34.0);
        }
        let hl = cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(day.hi).round() as i32, tf_(day.lo).round() as i32);
        text(&hl, tf("pop_hl"), rf(r.left + pop_in(), r.top + 164.0, r.right - pop_in(), r.top + 181.0), pop_ink(0.86));
        past_hour = Some(now_h);
        now_dot = Some(now_h);
    } else if let Some(hr) = hora {
        // hora selecionada no grafico: hora em cima, icone + temperatura centralizados
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 123.0, r.right - 14.0, r.top + 139.0), pop_ink(0.72));
        let v = val_at_hour(&vals, hr);
        let big = graus(v);
        let tw = text_w(tf("pop_bigleft"), &big);
        let icn = 38.0f32;
        let total = icn + 6.0 + tw;
        let sx = r.left + POP_W * 0.5 - total * 0.5;
        let hi_i = hr.round() as usize % 24;
        let slots = hours_of_day(wy, sel);
        let (code, dflag) = match slots[hi_i] {
            Some(i) => (wy.hours[i].code, wy.hours[i].day),
            None => (day.code, true),
        };
        unsafe {
            weather_glyph(code, dflag, sx + icn * 0.5, r.top + 159.0, icn);
        }
        text(&big, tf("pop_bigleft"), rf(sx + icn + 6.0, r.top + 138.0, sx + total + 8.0, r.top + 178.0), white);
        if sel == 0 {
            past_hour = Some(now_h);
        }
        sel_hour = Some(hr);
    } else {
        // outro dia (sem hora escolhida): maxima e minima + icone + unidade
        let hs = graus(hi);
        let ls = graus(lo);
        let mut x = r.left + pop_in();
        text(&hs, tf("pop_bigleft"), rf(x, r.top + 126.0, x + 110.0, r.top + 164.0), white);
        x += text_w(tf("pop_bigleft"), &hs) + 4.0;
        text(&ls, tf("pop_bigleft"), rf(x, r.top + 126.0, x + 110.0, r.top + 164.0), pop_ink(0.74));
        x += text_w(tf("pop_bigleft"), &ls) + 20.0;
        unsafe {
            weather_glyph(day.code, true, x.min(r.right - 24.0), r.top + 146.0, 36.0);
        }
        text(&tr("Celsius (°C)"), tf("pop_caption"), rf(r.left + pop_in(), r.top + 164.0, r.right - pop_in(), r.top + 180.0), pop_ink(0.66));
    }

    // faixa de 12 icones a cada 2 h (como na referencia)
    let slots = hours_of_day(wy, sel);
    for i in 0..12 {
        let hh = i * 2;
        let (code, dflag) = match slots[hh] {
            Some(idx) => (wy.hours[idx].code, wy.hours[idx].day),
            None => (day.code, true),
        };
        unsafe {
            weather_glyph(code, dflag, pop_col_x(r, i), r.top + if pop_azul() { 197.0 } else { 195.5 }, 11.0);
        }
    }

    // grafico: eixo igual ao da referencia (topo 18, base -3, passo 3) + marca de max/min
    // Tahoe/Sequoia: serie principal + segunda serie (actual/feels) e seletor no rodape do grafico
    let delta_f = wy.feels - wy.temp;
    let feels_vals = vals_for(wy, sel, |h| h.feels, |h| val_at_hour(&vals, h) + delta_f);
    let feels_sel = pop_azul() && a().pop_temp_feels;
    let (main_vals, extra_vals) = if feels_sel { (&feels_vals, &vals) } else { (&vals, &feels_vals) };
    let lo2 = lo.min(feels_vals.iter().cloned().fold(f32::INFINITY, f32::min));
    let hi2 = hi.max(feels_vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max));
    let (vmin, vmax, tick) = temp_axis(lo2, hi2);
    let marks = extrema_marks(main_vals, &tr("Pico de temperatura"), &tr("Vale de temperatura"));
    let line_c = if feels_sel { rgb(255, 186, 90, 1.0) } else { rgb(108, 198, 232, 1.0) };
    let f_top = col(0.42, 0.62, 0.74, 0.62);
    let f_bot = col(0.18, 0.25, 0.42, 0.55);
    draw_pop_chart(
        r,
        wy,
        sel,
        main_vals,
        vmin,
        vmax,
        tick,
        line_c,
        f_top,
        f_bot,
        210.0,
        past_hour,
        now_dot,
        sel_hour,
        &marks,
        &|v| format!("{}°", tf_(v).round() as i32),
        true,
        if pop_azul() { Some(extra_vals) } else { None },
        if feels_sel { rgb(108, 198, 232, 0.55) } else { rgb(255, 186, 90, 0.55) },
        false,
    );
    if pop_azul() {
        // seletor Actual / Feels Like (temperatureChartPicker)
        let (l0, l1) = if is_ja {
            ("実際の温度", "体感温度")
        } else if comum::idioma::en() {
            ("Actual", "Feels Like")
        } else {
            ("Temperatura real", "Sensação")
        };
        let ty = r.top + 434.0;
        let track = rf(r.left + pop_in(), ty, r.right - pop_in(), ty + 28.0);
        fill(track, pop_ink(0.10), 8.0);
        let half = (track.right - track.left) * 0.5;
        let selr = if feels_sel { rf(track.left + half, ty, track.right, ty + 28.0) } else { rf(track.left, ty, track.left + half, ty + 28.0) };
        fill(inflate(selr, -2.0), pop_ink(0.22), 6.0);
        text(l0, tf("pop_captionc"), rf(track.left, ty + 6.0, track.left + half, ty + 22.0), pop_ink(if feels_sel { 0.62 } else { 0.96 }));
        text(l1, tf("pop_captionc"), rf(track.left + half, ty + 6.0, track.right, ty + 22.0), pop_ink(if feels_sel { 0.96 } else { 0.62 }));
        let (dyv, scv) = (a().pop_dy, a().pop_scroll);
        hit(23, 0, rf(track.left, ty + dyv - scv, track.left + half, ty + 28.0 + dyv - scv));
        hit(24, 0, rf(track.left + half, ty + dyv - scv, track.right, ty + 28.0 + dyv - scv));
    }
    pop_heading(r, body_y, &heading);
    pop_body_lines(r, body_y, &lines, 0.95);
    let _ = is_ja;
}

// ---------------------------------------------------------------- 30: indice UV

fn uv_vals(wy: &Wx, k: usize) -> [f32; 25] {
    let d = wy.days.get(k).cloned().unwrap_or_default();
    let peak = d.uv.max(0.0);
    vals_for(wy, k, |h| h.uv, move |h| {
        if h <= 6.0 || h >= 18.0 {
            0.0
        } else {
            let t = (h - 6.0) / 12.0;
            peak * (PIF * t).sin().max(0.0).powf(1.35)
        }
    })
}

fn uv_cat2(v: f32) -> String {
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
    let uvk = format!("UV {key}");
    let s = tr(&uvk);
    if s == uvk {
        tr(key)
    } else {
        s
    }
}

fn pop_uv(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let vals = uv_vals(wy, sel);
    let mut peak = 0f32;
    let mut peak_t = 12.0f32;
    for i in 0..=96 {
        let t = i as f32 / 4.0;
        let v = val_at_hour(&vals, t);
        if v > peak {
            peak = v;
            peak_t = t;
        }
    }
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    let sel_t = match hora {
        Some(h) => h,
        None => {
            if sel == 0 {
                now_h
            } else {
                peak_t
            }
        }
    };
    let sel_v = val_at_hour(&vals, sel_t);
    let past_hour = if sel == 0 && hora.is_none() { Some(now_h) } else { None };
    // faixa de moderado ou superior
    let (mut f3, mut l3) = (None::<f32>, None::<f32>);
    for i in 0..=96 {
        let t = i as f32 / 4.0;
        if val_at_hour(&vals, t) >= 3.0 {
            if f3.is_none() {
                f3 = Some(t);
            }
            l3 = Some(t);
        }
    }
    let mut advice = cf!(tr("Agora está %s."), uv_cat2(sel_v));
    if let (Some(f), Some(l)) = (f3, l3) {
        advice.push(' ');
        if peak >= 8.0 {
            advice.push_str(&cf!(tr("Sun protection strongly recommended. Levels of Moderate or higher are reached from %s to %s."), hm_h(f), hm_h(l)));
        } else {
            advice.push_str(&cf!(tr("Níveis de Moderado ou superior das %s às %s."), hm_h(f), hm_h(l)));
        }
    }
    let advice_lines = wrap_lines(tf("pop_body"), &advice, pop_body_w());
    let sobre = tr("O Índice de Radiação Ultravioleta (IUV) da Organização Mundial da Saúde (OMS) mede a radiação ultravioleta. Quanto maior o IUV, maior o potencial de danos e mais rápido eles podem ocorrer. O IUV ajuda a saber quando se proteger do sol e quando evitar sair.");
    let sobre_lines = wrap_lines(tf("pop_body"), &sobre, pop_body_w());
    // geometria do conteudo (rolavel se passar de 638)
    // Ventura fig14 medido: numeros y194, plot 214-402, resumo y437;
    // Tahoe: numeros na linha de icones (abs240), plot abs258-446 como vento
    let row_vals_y = if pop_azul() { 199.0f32 } else { 194.0f32 };
    let ytop_off = if pop_azul() { 212.0f32 } else { 214.0f32 };
    let ybot_off = ytop_off + POP_PLOT_H;
    let sum_y = ybot_off + if pop_azul() { 46.0 } else { 35.0 };
    let adv_y = sum_y + 26.0;
    let div_y = adv_y + advice_lines.len() as f32 * 16.4 + 8.0;
    let about_t = div_y + 10.0;
    let about_b = about_t + 26.0;
    let ph = about_b + sobre_lines.len() as f32 * 16.4 + 18.0;
    let pi = pop_begin(sz, wy, ph, "uv", &tr("Índice UV"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    // valor grande + legenda a esquerda (Ventura fig14: glifo x19.8 y135.9-154.4,
    // legenda y163.1-170.5; Tahoe inset10 como os demais detalhes)
    text(&format!("{} {}", sel_v.round() as i32, uv_cat2(sel_v)), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 124.0, r.right - pop_in(), r.top + 160.0), white);
    text(&tr("Índice UV da Organização Mundial da Saúde"), tf("pop_caption"), rf(r.left + pop_in(), r.top + 158.0, r.right - pop_in(), r.top + 174.0), pop_ink(0.66));
    // coluna de categorias a esquerda (como precipitacao Tahoe medido: rotulos x17,
    // plot comeca x92); rotulos numericos a direita x282+6 (Tahoe) / x260+6 (Ventura)
    let (x0, x1) = if pop_azul() { (r.left + 92.0, r.right - 38.0) } else { (r.left + 92.0, r.right - 60.0) };
    if pop_azul() {
        fill(rf(r.left + 10.0, r.top + ytop_off - 29.0, r.right - 10.0, r.top + ybot_off + 23.0), pop_ink(0.07), 8.0);
    }
    let ytop = r.top + ytop_off;
    let ybot = r.top + ybot_off;
    let xu = |h: f32| -> f32 { x0 + (h / 24.0).clamp(0.0, 1.0) * (x1 - x0) };
    let uv_max = if tema_atual() == comum::tema::Tema::Sequoia { 13.0 } else { 12.0 };
    let yv = |v: f32| -> f32 { ybot - (v / uv_max).clamp(0.0, 1.0) * (ybot - ytop) };
    // linha de valores horarios (13 numeros: 0,2,...24 h)
    for i in 0..13 {
        let hh = i as f32 * 2.0;
        let v = if hh >= 24.0 { val_at_hour(&vals, 24.0) } else { vals[(hh as usize).min(24)] };
        text(&format!("{}", v.round() as i32), tf("pop_week"), rf(xu(hh) - 12.0, r.top + row_vals_y, xu(hh) + 12.0, r.top + row_vals_y + 14.0), pop_ink(0.86));
    }
    // eixo Y a direita (0..11) e categorias a esquerda
    let mut vv = 0i32;
    while vv as f32 <= uv_max + 0.01 {
        let y = yv(vv as f32);
        line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
        text(&format!("{vv}"), tf("pop_axisr"), rf(x1 + 6.0, y - 6.0, r.right - 2.0, y + 7.0), pop_ink(0.72));
        vv += 1;
    }
    for (val, catv) in [(0.9f32, 0.5f32), (4.5, 4.0), (7.0, 6.5), (9.2, 9.0), (11.2, 11.5)] {
        let y = yv(val);
        text(&uv_cat2(catv), tf("pop_caption"), rf(r.left + 17.0, y - 7.0, x0 - 4.0, y + 7.0), pop_ink(0.62));
    }
    let xl = hour_axis_labels();
    for (i, lab) in xl.iter().enumerate() {
        let x = xu(i as f32 * 6.0);
        line(pt(x, ytop), pt(x, ybot), pop_ink(0.08), 1.0);
        let bx = (x - 24.0).clamp(r.left + 2.0, r.right - 50.0);
        text(lab, tf("pop_axisc"), rf(bx, ybot + 4.0, bx + 48.0, ybot + 17.0), pop_ink(0.62));
    }
    push_clip(rf(x0, ytop - 1.0, x1 + 1.0, ybot + 0.5));
    unsafe {
        let st = ic_style();
        let n_s = 96usize;
        for i in 0..n_s {
            let u0 = i as f32 / 4.0;
            let u1 = (i + 1) as f32 / 4.0;
            let va = val_at_hour(&vals, (u0 + u1) * 0.5);
            if va > 0.03 {
                let past = past_hour.is_some_and(|ph| u1 <= ph + 0.001);
                let dim = if past { 0.65 } else { 1.0 };
                let ytop_i = yv(va).min(ybot).max(ytop);
                let c = uv_scale_color(va);
                let xa = xu(u0);
                let xb = xu(u1) + 0.4;
                if let Some(g) = linear(
                    rt(),
                    &[(0.0, col(c.r, c.g, c.b, 0.76 * dim)), (0.4, col(c.r, c.g, c.b, 0.34 * dim)), (1.0, col(c.r, c.g, c.b, 0.04 * dim))],
                    pt(0.0, ytop_i),
                    pt(0.0, ybot),
                ) {
                    rt().FillRectangle(&rf(xa, ytop_i, xb, ybot), &g);
                }
            }
        }
        for i in 0..n_s {
            let u0 = i as f32 / 4.0;
            let u1 = (i + 1) as f32 / 4.0;
            let past = past_hour.is_some_and(|ph| u1 <= ph + 0.001);
            if past && i % 2 == 1 {
                continue;
            }
            let v0 = val_at_hour(&vals, u0);
            let v1 = val_at_hour(&vals, u1);
            let c = uv_scale_color((v0 + v1) * 0.5);
            let alpha = if past { 0.65 } else { 1.0 };
            br().SetColor(&col(c.r, c.g, c.b, alpha));
            let _ = rt().DrawLine(pt(xu(u0), yv(v0)), pt(xu(u1), yv(v1)), br(), 5.0, st.as_ref());
        }
    }
    pop_clip();
    // marcador
    let xp = xu(sel_t.clamp(0.0, 24.0));
    let yp = yv(sel_v);
    line(pt(xp, ytop - 22.0), pt(xp, ybot + 1.0), pop_ink(0.88), 1.0);
    circle(pt(xp, yp), 6.0, rgb(255, 255, 255, 0.98), true, 0.0);
    circle(pt(xp, yp), 4.0, uv_scale_color(sel_v), true, 0.0);
    let scv = a().pop_scroll;
    a().g_pop_plot = Some(rf(x0, ytop - 14.0 + a().pop_dy - scv, x1, ybot + 4.0 + a().pop_dy - scv));
    // rodape: hora atual + recomendacao + "UV指数について"
    let sum_lbl = if sel == 0 { cf!(tr("Agora, %s"), hm_h(sel_t)) } else { format!("{}{}{}", weekday_short(wd_of_day(wy, sel)), if is_ja_ui() { " " } else { ", " }, hm_h(sel_t)) };
    text(&sum_lbl, tf("pop_b"), rf(r.left + pop_in(), r.top + sum_y, r.right - pop_in(), r.top + sum_y + 20.0), white);
    pop_body_lines(r, adv_y, &advice_lines, 0.92);
    line(pt(r.left + 16.0, r.top + div_y), pt(r.right - 16.0, r.top + div_y), pop_ink(0.14), 0.7);
    text(&tr("Sobre o índice UV"), tf("pop_sect"), rf(r.left + pop_in(), r.top + about_t, r.right - pop_in(), r.top + about_t + 22.0), white);
    pop_body_lines(r, about_b, &sobre_lines, 0.92);
}

fn wd_of_day(wy: &Wx, k: usize) -> i32 {
    let bt = wy.days.get(k).map(|d| d.t).unwrap_or_else(|| wy.days.first().map(|d| d.t).unwrap_or(0.0) + k as f64 * 86400.0);
    local_ymd(bt, wy.off).3
}

// ---------------------------------------------------------------- 32: qualidade do ar

fn pop_air(sz: D2D_SIZE_F, wy: &Wx, _now: f64, sel: usize) {
    // Tahoe内部座標 (dy=12 descontado; abs = fn+12): titulo glifo 25.5-36.4, categoria
    // y58, escala y90, descricao y110, barra h10, divisores margem16,見出し15.5/本文16.4,
    // tabela de poluentes passo 30, texto inset10 (medidos do sistema Tahoe: inset10,
    // divisor16, placa r8 margem10). Ventura mantem a mesma estrutura com inset20.
    let v = wy.aqi;
    let cat = aqi_color(v);
    let white = pop_ink(1.0);
    let ja = is_ja_ui();
    let desc = if wy.aqi_ok {
        cf!(tr("O índice de qualidade do ar é %d. Está quase igual ao de ontem a esta hora."), v.round() as i32)
    } else {
        tr("Sem dados de qualidade do ar agora.")
    };
    let desc_lines = wrap_lines(tf("pop_body"), &desc, pop_body_w());
    let health = tr("A qualidade do ar é aceitável, mas neste nível de poluição uma pequena parte das pessoas pode sentir efeitos moderados. Pessoas especialmente sensíveis à poluição por ozônio e partículas podem apresentar sintomas respiratórios.");
    let health_lines = wrap_lines(tf("pop_body"), &health, pop_body_w());
    // poluentes atuais (Open-Meteo air-quality, ug/m3); primario = maior razao ao limiar
    let pols: Vec<(String, f32, f32)> = vec![
        ("PM2.5".into(), wy.pm25, 35.0),
        ("PM10".into(), wy.pm10, 50.0),
        (if ja { "オゾン".into() } else { "Ozone".into() }, wy.o3, 100.0),
        (if ja { "二酸化窒素".into() } else { "Nitrogen Dioxide".into() }, wy.no2, 100.0),
        (if ja { "二酸化硫黄".into() } else { "Sulfur Dioxide".into() }, wy.so2, 75.0),
        (if ja { "一酸化炭素".into() } else { "Carbon Monoxide".into() }, wy.co, 4000.0),
    ];
    let primary = pols.iter().filter(|p| p.1 > 0.0).max_by(|a2, b2| (a2.1 / a2.2).partial_cmp(&(b2.1 / b2.2)).unwrap());
    // Ventura fig13 medido (dy=0): categoria glifo y39.2-51.5, nivel y58.9-65.0,
    // descricao y79.7-106.7; Tahoe mantem +12 do titulo maior
    let (y_cat, y_nivel, y_desc) = if is_leopard() { (36.0f32, 56.0f32, 76.0f32) } else { (46.0f32, 76.0f32, 94.0f32) };
    let y_bar = y_desc + desc_lines.len() as f32 * 16.4 + 10.0;
    let y_div1 = y_bar + 28.0;
    let y_health_t = y_div1 + 14.0;
    let y_health_b = y_health_t + 26.0;
    let y_div2 = y_health_b + health_lines.len() as f32 * 16.4 + 12.0;
    let y_pol_t = y_div2 + 14.0;
    let y_pol_rows = y_pol_t + 30.0;
    let y_div3 = y_pol_rows + pols.len() as f32 * 30.0 + 8.0;
    let y_src = y_div3 + 14.0;
    let ph = y_src + 22.0 + 14.0;
    let pi = pop_begin(sz, wy, ph, "air", &heading("QUALIDADE DO AR"), sel as i32, false);
    let r = pi.r;
    text(&aqi_cat(v), tf("pop_h2"), rf(r.left + pop_in(), r.top + y_cat, r.right - pop_in(), r.top + y_cat + 26.0), white);
    let nivel = if ja { "等級: 米国 (AQI)".to_string() } else { tr("Nível: EUA (AQI)") };
    text(&nivel, tf("pop_caption"), rf(r.left + pop_in(), r.top + y_nivel, r.right - pop_in(), r.top + y_nivel + 16.0), pop_ink(0.66));
    pop_body_lines(r, y_desc, &desc_lines, 0.95);
    if wy.aqi_ok {
        let bar = rf(r.left + pop_in(), r.top + y_bar, r.right - pop_in(), r.top + y_bar + 10.0);
        grad_bar(
            bar,
            5.0,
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
        marker(pt(px, (bar.top + bar.bottom) * 0.5), cat);
    }
    line(pt(r.left + 16.0, r.top + y_div1), pt(r.right - 16.0, r.top + y_div1), pop_ink(0.14), 0.7);
    text(&tr("Impactos na saúde"), tf("pop_sect"), rf(r.left + pop_in(), r.top + y_health_t, r.right - pop_in(), r.top + y_health_t + 22.0), white);
    pop_body_lines(r, y_health_b, &health_lines, 0.92);
    line(pt(r.left + 16.0, r.top + y_div2), pt(r.right - 16.0, r.top + y_div2), pop_ink(0.14), 0.7);
    let pol_lab = if ja { "大気汚染物質の詳細" } else { "Pollutant Details" };
    text(pol_lab, tf("pop_sect"), rf(r.left + pop_in(), r.top + y_pol_t, r.right - pop_in(), r.top + y_pol_t + 22.0), white);
    for (i, (lab, val, _)) in pols.iter().enumerate() {
        let y = r.top + y_pol_rows + i as f32 * 30.0;
        if i > 0 {
            line(pt(r.left + 16.0, y - 5.0), pt(r.right - 16.0, y - 5.0), pop_ink(0.10), 0.6);
        }
        let is_primary = primary.map(|p| &p.0) == Some(lab);
        let lab_s = if is_primary {
            if ja { format!("{}（主要汚染物質）", lab) } else { format!("{} (Primary)", lab) }
        } else {
            lab.clone()
        };
        text(&lab_s, tf("pop_body"), rf(r.left + pop_in(), y, r.right - 110.0, y + 20.0), pop_ink(0.92));
        let val_s = if *val > 0.0 { format!("{:.0} µg/m³", val) } else { "-".into() };
        text(&val_s, tf("pop_br"), rf(r.right - 110.0, y, r.right - pop_in(), y + 20.0), white);
    }
    line(pt(r.left + 16.0, r.top + y_div3), pt(r.right - 16.0, r.top + y_div3), pop_ink(0.14), 0.7);
    let src = if ja { "空気質データ提供元: Open-Meteo".to_string() } else { "Air Quality data provided by Open-Meteo".to_string() };
    text(&src, tf("pop_caption"), rf(r.left + pop_in(), r.top + y_src, r.right - pop_in(), r.top + y_src + 16.0), pop_ink(0.62));
}


// ---------------------------------------------------------------- 33: precipitacao

/// x do centro da coluna de 2h no plot (Tahoe x10..282, Ventura x20..260)
fn pop_col_x(r: RectF, i: usize) -> f32 {
    let (x0, x1) = if pop_azul() { (r.left + 10.0, r.right - 38.0) } else if is_seq() { (r.left + 10.0, r.right - 58.0) } else { (r.left + 20.0, r.right - 60.0) };
    x0 + (i as f32 * 2.0 + 1.0) / 24.0 * (x1 - x0)
}

unsafe fn pop_hourly_icons(wy: &Wx, sel: usize, day_code: i32, r: RectF, cy: f32) {
    let slots = hours_of_day(wy, sel);
    for i in 0..12 {
        let hh = i * 2;
        let (code, dflag) = match slots[hh] {
            Some(idx) => (wy.hours[idx].code, wy.hours[idx].day),
            None => (day_code, true),
        };
        weather_glyph(code, dflag, pop_col_x(r, i), cy, 11.0);
    }
}

fn pop_precip(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let day0 = wy.days.first().cloned().unwrap_or_default();
    let vals = vals_for(wy, sel, |h| h.precip.max(0.0), move |_| 0.0);
    let maxv = vals.iter().cloned().fold(0.05f32, f32::max);
    let tick = if maxv <= 0.5 { 0.1 } else if maxv <= 2.0 { 0.5 } else if maxv <= 6.0 { 1.0 } else if maxv <= 12.0 { 2.0 } else if maxv <= 30.0 { 5.0 } else { 10.0 };
    let vmax = ((maxv / tick).ceil() * tick).max(tick);
    let (big, cap) = if sel == 0 && pop_azul() {
        // Tahoe medido: ".45\" / Total for the day" (total do dia selecionado)
        let cap = if is_ja_ui() { "今日の総降水量".to_string() } else if comum::idioma::en() { "Total for the day".to_string() } else { "Total do dia".to_string() };
        (format!("{} mm", fmt_mm(day0.precip)), cap)
    } else if sel == 0 {
        (format!("{} mm", fmt_mm(chuva_24h(wy, now))), tr("Total das últimas 24 horas").to_string())
    } else {
        (format!("{} mm", fmt_mm(day.precip)), day_label(wy, sel))
    };
    // texto do rodape (resumo diario como na referencia)
    let p24 = chuva_24h(wy, now);
    let p1 = cf!(tr("Nas últimas 24 horas choveu %s mm."), fmt_mm(p24));
    let p2 = cf!(tr("Hoje o total previsto é de %s mm."), fmt_mm(day0.precip));
    let prox_chuva = (1..wy.days.len()).find(|&k| wy.days[k].precip >= 0.5);
    let p3 = match prox_chuva {
        Some(k) => cf!(tr("A próxima chuva será em %s, com %s mm previstos."), day_label(wy, k), fmt_mm(wy.days[k].precip)),
        None => tr("Nenhuma precipitação esperada nos próximos 10 dias."),
    };
    let para = format!("{p1} {p2} {p3}");
    let lines = wrap_lines(tf("pop_body"), &para, pop_body_w());
    // Tahoe: 2 graficos pequenos (placa 180 cada); coordenadas da funcao = abs-41 (dy).
    // Medido (abs): intensidade plot 215-355 (140), titulo chance 396, chance plot
    // 453-571 (118), nota 603. Ventura: total 188 + legenda de tipos.
    let azul = pop_azul();
    let ytop_off = if azul { 174.0 } else { 210.0 };
    let ybot_off = ytop_off + if azul { 140.0 } else { POP_PLOT_H };
    let legend_y = if azul { 355.0 } else { ybot_off + 34.0 };
    let chance_top = 412.0f32;
    let chance_bot = chance_top + 118.0;
    let div_y = if azul { chance_bot + 66.0 } else { legend_y + 20.0 };
    let head_t = div_y + 10.0;
    let body_y = head_t + 28.0;
    let ph = body_y + lines.len() as f32 * 16.4 + 16.0;
    let pi = pop_begin(sz, wy, ph, "drop", &heading("PRECIPITAÇÃO"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let hora = a().detalhe_hora;
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&format!("{} mm", fmt_mm(val_at_hour(&vals, hr))), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
    } else {
        text(&big, tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 124.0, r.right - pop_in(), r.top + 162.0), white);
        text(&cap, tf("pop_caption"), rf(r.left + pop_in(), r.top + 161.0, r.right - pop_in(), r.top + 178.0), pop_ink(0.72));
    }
    if !azul {
        unsafe {
            pop_hourly_icons(wy, sel, day.code, r, r.top + 194.0);
        }
    }
    // Tahoe medido: coluna de categorias x17, plot x92..261 (os dois graficos alinhados)
    let (x0, x1) = if azul { (r.left + 92.0, r.right - 59.0) } else if is_seq() { (r.left + 10.0, r.right - 58.0) } else { (r.left + 20.0, r.right - 60.0) };
    let ytop = r.top + ytop_off;
    let ybot = r.top + ybot_off;
    if azul {
        // placa pequena 180: abs 208-388
        fill(rf(r.left + 10.0, ytop - 7.0, r.right - 10.0, ytop - 7.0 + POP_CHART_SMALL_H), pop_ink(0.07), 8.0);
    }
    // intensidade (mm/h) por faixas: Light <2.5, Moderate 2.5-10, Heavy >10 (3 faixas iguais)
    let frac_int = |v: f32| -> f32 {
        if v <= 2.5 { (v / 2.5) / 3.0 } else if v <= 10.0 { (1.0 + (v - 2.5) / 7.5) / 3.0 } else { (2.0 + ((v - 10.0) / 20.0).min(1.0)) / 3.0 }
    };
    let yv = |v: f32| -> f32 {
        if azul { ybot - frac_int(v) * (ybot - ytop) } else { ybot - (v / vmax).clamp(0.0, 1.0) * (ybot - ytop) }
    };
    let xu = |h: f32| -> f32 { x0 + (h / 24.0).clamp(0.0, 1.0) * (x1 - x0) };
    if azul {
        // faixas Heavy/Moderate/Light: grade nas fronteiras, rotulo no topo da faixa (x17)
        let cats: [&str; 3] = if is_ja_ui() {
            ["激しい降水", "中程度の降水", "弱い降水"]
        } else if comum::idioma::en() {
            ["Heavy", "Moderate", "Light"]
        } else {
            ["Forte", "Moderada", "Leve"]
        };
        for i in 0..=3 {
            let y = ytop + (ybot - ytop) * i as f32 / 3.0;
            line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
            if i < 3 {
                text(cats[i], tf("pop_caption"), rf(r.left + 17.0, y + 1.0, x0 - 4.0, y + 15.0), pop_ink(0.72));
            }
        }
    } else {
        let mut v = 0.0f32;
        while v <= vmax + tick * 0.01 {
            let y = yv(v);
            line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
            text(&fmt_mm(v), tf("pop_axisr"), rf(x1 + 6.0, y - 7.0, r.right - 2.0, y + 7.0), pop_ink(0.70));
            v += tick;
        }
    }
    let xl = hour_axis_labels();
    for (i, lab) in xl.iter().enumerate() {
        let x = xu(i as f32 * 6.0);
        line(pt(x, ytop), pt(x, ybot), pop_ink(0.08), 1.0);
        let bx = (x - 26.0).clamp(r.left + 2.0, r.right - 54.0);
        text(lab, tf("pop_axisc"), rf(bx, ybot + 5.0, bx + 52.0, ybot + 19.0), pop_ink(0.64));
    }
    let slot = (x1 - x0) / 24.0;
    let bw = (slot - 2.2).max(2.0);
    for h in 0..24 {
        let val = vals[h];
        let x = x0 + h as f32 * slot + (slot - bw) * 0.5;
        if val > 0.005 {
            let y = yv(val).max(ytop);
            grad_fill(rf(x, y, x + bw, ybot), rgb(120, 205, 255, 0.55), rgb(130, 220, 255, 0.95), pt(x, y), pt(x, ybot), (bw * 0.5).min(3.0));
        } else {
            fill(rf(x, ybot - 1.5, x + bw, ybot), pop_ink(0.16), 1.0);
        }
    }
    if let Some(hr) = hora {
        let px = xu(hr);
        let py = yv(val_at_hour(&vals, hr));
        line(pt(px, ytop - 18.0), pt(px, ybot + 1.0), pop_ink(0.88), 1.0);
        circle(pt(px, py), 6.0, rgb(255, 255, 255, 0.98), true, 0.0);
        circle(pt(px, py), 3.4, rgb(130, 215, 255, 1.0), true, 0.0);
    }
    let scv = a().pop_scroll;
    a().g_pop_plot = Some(rf(x0, ytop - 14.0 + a().pop_dy - scv, x1, ybot + 4.0 + a().pop_dy - scv));
    if azul {
        // Chance of Precipitation: linha 2pt, eixo 0-100% passo 20
        let (ch, note) = if is_ja_ui() {
            ("降水確率", "日別の降水確率は1時間ごとの確率より高くなる傾向があります。")
        } else if comum::idioma::en() {
            ("Chance of Precipitation", "The daily chance of precipitation tends to be higher than the chance for each hour.")
        } else {
            ("Chance de precipitação", "A chance diária tende a ser maior que a de cada hora.")
        };
        text(ch, tf("pop_sect"), rf(r.left + pop_in(), r.top + legend_y, r.right - pop_in(), r.top + legend_y + 22.0), white);
        // sublinha medida: "Today's chance: 55%" (probabilidade maxima do dia)
        let chance_s = if is_ja_ui() {
            format!("今日の降水確率: {}%", day.prob.round() as i32)
        } else if comum::idioma::en() {
            format!("Today's chance: {}%", day.prob.round() as i32)
        } else {
            format!("Chance de hoje: {}%", day.prob.round() as i32)
        };
        text(&chance_s, tf("pop_caption"), rf(r.left + pop_in(), r.top + legend_y + 20.0, r.right - pop_in(), r.top + legend_y + 36.0), pop_ink(0.72));
        let probs = vals_for(wy, sel, |h| h.prob.clamp(0.0, 100.0), |_| day.prob.clamp(0.0, 100.0));
        let ctop = r.top + chance_top;
        let cbot = r.top + chance_bot;
        // placa pequena 180: abs 440-620 (titulo acima da placa, nota dentro embaixo)
        fill(rf(r.left + 10.0, ctop - 13.0, r.right - 10.0, ctop - 13.0 + POP_CHART_SMALL_H), pop_ink(0.07), 8.0);
        for i in 0..=5 {
            let v = i as f32 * 20.0;
            let y = cbot - v / 100.0 * (cbot - ctop);
            line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
            text(&format!("{}%", v as i32), tf("pop_axisr"), rf(x1 + 6.0, y - 7.0, r.right - 2.0, y + 7.0), pop_ink(0.70));
        }
        for (i, lab) in xl.iter().enumerate() {
            let x = xu(i as f32 * 6.0);
            line(pt(x, ctop), pt(x, cbot), pop_ink(0.08), 1.0);
            let bx = (x - 26.0).clamp(r.left + 2.0, r.right - 54.0);
            text(lab, tf("pop_axisc"), rf(bx, cbot + 5.0, bx + 52.0, cbot + 19.0), pop_ink(0.64));
        }
        let dense = catmull_dense(&probs);
        let vp: Vec<Ponto> = dense.iter().map(|&(h, v)| pt(xu(h), cbot - v.clamp(0.0, 100.0) / 100.0 * (cbot - ctop))).collect();
        unsafe {
            br().SetColor(&rgb(130, 215, 255, 1.0));
            let st = ic_style();
            comum::draw_polyline(rt(), br(), &vp, 2.0, false, st.as_ref());
        }
        let note_lines = wrap_lines(tf("pop_body"), note, pop_body_w());
        pop_body_lines(r, chance_bot + 32.0, &note_lines[..note_lines.len().min(2)], 0.80);
    }
    // legenda dos tipos de precipitacao (Ventura)
    let leg = [
        (rgb(90, 180, 255, 1.0), tr("Precipitação: Chuva")),
        (rgb(120, 215, 250, 1.0), tr("Precipitação: Sleet")),
        (rgb(140, 130, 250, 1.0), tr("Precipitação: Mista")),
        (pop_ink(0.92), tr("Precipitação: Neve")),
    ];
    let colw = (pop_body_w()) / 4.0;
    for (i, (c, lab)) in leg.iter().enumerate().filter(|_| !azul) {
        let lx = r.left + pop_in() + i as f32 * colw;
        circle(pt(lx + 4.0, r.top + legend_y + 6.0), 3.6, *c, true, 0.0);
        text(lab, tf("pop_caption"), rf(lx + 12.0, r.top + legend_y, lx + colw - 2.0, r.top + legend_y + 16.0), pop_ink(0.84));
    }
    line(pt(r.left + 16.0, r.top + div_y), pt(r.right - 16.0, r.top + div_y), pop_ink(0.14), 0.7);
    text(&tr("Resumo diário"), tf("pop_sect"), rf(r.left + pop_in(), r.top + head_t, r.right - pop_in(), r.top + head_t + 22.0), white);
    pop_body_lines(r, body_y, &lines, 0.92);
}

// ---------------------------------------------------------------- 34: vento

/// seta de direcao do vento (aponta para onde o vento vai; dir = de onde ele vem)
unsafe fn wind_arrow_glyph(cx: f32, cy: f32, sz: f32, dir_deg: f32, c: Cor) {
    let a = dir_deg.to_radians();
    let (vx, vy) = (-a.sin(), a.cos());
    let tip = pt(cx + vx * sz * 0.5, cy + vy * sz * 0.5);
    let tail = pt(cx - vx * sz * 0.42, cy - vy * sz * 0.42);
    let mut segs: Vec<(Ponto, Ponto)> = vec![(tail, tip)];
    for sg in [-0.62f32, 0.62] {
        let ang = sg;
        let (ca, sa) = (ang.cos(), ang.sin());
        let bx = -(vx * ca - vy * sa);
        let by = -(vx * sa + vy * ca);
        segs.push((tip, pt(tip.x + bx * sz * 0.42, tip.y + by * sz * 0.42)));
    }
    ic_stroke_segs(&segs, c, (sz * 0.11).max(1.2));
}

fn pop_wind(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let wmax_d = day.wind_max.max(wy.wind);
    let gmax_d = day.gust_max.max(wy.gust);
    let wfb = move |h: f32| {
        let b = if h <= 6.0 || h >= 21.0 { 0.45 } else { ((h - 6.0) / 15.0 * PIF).sin().max(0.0) * 0.55 + 0.45 };
        wmax_d * b
    };
    let gfb = move |h: f32| {
        let b = if h <= 6.0 || h >= 21.0 { 0.45 } else { ((h - 6.0) / 15.0 * PIF).sin().max(0.0) * 0.55 + 0.45 };
        gmax_d * b
    };
    let vals = vals_for(wy, sel, |h| h.wind.max(0.0), wfb);
    let gvals = vals_for(wy, sel, |h| h.gust.max(0.0), gfb);
    let wmin = vals.iter().take(24).cloned().fold(f32::INFINITY, f32::min);
    let wmax = vals.iter().take(24).cloned().fold(0f32, f32::max);
    let gmax = gvals.iter().take(24).cloned().fold(0f32, f32::max);
    let axis_max = gmax.max(wmax).max(5.0);
    let tick = if axis_max <= 10.0 { 2.0 } else if axis_max <= 24.0 { 2.0 } else if axis_max <= 50.0 { 5.0 } else { 10.0 };
    let vmax = ((axis_max / tick).ceil() * tick).max(tick);
    let dir_s = compass_dir16(wy.dir);
    let spd = |v: f32| {
        let (a, b) = vel_parts(v);
        format!("{a} {b}")
    };
    let p1 = cf!(tr("Agora o vento vem de %s a %s."), dir_s.clone(), spd(wy.wind));
    let p2 = cf!(tr("Hoje o vento fica entre %s e %s, com rajadas de até %s."), spd(wmin), spd(wmax), spd(gmax_d));
    let para = format!("{p1} {p2}");
    let lines = wrap_lines(tf("pop_body"), &para, pop_body_w());
    let expl = tr("A velocidade do vento é calculada como a média em um curto período. Uma rajada é um vento de curta duração que ultrapassa essa média; as rajadas geralmente duram menos de 20 segundos.");
    let expl_lines = wrap_lines(tf("pop_body"), &expl, pop_body_w());
    let ytop_off = 212.0f32;
    let ybot_off = ytop_off + 188.0;
    let head_t = ybot_off + 34.0 + if pop_azul() { 12.0 } else { 0.0 };
    let body_y = head_t + 28.0;
    let div_y = body_y + lines.len() as f32 * 16.4 + 10.0;
    let expl_t = div_y + 10.0;
    let expl_b = expl_t + 28.0;
    let ph = expl_b + expl_lines.len() as f32 * 16.4 + 16.0;
    let pi = pop_begin(sz, wy, ph, "wind", &heading("VENTO"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let hora = a().detalhe_hora;
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&format!("{} {}", compass_dir16(hour_dir(wy, sel, hr)), spd(val_at_hour(&vals, hr))), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
        text(&cf!(tr("Rajadas: %s"), spd(val_at_hour(&gvals, hr))), tf("pop_captionc"), rf(r.left + 14.0, r.top + 172.0, r.right - 14.0, r.top + 188.0), pop_ink(0.72));
    } else {
        text(&format!("{} {}", dir_s, spd(wy.wind)), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 124.0, r.right - pop_in(), r.top + 162.0), white);
        text(&cf!(tr("Rajadas: %s"), spd(wy.gust)), tf("pop_caption"), rf(r.left + pop_in(), r.top + 161.0, r.right - pop_in(), r.top + 178.0), pop_ink(0.72));
    }
    // setas horarias (a cada 2 h)
    let slots = hours_of_day(wy, sel);
    for i in 0..12 {
        let hh = i * 2;
        let d = match slots[hh] {
            Some(idx) if wy.hours[idx].wind > 0.2 => wy.hours[idx].dir,
            _ => wy.dir,
        };
        unsafe {
            wind_arrow_glyph(pop_col_x(r, i), r.top + if pop_azul() { 199.0 } else { 193.0 }, 10.2, ((d + 180.0) / 45.0).round() * 45.0 - 180.0, pop_ink(0.88)); // bold canvas 6.10x9.34pt, 8-dir quantize
        }
    }
    let now_h = now_hour_local(wy, now);
    let past_hour = if sel == 0 { Some(now_h) } else { None };
    let now_dot = if sel == 0 && hora.is_none() { Some(now_h) } else { None };
    let marks: Vec<(f32, String)> = Vec::new();
    draw_pop_chart(
        r,
        wy,
        sel,
        &vals,
        0.0,
        vmax,
        tick,
        rgb(91, 187, 173, 1.0), // v30 wind line measured #5BBBAD
        col(0.21, 0.41, 0.41, 0.49), // fill measured #356867 x0.7
        col(0.16, 0.24, 0.40, 0.40),
        ytop_off,
        past_hour,
        now_dot,
        hora,
        &marks,
        &|v| format!("{}", v.round() as i32),
        true,
        Some(&gvals),
        col(0.357, 0.733, 0.678, 0.5), // v30 gusts: same gradient, opacity 0.5
        false,
    );
    line(pt(r.left + 16.0, r.top + head_t - 10.0), pt(r.right - 16.0, r.top + head_t - 10.0), pop_ink(0.12), 0.7);
    text(&tr("Resumo diário"), tf("pop_sect"), rf(r.left + pop_in(), r.top + head_t, r.right - pop_in(), r.top + head_t + 22.0), white);
    pop_body_lines(r, body_y, &lines, 0.92);
    line(pt(r.left + 16.0, r.top + div_y), pt(r.right - 16.0, r.top + div_y), pop_ink(0.14), 0.7);
    text(&tr("Sobre vento e rajadas"), tf("pop_sect"), rf(r.left + pop_in(), r.top + expl_t, r.right - pop_in(), r.top + expl_t + 22.0), white);
    pop_body_lines(r, expl_b, &expl_lines, 0.92);
}

// ---------------------------------------------------------------- 35: sensacao

fn pop_feels(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let dv = temp_vals(wy, sel);
    let delta = wy.feels - wy.temp;
    let vals = vals_for(wy, sel, |h| h.feels, |h| val_at_hour(&dv, h) + delta);
    let lo = vals.iter().cloned().fold(f32::INFINITY, f32::min);
    let hi = vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    let body = sensacao(wy);
    let lines = wrap_lines(tf("pop_body"), &body, pop_body_w());
    let body_y = if pop_azul() { 474.0f32 } else { 462.0f32 }; // titulo do resumo 444/434, como vento
    let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
    let pi = pop_begin(sz, wy, ph, "feels", &heading("SENSAÇÃO"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&graus(val_at_hour(&vals, hr)), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
    } else {
        text(&graus(wy.feels), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 126.0, r.right - pop_in(), r.top + 164.0), white);
        text(&cf!(tr("Temperatura atual: %d°"), tf_(wy.temp).round() as i32), tf("pop_caption"), rf(r.left + pop_in(), r.top + 163.0, r.right - pop_in(), r.top + 180.0), pop_ink(0.72));
    }
    let actual_vals = temp_vals(wy, sel);
    let (vmin, vmax, tick) = temp_axis(lo.min(wy.feels), hi.max(wy.feels));
    let marks = extrema_marks(&vals, &tr("Pico de temperatura"), &tr("Vale de temperatura"));
    draw_pop_chart(
        r,
        wy,
        sel,
        &vals,
        vmin,
        vmax,
        tick,
        rgb(255, 186, 90, 1.0),
        col(0.75, 0.48, 0.28, 0.45),
        col(0.40, 0.24, 0.20, 0.40),
        212.0,
        if sel == 0 { Some(now_h) } else { None },
        if sel == 0 && hora.is_none() { Some(now_h) } else { None },
        hora,
        &marks,
        &|v| format!("{}°", tf_(v).round() as i32),
        true,
        if pop_azul() { Some(&actual_vals) } else { None },
        rgb(108, 198, 232, 0.55),
        false,
    );
    pop_heading(r, body_y, &tr("Previsão"));
    pop_body_lines(r, body_y, &lines, 0.92);
}

// ---------------------------------------------------------------- 36: umidade

fn pop_hum(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let _ = day;
    let vals = vals_for(wy, sel, |h| h.hum.clamp(0.0, 100.0), |h| {
        let b = if h <= 5.0 || h >= 20.0 { 0.5 } else { (PIF * (h - 5.0) / 15.0).cos().max(0.0) * 0.5 };
        (wy.hum + (0.45 - b) * 30.0).clamp(15.0, 100.0)
    });
    let dew = hour_now(wy, now).map(|h| h.dew).unwrap_or_else(|| wy.temp - (100.0 - wy.hum) / 5.0);
    let s = if wy.hum >= 70.0 {
        tr("O ar está úmido agora.")
    } else if wy.hum <= 35.0 {
        tr("O ar está seco agora.")
    } else {
        tr("Umidade confortável agora.")
    };
    let body = format!("{} {}", cf!(tr("O ponto de orvalho é de %d° agora."), tf_(dew).round() as i32), s);
    let lines = wrap_lines(tf("pop_body"), &body, pop_body_w());
    let body_y = if pop_azul() { 474.0f32 } else { 462.0f32 }; // titulo do resumo 444/434, como vento
    let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
    let pi = pop_begin(sz, wy, ph, "hum", &heading("UMIDADE"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&format!("{}%", val_at_hour(&vals, hr).round() as i32), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
    } else {
        text(&format!("{}%", wy.hum.round() as i32), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 126.0, r.right - pop_in(), r.top + 164.0), white);
        text(&cf!(tr("Ponto de orvalho: %d°"), tf_(dew).round() as i32), tf("pop_caption"), rf(r.left + pop_in(), r.top + 163.0, r.right - pop_in(), r.top + 180.0), pop_ink(0.72));
    }
    let marks: Vec<(f32, String)> = Vec::new();
    draw_pop_chart(
        r,
        wy,
        sel,
        &vals,
        0.0,
        100.0,
        25.0,
        rgb(191, 90, 242, 1.0), // v30 humidity gradient end #BF5AF2
        col(0.35, 0.58, 0.75, 0.49),
        col(0.16, 0.24, 0.42, 0.42),
        212.0,
        if sel == 0 { Some(now_h) } else { None },
        if sel == 0 && hora.is_none() { Some(now_h) } else { None },
        hora,
        &marks,
        &|v| format!("{}%", v.round() as i32),
        true,
        None,
        rgb(191, 90, 242, 1.0),
        true,
    );
    pop_heading(r, body_y, &tr("Previsão"));
    pop_body_lines(r, body_y, &lines, 0.92);
}

// ---------------------------------------------------------------- 37: nascer e por do sol

fn dur_fmt(secs: f64) -> String {
    let total = (secs / 60.0).round() as i64;
    let h = total / 60;
    let m = total.rem_euclid(60);
    if is_ja_ui() {
        format!("{h}時間{m:02}分")
    } else {
        format!("{h}h {m:02}m")
    }
}

/// evento solar (Almanac for Computers): zenith 90.833 nascer/por, 96 crepusculo civil.
/// Devolve unix do evento na data local (y,m,d). Precisao ~1min (Nagoya 2026-12-20:
/// 6:56/16:43, civil 6:27/17:11).
fn sun_event_unix(y: i32, m: i32, d: i32, lat: f64, lon: f64, zenith: f64, rising: bool, off: i64) -> Option<f64> {
    let dim = [31, if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let n: i32 = dim[..(m - 1) as usize].iter().sum::<i32>() + d;
    let lng_hour = lon / 15.0;
    let t = n as f64 + if rising { (6.0 - lng_hour) / 24.0 } else { (18.0 - lng_hour) / 24.0 };
    let mean_anom = 0.9856 * t - 3.289;
    let mut lng = mean_anom + 1.916 * mean_anom.to_radians().sin() + 0.020 * (2.0 * mean_anom).to_radians().sin() + 282.634;
    lng = lng.rem_euclid(360.0);
    let mut ra = (0.91764 * lng.to_radians().tan()).atan().to_degrees().rem_euclid(360.0);
    ra += (lng / 90.0).floor() * 90.0 - (ra / 90.0).floor() * 90.0;
    ra /= 15.0;
    let sin_dec = 0.39782 * lng.to_radians().sin();
    let cos_dec = sin_dec.asin().cos();
    let cos_h = (zenith.to_radians().cos() - sin_dec * lat.to_radians().sin()) / (cos_dec * lat.to_radians().cos());
    if !(-1.0..=1.0).contains(&cos_h) {
        return None;
    }
    let h = if rising { 360.0 - cos_h.acos().to_degrees() } else { cos_h.acos().to_degrees() } / 15.0;
    let local_t = h + ra - 0.06571 * t - 6.622;
    let ut = (local_t - lng_hour).rem_euclid(24.0);
    // meia-noite UTC da data civil + UT, ajustado para o dia local
    let days = {
        let y2 = if m <= 2 { y - 1 } else { y } as i64;
        let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
        let yoe = y2 - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + d as i64 - 1 - 719468
    };
    let mut ev = days as f64 * 86400.0 + ut * 3600.0;
    let dia0 = days as f64 * 86400.0 - off as f64;
    while ev < dia0 - 43200.0 { ev += 86400.0; }
    while ev > dia0 + 129600.0 { ev -= 86400.0; }
    Some(ev)
}

fn pop_sun(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    // Tahoe内部座標 (dy=12 descontado): valor y56, legenda y92, placa do arco
    // abs 164-300 (margem10 r8), linhas passo32 a partir de abs334, divisores margem16,
    // medias mensais passo28 (rola alem de 640).
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let day0 = wy.days.first().cloned().unwrap_or_default();
    let white = pop_ink(1.0);
    let dur = (day.set - day.rise).max(0.0);
    // proximo evento solar (hoje) ou nascer do dia escolhido
    let big_t = if sel == 0 {
        if now < day0.rise {
            day0.rise
        } else if now < day0.set {
            day0.set
        } else if let Some(d1) = wy.days.get(1) {
            d1.rise
        } else {
            day0.set
        }
    } else {
        day.rise
    };
    let cap = cf!(tr("Horas de luz: %s."), dur_fmt(dur));
    let (lat, lon) = a().places.get(a().sel.max(0) as usize)
        .map(|pl| (pl.lat.parse::<f64>().unwrap_or(0.0), pl.lon.parse::<f64>().unwrap_or(0.0)))
        .unwrap_or((0.0, 0.0));
    let (yy0, mm0, _, _) = local_ymd(now, wy.off);
    // medias mensais calculadas (12 meses, todos os dias) + dia mais longo do mes
    let dim_of = |y: i32, m: i32| -> i32 {
        [31, if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize]
    };
    let mut monthly: Vec<(String, String)> = Vec::new();
    let (mut melhor_dur, mut melhor_md) = (0.0f64, (mm0, 1i32));
    for m in 1..=12 {
        let (mut sr, mut ss, mut n) = (0.0f64, 0.0f64, 0usize);
        for d in 1..=dim_of(yy0, m) {
            if let (Some(rise), Some(mut set)) = (
                sun_event_unix(yy0, m, d, lat, lon, 90.833, true, wy.off),
                sun_event_unix(yy0, m, d, lat, lon, 90.833, false, wy.off),
            ) {
                if set < rise { set += 86400.0; }
                sr += ((rise as i64 + wy.off).rem_euclid(86400)) as f64;
                ss += ((set as i64 + wy.off).rem_euclid(86400)) as f64;
                n += 1;
                if m == mm0 && set - rise > melhor_dur {
                    melhor_dur = set - rise;
                    melhor_md = (m, d);
                }
            }
        }
        if n > 0 {
            let hm = |secs: f64| format!("{}:{:02}", (secs / 3600.0) as i32, ((secs % 3600.0) / 60.0).round() as i32 % 60);
            monthly.push((idioma::month_name(m, false), format!("{} – {}", hm(sr / n as f64), hm(ss / n as f64))));
        }
    }
    let md_str = if is_ja_ui() {
        format!("{}月{}日", melhor_md.0, melhor_md.1)
    } else {
        format!("{} {}", idioma::month_name(melhor_md.0, true), melhor_md.1)
    };
    let long_txt = if is_ja_ui() {
        format!("最長日照時間: {} {}", dur_fmt(melhor_dur), md_str)
    } else {
        format!("Longest daylight: {} {}", dur_fmt(melhor_dur), md_str)
    };
    // layout vertical: Ventura fig15 medido (painel y104-340, rotulos x y328.6,
    // linhas y362.0 passo 44.5, medias mensais mesmo passo fig15b);
    // Tahoe: passo de tabela 37.3 como a lua
    let (panel_t, panel_h) = if is_leopard() { (104.0f32, 236.0f32) } else { (152.0f32, 136.0f32) };
    let rows_t = panel_t + panel_h + if is_leopard() { 22.0 } else { 34.0 };
    let row_h = if is_leopard() { 44.5f32 } else { 37.3f32 };
    let n_rows = 5usize;
    let div_y = rows_t + n_rows as f32 * row_h + 10.0;
    let avg_t = div_y + 12.0;
    let avg_b = avg_t + 28.0;
    let mon_rows_t = avg_b + 26.0;
    let mon_h = if is_leopard() { 44.5f32 } else { 28.0f32 };
    let ph = mon_rows_t + monthly.len() as f32 * mon_h + 18.0;
    let pi = pop_begin(sz, wy, ph, "sunset", &heading("NASCER E PÔR DO SOL"), sel as i32, false);
    let r = pi.r;
    if is_leopard() {
        // Ventura fig15: hora grande e legenda alinhadas a direita (x189-250.8 / 154.4-281.7)
        text(&hm_of(big_t, wy.off), tf("pop_bigr"), rf(r.left + pop_in(), r.top + 48.0, r.right - 28.0, r.top + 82.0), white);
        text(&cap, tf("pop_captionr"), rf(r.left + pop_in(), r.top + 80.0, r.right - 28.0, r.top + 96.0), pop_ink(0.72));
    } else {
        text(&hm_of(big_t, wy.off), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 44.0, r.right - pop_in(), r.top + 82.0), white);
        text(&cap, tf("pop_caption"), rf(r.left + pop_in(), r.top + 80.0, r.right - pop_in(), r.top + 96.0), pop_ink(0.72));
    }
    // painel do arco solar
    let px0 = r.left + 10.0;
    let px1 = r.right - 10.0;
    let ptop = r.top + panel_t;
    let pbot = ptop + panel_h;
    fill(rf(px0, ptop, px1, pbot), pop_ink(0.07), 8.0);
    let bx0 = px0 + 14.0;
    let bx1 = px1 - 14.0;
    let base = pbot - 24.0;
    let amp = panel_h - 60.0;
    let xl = hour_axis_labels();
    for (i, lab) in xl.iter().enumerate() {
        let x = bx0 + (bx1 - bx0) * (i as f32 * 6.0 / 24.0);
        line(pt(x, ptop + 6.0), pt(x, pbot - 20.0), pop_ink(0.06), 0.6);
        text(lab, tf("pop_axisc"), rf(x - 24.0, pbot - 18.0, x + 24.0, pbot - 4.0), pop_ink(0.66));
    }
    let arc_pts = |u0: f32, u1: f32| -> Vec<Ponto> {
        let n = 36;
        (0..=n)
            .map(|k| {
                let u = u0 + (u1 - u0) * k as f32 / n as f32;
                pt(bx0 + (bx1 - bx0) * u, base - (u * PIF).sin() * amp)
            })
            .collect()
    };
    // fracao do dia coberta pela luz solar
    let off = wy.off as f64;
    let loc_frac = |t: f64| -> f32 { (((t + off).rem_euclid(86400.0)) / 86400.0) as f32 };
    let u_rise = loc_frac(day.rise);
    let u_set = loc_frac(day.set);
    polyline(&arc_pts(0.0, 1.0), pop_ink(0.26), 1.8, false);
    if u_set > u_rise {
        polyline(&arc_pts(u_rise, u_set), rgb(255, 204, 0, 0.92), 2.4, false);
    }
    // marcador: agora (hoje) ou meio do dia
    let u_now = if sel == 0 {
        (((now + off).rem_euclid(86400.0)) / 86400.0) as f32
    } else {
        0.5
    };
    let mx = bx0 + (bx1 - bx0) * u_now;
    let my = base - ((u_now * PIF).sin() * amp).max(0.0);
    circle(pt(mx, my), 6.0, rgb(0, 0, 0, 0.28), true, 0.0);
    circle(pt(mx, my), 4.6, if u_now >= u_rise && u_now <= u_set && sel == 0 { rgb(255, 214, 60, 1.0) } else { rgb(245, 246, 250, 0.95) }, true, 0.0);
    // linhas de dados: crepusculo civil calculado (zenith 96), nao +-28min fixo
    let (dy_y, dy_m, dy_d, _) = local_ymd(day.t + 43200.0, wy.off);
    let tw_start = sun_event_unix(dy_y, dy_m, dy_d, lat, lon, 96.0, true, wy.off).unwrap_or(day.rise - 28.0 * 60.0);
    let tw_end = sun_event_unix(dy_y, dy_m, dy_d, lat, lon, 96.0, false, wy.off).unwrap_or(day.set + 28.0 * 60.0);
    let rows: [(String, String); 5] = [
        (tr("Início do crepúsculo"), hm_of(tw_start, wy.off)),
        (tr("Nascer do sol"), hm_of(day.rise, wy.off)),
        (tr("Pôr do sol"), hm_of(day.set, wy.off)),
        (tr("Fim do crepúsculo"), hm_of(tw_end, wy.off)),
        (tr("Duração do dia"), dur_fmt(dur)),
    ];
    for (i, (lab, val)) in rows.iter().enumerate() {
        let y = r.top + rows_t + i as f32 * row_h;
        if i > 0 {
            line(pt(r.left + 16.0, y), pt(r.right - 16.0, y), pop_ink(0.10), 0.6);
        }
        text(lab, tf("pop_body"), rf(r.left + pop_in(), y + 5.0, r.right - 110.0, y + 27.0), pop_ink(0.92));
        text(val, tf("pop_br"), rf(r.right - 110.0, y + 5.0, r.right - 18.0, y + 27.0), white);
    }
    line(pt(r.left + 16.0, r.top + div_y), pt(r.right - 16.0, r.top + div_y), pop_ink(0.14), 0.7);
    text(&tr("Média de nascer e pôr do sol"), tf("pop_sect"), rf(r.left + pop_in(), r.top + avg_t, r.right - pop_in(), r.top + avg_t + 22.0), white);
    text(&long_txt, tf("pop_caption"), rf(r.left + pop_in(), r.top + avg_b, r.right - pop_in(), r.top + avg_b + 18.0), pop_ink(0.70));
    for (i, (lab, val)) in monthly.iter().enumerate() {
        let y = r.top + mon_rows_t + i as f32 * mon_h;
        if i > 0 {
            line(pt(r.left + 16.0, y - 4.0), pt(r.right - 16.0, y - 4.0), pop_ink(0.10), 0.6);
        }
        text(lab, tf("pop_body"), rf(r.left + pop_in(), y, r.right - 140.0, y + 20.0), pop_ink(0.92));
        text(val, tf("pop_br"), rf(r.right - 140.0, y, r.right - pop_in(), y + 20.0), white);
    }
}

// ---------------------------------------------------------------- 38: lua

fn pop_moon(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let p_day = moon_phase(day.t + 43200.0);
    if !pop_azul() {
        // Ventura nao tem detalhe da lua; mantem a forma simples com faixa de dias
        let p = p_day;
        let illum = moon_illum(day.t + 43200.0);
        let dias = (((0.5 - p).rem_euclid(1.0)) * 29.530588853).round() as i32;
        let frase = if dias <= 0 { tr("A lua está cheia hoje.") } else { cf!(tr("Próxima lua cheia em %d dias."), dias) };
        let body = format!("{} {}", cf!(tr("Iluminada: %d%%"), (illum * 100.0).round() as i32), frase);
        let lines = wrap_lines(tf("pop_body"), &body, pop_body_w());
        let body_y = 320.0f32;
        let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
        let pi = pop_begin(sz, wy, ph, "moon", &heading("LUA"), sel as i32, true);
        let r = pi.r;
        let cx = r.left + pop_w_cur() * 0.5;
        unsafe {
            moon_phase_glyph(cx, r.top + 206.0, 44.0, p);
        }
        text(&moon_name(p), tf("pop_big"), rf(r.left + 14.0, r.top + 258.0, r.right - 14.0, r.top + 290.0), pop_ink(1.0));
        pop_heading(r, body_y, &tr("Detalhes da lua"));
        pop_body_lines(r, body_y, &lines, 0.92);
        return;
    }
    // Tahoe (medido): disco d165 centro y164.5, nome, data+hora, scrubber (passo de dia
    // 67pt, marcas de 3h, triangulo azul no centro), tabela 5 linhas passo 37.3,
    // calendario mensal; sem faixa de dias. Coordenadas ja descontam dy=12 do titulo.
    // Instante selecionado = agora + pop_moon_off_h (arrasto do scrubber / dia do calendario).
    let ja = is_ja_ui();
    let sel_t = now + a().pop_moon_off_h as f64 * 3600.0;
    let p = moon_phase(sel_t);
    let illum = moon_illum(sel_t);
    let (yy, mm, dd, wd) = local_ymd(sel_t, wy.off);
    // calendario: mes selecionado + pop_moon_cal (botoes de mes)
    let cal_total = yy * 12 + (mm - 1) + a().pop_moon_cal;
    let (cy, cm) = (cal_total.div_euclid(12), cal_total.rem_euclid(12) + 1);
    let dim_of = |y: i32, m: i32| -> i32 {
        [31, if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize]
    };
    let days_civil = |y: i32, m: i32, d: i32| -> i64 {
        let y2 = if m <= 2 { y - 1 } else { y } as i64;
        let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
        let yoe = y2 - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
    };
    let cal_first_days = days_civil(cy, cm, 1);
    let first_wd = (cal_first_days + 4).rem_euclid(7) as i32;
    let dim = dim_of(cy, cm);
    let nrows = ((first_wd + dim + 6) / 7).max(1);
    let about = if ja {
        "輝面率とは、月の光っている部分の面積率を表しています。満月は100%、新月は0%です。"
    } else if comum::idioma::en() {
        "Illumination refers to the percentage of the moon's Earth-facing surface that is lit. A full moon is 100% and a new moon is 0%."
    } else {
        "A iluminação é a porcentagem da face voltada para a Terra que está iluminada. Lua cheia é 100% e lua nova é 0%."
    };
    let about_lines = wrap_lines(tf("pop_body"), about, pop_body_w());
    let rows_t = 356.0f32;
    let cal_t = rows_t + 5.0 * 37.3 + 30.0;
    let grid_t = cal_t + 96.0;
    let nf_t = grid_t + nrows as f32 * 39.1 + 26.0;
    let about_t = nf_t + 2.0 * 37.3 + 26.0;
    let ph = about_t + 30.0 + about_lines.len() as f32 * 16.4 + 18.0;
    let pi = pop_begin(sz, wy, ph, "moon", &heading("LUA"), sel as i32, false);
    let r = pi.r;
    let white = pop_ink(1.0);
    let cx = r.left + pop_w_cur() * 0.5;
    unsafe {
        moon_phase_glyph(cx, r.top + 152.5, 82.5, p);
    }
    text(&moon_name(p), tf("pop_big"), rf(r.left + 14.0, r.top + 256.0, r.right - 14.0, r.top + 284.0), white);
    let hora_local = (((sel_t as i64 + wy.off).rem_euclid(86400)) / 3600) as i32;
    let date_s = if ja {
        format!("{}年{}月{}日 {} {}時", yy, mm, dd, idioma::day_name(wd, 0), hora_local)
    } else if comum::idioma::en() {
        let h12 = if hora_local % 12 == 0 { 12 } else { hora_local % 12 };
        format!("{}, {} {} at {} {}", idioma::day_name(wd, 0), idioma::month_name(mm, false), dd, h12, if hora_local < 12 { "AM" } else { "PM" })
    } else {
        format!("{}, {} {} às {}h", idioma::day_name(wd, 0), idioma::month_name(mm, false), dd, hora_local)
    };
    text(&date_s, tf("pop_captionc"), rf(r.left + 14.0, r.top + 284.0, r.right - 14.0, r.top + 300.0), pop_ink(0.72));
    // scrubber: marcas de 3h (passo 8.375pt), meia-noite branca alta, triangulo no centro
    let scr_y = r.top + 316.0;
    let (dyv, scv) = (a().pop_dy, a().pop_scroll);
    a().g_pop_scrub = Some(rf(r.left + 10.0, scr_y - 16.0 + dyv - scv, r.right - 10.0, scr_y + 26.0 + dyv - scv));
    {
        let t0 = sel_t - 2.5 * 86400.0;
        let mut t = (t0 / 10800.0).ceil() * 10800.0;
        while t <= sel_t + 2.5 * 86400.0 {
            let x = cx + ((t - sel_t) / 86400.0 * 67.0) as f32;
            if x >= r.left + 12.0 && x <= r.right - 12.0 {
                let local_h = (((t as i64 + wy.off).rem_euclid(86400)) / 3600) as i32;
                let (h, alpha) = if local_h == 0 { (13.0, 0.95) } else { (7.0, 0.40) };
                line(pt(x, scr_y - h * 0.5), pt(x, scr_y + h * 0.5), pop_ink(alpha), 1.4);
            }
            t += 10800.0;
        }
        // triangulo azul (medido no centro, acima das marcas)
        unsafe {
            br().SetColor(&rgb(64, 170, 255, 1.0));
            fill_poly_b(&[pt(cx - 6.0, scr_y - 15.0), pt(cx + 6.0, scr_y - 15.0), pt(cx, scr_y - 5.0)], br());
        }
    }
    for i in -2..=2i32 {
        let bt = sel_t + i as f64 * 86400.0;
        let is_today = local_ymd(bt, wy.off).2 == local_ymd(now, wy.off).2
            && local_ymd(bt, wy.off).1 == local_ymd(now, wy.off).1
            && local_ymd(bt, wy.off).0 == local_ymd(now, wy.off).0;
        let lab = if is_today {
            if ja { "今日".to_string() } else { "TODAY".to_string() }
        } else {
            idioma::day_name(local_ymd(bt, wy.off).3, 1).to_uppercase()
        };
        let x = cx + i as f32 * 67.0;
        text(&lab, tf("pop_captionc"), rf(x - 33.0, scr_y + 10.0, x + 33.0, scr_y + 24.0), pop_ink(if i == 0 { 0.96 } else { 0.62 }));
    }
    // tabela: rotulo x15.5, valor direita 300.9, passo 37.3 (medido)
    let next_full = moon_next_elong(sel_t, 180.0);
    let next_new = moon_next_elong(sel_t, 0.0);
    let fmt_date = |t: f64| -> String {
        let (_, m2, d2, _) = local_ymd(t, wy.off);
        if ja { format!("{}月{}日", m2, d2) } else { format!("{} {}", idioma::month_name(m2, true), d2) }
    };
    // distancia: Meeus 47.A completo (60 termos), separador de milhar
    let dist_km = moon_distance_km(sel_t);
    let milhar = |v: i64| -> String {
        let s = v.abs().to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); }
            out.push(ch);
        }
        out
    };
    let dist_s = if comum::idioma::en() && !ja {
        format!("{} MI", milhar((dist_km * 0.621371).round() as i64))
    } else {
        format!("{} km", milhar(dist_km.round() as i64))
    };
    // nascer/por da lua do dia selecionado (altitude Meeus, limbo h0=+0.125)
    let (lat, lon) = a().places.get(a().sel.max(0) as usize)
        .map(|pl| (pl.lat.parse::<f64>().unwrap_or(0.0), pl.lon.parse::<f64>().unwrap_or(0.0)))
        .unwrap_or((0.0, 0.0));
    let dia0 = (((sel_t as i64 + wy.off).div_euclid(86400)) * 86400 - wy.off) as f64;
    let moon_event = |rising: bool| -> Option<f64> {
        const H0: f64 = 0.125;
        let mut t0 = dia0;
        let mut v0 = moon_altitude(t0, lat, lon) - H0;
        let mut t = dia0 + 600.0;
        while t <= dia0 + 2.0 * 86400.0 {
            let v = moon_altitude(t, lat, lon) - H0;
            if (rising && v0 <= 0.0 && v > 0.0) || (!rising && v0 > 0.0 && v <= 0.0) {
                let (mut lo, mut hi) = (t0, t);
                for _ in 0..40 {
                    let mid = (lo + hi) / 2.0;
                    let vm = moon_altitude(mid, lat, lon) - H0;
                    if (rising && vm <= 0.0) || (!rising && vm > 0.0) { lo = mid; } else { hi = mid; }
                }
                return Some((lo + hi) / 2.0);
            }
            t0 = t;
            v0 = v;
            t += 600.0;
        }
        None
    };
    let ev_rise = moon_event(true);
    let ev_set = moon_event(false);
    let ev_row = |ev: Option<f64>, rising: bool| -> (String, String, f64) {
        let (lab, lab_next) = if ja {
            if rising { ("月の出", "次の月の出") } else { ("月の入", "次の月の入") }
        } else if rising { ("Moonrise", "Next Moonrise") } else { ("Moonset", "Next Moonset") };
        match ev {
            Some(t) => {
                let mesmo_dia = local_ymd(t, wy.off).2 == dd && local_ymd(t, wy.off).1 == mm;
                (if mesmo_dia { lab.into() } else { lab_next.into() }, hm_of(t, wy.off), t)
            }
            None => (lab.into(), "-".into(), f64::MAX),
        }
    };
    let mut ev_rows = vec![ev_row(ev_set, false), ev_row(ev_rise, true)];
    ev_rows.sort_by(|a2, b2| a2.2.partial_cmp(&b2.2).unwrap());
    let dias_full = ((next_full - sel_t) / 86400.0).ceil() as i32;
    let full_s = if ja {
        if dias_full <= 0 { "今日".into() } else { format!("{}日後", dias_full) }
    } else if dias_full <= 0 { "TODAY".into() } else if dias_full == 1 { "1 DAY".into() } else { format!("{} DAYS", dias_full) };
    let rows: Vec<(String, String)> = vec![
        (if ja { "輝面率".into() } else { "Illumination".into() }, format!("{}%", (illum * 100.0).round() as i32)),
        (ev_rows[0].0.clone(), ev_rows[0].1.clone()),
        (ev_rows[1].0.clone(), ev_rows[1].1.clone()),
        (if ja { "次の満月".into() } else { "Next Full Moon".into() }, full_s),
        (if ja { "距離".into() } else { "Distance".into() }, dist_s),
    ];
    for (i, (lab, val)) in rows.iter().enumerate() {
        let y = r.top + rows_t + i as f32 * 37.3;
        if i > 0 {
            line(pt(r.left + 16.0, y - 6.0), pt(r.right - 16.0, y - 6.0), pop_ink(0.10), 0.6);
        }
        text(lab, tf("pop_body"), rf(r.left + 15.5, y, r.left + 170.0, y + 20.0), pop_ink(0.92));
        text(val, tf("pop_br"), rf(r.right - 150.0, y, r.right - 19.1, y + 20.0), white);
    }
    // calendario do mes (botoes de mes clicaveis kind 27/28)
    let cal_lab = if ja { "カレンダー" } else { "Calendar" };
    text(cal_lab, tf("pop_sect"), rf(r.left + pop_in(), r.top + cal_t, r.right - pop_in(), r.top + cal_t + 22.0), white);
    let btn_y = r.top + cal_t + 40.0;
    for lado in 0..2 {
        let bx = if lado == 0 { r.left + 31.0 } else { r.right - 31.0 };
        let br = rf(bx - 15.45, btn_y - 9.55, bx + 15.45, btn_y + 9.55);
        fill(br, pop_ink(0.10), 6.0);
        let segs = if lado == 0 {
            vec![(pt(bx + 2.0, btn_y - 5.0), pt(bx - 2.5, btn_y)), (pt(bx - 2.5, btn_y), pt(bx + 2.0, btn_y + 5.0))]
        } else {
            vec![(pt(bx - 2.0, btn_y - 5.0), pt(bx + 2.5, btn_y)), (pt(bx + 2.5, btn_y), pt(bx - 2.0, btn_y + 5.0))]
        };
        strokes(&segs, pop_ink(0.85), 1.6);
        hit(27 + lado, 0, rf(br.left, br.top + dyv - scv, br.right, br.bottom + dyv - scv));
    }
    let mon_lab = if ja { format!("{}年{}月", cy, cm) } else { format!("{} {}", idioma::month_name(cm, false), cy) };
    text(&mon_lab, tf("pop_date"), rf(r.left + 80.0, btn_y - 11.0, r.right - 80.0, btn_y + 11.0), white);
    line(pt(r.left + 16.0, r.top + cal_t + 62.0), pt(r.right - 16.0, r.top + cal_t + 62.0), pop_ink(0.14), 0.7);
    for i in 0..7 {
        let x = r.left + 30.0 + i as f32 * 42.7;
        let letter: String = idioma::day_name(i, 1).chars().next().map(|c| c.to_string()).unwrap_or_default();
        text(&letter, tf("pop_week"), rf(x - 21.0, r.top + cal_t + 68.0, x + 21.0, r.top + cal_t + 83.0), pop_ink(0.70));
    }
    let hoje_days = days_civil(local_ymd(now, wy.off).0, local_ymd(now, wy.off).1, local_ymd(now, wy.off).2);
    for dnum in 1..=dim {
        let idx = first_wd + dnum - 1;
        let (col, row) = (idx % 7, idx / 7);
        let x = r.left + 30.0 + col as f32 * 42.7;
        let y = r.top + grid_t + row as f32 * 39.1;
        if cy == yy && cm == mm && dnum == dd {
            fill(rf(x - 16.8, y - 4.0, x + 16.8, y + 36.0), pop_ink(0.16), 8.0);
        }
        text(&format!("{dnum}"), tf("pop_captionc"), rf(x - 21.0, y, x + 21.0, y + 16.0), pop_ink(0.94));
        let t_day = (cal_first_days + dnum as i64 - 1) as f64 * 86400.0 + 43200.0 - wy.off as f64;
        unsafe {
            moon_phase_glyph(x, y + 24.0, 6.8, moon_phase(t_day));
        }
        // qualquer dia do calendario e clicavel (kind 29, arg = dias a partir de hoje)
        let arg = (cal_first_days + dnum as i64 - 1 - hoje_days) as i32;
        hit(29, arg, rf(x - 21.0, y - 4.0 + dyv - scv, x + 21.0, y + 36.0 + dyv - scv));
    }
    let nf_rows: [(String, String); 2] = if ja {
        [("新月".into(), fmt_date(next_new)), ("満月".into(), fmt_date(next_full))]
    } else {
        [("New Moon".into(), fmt_date(next_new)), ("Full Moon".into(), fmt_date(next_full))]
    };
    for (i, (lab, val)) in nf_rows.iter().enumerate() {
        let y = r.top + nf_t + i as f32 * 37.3;
        line(pt(r.left + 16.0, y - 6.0), pt(r.right - 16.0, y - 6.0), pop_ink(0.10), 0.6);
        text(lab, tf("pop_body"), rf(r.left + pop_in(), y, r.left + 170.0, y + 20.0), pop_ink(0.92));
        text(val, tf("pop_br"), rf(r.right - 150.0, y, r.right - pop_in(), y + 20.0), white);
    }
    let about_lab = if ja { "輝面率について" } else { "About Illumination" };
    text(about_lab, tf("pop_sect"), rf(r.left + pop_in(), r.top + about_t, r.right - pop_in(), r.top + about_t + 22.0), white);
    pop_body_lines(r, about_t + 30.0, &about_lines, 0.92);
}


// ---------------------------------------------------------------- 39: pressao

fn pop_press(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let day = wy.days.get(sel).cloned().unwrap_or_default();
    let _ = day;
    let p = wy.pressure;
    let vals = vals_for(wy, sel, |h| h.press.max(1.0), |_| p);
    let lo = vals.iter().cloned().fold(f32::INFINITY, f32::min);
    let hi = vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let (vmin, vmax, tick) = nice_axis(lo.min(p) - 0.5, hi.max(p) + 0.5, 4.0);
    let (lab, _) = if p >= 1023.0 {
        ("Pressão alta", "A pressão atmosférica está alta agora.")
    } else if p <= 1009.0 {
        ("Pressão baixa", "A pressão atmosférica está baixa agora.")
    } else {
        ("Pressão normal", "A pressão atmosférica está normal agora.")
    };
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
    let body = format!("{} {}", cf!(tr("A pressão atmosférica está em %d hPa."), p.round() as i32), tr(tend));
    let lines = wrap_lines(tf("pop_body"), &body, pop_body_w());
    let body_y = if pop_azul() { 474.0f32 } else { 462.0f32 }; // titulo do resumo 444/434, como vento
    let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
    let pi = pop_begin(sz, wy, ph, "gauge", &heading("PRESSÃO"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&format!("{} hPa", val_at_hour(&vals, hr).round() as i32), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
    } else {
        text(&format!("{} hPa", p.round() as i32), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 126.0, r.right - pop_in(), r.top + 164.0), white);
        text(&tr(lab), tf("pop_caption"), rf(r.left + pop_in(), r.top + 163.0, r.right - pop_in(), r.top + 180.0), pop_ink(0.72));
    }
    let marks: Vec<(f32, String)> = Vec::new();
    draw_pop_chart(
        r,
        wy,
        sel,
        &vals,
        vmin,
        vmax,
        tick,
        rgb(191, 90, 242, 1.0), // v30 pressure purple
        col(0.749, 0.353, 0.949, 0.07),
        col(0.15, 0.22, 0.38, 0.42),
        212.0,
        if sel == 0 { Some(now_h) } else { None },
        if sel == 0 && hora.is_none() { Some(now_h) } else { None },
        hora,
        &marks,
        &|v| format!("{}", v.round() as i32),
        true,
        None,
        rgb(191, 90, 242, 1.0),
        true,
    );
    pop_heading(r, body_y, &tr("Previsão"));
    pop_body_lines(r, body_y, &lines, 0.92);
}

// ---------------------------------------------------------------- 40: visibilidade

fn pop_vis(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let vis_m = hour_now(wy, now).map(|h| h.vis).unwrap_or(0.0);
    let km = vis_m / 1000.0;
    let vals = vals_for(wy, sel, |h| (h.vis / 1000.0).max(0.0), move |_| km);
    let vmax_data = vals.iter().cloned().fold(1f32, f32::max).max(km);
    let (vmin, vmax, tick) = nice_axis(0.0, vmax_data, 4.0);
    let desc = if km >= 10.0 {
        tr("Visibilidade perfeita.")
    } else if km >= 5.0 {
        tr("Boa visibilidade.")
    } else if km > 0.0 {
        tr("Visibilidade reduzida.")
    } else {
        tr("Sem dados de visibilidade agora.")
    };
    let lines = wrap_lines(tf("pop_body"), &desc, pop_body_w());
    let body_y = if pop_azul() { 474.0f32 } else { 462.0f32 }; // titulo do resumo 444/434, como vento
    let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
    let pi = pop_begin(sz, wy, ph, "eye", &heading("VISIBILIDADE"), sel as i32, true);
    let r = pi.r;
    let white = pop_ink(1.0);
    let now_h = now_hour_local(wy, now);
    let hora = a().detalhe_hora;
    let fm = |v: f32| if v >= 10.0 { format!("{:.0} km", v) } else if v > 0.0 { format!("{:.1} km", v) } else { "—".to_string() };
    if let Some(hr) = hora {
        text(&hm_h(hr), tf("pop_captionc"), rf(r.left + 14.0, r.top + 121.0, r.right - 14.0, r.top + 137.0), pop_ink(0.72));
        text(&fm(val_at_hour(&vals, hr)), tf("pop_bigc"), rf(r.left + 14.0, r.top + 136.0, r.right - 14.0, r.top + 174.0), white);
    } else {
        text(&fm(km), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 126.0, r.right - pop_in(), r.top + 164.0), white);
        text(&desc, tf("pop_caption"), rf(r.left + pop_in(), r.top + 163.0, r.right - pop_in(), r.top + 180.0), pop_ink(0.72));
    }
    let marks: Vec<(f32, String)> = Vec::new();
    draw_pop_chart(
        r,
        wy,
        sel,
        &vals,
        vmin,
        vmax,
        tick,
        pop_ink(1.0), // v30 visibility white
        col(1.0, 1.0, 1.0, 0.525),
        col(0.15, 0.24, 0.38, 0.42),
        212.0,
        if sel == 0 { Some(now_h) } else { None },
        if sel == 0 && hora.is_none() { Some(now_h) } else { None },
        hora,
        &marks,
        &|v| format!("{:.0}", v),
        true,
        None,
        pop_ink(1.0),
        true,
    );
    pop_heading(r, body_y, &tr("Previsão"));
    pop_body_lines(r, body_y, &lines, 0.92);
}

fn pop_averages(sz: D2D_SIZE_F, wy: &Wx, now: f64, sel: usize) {
    let (hoje, media) = match (wy.days.first(), wy.avg_hi) {
        (Some(d0), m) if m != 0.0 => (d0.hi, m),
        _ => (0.0, 0.0),
    };
    let dif = (tf_(hoje) - tf_(media)).round() as i32;
    if !pop_azul() {
        // Ventura nao tem detalhe de medias; forma simples
        let desc = if is_ja_ui() {
            format!("今日 最高: {}
平均 最高: {}", tf_(hoje).round() as i32, tf_(media).round() as i32)
        } else {
            format!("Hoje Max: {}
Media Max: {}", tf_(hoje).round() as i32, tf_(media).round() as i32)
        };
        let lines = wrap_lines(tf("pop_body"), &desc, pop_body_w());
        let body_y = 128.0f32;
        let ph = body_y + lines.len() as f32 * 16.4 + 14.0;
        let pi = pop_begin(sz, wy, ph, "temp", &heading("MEDIAS"), sel as i32, false);
        let r = pi.r;
        let white = pop_ink(1.0);
        let sinal = if dif > 0 { "+" } else { "" };
        let uni = if unidade_f() { "°F" } else { "°C" };
        text(&format!("{sinal}{dif}{uni}"), tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 56.0, r.right - pop_in(), r.top + 94.0), white);
        pop_heading(r, body_y, &tr("Previsão"));
        pop_body_lines(r, body_y, &lines, 0.92);
        return;
    }
    // Tahoe (medido): seletor Temperatura/Precipitacao, valor, grafico 240 com hero e
    // legenda (margens t10/l16/b0/r16), Summary e Monthly Averages. dy=12 descontado.
    // Dados: climatologia ERA5 2016-2025 (media_clima): faixa normal horaria p10/p90,
    // medias mensais, chuva de 30 dias e media do periodo.
    let ja = is_ja_ui();
    let kind = a().pop_avg_kind.clamp(0, 1);
    let (_, mm, dd, _) = local_ymd(now, wy.off);
    let mes_nome = idioma::month_name(mm, false);
    let band: Vec<(f32, f32)> = if wy.norm_band.len() == 24 {
        wy.norm_band.clone()
    } else {
        (0..24).map(|h| {
            let c = bell_temp(wy.avg_lo, media, h as f32);
            (c - 2.5, c + 2.5)
        }).collect()
    };
    let norm_lo = band.iter().map(|b| b.0).fold(f32::INFINITY, f32::min);
    let norm_hi = band.iter().map(|b| b.1).fold(f32::NEG_INFINITY, f32::max);
    let mon_hi = if wy.mon_avg_hi != 0.0 { wy.mon_avg_hi } else { media };
    let mon_lo = if wy.mon_avg_lo != 0.0 { wy.mon_avg_lo } else { wy.avg_lo };
    let (summary, monthly) = if kind == 0 {
        let s = if ja {
            format!("{}月{}日の標準範囲は{}°から{}°で、平均最高気温は{}°です。今日の最高気温は{}°の予想です。", mm, dd, tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32, tf_(media).round() as i32, tf_(hoje).round() as i32)
        } else if comum::idioma::en() {
            format!("For {} {}, the normal temperature range is {}° to {}°, and the average high is {}°. Today's high temperature is {}°.", mes_nome, dd, tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32, tf_(media).round() as i32, tf_(hoje).round() as i32)
        } else {
            format!("Para {} de {}, a faixa normal e de {}° a {}°, e a maxima media e {}°. A maxima de hoje e {}°.", dd, mes_nome, tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32, tf_(media).round() as i32, tf_(hoje).round() as i32)
        };
        let m = if ja {
            format!("{}月の平均最低気温は{}°、平均最高気温は{}°です。", mm, tf_(mon_lo).round() as i32, tf_(mon_hi).round() as i32)
        } else if comum::idioma::en() {
            format!("For {}, the average daily low is {}°, and the average daily high is {}°.", mes_nome, tf_(mon_lo).round() as i32, tf_(mon_hi).round() as i32)
        } else {
            format!("Para {}, a minima media diaria e {}° e a maxima media diaria e {}°.", mes_nome, tf_(mon_lo).round() as i32, tf_(mon_hi).round() as i32)
        };
        (s, m)
    } else {
        let rel = if wy.precip30_avg > 0.0 {
            let d = wy.precip30 - wy.precip30_avg;
            if d.abs() <= wy.precip30_avg * 0.1 {
                if ja { "平均的な量です" } else if comum::idioma::en() { "about average for this time frame" } else { "perto da media do periodo" }
            } else if d > 0.0 {
                if ja { "平均より多い量です" } else if comum::idioma::en() { "above average for this time frame" } else { "acima da media do periodo" }
            } else if ja { "平均より少ない量です" } else if comum::idioma::en() { "below average for this time frame" } else { "abaixo da media do periodo" }
        } else { "" };
        let s = if ja {
            format!("過去30日間に{}mmの降水がありました。これはこの期間の{}。30日平均は{}mmです。", fmt_mm(wy.precip30), rel, fmt_mm(wy.precip30_avg))
        } else if comum::idioma::en() {
            format!("There has been {} mm of precipitation over the past 30 days, which is {}. The 30-day average is {} mm.", fmt_mm(wy.precip30), rel, fmt_mm(wy.precip30_avg))
        } else {
            format!("Houve {} mm de precipitacao nos ultimos 30 dias, {}. A media de 30 dias e {} mm.", fmt_mm(wy.precip30), rel, fmt_mm(wy.precip30_avg))
        };
        let m = if ja {
            format!("{}月の平均総降水量は{}mmです。", mm, fmt_mm(wy.mon_precip))
        } else if comum::idioma::en() {
            format!("For {}, the average total precipitation is {} mm.", mes_nome, fmt_mm(wy.mon_precip))
        } else {
            format!("Para {}, a precipitacao total media e {} mm.", mes_nome, fmt_mm(wy.mon_precip))
        };
        (s, m)
    };
    let sum_lines = wrap_lines(tf("pop_body"), &summary, pop_body_w());
    let mon_lines = wrap_lines(tf("pop_body"), &monthly, pop_body_w());
    let frame_t = 158.0f32;
    let legend_y = frame_t + POP_CHART_H + 10.0;
    let sum_t = legend_y + 36.0;
    let sum_b = sum_t + 28.0;
    let div_y = sum_b + sum_lines.len() as f32 * 16.4 + 14.0;
    let mon_t = div_y + 16.0;
    let mon_b = mon_t + 28.0;
    let ph = mon_b + mon_lines.len() as f32 * 16.4 + 18.0;
    let pi = pop_begin(sz, wy, ph, "temp", &heading("MEDIAS"), sel as i32, false);
    let r = pi.r;
    let white = pop_ink(1.0);
    let (dyv, scv) = (a().pop_dy, a().pop_scroll);
    // seletor Temperature / Precipitation (clicavel kind 25/26)
    let track = rf(r.left + 15.5, r.top + 61.6, r.right - 15.5, r.top + 92.5);
    fill(track, pop_ink(0.10), 9.0);
    let half = (track.right - track.left) * 0.5;
    let sel_rect = if kind == 0 {
        rf(track.left, track.top, track.left + half, track.bottom)
    } else {
        rf(track.left + half, track.top, track.right, track.bottom)
    };
    fill(inflate(sel_rect, -2.0), pop_ink(0.34), 7.0);
    let (seg0, seg1) = if ja { ("気温", "降水") } else if comum::idioma::en() { ("Temperature", "Precipitation") } else { ("Temperatura", "Precipitação") };
    text(seg0, tf("pop_captionc"), rf(track.left, track.top + 8.0, track.left + half, track.bottom - 4.0), pop_ink(if kind == 0 { 0.96 } else { 0.55 }));
    text(seg1, tf("pop_captionc"), rf(track.left + half, track.top + 8.0, track.right, track.bottom - 4.0), pop_ink(if kind == 1 { 0.96 } else { 0.55 }));
    hit(25, 0, rf(track.left, track.top + dyv - scv, track.left + half, track.bottom + dyv - scv));
    hit(26, 0, rf(track.left + half, track.top + dyv - scv, track.right, track.bottom + dyv - scv));
    let (main_s, sub_s) = if kind == 0 {
        let main_s = if ja {
            format!("平均より{}°{}", dif.abs(), if dif >= 0 { "高い" } else { "低い" })
        } else if comum::idioma::en() {
            format!("{}{}° from average", if dif > 0 { "+" } else { "" }, dif)
        } else {
            format!("{}{}° da media", if dif > 0 { "+" } else { "" }, dif)
        };
        let sub_s = if ja {
            format!("平均最高気温: {}°", tf_(media).round() as i32)
        } else if comum::idioma::en() {
            format!("Average high: {}°", tf_(media).round() as i32)
        } else {
            format!("Maxima media: {}°", tf_(media).round() as i32)
        };
        (main_s, sub_s)
    } else {
        let dmm = wy.precip30 - wy.precip30_avg;
        let main_s = if ja {
            format!("平均より{}{}mm", if dmm >= 0.0 { "+" } else { "-" }, fmt_mm(dmm.abs()))
        } else if comum::idioma::en() {
            format!("{}{} mm from average", if dmm >= 0.0 { "+" } else { "-" }, fmt_mm(dmm.abs()))
        } else {
            format!("{}{} mm da media", if dmm >= 0.0 { "+" } else { "-" }, fmt_mm(dmm.abs()))
        };
        let sub_s = if ja {
            format!("過去30日: {}mm", fmt_mm(wy.precip30))
        } else if comum::idioma::en() {
            format!("Last 30 days: {} mm", fmt_mm(wy.precip30))
        } else {
            format!("Ultimos 30 dias: {} mm", fmt_mm(wy.precip30))
        };
        (main_s, sub_s)
    };
    text(&main_s, tf("pop_bigleft"), rf(r.left + pop_in(), r.top + 108.0, r.right - pop_in(), r.top + 140.0), white);
    text(&sub_s, tf("pop_caption"), rf(r.left + pop_in(), r.top + 138.0, r.right - pop_in(), r.top + 154.0), pop_ink(0.72));
    // quadro do grafico 240, placa raio 8 margem 10 (medido abs y170-410)
    let fr = rf(r.left + 10.0, r.top + frame_t, r.right - 10.0, r.top + frame_t + POP_CHART_H);
    fill(fr, pop_ink(0.07), 8.0);
    let x0 = r.left + 24.0;
    let x1 = r.left + 272.7;
    let ptop = fr.top + 72.0;
    let pbot = fr.top + 220.0;
    if kind == 0 {
        let hero_lab = if ja { "今日の最高気温" } else if comum::idioma::en() { "Today's High" } else { "Maxima de hoje" };
        text(hero_lab, tf("pop_caption"), rf(r.left + 23.6, fr.top + 14.0, r.left + 180.0, fr.top + 28.0), pop_ink(0.80));
        text(&graus(hoje), tf("pop_bigleft"), rf(r.left + 23.6, fr.top + 30.0, r.left + 180.0, fr.top + 62.0), white);
        let today = temp_vals(wy, 0);
        let lo_v = norm_lo.min(today.iter().cloned().fold(f32::INFINITY, f32::min)) - 2.0;
        let hi_v = norm_hi.max(today.iter().cloned().fold(f32::NEG_INFINITY, f32::max)) + 2.0;
        let (amin, amax, atick) = nice_axis(lo_v, hi_v, 8.0);
        let yv = |v: f32| pbot - ((v - amin) / (amax - amin).max(1.0)).clamp(0.0, 1.0) * (pbot - ptop);
        let xu = |h: f32| x0 + (h / 24.0).clamp(0.0, 1.0) * (x1 - x0);
        let mut v = amin;
        while v <= amax + atick * 0.01 {
            let y = yv(v);
            line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
            text(&format!("{}°", tf_(v).round() as i32), tf("pop_axisr"), rf(x1 + 6.0, y - 7.0, r.right - 2.0, y + 7.0), pop_ink(0.70));
            v += atick;
        }
        // faixa normal horaria (p10-p90): poligono entre as curvas superior e inferior
        let mut poly: Vec<Ponto> = Vec::new();
        for h in 0..=24 {
            let b = band[h.min(23)];
            poly.push(pt(xu(h as f32), yv(b.1)));
        }
        for h in (0..=24).rev() {
            let b = band[h.min(23)];
            poly.push(pt(xu(h as f32), yv(b.0)));
        }
        unsafe {
            if let Some(g) = linear(rt(), &[(0.0, rgb(190, 150, 70, 0.62)), (1.0, rgb(130, 105, 45, 0.45))], pt(0.0, ptop), pt(0.0, pbot)) {
                fill_poly_b(&poly, &g);
            }
        }
        // curva de hoje (5pt) + marcador na hora atual
        let dense = catmull_dense(&today);
        let pts: Vec<Ponto> = dense.iter().map(|&(h, v)| pt(xu(h), yv(v))).collect();
        unsafe {
            br().SetColor(&rgb(255, 197, 66, 1.0));
            let st = ic_style();
            comum::draw_polyline(rt(), br(), &pts, 5.0, false, st.as_ref());
        }
        let nh = now_hour_local(wy, now);
        let mp = pt(xu(nh), yv(val_at_hour(&today, nh)));
        circle(mp, 6.0, rgb(20, 20, 22, 0.95), true, 0.0);
        circle(mp, 3.2, rgb(255, 197, 66, 1.0), true, 0.0);
        let xl = hour_axis_labels();
        for (i, lab) in xl.iter().enumerate() {
            let x = xu(i as f32 * 6.0);
            let bx = (x - 20.0).clamp(r.left + 2.0, r.right - 42.0);
            text(lab, tf("pop_axisc"), rf(bx, pbot + 4.0, bx + 40.0, pbot + 18.0), pop_ink(0.64));
        }
    } else {
        let hero_lab = if ja { "過去30日" } else if comum::idioma::en() { "Last 30 Days" } else { "Ultimos 30 dias" };
        text(hero_lab, tf("pop_caption"), rf(r.left + 23.6, fr.top + 14.0, r.left + 200.0, fr.top + 28.0), pop_ink(0.80));
        text(&format!("{} mm", fmt_mm(wy.precip30)), tf("pop_bigleft"), rf(r.left + 23.6, fr.top + 30.0, r.left + 220.0, fr.top + 62.0), white);
        let daily = if wy.precip_daily30.len() == 30 { wy.precip_daily30.clone() } else { vec![0.0; 30] };
        let avg_day = if wy.precip30_avg > 0.0 { wy.precip30_avg / 30.0 } else { 0.0 };
        let vmax_d = daily.iter().cloned().fold(avg_day, f32::max).max(1.0);
        let (amin, amax, atick) = nice_axis(0.0, vmax_d * 1.15, 4.0);
        let yv = |v: f32| pbot - ((v - amin) / (amax - amin).max(0.1)).clamp(0.0, 1.0) * (pbot - ptop);
        let mut v = amin;
        while v <= amax + atick * 0.01 {
            let y = yv(v);
            line(pt(x0, y), pt(x1, y), pop_ink(0.10), 1.0);
            text(&fmt_mm(v), tf("pop_axisr"), rf(x1 + 6.0, y - 7.0, r.right - 2.0, y + 7.0), pop_ink(0.70));
            v += atick;
        }
        let slot = (x1 - x0) / 30.0;
        let bw = (slot - 2.0).max(2.0);
        for (i, &val) in daily.iter().enumerate() {
            let x = x0 + i as f32 * slot + (slot - bw) * 0.5;
            if val > 0.005 {
                grad_fill(rf(x, yv(val).max(ptop), x + bw, pbot), rgb(120, 205, 255, 0.55), rgb(130, 220, 255, 0.95), pt(x, yv(val)), pt(x, pbot), (bw * 0.5).min(3.0));
            } else {
                fill(rf(x, pbot - 1.5, x + bw, pbot), pop_ink(0.16), 1.0);
            }
        }
        if avg_day > 0.0 {
            unsafe {
                if let Some(ds) = dash_style(6.0, 10.0, 2.0) {
                    br().SetColor(&pop_ink(0.65));
                    let _ = rt().DrawLine(pt(x0, yv(avg_day)), pt(x1, yv(avg_day)), br(), 2.0, &ds);
                }
            }
        }
        for (i, lab) in [(0usize, "-30"), (10, "-20"), (20, "-10")].iter() {
            let x = x0 + *i as f32 * slot;
            text(lab, tf("pop_axisc"), rf(x - 20.0, pbot + 4.0, x + 20.0, pbot + 18.0), pop_ink(0.64));
        }
        let today_lab = if ja { "今日" } else { "Today" };
        text(today_lab, tf("pop_axisc"), rf(x1 - 40.0, pbot + 4.0, x1 + 4.0, pbot + 18.0), pop_ink(0.64));
    }
    // legenda: dot d9.1 margem esquerda 16, topo 10 abaixo do quadro
    let (leg0, leg1) = if kind == 0 {
        let l1 = if ja {
            format!("標準範囲 ({}°から{}°)", tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32)
        } else if comum::idioma::en() {
            format!("Normal Range ({}° to {}°)", tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32)
        } else {
            format!("Faixa normal ({}° a {}°)", tf_(norm_lo).round() as i32, tf_(norm_hi).round() as i32)
        };
        (if ja { "今日".to_string() } else { "Today".to_string() }, l1)
    } else {
        let l0 = if ja { "過去30日".to_string() } else { "Last 30 days".to_string() };
        let l1 = if ja {
            format!("平均 ({}mm/日)", fmt_mm(wy.precip30_avg / 30.0))
        } else {
            format!("Average ({} mm/day)", fmt_mm(wy.precip30_avg / 30.0))
        };
        (l0, l1)
    };
    let ly = r.top + legend_y;
    circle(pt(r.left + 20.5, ly + 6.0), 4.55, if kind == 0 { rgb(255, 197, 66, 1.0) } else { rgb(130, 215, 255, 1.0) }, true, 0.0);
    text(&leg0, tf("pop_caption"), rf(r.left + 31.0, ly, r.left + 130.0, ly + 14.0), pop_ink(0.88));
    let lx2 = r.left + 31.0 + text_w(tf("pop_caption"), &leg0) + 28.0;
    circle(pt(lx2 + 4.55, ly + 6.0), 4.55, rgb(190, 150, 70, 0.8), true, 0.0);
    text(&leg1, tf("pop_caption"), rf(lx2 + 15.0, ly, r.right - 16.0, ly + 14.0), pop_ink(0.88));
    let sum_lab = if ja { "概要" } else if comum::idioma::en() { "Summary" } else { "Resumo" };
    text(sum_lab, tf("pop_sect"), rf(r.left + pop_in(), r.top + sum_t, r.right - pop_in(), r.top + sum_t + 22.0), white);
    pop_body_lines(r, sum_b, &sum_lines, 0.92);
    line(pt(r.left + 16.0, r.top + div_y), pt(r.right - 16.0, r.top + div_y), pop_ink(0.14), 0.7);
    let mon_lab = if ja { "月間平均" } else if comum::idioma::en() { "Monthly Averages" } else { "Medias mensais" };
    text(mon_lab, tf("pop_sect"), rf(r.left + pop_in(), r.top + mon_t, r.right - pop_in(), r.top + mon_t + 22.0), white);
    pop_body_lines(r, mon_b, &mon_lines, 0.92);
}


// ---- vidro do Shell atras do balao (menu_vidro=1), mesmo protocolo dos menus
// de contexto (comum::ctxmenu ask_shell_glass / shell menus.rs vidro_msg):
// "WacOSMenuVidro" wParam = janela do balao, lParam bits 0-1 pedido
// (1 abriu, 0 fechou), bit 2 escuro, bits 4-15 margem da sombra (px),
// bits 16-27 raio do canto (px). O Shell poe o vidro (backdrop com blur)
// logo atras do corpo; o bico fica fora do vidro nesta etapa (o veu do
// material so entra com o pedido confirmado: pop_ext).
fn pop_glass_param(code: i32, dark_: bool) -> LPARAM {
    let k = sc().max(0.5);
    let margin = (POP_MARGIN * k).round() as usize;
    let radius = (pop_r() * k).round() as usize;
    LPARAM(((code & 3) as usize | if dark_ { 4 } else { 0 } | ((margin & 0xFFF) << 4) | ((radius & 0xFFF) << 16)) as isize)
}
fn pop_ask_shell_glass(hw: HWND) -> bool {
    if !pop_azul() {
        return false; // vidro claro e do Tahoe/GG, como nos menus
    }
    let Some(sh) = find_window("ShellMensagens") else { return false };
    let mut r = 0usize;
    unsafe {
        SendMessageTimeoutW(sh, reg_msg("WacOSMenuVidro"), WPARAM(hw.0 as usize), pop_glass_param(1, dark()), SMTO_ABORTIFHUNG, 250, Some(&mut r)).0 != 0 && r == 1
    }
}
fn pop_tell_shell_glass(code: i32) {
    if !a().pop_ext {
        return;
    }
    a().pop_ext = false;
    let Some(hw) = a().pop_hwnd else { return };
    let Some(sh) = find_window("ShellMensagens") else { return };
    unsafe {
        let _ = PostMessageW(sh, reg_msg("WacOSMenuVidro"), WPARAM(hw.0 as usize), pop_glass_param(code, false));
    }
}
/// fechar o balao: avisa o Shell (code 0) e esquece o retangulo do pedido,
/// para reabrir no mesmo lugar pedir o vidro de novo
pub(super) fn pop_tell_close() {
    pop_tell_shell_glass(0);
    a().pop_ext_rect = None;
}

fn pop_finish() {
    a().pop_drawing = false;
    if a().pop_clip {
        a().pop_clip = false;
        unsafe {
            let _ = rt().PopAxisAlignedClip();
            rt().SetTransform(&comum::mat::trans(a().pop_tx, a().pop_ty));
        }
        if a().pop_layer {
            a().pop_layer = false;
            unsafe {
                let _ = rt().PopLayer();
            }
        }
        // barra de rolagem (quando o conteudo passa da altura maxima de 638)
        if let Some(r) = a().g_pop_rect {
            let full = a().pop_full_h;
            let vis = a().pop_vis_h;
            if full > vis + 0.5 {
                let ct = a().pop_content_top;
                let track_top = r.top + ct + 8.0;
                let track_bot = r.bottom - 10.0;
                let track_h = (track_bot - track_top).max(20.0);
                let vis_c = (vis - ct).max(10.0);
                let full_c = (full - ct).max(vis_c);
                let thumb_h = (track_h * vis_c / full_c).clamp(24.0, track_h);
                let maxs = (full - vis).max(0.001);
                let ty = track_top + (track_h - thumb_h) * (a().pop_scroll / maxs).clamp(0.0, 1.0);
                fill(rf(r.right - 8.0, ty, r.right - 4.0, ty + thumb_h), pop_ink(0.34), 2.0);
            }
        }
    }
    if let Some(off) = a().pop_off.take() {
        let px = app2d::offscreen_pixels(&off);
        let (w, h) = (off.w, off.h);
        app2d::offscreen_end(off);
        if let (Some(hw), Some((x, y))) = (a().pop_hwnd, a().pop_dst) {
            // geometria nova (abriu, trocou de lado/tamanho): pede o vidro ao
            // Shell antes de mostrar (ele recusa pedido com a janela visivel);
            // mesmo retangulo nao pede de novo (rolagem/animacao nao piscam)
            let rect = (x, y, w, h);
            let pedir = a().pop_ext_rect != Some(rect);
            if pedir {
                pop_tell_shell_glass(0);
                unsafe {
                    let _ = ShowWindow(hw, SW_HIDE);
                }
            }
            app2d::present_layered(hw, x, y, w, h, &px);
            if pedir {
                a().pop_ext_rect = Some(rect);
                a().pop_ext = pop_ask_shell_glass(hw);
            }
            unsafe {
                let _ = ShowWindow(hw, SW_SHOWNOACTIVATE);
                // acima das janelas de sombra do shell (reerguidas na ativacao):
                // sem isto o clique no balao fora da janela principal caia na sombra
                let _ = SetWindowPos(hw, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            if pedir && a().pop_ext {
                invalidate(); // redesenha ja com o veu sobre o vidro confirmado
            }
        }
    }
}

pub(super) fn pop_hide() {
    pop_tell_close();
    if let Some(hw) = a().pop_hwnd {
        unsafe {
            let _ = ShowWindow(hw, SW_HIDE);
        }
    }
}

fn popover(sz: D2D_SIZE_F, wy: &Wx, now: f64, pk: i32, dk: i32) {
    let n = wy.days.len().max(1);
    let sel = dk.clamp(0, n as i32 - 1) as usize;
    a().g_pop_plot = None;
    a().g_pop_scrub = None;
    match pk {
        30 => pop_uv(sz, wy, now, sel),
        31 => pop_temp(sz, wy, now, sel),
        32 => pop_air(sz, wy, now, sel),
        33 => pop_precip(sz, wy, now, sel),
        34 => pop_wind(sz, wy, now, sel),
        35 => pop_feels(sz, wy, now, sel),
        36 => pop_hum(sz, wy, now, sel),
        37 => pop_sun(sz, wy, now, sel),
        38 => pop_moon(sz, wy, now, sel),
        39 => pop_press(sz, wy, now, sel),
        40 => pop_vis(sz, wy, now, sel),
        41 => pop_averages(sz, wy, now, sel),
        _ => {}
    }
    pop_finish();
}

// ---------------------------------------------------------------- rolagem / pintura geral

pub(super) fn on_wheel(h: HWND, l: LPARAM, w_: WPARAM) {
    if bar() <= 0.0 || a().mapa_aberto || a().detalhe.is_some() {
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
        a().g_pop_rect = None;
        a().g_pop_plot = None;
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
        let sb = sb_w();
        let fora = (1.0 - anim) * (sb + 16.0);
        let pr_painel = rf(8.0 - fora, 8.0, 8.0 + sb - fora, sz.height - 8.0); // largura ideal Tahoe 272
        let sbg = if th {
            if painel { (pr_painel.right + 4.0 * anim).max(0.0) } else { 0.0 }
        } else if painel {
            sb
        } else {
            0.0
        };
        let sel = a().sel;
        let have = sel >= 0 && (sel as usize) < a().places.len();
        let pl = if have { a().places[sel as usize].clone() } else { Place::default() };
        let area_ceu = rf(sbg, 0.0, sz.width, sz.height);
        a().sky_area = Some(area_ceu);
        sky_fill(area_ceu, &pl.wx);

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
                    if escuro {
                        // veu azul-acinzentado sobre o vidro (medido #252F3B translucido; antes neutro #323234)
                        comum::squircle::fill(rt(), br(), pr, 18.0, rgb(37, 47, 59, 0.55));
                    }
                } else {
                    comum::tahoe::set_panel(wnd(), rf(0.0, 0.0, 0.0, 0.0), 0.0);
                    comum::squircle::fill(rt(), br(), pr, 18.0, if escuro { rgb(37, 47, 59, 1.0) } else { app2d::sidebar_inativa(escuro) });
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
                pr = side_backdrop(sb, sz.height, escuro);
                if is_seq() && escuro {
                    // Sequoia sidebar ground measured (umimi cloudy day): slate (77,90,99)
                    fill(rf(0.0, 0.0, sb, sz.height), rgb(77, 90, 99, 1.0), 0.0);
                }
            }
            let sy = if th { 8.0 } else { 0.0 };
            let sx0 = if th { pr.left + 8.0 } else { 9.0 };
            let sx1 = if th { pr.right - 12.0 } else { (sb - 8.0).max(sx0 + 60.0) }; // Tahoe: 252 de largura
            let clip_p = if th { rf(pr.left + 2.0, 0.0, pr.right - 2.0, sz.height) } else if is_seq() { rf(0.0, 0.0, sz.width, sz.height) } else { rf(0.0, 0.0, sb, sz.height) };
            push_clip(clip_p);
            // busca (texto desenhado pelo app, sem o EDIT nativo); o botão + fica FORA do painel, ao lado do
            // botão da barra lateral, e só aparece quando um resultado da busca está em prévia
            // Sequoia measured: search is a toolbar field at content top-right, not in sidebar
            let sr = if th { rf(sx0, 53.0, sx1, 90.0) } else if is_seq() { rf(sz.width - 196.0, 10.0, sz.width - 12.0, 36.0) } else { rf(sx0, 63.0 + sy, sx1, 97.0 + sy) };
            if a().side {
                a().g_search = Some(sr);
            }
            glass_field(sr, escuro);
            if th && escuro {
                // campo mais escuro que o painel (medido #20242D sobre #28313A)
                fill(sr, rgb(16, 22, 30, 0.55), (sr.bottom - sr.top) / 2.0);
            }
            let foco = a().search_foco;
            let rad_sr = (sr.bottom - sr.top) / 2.0;
            if foco {
                fill(sr, if escuro { pop_ink(0.06) } else { rgb(255, 255, 255, 0.35) }, rad_sr);
                let ac = accent();
                stroke_rect(inflate(sr, 1.5), col(ac.r, ac.g, ac.b, 0.55), rad_sr + 1.5, 2.5);
            }
            icon_search(pt(sr.left + 18.0, (sr.top + sr.bottom) * 0.5), gray, 0.9);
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
                circle(pt(bcx, bcy), 8.5, if escuro { pop_ink(0.22) } else { rgb(0, 0, 0, 0.16) }, true, 0.0);
                strokes(
                    &[(pt(bcx - 3.2, bcy - 3.2), pt(bcx + 3.2, bcy + 3.2)), (pt(bcx - 3.2, bcy + 3.2), pt(bcx + 3.2, bcy - 3.2))],
                    if escuro { rgb(245, 245, 247, 0.95) } else { rgb(29, 29, 31, 0.9) },
                    1.5,
                );
                hit(12, 0, rf(bcx - 14.0, sr.top, sr.right, sr.bottom));
            }
            hit(2, 0, sr);
            let mut y = if th { 100.0 } else { 108.0 + sy };
            push_clip(rf(pr.left + 4.0, if th { 96.0 } else { 104.0 + sy }, pr.right - 4.0, sz.height));
            if a().achados.is_empty() {
                // convite da barra de menus (Tahoe medido): so enquanto barra_clima estiver desligado e sem dispensar
                let promo = ajustes::ler_padrao();
                if promo.get("barra_clima").map(String::as_str) != Some("1") && promo.get("clima_barra_promo").map(String::as_str) != Some("0") {
                    let pr2 = rf(sx0, y, sx1, y + if th { 164.0 } else { 118.0 });
                    fill(pr2, if escuro { rgb(16, 22, 30, 0.35) } else { rgb(255, 255, 255, 0.55) }, 14.0);
                    let (titulo, corpo, botao) = if is_ja_ui() {
                        ("\"天気\"をメニューバーに追加", "システム設定で今日の天気が常に画面の上部に表示されるようにできます。", "システム設定に移動")
                    } else if comum::idioma::en() {
                        ("Add \"Weather\" to the menu bar", "Show today's weather at the top of the screen at all times in Settings.", "Go to Settings")
                    } else {
                        ("Adicionar \"Tempo\" a barra de menus", "Mostre o tempo de hoje no topo da tela o tempo todo nos Ajustes.", "Ir para Ajustes")
                    };
                    if th {
                        // icone de Ajustes (quadrado cinza + engrenagem) como no banner real
                        let ic = rf(pr2.left + 16.0, pr2.top + 18.0, pr2.left + 60.0, pr2.top + 62.0);
                        fill(ic, rgb(120, 124, 130, 1.0), 10.0);
                        let (gcx, gcy) = ((ic.left + ic.right) * 0.5, (ic.top + ic.bottom) * 0.5);
                        let mut teeth: Vec<(Ponto, Ponto)> = Vec::new();
                        for k in 0..8 {
                            let a = k as f32 * std::f32::consts::PI / 4.0;
                            teeth.push((pt(gcx + a.cos() * 9.0, gcy + a.sin() * 9.0), pt(gcx + a.cos() * 14.0, gcy + a.sin() * 14.0)));
                        }
                        strokes(&teeth, rgb(235, 237, 240, 1.0), 4.0);
                        circle(pt(gcx, gcy), 9.5, rgb(235, 237, 240, 1.0), false, 3.5);
                        circle(pt(gcx, gcy), 3.5, rgb(120, 124, 130, 1.0), true, 0.0);
                        text(titulo, tf("promotitle"), rf(pr2.left + 72.0, pr2.top + 16.0, pr2.right - 36.0, pr2.top + 62.0), text_c);
                        text(corpo, tf("promobody"), rf(pr2.left + 72.0, pr2.top + 66.0, pr2.right - 16.0, pr2.top + 112.0), gray);
                    } else {
                        text(titulo, tf("smallc"), rf(pr2.left + 12.0, pr2.top + 8.0, pr2.right - 30.0, pr2.top + 28.0), text_c);
                        text(corpo, tf("desc"), rf(pr2.left + 12.0, pr2.top + 30.0, pr2.right - 12.0, pr2.top + 72.0), gray);
                    }
                    let br2 = rf(pr2.left + 16.0, pr2.bottom - 46.0, pr2.right - 16.0, pr2.bottom - 14.0);
                    fill(br2, accent(), 16.0);
                    text(botao, tf("promobtn"), br2, rgb(255, 255, 255, 1.0));
                    hit(60, 0, br2);
                    hit(61, 0, rf(pr2.right - 34.0, pr2.top + 10.0, pr2.right - 8.0, pr2.top + 36.0));
                    circle(pt(pr2.right - 21.0, pr2.top + 23.0), 11.0, if escuro { pop_ink(0.14) } else { rgb(0, 0, 0, 0.08) }, true, 0.0);
                    text("×", tf("smallc"), rf(pr2.right - 34.0, pr2.top + 10.0, pr2.right - 8.0, pr2.top + 36.0), gray);
                    y += if th { 178.0 } else { 126.0 };
                }
                let (card_h, card_pitch) = side_card_h();
                for i in 0..a().places.len() {
                    let base = rf(sx0, y, sx1, y + card_h);
                    let aberto = a().swipe_aberto == Some(i as i32);
                    let arrastando = a().swipe_arrasto.as_ref().is_some_and(|p| p.0 == i as i32);
                    let off = if (aberto || arrastando) && a().places.len() > 1 { a().swipe_dx.clamp(-SWIPE_W, 0.0) } else { 0.0 };
                    if off < -2.0 {
                        // botao vermelho de apagar atras do cartao (como no deslize do Mac)
                        let bx = sx1 - 32.0;
                        let by = y + card_h * 0.5;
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
                    y += card_pitch;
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
            if painel { (sb - 26.0, true) } else { (fechado_cx, false) }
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
            let px0 = if th { pr_painel.right + 8.0 } else { sb + 8.0 };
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

        // Ventura pinned: com o mapa aberto a coluna do meio fica so com
        // horario + 10 dias (213..533 em 984) e a busca vai para o topo direito;
        // o mapa ocupa o painel direito de 427 px (mapa_overlay)
        if a().mapa_aberto && !pop_azul() {
            iniciar_mapa(&pl);
            let mx0 = sbg + 13.0;
            let mx1 = (sz.width - 12.0 - 427.0 - 12.0).max(mx0 + 200.0);
            let now_p = now_unix();
            hourly_card(rf(mx0, 62.0, mx1, 144.0), &pl.wx, now_p);
            card_diario(rf(mx0, 160.0, mx1, sz.height - 12.0), &pl.wx, now_p);
            let sr = rf(sz.width - 204.0, 14.0, sz.width - 12.0, 42.0);
            fill(sr, rgb(255, 255, 255, 0.10), 8.0);
            unsafe {
                icon_search(pt(sr.left + 16.0, (sr.top + sr.bottom) * 0.5), rgb(255, 255, 255, 0.55), 0.85);
            }
            text(&tr("Buscar"), tf("searchg"), rf(sr.left + 30.0, sr.top, sr.right - 8.0, sr.bottom), rgb(255, 255, 255, 0.55));
            a().g_search = Some(sr);
            hit(2, 0, sr);
            mapa_overlay(sz, &pl);
            pop_hide();
            return;
        }

        header(x0c, sz.width - sbg, &pl, sel);

        let now = now_unix();
        let wy = &pl.wx;
        CARD_CLARO.store(wy.day || !wy.ok, std::sync::atomic::Ordering::Relaxed);
        // grade de tiles (guia): unidade 144x144, vao 16, raio 8 (Ventura) / 18 (Tahoe+).
        // Colunas pelo conteudo: <=663 = 2, 664-983 = 4, >=984 = 6 (max 6), centralizado, margem min 20.
        // Ventura mediu o 1o tile (horario) em y=252; Tahoe/Golden Gate em 224 (cabecalho sem compressao).
        let grid_top = if pop_azul() { 224.0f32 } else { 252.0f32 };
        let gap = 16.0f32; // GridGeometry gutterWidth Solarium 16 (2 col=304, 4 col=624)
        let tile0 = 144.0f32;
        let main_x0 = sbg;
        let main_w = (sz.width - sbg).max(120.0);
        let ncols = if main_w <= 663.0 {
            2usize
        } else if main_w < 984.0 {
            4usize
        } else {
            6usize
        };
        let need = ncols as f32 * tile0 + (ncols as f32 - 1.0) * gap;
        let avail_g = (main_w - 40.0).max(80.0);
        let cell = if need <= avail_g + 0.01 {
            tile0
        } else {
            ((avail_g - (ncols as f32 - 1.0) * gap) / ncols as f32).max(40.0)
        };
        let grid_w = ncols as f32 * cell + (ncols as f32 - 1.0) * gap;
        let gx0 = main_x0 + (main_w - grid_w) * 0.5;
        let gy0 = grid_top - a().g_scroll;
        let slot = |col: usize, row: usize, cs: usize, rs: usize| -> RectF {
            let x = gx0 + col as f32 * (cell + gap);
            let y = gy0 + row as f32 * (cell + gap);
            let w = cs as f32 * cell + (cs as f32 - 1.0) * gap;
            let h = rs as f32 * cell + (rs as f32 - 1.0) * gap;
            rf(x, y, x + w, y + h)
        };
        push_clip(rf(sbg, grid_top - 8.0, sz.width, sz.height));
        let gg = tema_atual() == comum::tema::Tema::GoldenGate;
        if ncols == 2 {
            if gg {
                // Golden Gate em 2 colunas: pilha de 2x1 / 1x1, diario e mapa em 2xN
                card_condicoes(slot(0, 0, 2, 1), wy, now);
                card_ar(slot(0, 1, 2, 1), wy);
                card_diario(slot(0, 2, 2, 3), wy, now); // 464h: row pitch 42.8 (GG rowHeight 50 regular)
                card_vento(slot(0, 5, 1, 1), wy);
                card_lua_gg(slot(1, 5, 1, 1), now);
                card_sol(slot(0, 6, 1, 1), wy, now);
                card_uv(slot(1, 6, 1, 1), wy, now);
                card_sensacao(slot(0, 7, 1, 1), wy);
                card_umidade(slot(1, 7, 1, 1), wy, now);
                card_visibilidade(slot(0, 8, 1, 1), wy, now);
                card_pressao(slot(1, 8, 1, 1), wy, now);
                card_precip(slot(0, 9, 2, 1), wy, now);
                iniciar_mapa(&pl);
                card_mapa(slot(0, 10, 2, 2), &pl);
            } else {
                // 2 colunas: horario 2x1; 10 dias 2x3 (=304x464); mapa 2x2; ar 2x1; 8 cartoes 1x1
                hourly_card(slot(0, 0, 2, 1), wy, now);
                card_diario(slot(0, 1, 2, 3), wy, now);
                iniciar_mapa(&pl);
                card_mapa(slot(0, 4, 2, 2), &pl);
                card_ar(slot(0, 6, 2, 1), wy);
                card_uv(slot(0, 7, 1, 1), wy, now);
                card_sol(slot(1, 7, 1, 1), wy, now);
                card_vento(slot(0, 8, 1, 1), wy);
                card_precip(slot(1, 8, 1, 1), wy, now);
                card_sensacao(slot(0, 9, 1, 1), wy);
                card_umidade(slot(1, 9, 1, 1), wy, now);
                card_visibilidade(slot(0, 10, 1, 1), wy, now);
                card_pressao(slot(1, 10, 1, 1), wy, now);
            }
        } else if ncols == 4 && gg {
            // Golden Gate (guia): Ar 1x2 + Condicoes 1x2; Vento + Lua + 10 dias 2x2;
            // Nascer + UV; sensacao/umidade/visibilidade/pressao; chuva 1x2 + mapa 2x2
            card_ar(slot(0, 0, 2, 1), wy);
            card_condicoes(slot(2, 0, 2, 1), wy, now);
            card_vento(slot(0, 1, 1, 1), wy);
            card_lua_gg(slot(1, 1, 1, 1), now);
            card_diario(slot(2, 1, 2, 3), wy, now); // 464h: row pitch 42.8
            card_sol(slot(0, 2, 1, 1), wy, now);
            card_uv(slot(1, 2, 1, 1), wy, now);
            card_sensacao(slot(0, 3, 1, 1), wy);
            card_umidade(slot(1, 3, 1, 1), wy, now);
            card_visibilidade(slot(0, 4, 1, 1), wy, now);
            card_pressao(slot(1, 4, 1, 1), wy, now);
            card_precip(slot(0, 5, 2, 1), wy, now);
            iniciar_mapa(&pl);
            card_mapa(slot(2, 4, 2, 2), &pl);
        } else if ncols == 4 {
            // 6x4: hourly 1x4; 10 dias 3x2; mapa 2x2; ar 1x2; 8 cartoes 1x1
            hourly_card(slot(0, 0, 4, 1), wy, now);
            card_diario(slot(0, 1, 2, 3), wy, now);
            iniciar_mapa(&pl);
            card_mapa(slot(2, 1, 2, 2), &pl);
            card_ar(slot(2, 3, 2, 1), wy);
            card_uv(slot(0, 4, 1, 1), wy, now);
            card_sol(slot(1, 4, 1, 1), wy, now);
            card_vento(slot(2, 4, 1, 1), wy);
            card_precip(slot(3, 4, 1, 1), wy, now);
            card_sensacao(slot(0, 5, 1, 1), wy);
            card_umidade(slot(1, 5, 1, 1), wy, now);
            card_visibilidade(slot(2, 5, 1, 1), wy, now);
            card_pressao(slot(3, 5, 1, 1), wy, now);
        } else {
            // 4x6: hourly 1x4 + mapa 2x2 no topo; 10 dias 3x2; ar 1x2; 8 cartoes 1x1
            hourly_card(slot(0, 0, 4, 1), wy, now);
            iniciar_mapa(&pl);
            card_mapa(slot(4, 0, 2, 2), &pl);
            card_diario(slot(0, 1, 2, 3), wy, now);
            card_ar(slot(2, 1, 2, 1), wy);
            card_uv(slot(2, 2, 1, 1), wy, now);
            card_sol(slot(3, 2, 1, 1), wy, now);
            card_vento(slot(4, 2, 1, 1), wy);
            card_precip(slot(5, 2, 1, 1), wy, now);
            card_sensacao(slot(2, 3, 1, 1), wy);
            card_umidade(slot(3, 3, 1, 1), wy, now);
            card_visibilidade(slot(4, 3, 1, 1), wy, now);
            card_pressao(slot(5, 3, 1, 1), wy, now);
        }
        let alerta_row = match ncols {
            2 => if gg { 12 } else { 11 },
            4 => 6,
            _ => 4,
        };
        if !wy.alerta.is_empty() {
            card_alerta(slot(0, alerta_row, ncols, 1), wy);
        }
        let base_row = alerta_row + if wy.alerta.is_empty() { 0 } else { 1 };
        card_medias(slot(0, base_row, 1, 1), wy);
        if !gg {
            // lua 2x1 ao lado das medias (2 colunas: linha seguinte, largura toda);
            // no Golden Gate a lua ja e o cartao 1x1 da grade
            let (la, lo) = (pl.lat.parse::<f64>().unwrap_or(0.0), pl.lon.parse::<f64>().unwrap_or(0.0));
            if ncols == 2 {
                card_lua(slot(0, base_row + 1, 2, 1), wy, now, la, lo);
            } else {
                card_lua(slot(1, base_row, 2, 1), wy, now, la, lo);
            }
        }
        // next-hour precipitation + report tip (+ highlights on GG/en)
        let extra_row = base_row + if ncols == 2 && !gg { 2 } else { 1 };
        let show_hl = gg && comum::idioma::en();
        if ncols == 2 {
            card_nhp(slot(0, extra_row, 2, 1), wy, now);
            card_report(slot(0, extra_row + 1, 2, 1));
            if show_hl {
                card_highlights(slot(0, extra_row + 2, 2, 1), wy);
            }
        } else if ncols == 4 {
            card_nhp(slot(0, extra_row, 2, 1), wy, now);
            card_report(slot(2, extra_row, 2, 1));
            if show_hl {
                card_highlights(slot(0, extra_row + 1, 2, 1), wy);
            }
        } else {
            card_nhp(slot(0, extra_row, 2, 1), wy, now);
            card_report(slot(2, extra_row, 2, 1));
            if show_hl {
                card_highlights(slot(4, extra_row, 2, 1), wy);
            }
        }
        let extra_rows = match ncols {
            2 => if show_hl { 3.0 } else { 2.0 },
            4 => if show_hl { 2.0 } else { 1.0 },
            _ => 1.0,
        } + if ncols == 2 && !gg { 1.0 } else { 0.0 };
        pop_clip();
        let nrows = extra_rows + (if wy.alerta.is_empty() { 1.0 } else { 2.0 }) + match ncols {
            2 => if gg { 12.0 } else { 12.0 },
            4 => 6.0,
            _ => 4.0,
        };
        let grid_h = nrows * cell + (nrows - 1.0) * gap;
        // g_total mantem a convencao do on_wheel: max = g_total - (altura - CONTEUDO_Y)
        let total = grid_top + grid_h + 34.0 - CONTEUDO_Y;
        a().g_total = total;
        let mx = (total - (sz.height - CONTEUDO_Y)).max(0.0);
        if a().g_scroll > mx {
            a().g_scroll = mx;
        }
        mapa_tip();
        if a().mapa_aberto {
            mapa_overlay(sz, &pl);
            pop_hide();
        } else {
            a().g_overlay_rect = None;
            a().g_overlay_close = None;
            if let Some((pk, dk)) = a().detalhe {
                popover(sz, wy, now, pk, dk);
            } else {
                pop_hide();
            }
        }
    }
}
