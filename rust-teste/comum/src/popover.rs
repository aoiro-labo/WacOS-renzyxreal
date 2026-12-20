//! Popover (balao com bico) comum: contorno unico corpo+bico nos 4 lados,
//! material igual ao menu de contexto (shell menus.rs / ctxmenu), sombra e
//! posicionamento. Usado pelo Tempo e disponivel para menus de
//! compartilhamento e outros popups em forma de balao.
//!
//! Geometria do bico (CoreUI __pathForRoundedRectWithAnchor, ipsw):
//! 3 addArc(tangent1End:tangent2End:radius:): filete concavo na base,
//! lado reto, arco da ponta, lado reto, filete. Solarium (Tahoe/GG):
//! len 13, halfW 13.75, c0=0.08 c1=0.42 c2=0.6 (contato +-12.71,
//! tangencia do filete +-15.99, ponta v=10.65). Nao-Solarium
//! (Ventura/Sequoia): len 11.5, halfW 14, c0=0 c1=0.142 c2=0.769
//! (tangencia +-17.17, ponta v=11.02).

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Material do menu (menus.rs): vidro claro (menu_vidro) ou regular.
/// Devolve (r,g,b,a) efetivo do fundo: tinta do backdrop composta com
/// o preenchimento frontal do menu, e a cor da borda.
pub fn material(dark: bool, clear_glass: bool) -> ((f32, f32, f32, f32), (f32, f32, f32, f32)) {
    // Mesmo fundo do menu de contexto dos apps (comum::ctxmenu):
    // Liquid Glass dark col(.165,.165,.172,.85), claro col(.96,.96,.965,.77).
    // clear_glass = vidro do Shell confirmado atras (menu_vidro=1, pedido
    // aceito): so o veu do menu com ext, col(.12,.12,.13,.26) no escuro e
    // col(.98,.98,.985,.30) no claro. Sem confirmacao, fundo regular.
    let fill = if clear_glass {
        if dark { (0.12, 0.12, 0.13, 0.26) } else { (0.98, 0.98, 0.985, 0.30) }
    } else if dark {
        (0.165, 0.165, 0.172, 0.85)
    } else {
        (0.96, 0.96, 0.965, 0.77)
    };
    let border = if dark { (1.0, 1.0, 1.0, 0.14) } else { (0.0, 0.0, 0.0, 0.12) };
    (fill, border)
}

/// Raio de blur do backdrop do menu: vidro claro 4, regular 18.
pub fn blur_radius(clear_glass: bool) -> f32 {
    if clear_glass { 4.0 } else { 18.0 }
}

fn add_arc(pts: &mut Vec<(f32, f32)>, from: (f32, f32), t1: (f32, f32), t2: (f32, f32), r: f32) {
    let v1 = (from.0 - t1.0, from.1 - t1.1);
    let v2 = (t2.0 - t1.0, t2.1 - t1.1);
    let l1 = (v1.0 * v1.0 + v1.1 * v1.1).sqrt();
    let l2 = (v2.0 * v2.0 + v2.1 * v2.1).sqrt();
    let u1 = (v1.0 / l1, v1.1 / l1);
    let u2 = (v2.0 / l2, v2.1 / l2);
    let phi = (u1.0 * u2.0 + u1.1 * u2.1).clamp(-1.0, 1.0).acos();
    let d = r / (phi * 0.5).tan();
    let pa = (t1.0 + u1.0 * d, t1.1 + u1.1 * d);
    let pb = (t1.0 + u2.0 * d, t1.1 + u2.1 * d);
    let bis = (u1.0 + u2.0, u1.1 + u2.1);
    let bl = (bis.0 * bis.0 + bis.1 * bis.1).sqrt();
    let cd = r / (phi * 0.5).sin();
    let c = (t1.0 + bis.0 / bl * cd, t1.1 + bis.1 / bl * cd);
    if pts.last().is_none_or(|q| (q.0 - pa.0).abs() > 0.01 || (q.1 - pa.1).abs() > 0.01) {
        pts.push(pa);
    }
    let a0 = (pa.1 - c.1).atan2(pa.0 - c.0);
    let mut a1 = (pb.1 - c.1).atan2(pb.0 - c.0);
    while a1 - a0 > std::f32::consts::PI {
        a1 -= std::f32::consts::TAU;
    }
    while a1 - a0 < -std::f32::consts::PI {
        a1 += std::f32::consts::TAU;
    }
    for i in 1..=24 {
        let ang = a0 + (a1 - a0) * i as f32 / 24.0;
        pts.push((c.0 + r * ang.cos(), c.1 + r * ang.sin()));
    }
}

/// Pontos locais do bico: u ao longo da aresta, v para fora.
/// half_w = metade da largura nominal, len = comprimento nominal.
pub fn beak_points(half_w: f32, len: f32, solarium: bool) -> Vec<(f32, f32)> {
    // Forma medida (Ventura, aoiro 2026-12-20): ponta so levemente
    // arredondada (raio ~2pt), lados retos, filete concavo na base.
    // c1=0.142 (ponta) e c2=0.769 (filete) nas duas geracoes; o
    // c1=0.42 do Solarium deixava a ponta romba demais.
    let _ = solarium;
    let (c0, c1, c2) = (0.0, 0.142, 0.769);
    let base_u = half_w - len * c0;
    let mut pts = Vec::new();
    add_arc(&mut pts, (-half_w - 1.0, 0.0), (-base_u, 0.0), (0.0, len), len * c2);
    let from = *pts.last().unwrap();
    add_arc(&mut pts, from, (0.0, len), (base_u, 0.0), len * c1);
    let from = *pts.last().unwrap();
    add_arc(&mut pts, from, (base_u, 0.0), (half_w + 1.0, 0.0), len * c2);
    pts
}

/// Contorno unico: retangulo arredondado (l,t,r,b,raio) + bico no lado
/// dado, apontando para (ax,ay) projetado na aresta.
pub fn contour(rect: (f32, f32, f32, f32), rad: f32, side: Side, ax: f32, ay: f32, half_w: f32, len: f32, solarium: bool) -> Vec<(f32, f32)> {
    let (l, t, r, b) = rect;
    let edges = [
        ((l + rad, t), (r - rad, t), (0.0, -1.0), Side::Top),
        ((r, t + rad), (r, b - rad), (1.0, 0.0), Side::Right),
        ((r - rad, b), (l + rad, b), (0.0, 1.0), Side::Bottom),
        ((l, b - rad), (l, t + rad), (-1.0, 0.0), Side::Left),
    ];
    let corners = [
        ((r - rad, t + rad), -90.0f32),
        ((r - rad, b - rad), 0.0),
        ((l + rad, b - rad), 90.0),
        ((l + rad, t + rad), 180.0),
    ];
    let mut pts = Vec::new();
    for (ei, (a, bb, (nx, ny), eside)) in edges.iter().enumerate() {
        pts.push(*a);
        if *eside == side {
            let (tx, ty) = (-ny, *nx);
            let (cx, cy) = if *nx == 0.0 { (ax, a.1) } else { (a.0, ay) };
            for (u, v) in beak_points(half_w, len, solarium) {
                pts.push((cx + tx * u + nx * v, cy + ty * u + ny * v));
            }
        }
        pts.push(*bb);
        let (cc, a0) = corners[ei];
        for i in 1..=6 {
            let ang = (a0 + i as f32 * 15.0).to_radians();
            pts.push((cc.0 + rad * ang.cos(), cc.1 + rad * ang.sin()));
        }
    }
    pts
}

/// Posicionamento: ao lado do item ancorado, invertendo na borda da
/// area util; depois abaixo/acima. Devolve (lado do bico, left, top).
pub fn place(tile: (f32, f32, f32, f32), work: (f32, f32, f32, f32), pw: f32, ph: f32, gap: f32) -> (Side, f32, f32) {
    let (tcx, tcy) = ((tile.0 + tile.2) * 0.5, (tile.1 + tile.3) * 0.5);
    let sa = tile.1 - work.1;
    let sb = work.3 - tile.3;
    let sr = work.2 - tile.2;
    let sl = tile.0 - work.0;
    let max_l = (work.2 - pw).max(work.0);
    let max_t = (work.3 - ph).max(work.1);
    if sr >= pw + gap {
        (Side::Left, tile.2 + gap, (tcy - ph * 0.5).clamp(work.1, max_t))
    } else if sl >= pw + gap {
        (Side::Right, tile.0 - gap - pw, (tcy - ph * 0.5).clamp(work.1, max_t))
    } else if sb >= ph + gap {
        (Side::Top, (tcx - pw * 0.5).clamp(work.0, max_l), tile.3 + gap)
    } else if sa >= ph + gap {
        (Side::Bottom, (tcx - pw * 0.5).clamp(work.0, max_l), tile.1 - gap - ph)
    } else {
        let m = sa.max(sb).max(sr).max(sl);
        if m == sa {
            (Side::Bottom, (tcx - pw * 0.5).clamp(work.0, max_l), (tile.1 - gap - ph).clamp(work.1, max_t))
        } else if m == sb {
            (Side::Top, (tcx - pw * 0.5).clamp(work.0, max_l), (tile.3 + gap).clamp(work.1, max_t))
        } else if m == sr {
            (Side::Left, (tile.2 + gap).clamp(work.0, max_l), (tcy - ph * 0.5).clamp(work.1, max_t))
        } else {
            (Side::Right, (tile.0 - gap - pw).clamp(work.0, max_l), (tcy - ph * 0.5).clamp(work.1, max_t))
        }
    }
}
