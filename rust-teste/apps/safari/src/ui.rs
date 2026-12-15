//! O desenho do Safari nos três temas. Medidas (pt):
//! - Golden Gate (macOS 27), das capturas do 512 Pixels (2x): barra de 52; semáforos de 14 com 23 entre centros, o
//!   1º a 25,75; cápsulas de 36 a 8 do topo: barra lateral 95..158, voltar/avançar 166,5..239, campo centrado na
//!   janela (455 numa janela de 1108), compartilhar/+/abas numa cápsula de 111 a 8 da borda. Página Inicial (227):
//!   coluna de 726, títulos em negrito de 20, ícones de 68 a cada 93, linhas de 131. Visão Geral: cartões de
//!   238 × 170 com faixa de título de 26, 19 entre eles.
//! - Tahoe (Safari 26): as mesmas cápsulas de vidro (36 pt, como nos apps do Tahoe), barra clara que segue o fundo
//!   da página, abas em pílulas numa canaleta.
//! - Sequoia (Safari 18): botões soltos (só ganham fundo no hover), campo arredondado (raio 8) cinza, semáforos de
//!   12 a cada 20, barra de abas separada de 30 com a aba ativa da cor da barra.

use comum::app2d::{self, *};
use comum::ctxmenu::{self, Item};
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Dwm::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::Graphics::Imaging::*;
use comum::windows::Win32::System::Com::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::windows::core::Interface;
use comum::*;

use crate::texto::t;
use crate::{a, cmd, dados, tf, Acao, Secao, Tema, Vista};

pub const BARRA: f32 = 52.0;
/// altura da faixa de título da janela própria de Ajustes (bolinhas + nome)
/// altura da faixa de título da janela de Ajustes (NSToolbar ausente): Sequoia 52 (luzes em y=25.5) e
/// Tahoe/Golden Gate 32 (luzes em y=16), conforme a especificação corrigida
pub fn altura_titulo_ajustes() -> f32 {
    if a().tema == Tema::Sequoia { 52.0 } else { 32.0 }
}
/// barra de categorias (abas) da janela de Ajustes
pub const BARRA_AJUSTES: f32 = 54.0;
const LATERAL_W: f32 = 250.0;

pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub lateral: RectF,
    pub barra: RectF,
    pub abas: RectF,
    pub favs: RectF,
    pub busca: RectF,
    /// faixa "Adicionar ao Safari" numa página de extensão da Chrome Web Store
    pub loja: RectF,
    pub pagina: RectF,
}

// ------------------------------------------------------------------ animações
// cada uma é (início, duração) em ms; o timer 5 da janela redesenha a ~60 qps enquanto alguma corre
static ANIM: Global<Vec<(&'static str, u32, u32)>> = Global::new(Vec::new());
pub fn animar(nome: &'static str, dur: u32) {
    if app2d::modo_foto() {
        return;
    }
    let v = ANIM.get();
    v.retain(|x| x.0 != nome);
    v.push((nome, crate::tick(), dur));
    unsafe {
        comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 5, 15, None);
    }
}
/// 0..1 com desaceleração (a curva "ease out" do macOS); 1 quando parada
/// a mola (como a do SwiftUI: resposta ~0,4 s, amortecimento 0,72): passa um pouco do ponto e assenta; 1 parada
pub fn anim(nome: &str) -> f32 {
    let Some(x) = ANIM.get().iter().find(|x| x.0 == nome) else { return 1.0 };
    let t = crate::tick().wrapping_sub(x.1) as f32 / 1000.0;
    if t * 1000.0 >= x.2 as f32 {
        return 1.0;
    }
    mola(t, 0.40, 0.72)
}
fn mola(t: f32, resposta: f32, amort: f32) -> f32 {
    let w0 = 2.0 * std::f32::consts::PI / resposta;
    let wd = w0 * (1.0 - amort * amort).sqrt();
    let e = (-amort * w0 * t).exp();
    1.0 - e * ((wd * t).cos() + (amort * w0 / wd) * (wd * t).sin())
}
/// sem passar do ponto (esmaecer, cores): ease-out
pub fn anim_suave(nome: &str) -> f32 {
    let Some(x) = ANIM.get().iter().find(|x| x.0 == nome) else { return 1.0 };
    let t = (crate::tick().wrapping_sub(x.1) as f32 / (x.2.max(1) as f32 * 0.6)).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
/// timer 5: avança; devolve se a página precisa ser reposicionada (barra lateral, busca)
pub fn tique_anim() -> bool {
    let agora = crate::tick();
    let v = ANIM.get();
    let mexe_pagina = v.iter().any(|x| matches!(x.0, "lateral" | "busca"));
    v.retain(|x| agora.wrapping_sub(x.1) < x.2 + 20);
    if v.is_empty() {
        unsafe {
            let _ = comum::windows::Win32::UI::WindowsAndMessaging::KillTimer(a().hwnd, 5);
        }
    }
    crate::invalidar();
    mexe_pagina
}

/// o efeito da borda de rolagem (Safari 26/27): só nos temas de vidro
pub fn borda_de_rolagem() -> bool {
    a().tema != Tema::Sequoia
}

fn liquid() -> bool {
    a().tema != Tema::Sequoia
}
fn tem_barra_abas() -> bool {
    a().ajustes.layout != "compacto" && (a().abas.len() > 1 || a().ajustes.sempre_barra_abas) && a().vista != Vista::VisaoAbas
}

pub fn layout() -> Layout {
    if a().ajustes_janela {
        // janela própria de Ajustes: faixa de título em cima, painel de ajustes no resto
        let sz = size();
        let (w, h) = (sz.width, sz.height);
        let vazio = rf(0.0, 0.0, 0.0, 0.0);
        let ht = altura_titulo_ajustes();
        return Layout { w, h, lateral: vazio, barra: rf(0.0, 0.0, w, ht), abas: vazio, favs: vazio, busca: vazio, loja: vazio, pagina: rf(0.0, ht, w, h) };
    }
    let mut l = layout_base();
    if crate::barra_oculta() {
        // tela cheia: a página ocupa tudo; a barra volta com o mouse no alto
        l.pagina = rf(0.0, 0.0, l.w, l.h);
    }
    l
}
/// onde termina a moldura (barra + abas + favoritos) na tela cheia revelada
pub fn layout_cheio() -> f32 {
    layout_base().pagina.top
}
fn layout_base() -> Layout {
    let sz = size();
    let (w, h) = (sz.width, sz.height);
    // a barra lateral entra e sai deslizando pela esquerda
    let p = anim("lateral");
    let abertura = if a().ajustes.barra_lateral { p } else { 1.0 - p };
    let lat = abertura > 0.001 && a().vista == Vista::Pagina;
    let fora = (1.0 - abertura) * (LATERAL_W + 16.0);
    // Tahoe: painel de vidro menor, flutuante, com 8 px de margem em volta e canto arredondado (o mesmo
    // estilo do Finder/Ajustes do WacOS). Sequoia e Golden Gate: painel colado na borda esquerda, de
    // altura inteira (como o painel de grupos de abas da gravação de referência).
    let lateral = if !lat {
        rf(0.0, 0.0, 0.0, h)
    } else if a().tema == Tema::Tahoe {
        rf(8.0 - fora, 8.0, 8.0 + LATERAL_W - fora, h - 8.0)
    } else {
        rf(-fora, 0.0, LATERAL_W - fora, h)
    };
    let x0 = if lat { lateral.right.max(0.0) } else { 0.0 };
    let barra = rf(x0, 0.0, w, BARRA);
    let mut y = BARRA;
    let ab = if tem_barra_abas() { if liquid() { 38.0 } else { 30.0 } } else { 0.0 };
    let abas = rf(x0, y, w, y + ab);
    y += ab;
    let fv = if a().ajustes.barra_favoritos && a().vista == Vista::Pagina { 28.0 } else { 0.0 };
    let favs = rf(x0, y, w, y + fv);
    y += fv;
    let bh = if a().busca.is_some() && a().vista == Vista::Pagina { 34.0 * anim("busca") } else { 0.0 };
    let busca = rf(x0, y, w, y + bh);
    y += bh;
    let lh = if a().vista == Vista::Pagina && !a().privado && !a().abas.is_empty() && !a().cur().inicio && crate::extensoes::id_da_loja(&a().cur().url).is_some() { 44.0 } else { 0.0 };
    let loja = rf(x0, y, w, y + lh);
    y += lh;
    let pagina = rf(if lat && a().tema == Tema::Tahoe { (lateral.right + 8.0 * abertura).max(0.0) } else { x0 }, y, w, h);
    Layout { w, h, lateral, barra, abas, favs, busca, loja, pagina }
}

// ------------------------------------------------------------------ cores
pub fn fundo_pagina() -> Cor {
    let e = crate::escuro();
    match a().tema {
        Tema::Golden => if e { rgb(30, 30, 30, 1.0) } else { rgb(227, 227, 227, 1.0) },
        Tema::Tahoe => if e { rgb(30, 30, 32, 1.0) } else { rgb(245, 245, 247, 1.0) },
        Tema::Sequoia => if e { rgb(36, 36, 38, 1.0) } else { rgb(240, 240, 240, 1.0) },
    }
}
fn cor_barra_base() -> Cor {
    let e = crate::escuro();
    match a().tema {
        Tema::Golden => if e { rgb(40, 40, 40, 1.0) } else { rgb(242, 242, 242, 1.0) },
        Tema::Tahoe => if e { rgb(36, 36, 38, 1.0) } else { rgb(250, 250, 251, 1.0) },
        Tema::Sequoia => if e { rgb(50, 50, 52, 1.0) } else { rgb(244, 244, 244, 1.0) },
    }
}
/// a cor da barra: a do site (Ajustes > Abas > Mostrar cor na barra de abas) ou a do tema
fn cor_barra() -> Cor {
    let usa_site = a().ajustes.cor_na_barra && a().vista == Vista::Pagina && !a().privado;
    if usa_site {
        if let Some(c) = a().cur().cor.filter(|_| !a().cur().inicio) {
            return c;
        }
    }
    if a().privado && a().tema == Tema::Sequoia {
        return if crate::escuro() { rgb(40, 40, 42, 1.0) } else { rgb(236, 236, 238, 1.0) };
    }
    cor_barra_base()
}
fn luminancia(c: Cor) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}
/// texto e ícones sobre a barra
fn tinta(fundo: Cor) -> Cor {
    if luminancia(fundo) < 0.5 {
        rgb(240, 240, 242, 1.0)
    } else {
        rgb(40, 40, 42, 1.0)
    }
}
fn tinta2(fundo: Cor) -> Cor {
    if luminancia(fundo) < 0.5 {
        rgb(255, 255, 255, 0.55)
    } else {
        rgb(0, 0, 0, 0.45)
    }
}
fn mistura(a_: Cor, b: Cor, k: f32) -> Cor {
    col(a_.r + (b.r - a_.r) * k, a_.g + (b.g - a_.g) * k, a_.b + (b.b - a_.b) * k, 1.0)
}
fn texto_c() -> Cor {
    if crate::escuro() {
        rgb(236, 236, 238, 1.0)
    } else {
        rgb(29, 29, 31, 1.0)
    }
}
fn cinza_c() -> Cor {
    if crate::escuro() {
        rgb(152, 152, 157, 1.0)
    } else {
        rgb(110, 110, 115, 1.0)
    }
}
/// a cor de destaque do WacOS: azul do macOS ou grafite (Ajustes > Aparência)
pub fn azul() -> Cor {
    if semaforo::grafite() {
        rgb(118, 126, 140, 1.0)
    } else {
        rgb(0, 122, 255, 1.0)
    }
}
/// "rgb(36, 56, 74)" / "#24384a" -> cor
pub fn cor_css(s: &str) -> Option<Cor> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
        if h.len() >= 6 {
            let v = u32::from_str_radix(&h[..6], 16).ok()?;
            return Some(rgb((v >> 16) as i32 & 255, (v >> 8) as i32 & 255, v as i32 & 255, 1.0));
        }
        return None;
    }
    let i = s.find('(')?;
    let n: Vec<f32> = s[i + 1..].trim_end_matches(')').split([',', ' ', '/']).filter_map(|x| x.trim().parse().ok()).collect();
    if n.len() < 3 {
        return None;
    }
    if n.len() > 3 && n[3] < 0.9 {
        return None;
    }
    Some(rgb(n[0] as i32, n[1] as i32, n[2] as i32, 1.0))
}

// ------------------------------------------------------------------ fontes e ícones
pub fn fontes() {
    use DWRITE_TEXT_ALIGNMENT_CENTER as C;
    use DWRITE_TEXT_ALIGNMENT_LEADING as L;
    use DWRITE_TEXT_ALIGNMENT_TRAILING as T;
    let disp = if has_font("SF Pro Display") { Some("SF Pro Display".to_string()) } else { None };
    let ic = icon_family();
    let f = |s: f32, w_: DWRITE_FONT_WEIGHT, al: DWRITE_TEXT_ALIGNMENT, fam: Option<&str>| fmt_full(s, w_, al, false, fam);
    let wrap = fmt_full(13.0, DWRITE_FONT_WEIGHT_NORMAL, L, true, None);
    let wrapc = fmt_full(12.0, DWRITE_FONT_WEIGHT_NORMAL, C, true, None);
    let aj_wrap = fmt_full(11.0, DWRITE_FONT_WEIGHT_NORMAL, L, true, None);
    let aj_dica = fmt_full(11.0, DWRITE_FONT_WEIGHT_NORMAL, L, true, None);
    unsafe {
        let _ = wrap.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        let _ = wrapc.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        let _ = aj_wrap.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
        let _ = aj_dica.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
    }
    let n = DWRITE_FONT_WEIGHT_NORMAL;
    let m = DWRITE_FONT_WEIGHT_MEDIUM;
    let b = DWRITE_FONT_WEIGHT_BOLD;
    let sb = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    let t_ = &mut a().tf;
    for (k, v) in [
        ("campo", f(13.0, n, C, None)),
        ("campoL", f(13.0, n, L, None)),
        ("aba", f(12.0, n, C, None)),
        ("abaL", f(12.0, n, L, None)),
        ("abaB", f(12.0, m, C, None)),
        ("tituloJanela", f(13.0, sb, C, None)),
        ("secao", f(20.0, b, L, disp.as_deref())),
        ("rotulo", f(12.0, n, C, None)),
        ("mono", f(30.0, m, C, disp.as_deref())),
        ("corpo", f(13.0, n, L, None)),
        ("corpoB", f(13.0, sb, L, None)),
        ("corpoC", f(13.0, n, C, None)),
        ("corpoR", f(13.0, n, T, None)),
        ("peq", f(11.0, n, L, None)),
        ("peqC", f(11.0, n, C, None)),
        ("peqR", f(11.0, n, T, None)),
        ("ajCorpo", f(13.0, n, L, None)),
        ("ajCorpoB", f(13.0, sb, L, None)),
        ("ajTitulo15B", f(15.0, sb, L, None)),
        ("ajCorpoC", f(13.0, n, C, None)),
        ("ajCorpoCB", f(13.0, sb, C, None)),
        ("ajCorpoR", f(13.0, n, T, None)),
        ("ajCorpoML", f(12.0, n, L, None)),
        ("ajCorpoNL", f(11.0, n, L, None)),
        ("ajMiniL", f(10.0, n, L, None)),
        ("ajCorpoMR", f(12.0, n, T, None)),
        ("ajCorpoNR", f(11.0, n, T, None)),
        ("ajMiniR", f(10.0, n, T, None)),
        ("ajPeqL", f(11.0, n, L, None)),
        ("ajPeqR", f(11.0, n, T, None)),
        ("ajPeq13R", f(13.0, n, T, None)),
        ("ajWrap", aj_wrap),
        ("ajDica", aj_dica),
        ("ajAjuda", f(14.0, sb, C, None)),
        ("ajRotulo", f(10.0, sb, C, None)),
        ("ajRotuloN", f(10.0, n, C, None)),
        ("rotuloAjuste", f(11.0, sb, C, None)),
        ("lat", f(13.0, n, L, None)),
        ("latB", f(11.0, sb, L, None)),
        ("titulo", f(22.0, b, L, disp.as_deref())),
        ("grande", f(40.0, b, L, disp.as_deref())),
        ("wrap", wrap),
        ("wrapc", wrapc),
        ("i11", f(11.0, n, C, Some(&ic))),
        ("i12", f(12.0, n, C, Some(&ic))),
        ("i14", f(14.0, n, C, Some(&ic))),
        ("i16", f(16.0, n, C, Some(&ic))),
        ("i18", f(18.0, n, C, Some(&ic))),
        ("i24", f(24.0, n, C, Some(&ic))),
        ("i32", f(32.0, n, C, Some(&ic))),
    ] {
        t_.insert(k, v);
    }
}

/// lê os PNGs de uma pasta de ícones para `icones_dom` (só acrescenta o que ainda não está lá);
/// `prefixo` separa os favicons pequenos dos logos em alta resolução (ex.: "grande:")
fn carregar_dir_icones(pasta: &std::path::Path, prefixo: &str) {
    if let Ok(rd) = std::fs::read_dir(pasta) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if let Some(d) = n.strip_suffix(".png") {
                let chave = format!("{prefixo}{d}");
                if a().icones_dom.contains_key(&chave) {
                    continue;
                }
                if let Ok(b) = std::fs::read(e.path()) {
                    a().icones_dom.insert(chave, b);
                }
            }
        }
    }
}
// (o campo de endereço e o campo Homepage dos Ajustes usam o editor desenhado em Direct2D abaixo)
pub fn carregar_icones() {
    let p = dados::pasta().join("icones");
    carregar_dir_icones(&p, "");
    // logos em alta resolução (apple-touch-icon / favicon de 128 px) usados nos blocos da Página Inicial
    carregar_dir_icones(&p.join("grandes"), "grande:");
}
/// acrescenta os favicons que o navegador gravou depois que esta janela abriu (a janela de Ajustes e
/// outro processo: quando o site aberto ganha o icone, a lista de Websites passa a mostra-lo sem reabrir)
pub fn recarregar_icones() {
    let p = dados::pasta().join("icones");
    carregar_dir_icones(&p, "");
    carregar_dir_icones(&p.join("grandes"), "grande:");
}

pub fn vidro_dos_menus() {
    ctxmenu::init();
    ctxmenu::set_glass(ctxmenu::Glass { liquid: liquid(), golden: a().tema == Tema::Golden, leopard: false, alpha: None });
}

/// PNG -> bitmap do Direct2D no rt atual (cache por chave e pelo rt: no modo --foto o rt é outro)
fn bitmap(chave: (u32, u8), png: &[u8]) -> Option<ID2D1Bitmap> {
    let rtp = rt().as_raw() as usize;
    if let Some((r, n, b)) = a().bitmaps.get(&chave) {
        if *r == rtp && *n == png.len() {
            return Some(b.clone());
        }
    }
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let st = wic.CreateStream().ok()?;
        st.InitializeFromMemory(png).ok()?;
        let dec = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()?;
        let fr = dec.GetFrame(0).ok()?;
        let cv = wic.CreateFormatConverter().ok()?;
        cv.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let b = rt().CreateBitmapFromWicBitmap(&cv, None).ok()?;
        a().bitmaps.insert(chave, (rtp, png.len(), b.clone()));
        Some(b)
    }
}
fn chave_dom(d: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in d.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h | 0x8000_0000
}
fn desenha_bmp(b: &ID2D1Bitmap, r: RectF, alpha: f32) {
    unsafe {
        rt().DrawBitmap(b, Some(&r), alpha, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
    }
}
/// imagem cobrindo r (corta o que sobra embaixo/à direita, como a miniatura do Safari)
/// preenche um retângulo arredondado com gradiente vertical (topo → base)
fn fill_grad_v(r: RectF, rad: f32, stops: &[(f32, Cor)]) {
    unsafe {
        if let Some(lb) = comum::linear(rt(), stops, pt(r.left, r.top), pt(r.left, r.bottom)) {
            let br: ID2D1Brush = lb.cast().unwrap();
            rt().FillRoundedRectangle(&comum::rr(r, rad, rad), &br);
        }
    }
}
/// preenche uma elipse com gradiente vertical (topo → base)
fn fill_grad_v_ellipse(c: Ponto, rx: f32, ry: f32, stops: &[(f32, Cor)]) {
    unsafe {
        if let Some(lb) = comum::linear(rt(), stops, pt(c.x, c.y - ry), pt(c.x, c.y + ry)) {
            let br: ID2D1Brush = lb.cast().unwrap();
            rt().FillEllipse(&comum::ell(c, rx, ry), &br);
        }
    }
}
fn desenha_bmp_cobre(b: &ID2D1Bitmap, r: RectF) {
    unsafe {
        let s = b.GetSize();
        if s.width <= 0.0 || s.height <= 0.0 {
            return;
        }
        let k = ((r.right - r.left) / s.width).max((r.bottom - r.top) / s.height);
        let src = rf(0.0, 0.0, (r.right - r.left) / k, (r.bottom - r.top) / k);
        rt().DrawBitmap(b, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
    }
}
fn icone_do_site(url: &str, chave_aba: Option<u32>) -> Option<ID2D1Bitmap> {
    if let Some(id) = chave_aba {
        if let Some(png) = a().aba(id).and_then(|t| t.icone.clone()) {
            return bitmap((id, 0), &png);
        }
    }
    let d = dados::dominio(url);
    let png = a().icones_dom.get(&d)?.clone();
    bitmap((chave_dom(&d), 2), &png)
}
/// logo do site em alta resolução (apple-touch-icon do próprio site ou favicon de 128 px guardado em
/// icones\grandes\<domínio>.png) para os blocos grandes da Página Inicial: Favoritos, Visitados com
/// Frequência, Lista de Leitura, Abas Fechadas Recentemente e pastas de favoritos
fn logo_do_site(url: &str, chave_aba: Option<u32>) -> Option<ID2D1Bitmap> {
    let d = dados::dominio(url);
    if let Some(png) = a().icones_dom.get(&format!("grande:{d}")).cloned() {
        return bitmap((chave_dom(&d), 4), &png);
    }
    icone_do_site(url, chave_aba)
}

// ------------------------------------------------------------------ peças
fn hit(r: RectF, ac: Acao) {
    a().hits.push((r, ac));
}
fn quente(r: &RectF) -> bool {
    let (x, y) = a().mouse;
    in_rect(r, x, y)
}
fn glifo(g: &str, tam: &str, r: RectF, c: Cor) {
    text(g, tf(tam), r, c);
}
fn centro(r: &RectF) -> Ponto {
    pt((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
}
fn linha(x0: f32, y0: f32, x1: f32, y1: f32, c: Cor, w_: f32) {
    line(pt(x0, y0), pt(x1, y1), c, w_);
}
/// sombra leve embaixo de um cartão
fn sombra(r: RectF, rad: f32, forte: f32) {
    for k in 1..=3 {
        let k = k as f32;
        fill(rf(r.left - k * 0.3, r.top + k * 0.5, r.right + k * 0.3, r.bottom + k), col(0.0, 0.0, 0.0, 0.025 * forte), rad + k);
    }
}
/// cápsula de vidro (Tahoe e Golden Gate) sobre a barra de cor `fundo`
fn capsula(r: RectF, fundo: Cor) {
    let rad = (r.bottom - r.top) / 2.0;
    let e = luminancia(fundo) < 0.5;
    match a().tema {
        Tema::Tahoe => {
            // vidro mais presente: corpo claro, sombra e o contorno especular
            sombra(r, rad, if e { 2.5 } else { 1.4 });
            fill(r, if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.13) } else { mistura(fundo, rgb(255, 255, 255, 1.0), 0.85) }, rad);
            stroke_rect(inflate(r, -0.5), if e { col(1.0, 1.0, 1.0, 0.18) } else { col(1.0, 1.0, 1.0, 0.9) }, rad - 0.5, 1.0);
            stroke_rect(r, if e { col(0.0, 0.0, 0.0, 0.35) } else { col(0.0, 0.0, 0.0, 0.07) }, rad, 0.5);
        }
        _ => {
            // macOS 27: quase chapado, um tom acima da barra e um fio fino
            fill(r, if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.08) } else { mistura(fundo, rgb(255, 255, 255, 1.0), 0.55) }, rad);
            stroke_rect(r, if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.075) }, rad, 0.75);
        }
    }
}
/// botão com glifo: no Sequoia é solto (fundo só no hover); nos outros fica dentro da cápsula
fn botao(r: RectF, ac: Acao, g: &str, tam: &str, fundo: Cor, ligado: bool) {
    let hot = quente(&r) && ligado;
    if hot {
        let c = if luminancia(fundo) < 0.5 { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.065) };
        if liquid() {
            // dentro da cápsula: uma pílula da altura do ícone (28 pt), nunca mais alta que larga; em botão estreito
            // (a setinha) ela fica redonda e do tamanho dele, igual nos dois grupos
            let w = (r.right - r.left - 4.0).max(0.0);
            let h = (r.bottom - r.top - 8.0).min(28.0).min(w);
            let cx = (r.left + r.right) / 2.0;
            let cy = (r.top + r.bottom) / 2.0;
            let rr = rf(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
            fill(rr, c, h.min(w) / 2.0);
        } else {
            fill(r, c, 6.0);
        }
    }
    let mut c = tinta(fundo);
    if !ligado {
        c.a = 0.3;
    }
    glifo(g, tam, r, c);
    if ligado {
        hit(r, ac);
    }
}
/// o ícone da barra lateral (retângulo com a coluna da esquerda)
fn icone_lateral(r: RectF, c: Cor) {
    let p = centro(&r);
    let (w_, h) = (17.0, 13.0);
    let q = rf(p.x - w_ / 2.0, p.y - h / 2.0, p.x + w_ / 2.0, p.y + h / 2.0);
    stroke_rect(q, c, 3.0, 1.3);
    linha(q.left + 6.0, q.top, q.left + 6.0, q.bottom, c, 1.3);
    for k in 0..3 {
        let y = q.top + 3.2 + k as f32 * 2.3;
        linha(q.left + 2.0, y, q.left + 4.2, y, c, 1.0);
    }
}
/// o ícone da Visão Geral das abas (dois quadrados sobrepostos)
fn icone_abas(r: RectF, c: Cor) {
    let p = centro(&r);
    stroke_rect(rf(p.x - 5.5, p.y - 4.0, p.x + 6.0, p.y + 7.5), c, 2.5, 1.3);
    linha(p.x - 8.0, p.y + 3.0, p.x - 8.0, p.y - 5.5, c, 1.3);
    linha(p.x - 8.0, p.y - 6.5, p.x - 8.0, p.y - 6.5, c, 1.3);
    linha(p.x - 7.0, p.y - 7.5, p.x + 2.5, p.y - 7.5, c, 1.3);
}
/// o ícone do menu da página (três linhas, a de baixo mais curta)
fn icone_menu_pagina(r: RectF, c: Cor) {
    let p = centro(&r);
    linha(p.x - 7.0, p.y - 4.0, p.x + 7.0, p.y - 4.0, c, 1.3);
    linha(p.x - 7.0, p.y, p.x + 7.0, p.y, c, 1.3);
    linha(p.x - 7.0, p.y + 4.0, p.x + 2.0, p.y + 4.0, c, 1.3);
}
fn icone_compartilhar(r: RectF, c: Cor) {
    let p = centro(&r);
    let q = rf(p.x - 6.0, p.y - 2.0, p.x + 6.0, p.y + 8.0);
    linha(q.left, q.top, q.left - 0.0, q.bottom, c, 1.3);
    linha(q.left, q.bottom, q.right, q.bottom, c, 1.3);
    linha(q.right, q.bottom, q.right, q.top, c, 1.3);
    linha(q.left, q.top, q.left + 3.0, q.top, c, 1.3);
    linha(q.right - 3.0, q.top, q.right, q.top, c, 1.3);
    linha(p.x, p.y + 3.0, p.x, p.y - 9.0, c, 1.3);
    linha(p.x - 3.5, p.y - 5.5, p.x, p.y - 9.0, c, 1.3);
    linha(p.x + 3.5, p.y - 5.5, p.x, p.y - 9.0, c, 1.3);
}
fn icone_mais(r: RectF, c: Cor) {
    let p = centro(&r);
    linha(p.x - 7.5, p.y, p.x + 7.5, p.y, c, 1.4);
    linha(p.x, p.y - 7.5, p.x, p.y + 7.5, c, 1.4);
}
fn chevron(r: RectF, c: Cor, dir: i32, k: f32) {
    let p = centro(&r);
    match dir {
        0 => {
            // esquerda
            linha(p.x + 2.5 * k, p.y - 6.0 * k, p.x - 3.5 * k, p.y, c, 1.5);
            linha(p.x - 3.5 * k, p.y, p.x + 2.5 * k, p.y + 6.0 * k, c, 1.5);
        }
        1 => {
            linha(p.x - 2.5 * k, p.y - 6.0 * k, p.x + 3.5 * k, p.y, c, 1.5);
            linha(p.x + 3.5 * k, p.y, p.x - 2.5 * k, p.y + 6.0 * k, c, 1.5);
        }
        _ => {
            // para baixo
            linha(p.x - 4.0 * k, p.y - 2.0 * k, p.x, p.y + 2.0 * k, c, 1.4);
            linha(p.x, p.y + 2.0 * k, p.x + 4.0 * k, p.y - 2.0 * k, c, 1.4);
        }
    }
}
fn icone_recarregar(r: RectF, c: Cor) {
    glifo("\u{E72C}", "i12", r, c);
}
fn icone_lupa(r: RectF, c: Cor) {
    let p = centro(&r);
    circle(pt(p.x - 1.5, p.y - 1.5), 5.0, c, false, 1.4);
    linha(p.x + 2.2, p.y + 2.2, p.x + 6.0, p.y + 6.0, c, 1.5);
}
/// desenha um símbolo SF do pacote do WacOS (icones\simbolos\<nome>.svg) em r; false se o SVG não existir
fn simbolo_wacos(nome: &str, r: RectF, c: Cor) -> bool {
    unsafe { match rt().CreateSolidColorBrush(&c, None) { Ok(br) => comum::simbolo::draw(rt(), nome, r, &br), Err(_) => false } }
}
/// globo do pacote do WacOS (globe.svg): fallback dos sites sem favicon, como no Safari
fn globe_wacos(r: RectF, c: Cor) -> bool {
    simbolo_wacos("globe", r, c)
}
/// caminho do PNG de ícone do pacote do WacOS para o tema atual (icones\<tema>\<nome>.png).
/// Mesma ordem do pack_icon do shell: extra -> tema -> tahoe (temas de vidro) -> sequoia.
fn caminho_icone_wacos(nome: &str) -> Option<std::path::PathBuf> {
    let root = comum::install_dir().join("icones");
    let file = format!("{nome}.png");
    let ex = |p: std::path::PathBuf| p.exists().then_some(p);
    if let Some(p) = ex(root.join("extra").join(&file)) {
        return Some(p);
    }
    if a().tema == Tema::Golden {
        if let Some(p) = ex(root.join("goldengate").join(&file)) {
            return Some(p);
        }
    }
    if a().tema != Tema::Sequoia {
        if let Some(p) = ex(root.join("tahoe").join(&file)) {
            return Some(p);
        }
    }
    ex(root.join("sequoia").join(&file))
}
/// bitmap de um ícone do pacote do WacOS (pasta, etc.), guardado no cache de ícones em memória
fn icone_wacos_bmp(nome: &str) -> Option<ID2D1Bitmap> {
    let caminho = caminho_icone_wacos(nome)?;
    let chave_txt = format!("wacos:{}", caminho.to_string_lossy());
    let png = match a().icones_dom.get(&chave_txt).cloned() {
        Some(p) => p,
        None => {
            let b = std::fs::read(&caminho).ok()?;
            a().icones_dom.insert(chave_txt.clone(), b.clone());
            b
        }
    };
    bitmap((chave_dom(&chave_txt), 5), &png)
}
/// desenha o ícone do pacote do WacOS (ex.: "folder default", "folder downloads") em r
fn desenha_icone_wacos(nome: &str, r: RectF, alpha: f32) -> bool {
    if let Some(b) = icone_wacos_bmp(nome) {
        desenha_bmp(&b, r, alpha);
        true
    } else {
        false
    }
}
/// ícone de pasta de reserva (vetor) usado só se o PNG do pacote do WacOS não estiver instalado
fn icone_pasta(r: RectF, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    // aba (atrás do corpo)
    fill(rf(r.left + w * 0.04, r.top, r.left + w * 0.50, r.top + h * 0.38), rgb(126, 192, 250, alpha), 1.4);
    // corpo
    fill(rf(r.left, r.top + h * 0.20, r.right, r.bottom), rgb(74, 162, 246, alpha), 2.2);
    // brilho superior
    fill(rf(r.left + 1.0, r.top + h * 0.20 + 0.6, r.right - 1.0, r.top + h * 0.46), col(1.0, 1.0, 1.0, 0.24 * alpha), 1.6);
    // base um pouco mais escura
    fill(rf(r.left + 1.2, r.bottom - h * 0.22, r.right - 1.2, r.bottom - 0.7), col(0.0, 0.18, 0.42, 0.20 * alpha), 1.4);
}

fn semaforos(cy: f32, x0: f32) {
    // especificação: Sequoia 12/20 com centro vermelho em (25.5,25.5); Tahoe/Golden 14/23 em (26,26)
    let (raio, passo, x1) = if liquid() { (7.0, 23.0, 26.0) } else { (6.0, 20.0, 25.5) };
    semaforos_dim(cy, x0, raio, passo, x1);
}
/// Luzes da janela de Ajustes: mesmo desenho/cores das luzes da janela normal (`semaforos_dim`) e a
/// mesma especificação de tamanho/posição: Sequoia 12/20 com centro vermelho em (25.5,25.5); Tahoe e
/// Golden Gate 14/23 em (26,26); amarela e verde somam o passo em x. Como a janela não minimiza nem
/// redimensiona, com foco só a vermelha acende; ao passar o mouse as três acendem e mostram os símbolos.
/// Sem foco, as três ficam cinzas.
fn semaforos_ajustes(cy: f32) {
    let e = crate::escuro();
    let golden = a().tema == Tema::Golden;
    let ativo = a().ativo;
    let luzes = a().luzes;
    // janela sem NSToolbar (Tahoe): centro vermelho em (16,16), 14pt/23pt; Sequoia fixo em (25.5,25.5), 12pt/20pt
    let (raio, passo, x1) = if a().tema == Tema::Sequoia { (6.0f32, 20.0f32, 25.5f32) } else { (7.0f32, 23.0f32, 16.0f32) };
    let cores = semaforo::pick([rgb(255, 95, 87, 1.0), rgb(254, 188, 46, 1.0), rgb(40, 200, 64, 1.0)], semaforo::Kind::Fill);
    for (i, c) in cores.into_iter().enumerate() {
        let x = x1 + i as f32 * passo;
        let p = pt(x, cy);
        let aceso = luzes || (ativo && i == 0);
        if aceso && golden {
            unsafe { semaforo::draw_mac27(rt(), i, p, raio, if e { 0.14 } else { 0.0 }) };
        } else {
            let face = if aceso { c } else if e { rgb(86, 86, 89, 1.0) } else { rgb(202, 202, 205, 1.0) };
            circle(p, raio, face, true, 0.0);
            circle(p, raio - 0.3, col(0.0, 0.0, 0.0, 0.15), false, 0.6);
        }
        if i == 0 && ativo {
            hit(rf(x - 11.0, cy - 11.0, x + 11.0, cy + 11.0), Acao::Fechar);
        }
        if luzes {
            let k = col(0.1, 0.06, 0.04, 0.72);
            match i {
                0 => {
                    linha(x - 2.6, cy - 2.6, x + 2.6, cy + 2.6, k, 1.15);
                    linha(x - 2.6, cy + 2.6, x + 2.6, cy - 2.6, k, 1.15);
                }
                1 => linha(x - 3.2, cy, x + 3.2, cy, k, 1.15),
                _ => {
                    linha(x - 3.0, cy + 2.5, x + 2.5, cy - 3.0, k, 1.15);
                    linha(x - 3.0, cy + 2.5, x - 3.0, cy, k, 1.15);
                    linha(x + 2.5, cy - 3.0, x, cy - 3.0, k, 1.15);
                }
            }
        }
    }
}
fn semaforos_dim(cy: f32, x0: f32, raio: f32, passo: f32, x1: f32) {
    let e = crate::escuro();
    let golden = a().tema == Tema::Golden;
    let aceso = a().ativo || a().luzes;
    let cores = semaforo::pick([rgb(255, 95, 87, 1.0), rgb(254, 188, 46, 1.0), rgb(40, 200, 64, 1.0)], semaforo::Kind::Fill);
    for (i, c) in cores.into_iter().enumerate() {
        let x = x0 + x1 + i as f32 * passo;
        let p = pt(x, cy);
        if aceso && golden {
            unsafe { semaforo::draw_mac27(rt(), i, p, raio, if e { 0.14 } else { 0.0 }) };
        } else {
            let face = if aceso { c } else if e { rgb(86, 86, 89, 1.0) } else { rgb(202, 202, 205, 1.0) };
            circle(p, raio, face, true, 0.0);
            circle(p, raio - 0.3, col(0.0, 0.0, 0.0, 0.15), false, 0.6);
        }
        hit(rf(x - 10.0, cy - 10.0, x + 10.0, cy + 10.0), [Acao::Fechar, Acao::Minimizar, Acao::Ampliar][i]);
        if a().luzes {
            let k = col(0.1, 0.06, 0.04, 0.72);
            match i {
                0 => {
                    linha(x - 2.6, cy - 2.6, x + 2.6, cy + 2.6, k, 1.15);
                    linha(x - 2.6, cy + 2.6, x + 2.6, cy - 2.6, k, 1.15);
                }
                1 => linha(x - 3.2, cy, x + 3.2, cy, k, 1.15),
                _ => {
                    linha(x - 3.0, cy + 2.5, x + 2.5, cy - 3.0, k, 1.15);
                    linha(x - 3.0, cy + 2.5, x - 3.0, cy, k, 1.15);
                    linha(x + 2.5, cy - 3.0, x, cy - 3.0, k, 1.15);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ barra de ferramentas
static COR_CAMPO: Global<Cor> = Global::new(col(1.0, 1.0, 1.0, 1.0));
static RET_CAMPO: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));
static RET_BUSCA: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));

fn texto_do_campo() -> (String, bool) {
    if a().vista != Vista::Pagina {
        return (String::new(), true);
    }
    let tb = a().cur();
    if tb.inicio || tb.url.is_empty() {
        return (String::new(), true);
    }
    if let Some(q) = dados::termo_da_busca(&tb.url) {
        return (q, false);
    }
    if a().ajustes.endereco_completo {
        return (tb.url.clone(), false);
    }
    let d = dados::dominio(&tb.url);
    (if d.is_empty() { tb.url.clone() } else { d }, false)
}

fn barra(l: &Layout) {
    let fundo = cor_barra();
    let golden = a().tema == Tema::Golden;
    let r = l.barra;
    // fundo da barra (na lateral do Sequoia a barra começa depois dela)
    fill(rf(if liquid() { 0.0 } else { r.left }, 0.0, l.w, BARRA), fundo, 0.0);
    let lat_aberta = l.lateral.right > l.lateral.left;
    if liquid() {
        // Tahoe: sem fio, uma sombra curta (o efeito da borda de rolagem); Golden Gate: um fio
        if a().tema == Tahoe_() {
            for k in 0..6 {
                fill(rf(r.left, BARRA + k as f32, l.w, BARRA + k as f32 + 1.0), col(0.0, 0.0, 0.0, 0.035 * (1.0 - k as f32 / 6.0)), 0.0);
            }
        } else {
            fill(rf(r.left, BARRA - 0.5, l.w, BARRA), col(0.0, 0.0, 0.0, if luminancia(fundo) < 0.5 { 0.5 } else { 0.1 }), 0.0);
        }
    } else {
        fill(rf(r.left, BARRA - 1.0, l.w, BARRA), if luminancia(fundo) < 0.5 { col(0.0, 0.0, 0.0, 0.5) } else { col(0.0, 0.0, 0.0, 0.11) }, 0.0);
    }
    let tc = tinta(fundo);
    let tb = a().cur();
    let (pode_voltar, pode_avancar) = (tb.voltar && !tb.inicio, tb.avancar && !tb.inicio);
    let tem_dl = !a().downloads.is_empty();
    // --- esquerda
    let mut x;
    if liquid() {
        if !lat_aberta {
            semaforos(26.0, 0.0);
            x = 95.0;
        } else {
            x = r.left + 8.0;
        }
        if !lat_aberta {
            let c1 = rf(x, 8.0, x + 63.0, 44.0);
            capsula(c1, fundo);
            botao(rf(c1.left + 2.0, 8.0, c1.left + 40.0, 44.0), Acao::Lateral, "", "i16", fundo, true);
            icone_lateral(rf(c1.left + 2.0, 8.0, c1.left + 40.0, 44.0), tc);
            botao(rf(c1.left + 38.0, 8.0, c1.right - 2.0, 44.0), Acao::Grupos, "", "i12", fundo, true);
            chevron(rf(c1.left + 38.0, 8.0, c1.right - 4.0, 44.0), tc, 2, 1.0);
            x = c1.right + 8.5;
        }
        let c2 = rf(x, 8.0, x + 72.5, 44.0);
        capsula(c2, fundo);
        let (bv, ba) = (rf(c2.left + 2.0, 8.0, c2.left + 36.0, 44.0), rf(c2.left + 36.5, 8.0, c2.right - 2.0, 44.0));
        botao(bv, Acao::Voltar, "", "i14", fundo, pode_voltar);
        botao(ba, Acao::Avancar, "", "i14", fundo, pode_avancar);
        let mut cv = tc;
        if !pode_voltar {
            cv.a = 0.3;
        }
        chevron(bv, cv, 0, 1.0);
        let mut ca = tc;
        if !pode_avancar {
            ca.a = 0.3;
        }
        chevron(ba, ca, 1, 1.0);
        linha(c2.left + 36.25, 17.0, c2.left + 36.25, 35.0, tinta2(fundo), 0.6);
        x = c2.right;
    } else {
        if !lat_aberta {
            semaforos(25.5, 0.0);
            x = 78.0;
            let bl = rf(x, 12.0, x + 30.0, 40.0);
            botao(bl, Acao::Lateral, "", "i16", fundo, true);
            icone_lateral(bl, tc);
            let bg = rf(bl.right, 12.0, bl.right + 16.0, 40.0);
            botao(bg, Acao::Grupos, "", "i12", fundo, true);
            chevron(bg, tc, 2, 0.9);
            x = bg.right + 12.0;
        } else {
            x = r.left + 10.0;
        }
        let bv = rf(x, 12.0, x + 30.0, 40.0);
        let ba = rf(bv.right + 4.0, 12.0, bv.right + 34.0, 40.0);
        botao(bv, Acao::Voltar, "", "i14", fundo, pode_voltar);
        botao(ba, Acao::Avancar, "", "i14", fundo, pode_avancar);
        let mut cv = tc;
        if !pode_voltar {
            cv.a = 0.3;
        }
        chevron(bv, cv, 0, 1.0);
        let mut ca = tc;
        if !pode_avancar {
            ca.a = 0.3;
        }
        chevron(ba, ca, 1, 1.0);
        x = ba.right;
    }
    // --- direita
    let dir_ini;
    if liquid() {
        let c3 = rf(l.w - 8.0 - 111.0, 8.0, l.w - 8.0, 44.0);
        capsula(c3, fundo);
        let passo = 35.5;
        let bs = [rf(c3.left + 2.0, 8.0, c3.left + 2.0 + passo, 44.0), rf(c3.left + 2.0 + passo, 8.0, c3.left + 2.0 + 2.0 * passo, 44.0), rf(c3.left + 2.0 + 2.0 * passo, 8.0, c3.right - 2.0, 44.0)];
        let tem_pagina = !a().cur().inicio && a().vista == Vista::Pagina;
        botao(bs[0], Acao::Compartilhar, "", "i14", fundo, tem_pagina);
        let mut cs = tc;
        if !tem_pagina {
            cs.a = 0.3;
        }
        icone_compartilhar(bs[0], cs);
        botao(bs[1], Acao::NovaAba, "", "i14", fundo, true);
        icone_mais(bs[1], tc);
        botao(bs[2], Acao::VisaoAbas, "", "i14", fundo, true);
        icone_abas(bs[2], tc);
        dir_ini = if tem_dl {
            let d = rf(c3.left - 44.0, 8.0, c3.left - 8.0, 44.0);
            capsula(d, fundo);
            botao(d, Acao::Downloads, "", "i14", fundo, true);
            // botão de downloads com o símbolo do pacote do WacOS (arrow.down.circle.fill.svg)
            let c = centro(&d);
            if !simbolo_wacos("arrow.down.circle.fill", rf(c.x - 8.0, c.y - 8.0, c.x + 8.0, c.y + 8.0), tc) {
                glifo("\u{E896}", "i14", d, tc);
            }
            progresso_dl(d, tc);
            d.left
        } else {
            c3.left
        };
    } else {
        let bt = rf(l.w - 44.0, 12.0, l.w - 14.0, 40.0);
        let bm = rf(bt.left - 36.0, 12.0, bt.left - 6.0, 40.0);
        let bs = rf(bm.left - 36.0, 12.0, bm.left - 6.0, 40.0);
        let tem_pagina = !a().cur().inicio && a().vista == Vista::Pagina;
        botao(bs, Acao::Compartilhar, "", "i14", fundo, tem_pagina);
        let mut cs = tc;
        if !tem_pagina {
            cs.a = 0.3;
        }
        icone_compartilhar(bs, cs);
        botao(bm, Acao::NovaAba, "", "i14", fundo, true);
        icone_mais(bm, tc);
        botao(bt, Acao::VisaoAbas, "", "i14", fundo, true);
        icone_abas(bt, tc);
        dir_ini = if tem_dl {
            let d = rf(bs.left - 36.0, 12.0, bs.left - 6.0, 40.0);
            botao(d, Acao::Downloads, "", "i14", fundo, true);
            let c = centro(&d);
            if !simbolo_wacos("arrow.down.circle.fill", rf(c.x - 8.0, c.y - 8.0, c.x + 8.0, c.y + 8.0), tc) {
                glifo("\u{E896}", "i14", d, tc);
            }
            progresso_dl(d, tc);
            d.left
        } else {
            bs.left
        };
    }
    // --- extensões ligadas: ícones numa cápsula (Tahoe/Golden) ou soltos (Sequoia), à esquerda dos botões da direita
    let mut dir_ini = dir_ini;
    let ocultas = dados::extensoes_ocultas();
    let exts: Vec<usize> = if a().privado { Vec::new() } else { (0..a().extensoes.len()).filter(|i| a().extensoes[*i].ativa && !ocultas.contains(&a().extensoes[*i].id)).take(6).collect() };
    if !exts.is_empty() && l.w > 760.0 {
        let passo = if liquid() { 34.0 } else { 32.0 };
        let largura = exts.len() as f32 * passo + if liquid() { 6.0 } else { 0.0 };
        let cap = if liquid() { rf(dir_ini - 8.0 - largura, 8.0, dir_ini - 8.0, 44.0) } else { rf(dir_ini - 6.0 - largura, 12.0, dir_ini - 6.0, 40.0) };
        if liquid() {
            capsula(cap, fundo);
        }
        for (k, i) in exts.iter().enumerate() {
            let x0 = cap.left + if liquid() { 3.0 } else { 0.0 } + k as f32 * passo;
            let b = rf(x0, cap.top + if liquid() { 2.0 } else { 0.0 }, x0 + passo, cap.bottom - if liquid() { 2.0 } else { 0.0 });
            botao(b, Acao::Extensao(*i), "", "i14", fundo, true);
            let e = &a().extensoes[*i];
            let (id, png) = (e.id.clone(), e.icone.clone());
            let c = centro(&b);
            let ic = rf(c.x - 9.0, c.y - 9.0, c.x + 9.0, c.y + 9.0);
            if crate::escuro() && png.as_ref().is_some_and(|p| crate::extensoes::icone_escuro(p)) {
                fill(inflate(ic, 3.0), col(1.0, 1.0, 1.0, 0.85), 6.0);
            }
            match png.and_then(|p| bitmap((chave_dom(&id), 2), &p)) {
                Some(bm) => desenha_bmp(&bm, ic, 1.0),
                None => glifo("\u{EA86}", "i14", b, tc),
            }
        }
        dir_ini = cap.left;
    }
    // --- campo de endereço (ou, no layout compacto, as abas com o campo na ativa)
    let esq = x + if liquid() { 12.0 } else { 14.0 };
    let dir = dir_ini - if liquid() { 12.0 } else { 14.0 };
    if a().ajustes.layout == "compacto" && a().abas.len() > 1 && a().vista == Vista::Pagina {
        abas_compactas(esq, dir, fundo);
        return;
    }
    let larg_desejada = if liquid() { (l.w * 0.41).clamp(260.0, 700.0) } else { ((l.w - r.left) * 0.5).clamp(260.0, 760.0) };
    let larg = larg_desejada.min(dir - esq).max(120.0);
    let mut cx = l.w / 2.0;
    if cx - larg / 2.0 < esq {
        cx = esq + larg / 2.0;
    }
    if cx + larg / 2.0 > dir {
        cx = dir - larg / 2.0;
    }
    let campo = if liquid() { rf(cx - larg / 2.0, 8.0, cx + larg / 2.0, 44.0) } else { rf(cx - larg / 2.0, 11.0, cx + larg / 2.0, 41.0) };
    campo_endereco(campo, fundo, golden);
}

#[allow(non_snake_case)]
fn Tahoe_() -> Tema {
    Tema::Tahoe
}

fn progresso_dl(r: RectF, c: Cor) {
    let ativos: Vec<&crate::Download> = a().downloads.iter().filter(|d| d.estado == 0).collect();
    if ativos.is_empty() {
        return;
    }
    let (rec, tot): (i64, i64) = ativos.iter().fold((0, 0), |s, d| (s.0 + d.recebido, s.1 + d.total.max(1)));
    let p = (rec as f32 / tot.max(1) as f32).clamp(0.0, 1.0);
    let y = r.bottom - 9.0;
    let (x0, x1) = (r.left + 8.0, r.right - 8.0);
    fill(rf(x0, y, x1, y + 2.0), col(c.r, c.g, c.b, 0.2), 1.0);
    fill(rf(x0, y, x0 + (x1 - x0) * p, y + 2.0), azul(), 1.0);
}

fn campo_endereco(campo: RectF, fundo: Cor, golden: bool) {
    let e = luminancia(fundo) < 0.5;
    let rad = if liquid() { (campo.bottom - campo.top) / 2.0 } else { 8.0 };
    // janela privada: o campo fica escuro com texto branco
    let privado = a().privado;
    let cor_fundo_campo;
    if privado {
        cor_fundo_campo = rgb(62, 62, 66, 1.0);
        if liquid() {
            sombra(campo, rad, 1.0);
        }
        fill(campo, cor_fundo_campo, rad);
    } else if liquid() {
        capsula(campo, fundo);
        cor_fundo_campo = if a().tema == Tema::Tahoe {
            if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.13) } else { mistura(fundo, rgb(255, 255, 255, 1.0), 0.85) }
        } else if e {
            mistura(fundo, rgb(255, 255, 255, 1.0), 0.08)
        } else {
            mistura(fundo, rgb(255, 255, 255, 1.0), 0.55)
        };
    } else {
        cor_fundo_campo = if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.12) } else { mistura(fundo, rgb(0, 0, 0, 1.0), 0.065) };
        fill(campo, cor_fundo_campo, rad);
    }
    *COR_CAMPO.get() = cor_fundo_campo;
    *RET_CAMPO.get() = campo;
    let tc = if privado { rgb(245, 245, 247, 1.0) } else { tinta(fundo) };
    let t2 = if privado { rgb(255, 255, 255, 0.55) } else { tinta2(fundo) };
    let (txt, vazio) = texto_do_campo();
    let tb_carregando = a().cur().carregando && !a().cur().inicio;
    hit(campo, crate::Acao::Endereco);
    if a().editando {
        // em foco: a lupa à esquerda e o endereço inteiro, desenhado aqui
        icone_lupa(rf(campo.left + 10.0, campo.top, campo.left + 30.0, campo.bottom), t2);
        desenhar_campo_aberto(tc);
        return;
    }
    if vazio {
        // "Buscar ou digitar o nome do site": no Golden Gate com o campo vazio a lupa fica à esquerda (foco) ou
        // centrada com o texto (Visão Geral)
        let ph = t("Search or enter website name");
        let f = tf("campo");
        let tw = text_w(f, &ph);
        let centralizado = a().vista == Vista::VisaoAbas || !golden;
        let x_txt = if centralizado { (campo.left + campo.right) / 2.0 - (tw + 22.0) / 2.0 + 22.0 } else { campo.left + 36.0 };
        let lupa = rf(x_txt - 24.0, campo.top, x_txt - 4.0, campo.bottom);
        icone_lupa(lupa, t2);
        text(&ph, tf("campoL"), rf(x_txt, campo.top, campo.right - 12.0, campo.bottom), t2);
        if privado {
            text(&t("Private"), tf("campoL"), rf(campo.right - 70.0, campo.top, campo.right - 10.0, campo.bottom), rgb(255, 255, 255, 0.7));
        }
    } else {
        let bm = rf(campo.left + 6.0, campo.top, campo.left + 34.0, campo.bottom);
        // o menu da página: no Sequoia fica um botãozinho à esquerda; com Leitor ligado, fica azul
        let leitor = a().cur().leitor;
        if quente(&bm) {
            fill(inflate(bm, -4.0), if e || privado { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.07) }, 6.0);
        }
        icone_menu_pagina(bm, if leitor { azul() } else { tc });
        hit(bm, Acao::MenuPagina);
        let br_ = rf(campo.right - 32.0, campo.top, campo.right - 6.0, campo.bottom);
        if quente(&br_) {
            fill(inflate(br_, -4.0), if e || privado { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.07) }, 6.0);
        }
        if tb_carregando {
            glifo("\u{E711}", "i11", br_, tc);
        } else {
            icone_recarregar(br_, tc);
        }
        hit(br_, Acao::Recarregar);
        // pop-up bloqueado: o ícone no campo (clicar abre a janela)
        if !a().popup_bloqueado.is_empty() {
            let pb = rf(br_.left - 50.0, (campo.top + campo.bottom) / 2.0 - 9.0, br_.left - 30.0, (campo.top + campo.bottom) / 2.0 + 9.0);
            glifo("\u{E8A7}", "i12", pb, rgb(255, 149, 0, 1.0));
            hit(pb, Acao::AbrirPopup);
        }
        // a aba toca som: o alto-falante à direita no campo (clicar deixa muda)
        let at = a().atual;
        if a().abas[at].som || a().abas[at].mudo {
            alto_falante(rf(br_.left - 24.0, (campo.top + campo.bottom) / 2.0 - 9.0, br_.left - 4.0, (campo.top + campo.bottom) / 2.0 + 9.0), at, tc);
        }
        let f = tf("campo");
        let zona = rf(campo.left + 36.0, campo.top, campo.right - 34.0, campo.bottom);
        // https: cadeado discreto antes do domínio (como o Safari, só quando não é seguro aparece o aviso)
        let url = a().cur().url.clone();
        let seguro = url.starts_with("https://");
        let tw = text_w(f, &txt).min(zona.right - zona.left - 20.0);
        let cx = (zona.left + zona.right) / 2.0;
        if !seguro && url.starts_with("http://") {
            let aviso = t("Not Secure");
            let aw = text_w(f, &aviso) + 8.0;
            text(&aviso, tf("campoL"), rf(cx - (tw + aw) / 2.0, campo.top, cx - (tw + aw) / 2.0 + aw, campo.bottom), rgb(220, 60, 50, 1.0));
            text(&txt, tf("campoL"), rf(cx - (tw + aw) / 2.0 + aw, campo.top, zona.right, campo.bottom), tc);
        } else {
            text(&txt, f, zona, tc);
        }
        // progresso do carregamento: a linha azul embaixo do campo
        if tb_carregando {
            let y = campo.bottom - 2.0;
            push_clip(rf(campo.left + rad / 2.0, y, campo.right - rad / 2.0, campo.bottom));
            let fase = (unsafe { comum::windows::Win32::System::SystemInformation::GetTickCount() } % 1600) as f32 / 1600.0;
            let w_ = campo.right - campo.left;
            fill(rf(campo.left, y, campo.left + w_ * (0.3 + 0.6 * fase), campo.bottom), azul(), 0.0);
            pop_clip();
            unsafe {
                let _ = comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 3, 120, None);
            }
        }
    }
}

fn abas_compactas(esq: f32, dir: f32, fundo: Cor) {
    // a aba ativa é o próprio campo; as outras ficam ao lado como pílulas com ícone e título
    let n = a().abas.len();
    let atual = a().atual;
    let outras = (n - 1) as f32;
    let largura = dir - esq;
    let w_outra = ((largura * 0.45) / outras).clamp(36.0, 170.0);
    let w_ativa = (largura - w_outra * outras - 6.0 * outras).max(160.0);
    let mut x = esq;
    for i in 0..n {
        let w_ = if i == atual { w_ativa } else if a().abas[i].fixada { 36.0 } else { w_outra };
        let r = if liquid() { rf(x, 8.0, x + w_, 44.0) } else { rf(x, 11.0, x + w_, 41.0) };
        if i == atual {
            campo_endereco(r, fundo, a().tema == Tema::Golden);
        } else {
            if quente(&r) {
                fill(r, if luminancia(fundo) < 0.5 { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.05) }, if liquid() { 18.0 } else { 8.0 });
            }
            let tbx = &a().abas[i];
            let (url, id, titulo) = (tbx.url.clone(), tbx.id, if tbx.inicio { t("Start Page") } else { tbx.titulo.clone() });
            let ic = rf(r.left + 8.0, r.top + (r.bottom - r.top) / 2.0 - 8.0, r.left + 24.0, r.top + (r.bottom - r.top) / 2.0 + 8.0);
            if let Some(b) = icone_do_site(&url, Some(id)) {
                desenha_bmp(&b, ic, 1.0);
            } else if !globe_wacos(ic, tinta2(fundo)) {
                glifo("\u{E774}", "i12", ic, tinta2(fundo));
            }
            if w_ > 60.0 && !a().abas[i].fixada {
                text(&titulo, tf("abaL"), rf(ic.right + 6.0, r.top, r.right - 8.0, r.bottom), tinta(fundo));
            }
            hit(r, Acao::Aba(i));
        }
        x += w_ + 6.0;
    }
}

// ------------------------------------------------------------------ barra de abas (layout separado)
fn barra_abas(l: &Layout) {
    let r = l.abas;
    if r.bottom <= r.top {
        return;
    }
    push_clip(r);
    barra_abas_dentro(l);
    pop_clip();
    previa_aba();
}
fn barra_abas_dentro(l: &Layout) {
    let r = l.abas;
    let fundo = cor_barra();
    let e = luminancia(fundo) < 0.5;
    let n = a().abas.len();
    let atual = a().atual;
    match a().tema {
        Tema::Sequoia => {
            // trilho mais escuro; a aba ativa tem a cor da barra; fios entre as inativas
            fill(r, mistura(fundo, if e { rgb(0, 0, 0, 1.0) } else { rgb(0, 0, 0, 1.0) }, if e { 0.28 } else { 0.075 }), 0.0);
            fill(rf(r.left, r.bottom - 1.0, r.right, r.bottom), col(0.0, 0.0, 0.0, if e { 0.5 } else { 0.12 }), 0.0);
            let mais = rf(r.right - 30.0, r.top, r.right, r.bottom);
            let pos = posicoes_abas(r.left, mais.left);
            for i in 0..n {
                let (x, w_) = pos[i];
                let ab = rf(x, r.top, x + w_, r.bottom - 1.0);
                if i == atual {
                    fill(rf(ab.left, ab.top, ab.right, ab.bottom + 1.0), fundo, 0.0);
                } else {
                    if quente(&ab) {
                        fill(ab, col(0.0, 0.0, 0.0, if e { 0.12 } else { 0.035 }), 0.0);
                    }
                    if i + 1 != atual && i + 1 < n {
                        fill(rf(ab.right - 1.0, ab.top + 7.0, ab.right, ab.bottom - 6.0), col(0.0, 0.0, 0.0, if e { 0.5 } else { 0.13 }), 0.0);
                    }
                }
                conteudo_aba(i, ab, fundo, i == atual);
            }
            botao(inflate(mais, -3.0), Acao::NovaAba, "", "i12", fundo, true);
            let p = centro(&mais);
            let tc = tinta2(fundo);
            linha(p.x - 5.0, p.y, p.x + 5.0, p.y, tc, 1.2);
            linha(p.x, p.y - 5.0, p.x, p.y + 5.0, tc, 1.2);
        }
        _ => {
            // Safari 26: pílulas afundadas numa canaleta; a ativa se destaca
            fill(r, fundo, 0.0);
            let canal = rf(r.left + 8.0, r.top + 3.0, r.right - 8.0, r.bottom - 7.0);
            let rad = (canal.bottom - canal.top) / 2.0;
            fill(canal, if e { col(0.0, 0.0, 0.0, 0.28) } else { col(0.0, 0.0, 0.0, 0.055) }, rad);
            let pos = posicoes_abas(canal.left + 2.0, canal.right - 2.0);
            for i in 0..n {
                let (x, w_) = pos[i];
                let ab = rf(x + 1.0, canal.top + 2.0, x + w_ - 1.0, canal.bottom - 2.0);
                let rr_ = (ab.bottom - ab.top) / 2.0;
                if i == atual {
                    sombra(ab, rr_, 1.0);
                    fill(ab, if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.16) } else { rgb(255, 255, 255, 1.0) }, rr_);
                    if a().tema == Tema::Tahoe {
                        stroke_rect(inflate(ab, -0.5), col(1.0, 1.0, 1.0, if e { 0.15 } else { 0.9 }), rr_ - 0.5, 1.0);
                    }
                } else {
                    if quente(&ab) {
                        fill(ab, col(0.0, 0.0, 0.0, if e { 0.15 } else { 0.04 }), rr_);
                    }
                    if i + 1 != atual && i + 1 < n {
                        fill(rf(ab.right + 0.5, ab.top + 6.0, ab.right + 1.0, ab.bottom - 6.0), col(0.0, 0.0, 0.0, if e { 0.4 } else { 0.12 }), 0.0);
                    }
                }
                conteudo_aba(i, ab, fundo, i == atual);
            }
        }
    }
}
/// as posições das abas na barra: as fixadas são quadradinhas (só o ícone), as outras dividem o resto
fn posicoes_abas(x0: f32, x1: f32) -> Vec<(f32, f32)> {
    let n = a().abas.len();
    let fix = a().abas.iter().filter(|t| t.fixada).count();
    const W_FIX: f32 = 42.0;
    // muitas abas: cada uma tem pelo menos 110 pt e a barra rola (rodinha ou a aba ativa sempre à vista)
    const W_MIN: f32 = 110.0;
    let resto = ((x1 - x0) - fix as f32 * W_FIX).max(0.0);
    let mut w_comum = if n > fix { resto / (n - fix) as f32 } else { 0.0 };
    let mut desloc = 0.0;
    if w_comum < W_MIN && n > fix {
        w_comum = W_MIN;
        let total = fix as f32 * W_FIX + (n - fix) as f32 * W_MIN;
        let max_rol = (total - (x1 - x0)).max(0.0);
        // a aba ativa entra na vista
        let atual = a().atual;
        if atual >= fix {
            let ax = fix as f32 * W_FIX + (atual - fix) as f32 * W_MIN;
            let r = &mut a().rolagem_abas;
            if ax < *r + fix as f32 * W_FIX {
                *r = (ax - fix as f32 * W_FIX).max(0.0);
            } else if ax + W_MIN > *r + (x1 - x0) {
                *r = ax + W_MIN - (x1 - x0);
            }
        }
        a().rolagem_abas = a().rolagem_abas.clamp(0.0, max_rol);
        desloc = a().rolagem_abas;
    } else {
        a().rolagem_abas = 0.0;
    }
    let mut x = x0 - desloc;
    a().abas
        .iter()
        .map(|t| {
            let w_ = if t.fixada { W_FIX } else { w_comum };
            let r = if t.fixada { (x + desloc, w_) } else { (x, w_) };
            x += w_;
            r
        })
        .collect()
}

/// o alto-falante (aba tocando som; riscado quando muda): clicar deixa muda
fn alto_falante(r: RectF, i: usize, c: Cor) {
    let mudo = a().abas[i].mudo;
    if quente(&r) {
        fill(inflate(r, -1.0), col(c.r, c.g, c.b, 0.12), 4.0);
    }
    glifo(if mudo { "\u{E74F}" } else { "\u{E767}" }, "i11", r, if mudo { col(c.r, c.g, c.b, 0.6) } else { azul() });
    hit(r, Acao::Som(i));
}

fn conteudo_aba(i: usize, ab: RectF, fundo: Cor, ativa: bool) {
    if a().abas[i].fixada {
        // fixada: só o ícone do site, centrado
        let (url, id) = (a().abas[i].url.clone(), a().abas[i].id);
        let cy = (ab.top + ab.bottom) / 2.0;
        let cx = (ab.left + ab.right) / 2.0;
        let ic = rf(cx - 8.0, cy - 8.0, cx + 8.0, cy + 8.0);
        if let Some(b) = icone_do_site(&url, Some(id)) {
            desenha_bmp(&b, ic, if ativa { 1.0 } else { 0.85 });
        } else {
            let d = dados::dominio(&url);
            let letra: String = d.trim_start_matches("www.").chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            fill(ic, mistura(fundo, tinta(fundo), 0.35), 4.0);
            text(&letra, tf("abaB"), ic, fundo);
        }
        if a().abas[i].som || a().abas[i].mudo {
            fill(rf(ab.right - 9.0, ab.top + 4.0, ab.right - 4.0, ab.top + 9.0), azul(), 2.5);
        }
        hit(ab, Acao::Aba(i));
        return;
    }
    let tb = &a().abas[i];
    let (url, id) = (tb.url.clone(), tb.id);
    let titulo = if tb.inicio { t("Start Page") } else if tb.titulo.is_empty() { dados::dominio(&tb.url) } else { tb.titulo.clone() };
    let mut tc = tinta(fundo);
    if !ativa {
        tc.a = 0.75;
    }
    let f = tf(if ativa { "abaB" } else { "aba" });
    let tw = text_w(f, &titulo).min(ab.right - ab.left - 56.0);
    let cx = (ab.left + ab.right) / 2.0;
    let ic = rf(cx - tw / 2.0 - 22.0, (ab.top + ab.bottom) / 2.0 - 8.0, cx - tw / 2.0 - 6.0, (ab.top + ab.bottom) / 2.0 + 8.0);
    if ab.right - ab.left > 70.0 {
        if let Some(b) = icone_do_site(&url, Some(id)) {
            desenha_bmp(&b, ic, 1.0);
        } else if !a().abas[i].inicio && !globe_wacos(ic, tinta2(fundo)) {
            glifo("\u{E774}", "i12", ic, tinta2(fundo));
        }
    }
    text(&titulo, f, rf(ab.left + 26.0, ab.top, ab.right - 26.0, ab.bottom), tc);
    hit(ab, Acao::Aba(i));
    if (a().abas[i].som || a().abas[i].mudo) && ab.right - ab.left > 70.0 {
        let cy = (ab.top + ab.bottom) / 2.0;
        alto_falante(rf(ab.right - 24.0, cy - 8.0, ab.right - 6.0, cy + 8.0), i, tinta(fundo));
    }
    // o x de fechar aparece no hover, à esquerda (como no Safari)
    if quente(&ab) || (ativa && a().abas.len() > 1 && !liquid()) {
        let x = rf(ab.left + 6.0, (ab.top + ab.bottom) / 2.0 - 8.0, ab.left + 22.0, (ab.top + ab.bottom) / 2.0 + 8.0);
        if quente(&ab) {
            if quente(&x) {
                fill(x, col(0.0, 0.0, 0.0, if luminancia(fundo) < 0.5 { 0.0 } else { 0.08 }), 4.0);
            }
            glifo("\u{E711}", "i11", x, tinta2(fundo));
            hit(x, Acao::FecharAba(i));
        }
    }
}

fn barra_favoritos(l: &Layout) {
    let r = l.favs;
    if r.bottom <= r.top {
        return;
    }
    let fundo = cor_barra();
    fill(r, fundo, 0.0);
    fill(rf(r.left, r.bottom - 0.5, r.right, r.bottom), col(0.0, 0.0, 0.0, 0.1), 0.0);
    let mut x = r.left + 12.0;
    let favs = a().favoritos.clone();
    let mut botoes: Vec<(String, String, Acao, bool)> = favs.iter().enumerate().filter(|(_, f)| f.pasta.is_empty()).map(|(i, f)| (f.titulo.clone(), f.url.clone(), Acao::Link(4, i), false)).collect();
    for (k, pn) in dados::pastas(&favs).into_iter().enumerate() {
        botoes.push((pn, String::new(), Acao::Pasta(k), true));
    }
    for (titulo, url, ac, pasta) in botoes {
        // cada favorito na barra mostra o icone do site (16 px) e, se for pasta, o icone da pasta azul
        let tw = text_w(tf("aba"), &titulo).min(150.0) + if pasta { 48.0 } else { 37.0 };
        if x + tw > r.right - 8.0 {
            break;
        }
        let b = rf(x, r.top + 3.0, x + tw, r.bottom - 4.0);
        if quente(&b) {
            fill(b, col(0.0, 0.0, 0.0, 0.07), 5.0);
        }
        let ic = rf(b.left + 7.0, r.top + 6.0, b.left + 23.0, r.top + 22.0);
        if pasta {
            // pasta dentro do Safari = SF Symbol "folder" (do pacote do WacOS)
            if !simbolo_wacos("folder", ic, azul()) {
                if !desenha_icone_wacos("folder default", ic, 1.0) {
                    glifo("\u{E8B7}", "i14", ic, azul());
                }
            }
            text(&titulo, tf("aba"), rf(ic.right + 5.0, b.top, b.right - 16.0, b.bottom), tinta(fundo));
            chevron(rf(b.right - 15.0, b.top, b.right - 3.0, b.bottom), tinta2(fundo), 2, 0.6);
        } else {
            if let Some(bmp) = icone_do_site(&url, None) {
                desenha_bmp(&bmp, ic, 1.0);
            } else if !globe_wacos(ic, tinta2(fundo)) {
                glifo("\u{E774}", "i12", ic, tinta2(fundo));
            }
            text(&titulo, tf("aba"), rf(ic.right + 5.0, b.top, b.right - 5.0, b.bottom), tinta(fundo));
        }
        hit(b, ac);
        x += tw + 4.0;
    }
}

/// numa página de extensão da Chrome Web Store: "Esta extensão funciona no Safari. [Adicionar ao Safari]"
fn faixa_loja(l: &Layout) {
    let r = l.loja;
    if r.bottom <= r.top {
        return;
    }
    let fundo = cor_barra();
    let e = luminancia(fundo) < 0.5;
    fill(r, if e { rgb(40, 52, 72, 1.0) } else { rgb(232, 241, 254, 1.0) }, 0.0);
    fill(rf(r.left, r.bottom - 0.5, r.right, r.bottom), col(0.0, 0.0, 0.0, 0.14), 0.0);
    let id = crate::extensoes::id_da_loja(&a().cur().url).unwrap_or_default();
    let instalada = crate::extensoes::ids_instalados().contains(&id);
    let baixando = a().instalando.contains(&id);
    let tc = texto_c();
    glifo("\u{EA86}", "i16", rf(r.left + 14.0, r.top, r.left + 40.0, r.bottom), azul());
    let msg = if !a().aviso_ext.is_empty() {
        a().aviso_ext.clone()
    } else if instalada {
        t("This extension is installed in Safari.")
    } else {
        t("This Chrome extension also works in Safari.")
    };
    text(&msg, tf("corpo"), rf(r.left + 46.0, r.top, r.right - 200.0, r.bottom), tc);
    let rot = if baixando { t("Adding…") } else if instalada { t("Manage…") } else { t("Add to Safari") };
    let tw = text_w(tf("corpoC"), &rot) + 28.0;
    let b = rf(r.right - 14.0 - tw, r.top + 8.0, r.right - 14.0, r.bottom - 8.0);
    let rad = if liquid() { (b.bottom - b.top) / 2.0 } else { 6.0 };
    fill(b, if baixando { col(0.0, 0.0, 0.0, 0.15) } else if instalada { if e { rgb(70, 70, 74, 1.0) } else { rgb(255, 255, 255, 1.0) } } else { azul() }, rad);
    text(&rot, tf("corpoC"), b, if instalada || baixando { tc } else { rgb(255, 255, 255, 1.0) });
    if !baixando {
        hit(b, if instalada { Acao::Ajuste(27) } else { Acao::InstalarExt });
    }
}

fn barra_busca(l: &Layout) {
    let r = l.busca;
    if r.bottom <= r.top {
        return;
    }
    let fundo = cor_barra();
    let e = luminancia(fundo) < 0.5;
    fill(r, mistura(fundo, rgb(0, 0, 0, 1.0), if e { 0.15 } else { 0.03 }), 0.0);
    fill(rf(r.left, r.bottom - 0.5, r.right, r.bottom), col(0.0, 0.0, 0.0, 0.14), 0.0);
    let tc = tinta(fundo);
    let fim = rf(r.right - 70.0, r.top + 5.0, r.right - 12.0, r.bottom - 5.0);
    fill(fim, if e { col(1.0, 1.0, 1.0, 0.12) } else { col(1.0, 1.0, 1.0, 1.0) }, if liquid() { 12.0 } else { 5.0 });
    stroke_rect(fim, col(0.0, 0.0, 0.0, 0.12), if liquid() { 12.0 } else { 5.0 }, 0.5);
    text(&t("Done"), tf("corpoC"), fim, tc);
    hit(fim, Acao::BuscaFim);
    let campo = rf(fim.left - 250.0, r.top + 5.0, fim.left - 10.0, r.bottom - 5.0);
    let rad = if liquid() { 12.0 } else { 6.0 };
    fill(campo, if e { col(1.0, 1.0, 1.0, 0.1) } else { rgb(255, 255, 255, 1.0) }, rad);
    stroke_rect(campo, azul(), rad, 2.0);
    *RET_BUSCA.get() = campo;
    *COR_CAMPO.get() = if e { mistura(fundo, rgb(255, 255, 255, 1.0), 0.1) } else { rgb(255, 255, 255, 1.0) };
    icone_lupa(rf(campo.left + 4.0, campo.top, campo.left + 24.0, campo.bottom), tinta2(fundo));
    hit(campo, Acao::BuscaCampo);
    let (texto, total, atual) = a().busca.as_ref().map(|b| (b.texto.clone(), b.total, b.atual)).unwrap_or_default();
    if app2d::s().field.h.0.is_null() {
        text(&texto, tf("corpo"), rf(campo.left + 26.0, campo.top, campo.right - 80.0, campo.bottom), tc);
    }
    let cont = if texto.is_empty() { String::new() } else if total == 0 { t("Not Found") } else { format!("{} {} {}", atual.max(1), t("of"), total) };
    text(&cont, tf("corpoR"), rf(campo.right - 110.0, campo.top, campo.right - 8.0, campo.bottom), tinta2(fundo));
    let prox = rf(campo.left - 30.0, r.top + 5.0, campo.left - 6.0, r.bottom - 5.0);
    let ant = rf(prox.left - 26.0, r.top + 5.0, prox.left - 2.0, r.bottom - 5.0);
    botao(ant, Acao::BuscaAnterior, "", "i12", fundo, true);
    chevron(ant, tc, 0, 0.8);
    botao(prox, Acao::BuscaProxima, "", "i12", fundo, true);
    chevron(prox, tc, 1, 0.8);
}

// ------------------------------------------------------------------ barra lateral
fn lateral(l: &Layout) {
    let r = l.lateral;
    if r.right <= r.left {
        if GFX.get().is_some() {
            comum::tahoe::set_panel(a().hwnd, rf(0.0, 0.0, 0.0, 0.0), 0.0);
        }
        return;
    }
    let e = crate::escuro();
    let fundo_l = if liquid() {
        if e { rgb(44, 44, 46, 1.0) } else { rgb(246, 246, 247, 1.0) }
    } else if e && !a().ativo {
        // Sequoia inativo: material opaco (cor de fallback do acrílico no Finder/Ajustes inativos)
        rgb(66, 66, 66, 1.0)
    } else if e {
        tinted(rgb(40, 40, 42, 1.0))
    } else {
        tinted(if e { rgb(40, 40, 42, 1.0) } else { rgb(232, 232, 232, 1.0) })
    };
    let vidro = vidro_ativo();
    if !vidro && GFX.get().is_some() {
        comum::tahoe::set_panel(a().hwnd, rf(0.0, 0.0, 0.0, 0.0), 0.0);
    }
    if vidro {
        // o painel de vidro de baixo (tahoe::frame) aparece pelo furo; reto e de altura inteira no
        // Sequoia (rad 0), arredondado/18 no painel flutuante do Tahoe
        let rad = if a().tema == Tema::Tahoe { 18.0 } else { 0.0 };
        comum::tahoe::set_panel(a().hwnd, r, rad);
    }
    if a().tema == Tema::Tahoe {
        // Tahoe: painel de vidro menor e flutuante (8 px de margem, canto 18), como o Finder/Ajustes
        let rad = 18.0;
        sombra(r, rad, 1.6);
        if vidro {
            furar(r, rad);
        } else {
            fill(r, fundo_l, rad);
        }
        stroke_rect(r, if e { col(1.0, 1.0, 1.0, 0.1) } else { col(0.0, 0.0, 0.0, 0.08) }, rad, 0.5);
        stroke_rect(inflate(r, -0.75), col(1.0, 1.0, 1.0, if e { 0.12 } else { 0.85 }), rad - 0.75, 1.0);
        semaforos(26.0, 0.0);
    } else {
        // Sequoia/Golden Gate: painel colado na esquerda, de cima a baixo (gravação de referência).
        // Sequoia usa o vidro da Composição (desfoque + véu do size_estilo) — volta ao material de origem,
        // com o furo transparente; inativo cai no preenchimento opaco de fundo_l (vidro_ativo=false).
        if vidro {
            furar(r, 0.0);
        } else {
            fill(r, fundo_l, 0.0);
        }
        fill(rf(r.right - 1.0, 0.0, r.right, r.bottom), col(0.0, 0.0, 0.0, if e { 0.5 } else { 0.1 }), 0.0);
        semaforos(if a().tema == Tema::Golden { 26.0 } else { 25.5 }, 0.0);
    }
    // botões no alto da lateral
    let tc = texto_c();
    if a().tema == Tema::Tahoe {
        // painel flutuante do Tahoe: botão da barra lateral + setinha de grupos no canto direito do painel
        let topo = rf(r.right - 66.0, 12.0, r.right - 8.0, 40.0);
        let bl = rf(topo.left, topo.top, topo.left + 34.0, topo.bottom);
        botao(bl, Acao::Lateral, "", "i16", fundo_l, true);
        icone_lateral(bl, tc);
        let bg = rf(bl.right, topo.top, topo.right, topo.bottom);
        botao(bg, Acao::Grupos, "", "i12", fundo_l, true);
        chevron(bg, tc, 2, 0.9);
    } else {
        // Sequoia/Golden Gate (painel colado de altura inteira): botão da barra lateral junto às
        // bolinhas e botão quadrado "+" no canto direito do painel
        let bl = rf(80.0, 12.0, 110.0, 40.0);
        botao(bl, Acao::Lateral, "", "i16", fundo_l, true);
        icone_lateral(bl, tc);
        let bp = rf(r.right - 36.0, 12.0, r.right - 12.0, 36.0);
        if bp.left > bl.right + 6.0 {
            let hov = quente(&bp);
            fill(bp, if e { col(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 }) } else { col(0.0, 0.0, 0.0, if hov { 0.12 } else { 0.06 }) }, 5.0);
            stroke_rect(rf(bp.left + 0.5, bp.top + 0.5, bp.right - 0.5, bp.bottom - 0.5), if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.12) }, 4.5, 0.7);
            let c = centro(&bp);
            linha(c.x - 4.5, c.y, c.x + 4.5, c.y, tc, 1.3);
            linha(c.x, c.y - 4.5, c.x, c.y + 4.5, tc, 1.3);
            hit(bp, Acao::Grupos);
        }
    }
    // seções
    let x0 = r.left + 10.0;
    let x1 = r.right - 10.0;
    let mut y = BARRA + 6.0;
    let linha_h = 28.0;
    let rad_sel = if liquid() { 8.0 } else { 6.0 };
    let sel = |rr: RectF| fill(rr, if e { col(1.0, 1.0, 1.0, 0.1) } else { col(0.0, 0.0, 0.0, 0.08) }, rad_sel);
    // perfil (ou janela privada)
    let pr = rf(x0, y, x1, y + linha_h);
    if quente(&pr) {
        sel(pr);
    }
    glifo(if a().privado { "\u{ED1A}" } else { "\u{E77B}" }, "i14", rf(pr.left + 4.0, pr.top, pr.left + 26.0, pr.bottom), azul());
    text(&if a().privado { t("Private") } else { perfil_exibir(&a().perfil) }, tf("corpoB"), rf(pr.left + 32.0, pr.top, pr.right - 24.0, pr.bottom), tc);
    chevron(rf(pr.right - 22.0, pr.top, pr.right - 4.0, pr.bottom), cinza_c(), 2, 0.7);
    hit(pr, Acao::Perfil);
    y += linha_h + 10.0;
    let nome_abas = if !a().grupo.is_empty() { a().grupo.clone() } else if a().abas.len() == 1 { t("1 Tab") } else { format!("{} {}", a().abas.len(), t("Tabs")) };
    let secoes = [(Secao::Abas, nome_abas, "\u{E8A5}"), (Secao::Grupos, t("Tab Groups"), "\u{F168}"), (Secao::Favoritos, t("Bookmarks"), "\u{E8A4}"), (Secao::Leitura, t("Reading List"), "\u{E7BC}"), (Secao::Historico, t("History"), "\u{E81C}")];
    for (s, nome, g) in secoes {
        let rr_ = rf(x0, y, x1, y + linha_h);
        let ativa = a().secao == s && a().secao_aberta;
        if quente(&rr_) && !ativa {
            sel(rr_);
        }
        chevron(rf(rr_.left, rr_.top, rr_.left + 14.0, rr_.bottom), cinza_c(), if ativa { 2 } else { 1 }, 0.6);
        glifo(g, "i14", rf(rr_.left + 14.0, rr_.top, rr_.left + 36.0, rr_.bottom), azul());
        text(&nome, tf("lat"), rf(rr_.left + 42.0, rr_.top, rr_.right - 6.0, rr_.bottom), tc);
        hit(rr_, Acao::Secao(s));
        y += linha_h;
        if !ativa {
            continue;
        }
        // itens da seção
        let itens: Vec<(String, String, Acao, bool)> = match s {
            Secao::Abas => a().abas.iter().enumerate().map(|(i, tb)| (if tb.inicio { t("Start Page") } else if tb.titulo.is_empty() { dados::dominio(&tb.url) } else { tb.titulo.clone() }, tb.url.clone(), Acao::Aba(i), i == a().atual)).collect(),
            Secao::Favoritos => {
                let mut v: Vec<(String, String, Acao, bool)> = a().favoritos.iter().enumerate().filter(|(_, f)| f.pasta.is_empty()).map(|(i, f)| (f.titulo.clone(), f.url.clone(), Acao::Link(0, i), false)).collect();
                for (k, pn) in dados::pastas(&a().favoritos).into_iter().enumerate() {
                    v.push((pn, String::new(), Acao::Pasta(k), false));
                }
                v
            }
            Secao::Grupos => {
                let mut v: Vec<(String, String, Acao, bool)> = vec![(t("No Group"), String::new(), Acao::Grupo(usize::MAX), a().grupo.is_empty())];
                for (k, (g, _)) in dados::grupos().into_iter().enumerate() {
                    let sel = g == a().grupo;
                    v.push((g, String::new(), Acao::Grupo(k), sel));
                }
                v
            }
            Secao::Leitura => a().leitura.iter().enumerate().map(|(i, f)| (if f.titulo.is_empty() { dados::dominio(&f.url) } else { f.titulo.clone() }, f.url.clone(), Acao::Link(2, i), false)).collect(),
            Secao::Historico => a().historico.iter().take(40).enumerate().map(|(i, f)| (if f.titulo.is_empty() { dados::dominio(&f.url) } else { f.titulo.clone() }, f.url.clone(), Acao::Link(3, i), false)).collect(),
        };
        if itens.is_empty() {
            text(&t("No Items"), tf("lat"), rf(x0 + 42.0, y, x1, y + linha_h), cinza_c());
            y += linha_h;
        }
        for (titulo, url, ac, sel_) in itens {
            if y > r.bottom - linha_h {
                break;
            }
            let ir = rf(x0, y, x1, y + linha_h);
            if sel_ {
                fill(ir, if e { col(1.0, 1.0, 1.0, 0.14) } else { col(0.0, 0.0, 0.0, 0.1) }, rad_sel);
            } else if quente(&ir) {
                sel(ir);
            }
            let ic = rf(ir.left + 24.0, ir.top + 6.0, ir.left + 40.0, ir.top + 22.0);
            let id = if let Acao::Aba(i) = ac { a().abas.get(i).map(|t| t.id) } else { None };
            if let Acao::Grupo(_) = ac {
                if sel_ {
                    *RET_GRUPO.get() = ir;
                }
            }
            if matches!(ac, Acao::Pasta(_)) {
                if !simbolo_wacos("folder", ic, azul()) {
                    if !desenha_icone_wacos("folder default", ic, 1.0) {
                        glifo("\u{E8B7}", "i14", ic, azul());
                    }
                }
            } else if matches!(ac, Acao::Grupo(_)) {
                glifo("\u{F168}", "i12", ic, cinza_c());
            } else if let Some(b) = icone_do_site(&url, id) {
                desenha_bmp(&b, ic, 1.0);
            } else if !globe_wacos(ic, cinza_c()) {
                glifo("\u{E774}", "i12", ic, cinza_c());
            }
            text(&titulo, tf("lat"), rf(ir.left + 46.0, ir.top, ir.right - 6.0, ir.bottom), tc);
            hit(ir, ac);
            y += linha_h;
        }
        y += 4.0;
    }
}

// ------------------------------------------------------------------ Página Inicial
/// o bloco de uma pasta de favoritos: os ícones dos 4 primeiros sites num quadro
fn tile_pasta(r: RectF, nome: &str, ac: Acao) {
    let e = crate::escuro();
    let rad = if a().tema == Tema::Golden { 15.0 } else { 14.0 };
    let hot = quente(&rf(r.left, r.top, r.right, r.bottom + 30.0));
    sombra(r, rad, if hot { 1.6 } else { 0.8 });
    fill(r, if e { rgb(58, 58, 60, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
    let urls: Vec<String> = a().favoritos.iter().filter(|f| f.pasta == nome).take(4).map(|f| f.url.clone()).collect();
    for (k, u) in urls.iter().enumerate() {
        let (cx, cy) = ((k % 2) as f32, (k / 2) as f32);
        let q = rf(r.left + 10.0 + cx * 24.0, r.top + 10.0 + cy * 24.0, r.left + 30.0 + cx * 24.0, r.top + 30.0 + cy * 24.0);
        match logo_do_site(u, None) {
            Some(b) => desenha_bmp(&b, q, 1.0),
            None => fill(q, col(0.5, 0.5, 0.5, 0.3), 5.0),
        }
    }
    if hot {
        fill(r, col(0.0, 0.0, 0.0, 0.05), rad);
    }
    text(nome, tf("rotulo"), rf(r.left - 12.0, r.bottom + 6.0, r.right + 12.0, r.bottom + 26.0), texto_c());
    hit(rf(r.left, r.top, r.right, r.bottom + 26.0), ac);
}
fn tile(r: RectF, titulo: &str, url: &str, ac: Acao) {
    let e = crate::escuro();
    let rad = if a().tema == Tema::Golden { 15.0 } else { 14.0 };
    let hot = quente(&rf(r.left, r.top, r.right, r.bottom + 30.0));
    sombra(r, rad, if hot { 1.6 } else { 0.8 });
    if let Some(b) = logo_do_site(url, None) {
        fill(r, if e { rgb(58, 58, 60, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
        let p = centro(&r);
        desenha_bmp(&b, rf(p.x - 16.0, p.y - 16.0, p.x + 16.0, p.y + 16.0), 1.0);
    } else {
        // monograma colorido, como o Safari faz para sites sem ícone grande
        let d = dados::dominio(url);
        let h = chave_dom(&d);
        const CORES: [(i32, i32, i32); 8] = [(255, 101, 0), (245, 166, 0), (98, 44, 213), (0, 122, 255), (52, 199, 89), (255, 45, 85), (88, 86, 214), (90, 200, 250)];
        let c = CORES[(h % 8) as usize];
        fill(r, rgb(c.0, c.1, c.2, 1.0), rad);
        let letra: String = titulo.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "•".into());
        text(&letra, tf("mono"), r, rgb(255, 255, 255, 1.0));
    }
    if hot {
        fill(r, col(0.0, 0.0, 0.0, 0.05), rad);
    }
    text(titulo, tf("rotulo"), rf(r.left - 12.0, r.bottom + 6.0, r.right + 12.0, r.bottom + 26.0), texto_c());
    hit(rf(r.left - 8.0, r.top, r.right + 8.0, r.bottom + 26.0), ac);
}

fn pagina_inicial(p: RectF) {
    let e = crate::escuro();
    fill(p, fundo_pagina(), 0.0);
    // Ajustes > Geral > "abrir com página vazia"
    if a().ajustes.abrir_aba == "vazia" && !app2d::modo_foto() {
        return;
    }
    push_clip(p);
    // a imagem de fundo escolhida (Personalizar > Imagem de Fundo), cobrindo a página, com um véu para os nomes
    let fundo = a().ajustes.fundo_inicial.clone();
    if !fundo.is_empty() && !a().privado {
        let png = FUNDO_INICIAL.get().get_or_insert_with(|| std::fs::read(&fundo).unwrap_or_default()).clone();
        if let Some(b) = (!png.is_empty()).then(|| bitmap((0x7FFF_FFF1, 3), &png)).flatten() {
            desenha_bmp_cobre(&b, p);
            fill(p, if e { col(0.0, 0.0, 0.0, 0.35) } else { col(1.0, 1.0, 1.0, 0.35) }, 0.0);
        }
    }
    let col_w = (p.right - p.left - 80.0).min(726.0);
    let x0 = (p.left + p.right) / 2.0 - col_w / 2.0;
    let mut y = p.top + 48.0 - a().rolagem;
    let y_ini = y;
    let tile_w = if a().tema == Tema::Golden { 68.0 } else { 64.0 };
    let passo = 93.0;
    let por_linha = (((col_w + passo - tile_w) / passo).floor() as usize).max(1);
    let secao = |y: &mut f32, nome: &str| {
        text(nome, tf("secao"), rf(x0, *y, x0 + col_w, *y + 30.0), texto_c());
        *y += 44.0;
    };
    // Favoritos
    let favs = a().favoritos.clone();
    if !favs.is_empty() && a().ajustes.inicial_favoritos {
        secao(&mut y, &t("Favorites"));
        // os soltos e as pastas (um bloco com a pasta; clicar abre a lista)
        let mut blocos: Vec<(String, String, Acao)> = favs.iter().enumerate().filter(|(_, f)| f.pasta.is_empty()).map(|(i, f)| (f.titulo.clone(), f.url.clone(), Acao::Link(0, i))).collect();
        for (k, pn) in dados::pastas(&favs).into_iter().enumerate() {
            blocos.push((pn, String::new(), Acao::Pasta(k)));
        }
        for (n, (titulo, url, ac)) in blocos.iter().enumerate() {
            let (cx, ly) = ((n % por_linha) as f32, (n / por_linha) as f32);
            let r = rf(x0 + cx * passo, y + ly * 131.0, x0 + cx * passo + tile_w, y + ly * 131.0 + tile_w);
            if url.is_empty() {
                tile_pasta(r, titulo, *ac);
            } else {
                tile(r, titulo, url, *ac);
            }
        }
        y += ((blocos.len() + por_linha - 1) / por_linha) as f32 * 131.0 + 20.0;
    }
    // Visitados com Frequência
    if a().ajustes.inicial_frequentes && !a().privado {
        if a().historico.is_empty() {
            a().historico = dados::historico();
        }
        let fr = dados::frequentes(&a().historico, por_linha);
        let fr: Vec<dados::Link> = fr.into_iter().filter(|l| !favs.iter().any(|f| dados::dominio(&f.url) == dados::dominio(&l.url))).collect();
        if !fr.is_empty() {
            secao(&mut y, &t("Frequently Visited"));
            for (i, f) in fr.iter().enumerate() {
                let r = rf(x0 + i as f32 * passo, y, x0 + i as f32 * passo + tile_w, y + tile_w);
                let nome = if f.titulo.is_empty() { dados::dominio(&f.url) } else { f.titulo.clone() };
                tile(r, &nome, &f.url, Acao::Link(1, i));
            }
            y += 131.0 + 20.0;
        }
    }
    // Relatório de Privacidade
    if a().ajustes.inicial_privacidade {
        secao(&mut y, &t("Privacy Report"));
        let (total, por, sites) = dados::privacidade();
        let c = rf(x0, y, x0 + col_w, y + 92.0);
        fill(c, if e { rgb(44, 44, 46, 1.0) } else { rgb(250, 250, 250, 1.0) }, if liquid() { 22.0 } else { 14.0 });
        let esc = rf(c.left + 20.0, c.top + 18.0, c.left + 76.0, c.bottom - 18.0);
        // o escudo com o número
        glifo("\u{EA18}", "i32", esc, rgb(110, 110, 115, 1.0));
        text(&total.to_string(), tf("titulo"), rf(esc.right + 6.0, c.top + 16.0, esc.right + 100.0, c.top + 48.0), texto_c());
        let frase = if total == 0 {
            t("Safari has not prevented any trackers from profiling you in the last 30 days.")
        } else {
            format!("{} {} {}", t("In the last 30 days, Safari has prevented"), total, t("trackers from profiling you."))
        };
        text_opt(&frase, tf("wrap"), rf(esc.right + 6.0, c.top + 48.0, c.left + col_w * 0.62, c.bottom - 6.0), cinza_c(), D2D1_DRAW_TEXT_OPTIONS_CLIP);
        let lado = rf(c.left + col_w * 0.64, c.top + 16.0, c.right - 20.0, c.bottom - 14.0);
        text(&format!("{} {}", sites, t("websites contacted trackers")), tf("corpo"), rf(lado.left, lado.top, lado.right, lado.top + 20.0), texto_c());
        if let Some((nome, n)) = por.first() {
            text(&format!("{} {} ({})", t("Most contacted:"), nome, n), tf("peq"), rf(lado.left, lado.top + 24.0, lado.right, lado.top + 42.0), cinza_c());
        }
        y += 92.0 + 34.0;
    }
    // Lista de Leitura
    if a().ajustes.inicial_leitura && !a().leitura.is_empty() {
        secao(&mut y, &t("Reading List"));
        let n = a().leitura.len().min(6);
        let cw = (col_w - 24.0) / 3.0;
        for i in 0..n {
            let l = a().leitura[i].clone();
            let (cx, ly) = ((i % 3) as f32, (i / 3) as f32);
            let r = rf(x0 + cx * (cw + 12.0), y + ly * 84.0, x0 + cx * (cw + 12.0) + cw, y + ly * 84.0 + 72.0);
            fill(r, if e { rgb(44, 44, 46, 1.0) } else { rgb(250, 250, 250, 1.0) }, 12.0);
            if quente(&r) {
                fill(r, col(0.0, 0.0, 0.0, 0.04), 12.0);
            }
            let ic = rf(r.left + 14.0, r.top + 18.0, r.left + 50.0, r.top + 54.0);
            fill(ic, if e { rgb(70, 70, 72, 1.0) } else { rgb(236, 236, 238, 1.0) }, 8.0);
            if let Some(b) = logo_do_site(&l.url, None) {
                desenha_bmp(&b, inflate(ic, -9.0), 1.0);
            } else {
                glifo("\u{E7BC}", "i16", ic, cinza_c());
            }
            if !l.lido {
                fill(rf(r.left + 5.0, r.top + 33.0, r.left + 11.0, r.top + 39.0), azul(), 3.0);
            }
            text(&if l.titulo.is_empty() { dados::dominio(&l.url) } else { l.titulo.clone() }, tf(if l.lido { "corpo" } else { "corpoB" }), rf(ic.right + 12.0, r.top + 16.0, r.right - 12.0, r.top + 36.0), texto_c());
            text(&dados::dominio(&l.url), tf("peq"), rf(ic.right + 12.0, r.top + 38.0, r.right - 12.0, r.top + 56.0), cinza_c());
            hit(r, Acao::Link(2, i));
        }
        y += ((n + 2) / 3) as f32 * 84.0 + 20.0;
    }
    // Abas Fechadas Recentemente
    if a().ajustes.inicial_fechadas && !a().privado && !a().fechadas.is_empty() {
        secao(&mut y, &t("Recently Closed Tabs"));
        let n = a().fechadas.len().min(por_linha);
        let lista: Vec<(String, String)> = a().fechadas.iter().rev().zip(a().fechadas_titulos.iter().rev()).take(n).map(|(u, t)| (t.clone(), u.clone())).collect();
        for (i, (titulo, url)) in lista.iter().enumerate() {
            let r = rf(x0 + i as f32 * passo, y, x0 + i as f32 * passo + tile_w, y + tile_w);
            tile(r, titulo, url, Acao::Link(5, i));
        }
        y += 131.0 + 20.0;
    }
    if a().privado {
        let c = rf(x0, y, x0 + col_w, y + 78.0);
        fill(c, if e { rgb(44, 44, 46, 1.0) } else { rgb(250, 250, 250, 1.0) }, 14.0);
        text(&t("Private Browsing"), tf("corpoB"), rf(c.left + 20.0, c.top + 14.0, c.right - 20.0, c.top + 34.0), texto_c());
        text_opt(&t("Safari won't remember the pages you visit, your search history or your AutoFill information after you close this window."), tf("wrap"), rf(c.left + 20.0, c.top + 36.0, c.right - 20.0, c.bottom - 8.0), cinza_c(), D2D1_DRAW_TEXT_OPTIONS_CLIP);
        y += 92.0;
        text(&t("Extensions are off in Private Browsing."), tf("peq"), rf(x0 + 4.0, y, x0 + col_w, y + 18.0), cinza_c());
        y += 26.0;
    }
    a().rolagem_total = (y - y_ini + 80.0 - (p.bottom - p.top - 48.0)).max(0.0);
    pop_clip();
    // o botão de personalizar no canto de baixo
    let b = match a().tema {
        Tema::Golden => rf(p.right - 18.0 - 51.0, p.bottom - 16.0 - 26.0, p.right - 18.0, p.bottom - 16.0),
        _ => rf(p.right - 16.0 - 30.0, p.bottom - 16.0 - 30.0, p.right - 16.0, p.bottom - 16.0),
    };
    let rad = (b.bottom - b.top) / 2.0;
    match a().tema {
        Tema::Golden => {
            fill(b, if quente(&b) { rgb(140, 140, 142, 1.0) } else { rgb(158, 158, 160, 1.0) }, rad);
            text(&t("Edit"), tf("corpoC"), b, rgb(255, 255, 255, 1.0));
        }
        Tema::Tahoe => {
            capsula(b, fundo_pagina());
            glifo("\u{E9E9}", "i14", b, texto_c());
        }
        Tema::Sequoia => {
            fill(b, if e { rgb(70, 70, 72, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
            stroke_rect(b, col(0.0, 0.0, 0.0, 0.12), rad, 0.5);
            glifo("\u{E9E9}", "i14", b, texto_c());
        }
    }
    hit(b, Acao::Personalizar);
}

// ------------------------------------------------------------------ Visão Geral das Abas
fn visao_abas(p: RectF) {
    let e = crate::escuro();
    fill(p, fundo_pagina(), 0.0);
    // "Buscar nas Abas" no canto
    let bf = rf(p.right - 8.0 - 171.0, p.top + 7.0, p.right - 8.0, p.top + 7.0 + 23.0);
    fill(bf, if e { col(1.0, 1.0, 1.0, 0.08) } else { col(1.0, 1.0, 1.0, 0.9) }, 11.5);
    stroke_rect(bf, col(0.0, 0.0, 0.0, 0.12), 11.5, 0.5);
    icone_lupa(rf(bf.left + 4.0, bf.top, bf.left + 24.0, bf.bottom), cinza_c());
    text(&if a().filtro.is_empty() { t("Search Tabs") } else { a().filtro.clone() }, tf("corpo"), rf(bf.left + 26.0, bf.top, bf.right - 8.0, bf.bottom), cinza_c());
    let (cw, ch, gap, cab) = (238.0, 170.0, 19.0, 26.0);
    let area = rf(p.left + 48.0, p.top + 60.0, p.right - 48.0, p.bottom);
    let cols = (((area.right - area.left + gap) / (cw + gap)).floor() as usize).max(1);
    let total_w = cols as f32 * (cw + gap) - gap;
    let x0 = (area.left + area.right) / 2.0 - total_w / 2.0;
    push_clip(rf(p.left, p.top + 40.0, p.right, p.bottom));
    let n = a().abas.len();
    let y0 = area.top - a().rolagem;
    for i in 0..=n {
        let (cx, ly) = ((i % cols) as f32, (i / cols) as f32);
        let r = rf(x0 + cx * (cw + gap), y0 + ly * (ch + gap + 6.0), x0 + cx * (cw + gap) + cw, y0 + ly * (ch + gap + 6.0) + ch);
        if i == n {
            // cartão de nova aba
            fill(r, if e { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.07) }, 12.0);
            let pc_ = centro(&r);
            linha(pc_.x - 14.0, pc_.y, pc_.x + 14.0, pc_.y, cinza_c(), 2.0);
            linha(pc_.x, pc_.y - 14.0, pc_.x, pc_.y + 14.0, cinza_c(), 2.0);
            hit(r, Acao::NovaAba);
            break;
        }
        let tb = &a().abas[i];
        let (id, url, inicio, mini) = (tb.id, tb.url.clone(), tb.inicio, tb.miniatura.clone());
        let titulo = if inicio { t("Start Page") } else if tb.titulo.is_empty() { dados::dominio(&tb.url) } else { tb.titulo.clone() };
        sombra(r, 12.0, if i == a().atual { 3.0 } else { 1.5 });
        fill(r, if e { rgb(50, 50, 52, 1.0) } else { rgb(255, 255, 255, 1.0) }, 12.0);
        let corpo = rf(r.left, r.top + cab, r.right, r.bottom);
        unsafe {
            if let Ok(g) = d2d().CreateRoundedRectangleGeometry(&rr(r, 12.0, 12.0)) {
                let lp = D2D1_LAYER_PARAMETERS { contentBounds: corpo, geometricMask: std::mem::ManuallyDrop::new(Some(g.cast().unwrap())), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: comum::windows::Foundation::Numerics::Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
                rt().PushLayer(&lp, None);
                if let Some(b) = mini.and_then(|png| bitmap((id, 1), &png)) {
                    desenha_bmp_cobre(&b, corpo);
                } else if inicio {
                    fill(corpo, fundo_pagina(), 0.0);
                    glifo("\u{E80F}", "i32", corpo, cinza_c());
                } else {
                    fill(corpo, if e { rgb(40, 40, 42, 1.0) } else { rgb(246, 246, 246, 1.0) }, 0.0);
                }
                rt().PopLayer();
            }
        }
        if i == a().atual {
            stroke_rect(inflate(r, 2.5), azul(), 14.5, 3.0);
        }
        let cabr = rf(r.left, r.top, r.right, r.top + cab);
        let ic = rf((r.left + r.right) / 2.0 - text_w(tf("aba"), &titulo).min(cw - 70.0) / 2.0 - 22.0, cabr.top + 5.0, 0.0, cabr.bottom - 5.0);
        let ic = rf(ic.left, ic.top, ic.left + 16.0, ic.bottom);
        if let Some(b) = icone_do_site(&url, Some(id)) {
            desenha_bmp(&b, ic, 1.0);
        }
        text(&titulo, tf("aba"), rf(r.left + 30.0, cabr.top, r.right - 30.0, cabr.bottom), texto_c());
        let x = rf(r.left + 6.0, cabr.top + 4.0, r.left + 24.0, cabr.bottom - 4.0);
        glifo("\u{E711}", "i11", x, cinza_c());
        hit(r, Acao::Aba(i));
        hit(x, Acao::FecharAba(i));
    }
    let linhas = (n + 1).div_ceil(cols) as f32;
    a().rolagem_total = (linhas * (ch + gap + 6.0) + 80.0 - (p.bottom - area.top)).max(0.0);
    pop_clip();
}

// ------------------------------------------------------------------ Ajustes do Safari
/// uma linha de caixa dos Ajustes: rótulo, texto menor, ícone e controles da direita para a esquerda
/// (valor "0"/"1" = interruptor; "!texto" = botão simples; outro texto = botão de menu)
struct Linha {
    rot: String,
    sub: String,
    #[allow(dead_code)]
    icone: Option<(u32, Vec<u8>)>,
    ctls: Vec<(String, u16)>,
    /// pop-up de pasta: desenha o ícone da pasta do pacote do WacOS antes do nome (ex.: local de downloads)
    pasta: bool,
    /// a pasta é a "Downloads" do usuário (usa folder downloads.png; senão folder default.png)
    pasta_dl: bool,
}
fn ln(rot: String, valor: String, id: u16) -> Linha {
    Linha { rot, sub: String::new(), icone: None, ctls: if valor.is_empty() { Vec::new() } else { vec![(valor, id)] }, pasta: false, pasta_dl: false }
}
fn ln_pasta(rot: String, valor: String, id: u16, downloads: bool) -> Linha {
    Linha { pasta: true, pasta_dl: downloads, ..ln(rot, valor, id) }
}

/// (SF Symbols sem preenchimento, como na barra de ícones dos Ajustes do Safari do Mac)
const PAINEIS: [(&str, &str, &str, u8); 12] = [
    ("gearshape", "\u{E713}", "General", 0),
    ("square.on.square", "\u{E8A9}", "Tabs", 1),
    ("rectangle.and.pencil.and.ellipsis", "\u{E70F}", "AutoFill", 8),
    ("key", "\u{E8D7}", "Passwords", 9),
    ("magnifyingglass", "\u{E721}", "Search", 2),
    ("lock", "\u{EA18}", "Security", 10),
    ("hand.raised", "\u{E72E}", "Privacy", 3),
    ("globe", "\u{E774}", "Websites", 11),
    ("person", "\u{E77B}", "Profiles", 4),
    ("puzzlepiece.extension", "\u{EA86}", "Extensions", 5),
    // no Safari do Mac a sincronização fica nos Ajustes do Sistema (iCloud); aqui o Safari é Chromium/WebView2,
    // então este painel é a sincronização com o Chrome
    ("arrow.trianglehead.2.clockwise.rotate.90", "\u{E895}", "Sync", 6),
    ("gearshape.2", "\u{E90F}", "Advanced", 7),
];
/// Título da janela/painel de Ajustes: nome do item selecionado (como no Safari do Mac)
pub fn titulo_ajustes(painel: u8) -> String {
    let nome = PAINEIS.iter().find(|p| p.3 == painel).map(|p| p.2).unwrap_or("General");
    t(nome)
}

/// Cores da janela de Ajustes: seguem o tema e a aparencia do WacOS (claro/escuro, Sequoia/Tahoe/Golden,
/// tinta do papel de parede no Tahoe e cor de destaque de Ajustes > Aparencia).
fn aj_fundo() -> Cor {
    // mesma cor de fundo da janela normal (antes o Tahoe levava um toque de tinted(), diferente da página)
    fundo_pagina()
}
fn aj_barra() -> Cor {
    // mesma cor da barra da janela normal do Safari (antes era uma mistura de 35%, mais clara/escura)
    cor_barra()
}
fn aj_texto() -> Cor {
    texto_c()
}
fn aj_cinza() -> Cor {
    cinza_c()
}
/// Sem foco, só o título da janela escurece; o conteúdo mantém o texto normal e perde apenas a cor de destaque.
fn aj_texto_titulo() -> Cor {
    let c = texto_c();
    if a().ativo { c } else { mistura(c, aj_fundo(), 0.42) }
}
fn aj_azul() -> Cor {
    // lê a cor de destaque do ajustes.txt na hora (sem o cache de 2 s): mudar em Ajustes > Aparência
    // repinta a janela de Ajustes do Safari imediatamente
    let d = comum::ajustes::setting("destaque", "multicor");
    const CORES: [(&str, u32); 8] = [("roxo", 0x953D96), ("rosa", 0xF74F9E), ("vermelho", 0xE0383E), ("laranja", 0xF7821B), ("amarelo", 0xFCB827), ("verde", 0x62BA46), ("grafite", 0x8C8C8C), ("lavanda", 0x98A8D9)];
    if let Some((_, c)) = CORES.iter().find(|(n, _)| *n == d) {
        col(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0)
    } else {
        azul()
    }
}
/// Textos novos da aba Abas: japonês (como no Safari do Mac) ou inglês nos demais idiomas.
fn aj_ja() -> bool {
    comum::idioma::current() == comum::idioma::JA
}
fn aj_txt(en: &str, jp: &str) -> String {
    if aj_ja() { jp.to_string() } else { en.to_string() }
}
/// nome do perfil para exibir na interface: o perfil padrao interno "Personal" aparece como "個人用" em japones
fn perfil_exibir(nome: &str) -> String {
    if nome == "Personal" { aj_txt("Personal", "個人用") } else { nome.to_string() }
}
fn perfil_exibir_lista(nome: &str) -> String {
    if nome == "Personal" { aj_txt("Personal (Default)", "個人用（デフォルト）") } else { nome.to_string() }
}
/// Fonte do rótulo da coluna da esquerda: diminui um pouco quando a frase não cabe na coluna (sem reticências).
fn aj_fonte_rotulo(rot: &str, col_esq: f32) -> &'static IDWriteTextFormat {
    let w = text_w(tf("ajCorpoR"), rot);
    if w <= col_esq - 4.0 {
        tf("ajCorpoR")
    } else if w * 12.0 / 13.0 <= col_esq - 4.0 {
        tf("ajCorpoMR")
    } else if w * 11.0 / 13.0 <= col_esq - 4.0 {
        tf("ajCorpoNR")
    } else {
        tf("ajMiniR")
    }
}
/// Fonte de um texto de caixa (à esquerda): diminui um pouco quando não cabe na largura disponível.
fn aj_fonte_texto(rot: &str, largura: f32) -> &'static IDWriteTextFormat {
    let w = text_w(tf("ajCorpo"), rot);
    if w <= largura {
        tf("ajCorpo")
    } else if w * 12.0 / 13.0 <= largura {
        tf("ajCorpoML")
    } else if w * 11.0 / 13.0 <= largura {
        tf("ajCorpoNL")
    } else {
        tf("ajMiniL")
    }
}

// ------------------------------------------------------------------ dicas (tooltips) dos Ajustes
static DICA_CAND: Global<Option<(String, RectF)>> = Global::new(None);
static DICA_ESTADO: Global<Option<(String, RectF, u32, bool)>> = Global::new(None);

/// Registra um texto de dica para a área `r` enquanto o ponteiro estiver nela.
fn dica(r: RectF, texto: &str) {
    let (mx, my) = a().mouse;
    if mx >= 0.0 && in_rect(&r, mx, my) {
        *DICA_CAND.get() = Some((texto.to_string(), r));
    }
}
/// Fecha a lista de dicas do quadro: a mesma área sob o ponteiro por 900 ms vira dica visível.
fn dica_fim() -> bool {
    let cand = (*DICA_CAND.get()).clone();
    let agora = unsafe { comum::windows::Win32::System::SystemInformation::GetTickCount() };
    let estado = DICA_ESTADO.get();
    if app2d::modo_foto() {
        *estado = cand.as_ref().map(|(t, r)| (t.clone(), *r, agora, true));
        return cand.is_some();
    }
    match cand {
        Some((txt, area)) => {
            let mesmo = matches!(estado.as_ref(), Some((t, _, _, _)) if *t == txt);
            if !mesmo {
                *estado = Some((txt, area, agora, false));
                unsafe {
                    let _ = comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 11, 900, None);
                }
            }
            match estado.as_mut() {
                Some((_, _, inicio, mostrando)) => {
                    if !*mostrando && agora.wrapping_sub(*inicio) >= 900 {
                        *mostrando = true;
                    }
                    *mostrando
                }
                None => false,
            }
        }
        None => {
            *estado = None;
            false
        }
    }
}
/// Desenha a dica ao lado direito da área (ou à esquerda, se não couber), com quebra em até 320 px de texto.
fn desenhar_dica() {
    let estado = DICA_ESTADO.get();
    let Some((txt, area, _, true)) = estado.as_ref() else { return };
    let (txt, area) = (txt.clone(), *area);
    let e = crate::escuro();
    let f = tf("ajDica");
    let tw = text_w(f, &txt);
    // a dica do layout compacto quebra depois de "スマ" como no Safari do Mac
    let inner = if txt.starts_with("ツールバーにタブを表示します。選択中のタブがスマ") {
        (text_w(f, "ツールバーにタブを表示します。選択中のタブがスマ") + 2.0).min(300.0)
    } else {
        tw.min(230.0).max(36.0)
    };
    let w = inner + 16.0;
    let linhas = (tw / inner).ceil().max(1.0);
    let h = linhas * 14.0 + 8.0;
    let sz = size();
    let mut x = area.right + 5.0;
    if x + w > sz.width - 6.0 {
        // empurra para a esquerda, mas ainda à direita da área (como no Safari do Mac)
        let encaixa = sz.width - 6.0 - w;
        if encaixa >= area.left + 12.0 {
            x = encaixa;
        } else {
            let esq = area.left - w - 5.0;
            x = if esq >= 6.0 { esq } else { (area.left + area.right) / 2.0 - w / 2.0 };
        }
    }
    let x = x.min(sz.width - w - 6.0).max(6.0);
    let y = (area.top + 16.0).min(sz.height - h - 6.0).max(6.0);
    let r = rf(x, y, x + w, y + h);
    let rad = 5.0;
    fill(rf(r.left, r.top + 1.0, r.right, r.bottom + 1.4), if e { col(0.0, 0.0, 0.0, 0.35) } else { col(0.0, 0.0, 0.0, 0.18) }, rad);
    fill(r, if e { rgb(58, 58, 62, 1.0) } else { rgb(236, 236, 238, 1.0) }, rad);
    stroke_rect(rf(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), if e { col(1.0, 1.0, 1.0, 0.14) } else { col(0.0, 0.0, 0.0, 0.14) }, rad - 0.5, 0.5);
    text(&txt, f, rf(r.left + 8.0, r.top + 4.0, r.right - 8.0, r.bottom - 4.0), if e { rgb(240, 240, 242, 1.0) } else { rgb(38, 38, 40, 1.0) });
}
/// Caixa de desenho de cada símbolo SF na barra de ícones, medida na captura do Safari (janela de 1040):
/// símbolos largos (AutoFill, Extensões, Sincronizar, Avançado) são mais largos que 28 px, a chave é mais alta
/// e o cadeado é menor; o centro de todos fica na mesma linha.
fn icone_painel(sym: &str) -> (f32, f32) {
    // tamanhos do Safari de 4K (774 px de largura): ~0,69 dos valores medidos na captura de 1128 px.
    // Geral (gearshape), Busca (magnifyingglass), Sites (globe) e Avançado (gearshape.2) ficam como estão;
    // os demais ícones um pouco maiores que antes, como pedido pelo usuário.
    match sym {
        "square.on.square" => (22.0, 22.0),
        "rectangle.and.pencil.and.ellipsis" => (27.0, 22.5),
        "key" => (25.0, 25.0),
        "magnifyingglass" => (19.0, 19.0),
        "lock" => (21.5, 21.5),
        "hand.raised" => (22.0, 22.0),
        "puzzlepiece.extension" => (25.5, 23.0),
        "arrow.trianglehead.2.clockwise.rotate.90" => (26.0, 22.5),
        "gearshape.2" => (25.0, 20.0),
        _ => (20.0, 20.0),
    }
}

// ------------------------------------------------------------------ Websites: dados reais por categoria
/// icones reais do Safari (PerSitePreferences_* @2x, 64 px, extraidos de safari-icons.html; iguais em
/// Ventura/Sequoia/Tahoe/Golden Gate), desenhados a 28 px como na captura do Safari 26.
const WEB_ICONES: [&[u8]; 12] = [
    include_bytes!("../assets/websites/reader.png"),
    include_bytes!("../assets/websites/content_blockers.png"),
    include_bytes!("../assets/websites/auto_play.png"),
    include_bytes!("../assets/websites/page_zoom.png"),
    include_bytes!("../assets/websites/camera.png"),
    include_bytes!("../assets/websites/microphone.png"),
    include_bytes!("../assets/websites/screen_sharing.png"),
    include_bytes!("../assets/websites/location.png"),
    include_bytes!("../assets/websites/downloads.png"),
    include_bytes!("../assets/websites/notifications.png"),
    include_bytes!("../assets/websites/popup_windows.png"),
    include_bytes!("../assets/websites/lockdown.png"),
];
const WEB_CATS_TOTAL: usize = 13;
const WEB_CAT_LOCKDOWN: usize = 11;
/// hosts abertos agora nas janelas do navegador deste perfil (arquivos abertos/<perfil>_<pid>.txt
/// gravados a cada segundo pela janela do navegador; a primeira linha e "#<epoch>")
fn web_sites_abertos() -> Vec<String> {
    let dir = dados::pasta().join("abertos");
    let prefix = format!("{}_", dados::nome_seguro(&dados::perfil_atual()));
    let agora = dados::agora();
    let mut v: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let nome = e.file_name().to_string_lossy().into_owned();
            if !nome.starts_with(&prefix) || !nome.ends_with(".txt") {
                continue;
            }
            let Ok(s) = std::fs::read_to_string(e.path()) else { continue };
            let mut linhas = s.lines();
            let primeira = linhas.next().unwrap_or("");
            let (fresco, inicio_carimbo) = match primeira.strip_prefix('#').and_then(|x| x.trim().parse::<i64>().ok()) {
                Some(ts) => (agora - ts <= 5, true),
                None => (true, false),
            };
            if !fresco {
                continue;
            }
            let mut add = |d: &str| {
                let d = d.trim();
                if !d.is_empty() && !v.iter().any(|x| x == d) {
                    v.push(d.to_string());
                }
            };
            if !inicio_carimbo {
                add(primeira);
            }
            for l in linhas {
                add(l);
            }
        }
    }
    v.sort_by_key(|x| x.to_lowercase());
    v
}
/// quantas categorias aparecem: "Open Links With Profile" so existe com mais de um perfil
fn web_cats_visiveis() -> usize {
    if dados::perfis().len() > 1 { WEB_CATS_TOTAL } else { WEB_CATS_TOTAL - 1 }
}
/// tipo de permissao do WebView2 ligado a cada categoria do painel Websites
fn web_cat_tipo(cat: usize) -> &'static str {
    match cat {
        4 => "camera",
        5 => "microphone",
        6 => "screen",
        7 => "location",
        8 => "downloads",
        9 => "notifications",
        _ => "",
    }
}
fn web_zoom_label(z: f64) -> String {
    format!("{}%", (z * 100.0).round() as i32)
}
const ZOOM_NIVEIS: [f64; 12] = [0.5, 0.75, 0.85, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
fn web_autoplay_label(v: &str) -> String {
    match v {
        "all" => aj_txt("Allow All Auto-Play", "すべてのメディアを自動再生"),
        "none" => aj_txt("Never Auto-Play", "自動再生しない"),
        _ => aj_txt("Stop Media with Sound", "音声付きメディアは再生しない"),
    }
}
fn web_popup_label(v: &str) -> String {
    match v {
        "allow" => aj_txt("Allow", "許可"),
        "deny" => aj_txt("Don’t Open", "開かない"),
        _ => aj_txt("Block and Notify", "ブロックして通知"),
    }
}
fn web_perm_padrao_label(v: &str) -> String {
    match v {
        "allow" => aj_txt("Allow", "許可"),
        "deny" => aj_txt("Deny", "拒否"),
        _ => aj_txt("Ask", "確認"),
    }
}
/// largura do pop-up de uma linha da lista conforme o texto possivel
fn web_pop_w(cat: usize) -> f32 {
    match cat {
        2 => 206.0,
        10 => 140.0,
        12 => 150.0,
        _ => 82.0,
    }
}
fn web_pop_w_default(cat: usize) -> f32 {
    match cat {
        2 => 206.0,
        10 => 140.0,
        12 => 150.0,
        _ => 88.0,
    }
}
/// dominios com regra explicita (salva) na categoria (Lockdown Mode nao tem regras configuraveis aqui)
fn web_sites_cat(cat: usize) -> Vec<String> {
    match cat {
        0 => dados::leitor_sites(),
        1 => dados::bloqueadores_lista().into_iter().map(|(d, _)| d).collect(),
        2 => dados::autoplay_lista().into_iter().map(|(d, _)| d).collect(),
        3 => dados::zoom_sites().into_iter().map(|(d, _)| d).collect(),
        4..=9 => {
            let tp = web_cat_tipo(cat);
            let mut v: Vec<String> = dados::permissoes().into_iter().filter(|(_, k, _)| k == tp).map(|(d, _, _)| d).collect();
            for (d, k) in dados::permissoes_ask_lista() {
                if k == tp && !v.iter().any(|x| x == &d) {
                    v.push(d);
                }
            }
            v
        }
        10 => dados::popups_lista().into_iter().map(|(d, _)| d).collect(),
        11 => Vec::new(),
        12 => dados::rotas_lista().into_iter().map(|(d, _)| d).collect(),
        _ => Vec::new(),
    }
}
/// lista da direita: "Currently Open Websites" (todas abertas) e depois "Configured Websites" (regras salvas).
/// Um site aberto pode aparecer nos dois grupos, como no Safari. "Lockdown Mode" fica sempre vazio aqui.
fn web_linhas_cat(cat: usize) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = Vec::new();
    if cat == WEB_CAT_LOCKDOWN {
        return v;
    }
    for d in web_sites_abertos() {
        v.push((d, true));
    }
    for d in web_sites_cat(cat) {
        v.push((d, false));
    }
    v
}
fn web_site_configurado(cat: usize, dom: &str) -> bool {
    match cat {
        0 => dados::leitor_sites().iter().any(|x| x == dom),
        1 => dados::bloqueador_site(dom).is_some(),
        2 => dados::autoplay_site(dom).is_some(),
        3 => dados::zoom_sites().iter().any(|(d, _)| d == dom),
        4..=9 => dados::permissao_estado(dom, web_cat_tipo(cat)).is_some(),
        10 => dados::popup_site(dom).is_some(),
        12 => dados::rota_site(dom).is_some(),
        _ => false,
    }
}
/// texto do pop-up de um site: a regra explicita ou, se nao houver, o padrao efetivo
fn web_site_valor(cat: usize, dom: &str, aj: &dados::Ajustes) -> String {
    match cat {
        0 => {
            if dados::leitor_sites().iter().any(|x| x == dom) {
                aj_txt("On", "オン")
            } else {
                aj_txt("Off", "オフ")
            }
        }
        1 => {
            if dados::bloqueador_ativo(dom, aj.bloquear_rastreadores) {
                aj_txt("On", "オン")
            } else {
                aj_txt("Off", "オフ")
            }
        }
        2 => web_autoplay_label(&dados::autoplay_modo(dom, &aj.autoplay_padrao)),
        3 => {
            let z = dados::zoom_sites().into_iter().find(|(d, _)| d == dom).map(|(_, z)| z).unwrap_or(aj.zoom);
            web_zoom_label(z)
        }
        4..=9 => {
            let tp = web_cat_tipo(cat);
            let est = dados::permissao_estado(dom, tp).unwrap_or_else(|| dados::permissao_padrao(tp));
            web_perm_padrao_label(&est)
        }
        10 => web_popup_label(&dados::popup_modo(dom, &aj.bloquear_popups)),
        12 => match dados::rota_site(dom) {
            Some(p) => perfil_exibir(&p),
            None => aj_txt("Current Profile", "現在のプロファイル"),
        },
        _ => String::new(),
    }
}
fn web_default_label(cat: usize, aj: &dados::Ajustes) -> String {
    match cat {
        0 => aj_txt("Off", "オフ"),
        1 => {
            if aj.bloquear_rastreadores {
                aj_txt("On", "オン")
            } else {
                aj_txt("Off", "オフ")
            }
        }
        2 => web_autoplay_label(&aj.autoplay_padrao),
        3 => web_zoom_label(aj.zoom),
        4..=9 => web_perm_padrao_label(&dados::permissao_padrao(web_cat_tipo(cat))),
        10 => web_popup_label(&aj.bloquear_popups),
        12 => aj_txt("Current Profile", "現在のプロファイル"),
        _ => String::new(),
    }
}
/// categorias com pop-up de padrao ativo (Reader e Open Links With Profile ficam desabilitados;
/// Lockdown Mode nem tem pop-up de padrao)
fn web_cat_default_habilitado(cat: usize) -> bool {
    matches!(cat, 1..=10)
}
/// aplica o zoom a todas as abas abertas do dominio (se dom vazio, respeita as regras por site)
fn aplicar_zoom_dominio(dom: &str, z: f64) {
    let regras = dados::zoom_sites();
    for tb in a().abas.iter_mut() {
        let alvo = if dom.is_empty() {
            let d = dados::dominio(&tb.url);
            regras.iter().find(|(x, _)| *x == d).map(|(_, zz)| *zz).unwrap_or(z)
        } else if dados::dominio(&tb.url) == dom {
            z
        } else {
            continue;
        };
        tb.zoom = alvo;
        if let Some(c) = &tb.ctl {
            unsafe {
                let _ = c.SetZoomFactor(alvo);
            }
        }
    }
}
pub fn aplicar_zoom_padrao(z: f64) {
    aplicar_zoom_dominio("", z);
}

// ------------------------------------------------------------------ Extensoes: permissoes e estado
/// titulo e descricao, em linguagem do Safari, de uma permissao do manifest de extensao do Chrome
fn ext_perm_info(k: &str) -> (String, String) {
    if k.contains("://") || k == "<all_urls>" || k.starts_with("*.") {
        return (
            aj_txt("Website content", "Webページのコンテンツ"),
            aj_txt("This extension can read and change information on the websites you visit.", "この機能拡張は、アクセスしたWebページの情報の読み取りと変更を行えます。"),
        );
    }
    match k {
        "tabs" | "webNavigation" | "history" => (
            aj_txt("Browsing history", "閲覧履歴"),
            aj_txt("This extension can read and change your browsing history.", "この機能拡張は、閲覧履歴の読み取りと変更を行えます。"),
        ),
        "bookmarks" => (
            aj_txt("Bookmarks", "ブックマーク"),
            aj_txt("This extension can read and change your bookmarks.", "この機能拡張は、ブックマークの読み取りと変更を行えます。"),
        ),
        "cookies" => (
            aj_txt("Cookies", "Cookie"),
            aj_txt("This extension can read and change the cookies on websites you visit.", "この機能拡張は、アクセスしたWebサイトのCookieの読み取りと変更を行えます。"),
        ),
        "storage" | "unlimitedStorage" => (
            aj_txt("Data storage", "データの保存"),
            aj_txt("This extension can store data on this device.", "この機能拡張は、このデバイスにデータを保存できます。"),
        ),
        "downloads" => (
            aj_txt("Downloads", "ダウンロード"),
            aj_txt("This extension can manage your downloads.", "この機能拡張は、ダウンロードを管理できます。"),
        ),
        "notifications" => (
            aj_txt("Notifications", "通知"),
            aj_txt("This extension can show notifications.", "この機能拡張は、通知を表示できます。"),
        ),
        "clipboardRead" | "clipboardWrite" => (
            aj_txt("Clipboard", "クリップボード"),
            aj_txt("This extension can read and change the clipboard.", "この機能拡張は、クリップボードの読み取りと変更を行えます。"),
        ),
        "management" => (
            aj_txt("Extension management", "機能拡張の管理"),
            aj_txt("This extension can manage your extensions.", "この機能拡張は、他の機能拡張を管理できます。"),
        ),
        "activeTab" | "scripting" => (
            aj_txt("Website content", "Webページのコンテンツ"),
            aj_txt("This extension can read and change information on the websites you visit when you allow it.", "この機能拡張は、許可したときにアクセスしたWebページの情報の読み取りと変更を行えます。"),
        ),
        "webRequest" | "webRequestBlocking" | "declarativeNetRequest" => (
            aj_txt("Network requests", "ネットワークリクエスト"),
            aj_txt("This extension can observe and change network requests.", "この機能拡張は、ネットワークリクエストの監視と変更を行えます。"),
        ),
        "contextMenus" => (
            aj_txt("Context menu", "コンテキストメニュー"),
            aj_txt("This extension can add items to the context menu.", "この機能拡張は、コンテキストメニューに項目を追加できます。"),
        ),
        "alarms" => (
            aj_txt("Background activity", "バックグラウンドでの動作"),
            aj_txt("This extension can run tasks in the background.", "この機能拡張は、バックグラウンドでタスクを実行できます。"),
        ),
        _ => (k.to_string(), aj_txt("This extension requests access to this feature.", "この機能拡張は、この機能へのアクセスを要求しています。")),
    }
}
/// permissoes do manifest agrupadas por titulo (sem repetir "Website content" para cada padrao de URL)
fn ext_permissoes_agrupadas(pasta: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for k in crate::extensoes::permissoes(pasta) {
        let (titulo, desc) = ext_perm_info(&k);
        if !out.iter().any(|(t_, _)| *t_ == titulo) {
            out.push((titulo, desc));
        }
    }
    out
}

// ------------------------------------------------------------------ transicao ao trocar de painel
// Como no Safari do Ventura: o conteudo some, a altura da janela muda suavemente e o conteudo novo aparece.
pub struct TransAjustes {
    pub de: u8,
    pub para: u8,
    pub fase: u8, // 0 esconde o conteudo antigo, 1 muda a altura, 2 mostra o conteudo novo
    pub t0: u32,
    pub h_de: i32,
    pub h_para: i32,
}
static TRANS: Global<Option<TransAjustes>> = Global::new(None);
static PAINEL_DESENHO: Global<Option<u8>> = Global::new(None);
static SEL_SITE_CAT: Global<usize> = Global::new(0);
static SEL_SITE_ROW: Global<usize> = Global::new(0);
/// rolagem vertical da lista de categorias do painel Websites (px)
static WEB_CAT_SCROLL: Global<f32> = Global::new(0.0);
const WEB_CAT_ROW_H: f32 = 39.0;
/// roda do mouse sobre a lista de categorias do Websites: rola so a lista (nao o painel inteiro)
pub fn web_cat_wheel(x: f32, y: f32, linhas: f32) -> bool {
    if x >= 20.0 && x <= 262.0 && y >= 100.0 && y <= 470.0 {
        let maxs = ((web_cats_visiveis() as f32) * WEB_CAT_ROW_H - 341.0).max(0.0);
        *WEB_CAT_SCROLL.get() = (*WEB_CAT_SCROLL.get() - linhas * WEB_CAT_ROW_H).clamp(0.0, maxs);
        crate::invalidar();
        return true;
    }
    false
}
static SEL_EXT: Global<usize> = Global::new(0);
// Perfis (painel do Safari 26): perfil selecionado na lista, aba (geral/extensiones), estado da folha "criar perfil"
static SEL_PERFIL: Global<usize> = Global::new(0);
static SEL_PERFIL_INIT: Global<bool> = Global::new(false);
static PROF_TAB: Global<u8> = Global::new(0);
#[derive(Clone)]
pub struct SheetPerfil {
    pub nome: String,
    pub icone: usize,
    pub cor: usize,
    pub fav_modo: u8, // 0 = criar nova pasta de favoritos, 1 = usar pasta existente
    pub fav_pasta: String,
    pub erro: String,
}
static PROF_SHEET: Global<Option<SheetPerfil>> = Global::new(None);
/// simbolos e cores dos perfis (a mesma lista no painel e na folha de criar perfil).
/// Os 5 primeiros sao os atalhos visiveis (lanyardcard.fill, graduationcap.fill, bag.fill,
/// hammer.fill, building.2.fill); o botao "…" abre o seletor com todos, incluindo os antigos
/// (person.fill, note.text, ...) para nao quebrar perfis ja criados.
const PERFIS_ICONES: [(&str, &str); 17] = [
    ("lanyardcard.fill", "ID"),
    ("graduationcap.fill", "School"),
    ("bag.fill", "Work"),
    ("hammer.fill", "Builder"),
    ("building.2.fill", "Office"),
    ("person.fill", "Personal"),
    ("note.text", "School"),
    ("briefcase.fill", "Work"),
    ("pencil.tip.crop.circle", "Creative"),
    ("globe", "Web"),
    ("gamecontroller.fill", "Games"),
    ("moon.fill", "Night"),
    ("sun.max.fill", "Day"),
    ("music.note", "Music"),
    ("camera.fill", "Photos"),
    ("sparkles", "Favorites"),
    ("headphones", "Other"),
];
/// seletor de simbolos aberto pelo botao "…" (0 = fechado, 1 = folha criar perfil, 2 = editor do perfil)
static ICONE_PICKER: Global<u8> = Global::new(0);
/// retangulo do botao "…" que abriu o seletor (ancora do popover)
static ICONE_PICKER_ANCORA: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));
pub fn icone_picker_ativo() -> bool {
    *ICONE_PICKER.get() != 0
}
/// teste de foto: abre o seletor de símbolos (1 = folha criar perfil, 2 = editor do perfil)
pub fn icone_picker_forcar(alvo: u8) {
    *ICONE_PICKER.get() = alvo;
}
pub fn fechar_icone_picker() {
    if *ICONE_PICKER.get() != 0 {
        *ICONE_PICKER.get() = 0;
        crate::invalidar();
    }
}
const PERFIS_CORES: [u32; 10] = [0xA8D5A2, 0x9FC4E0, 0xE6B8D8, 0xC9B8E8, 0xF2C38A, 0xF2A6A6, 0xF4E39B, 0xB8C2CC, 0x4A90E2, 0x9BD4C8];
fn perfil_icone_indice(sym: &str) -> usize {
    PERFIS_ICONES.iter().position(|x| x.0 == sym).unwrap_or(0)
}
fn perfil_cor_indice(cor: u32) -> usize {
    PERFIS_CORES.iter().position(|x| *x == cor).unwrap_or(0)
}
/// abre a folha de criar perfil (botao "+", "Perfil... -> New Profile..." do menu)
/// teste de foto: escolhe a categoria e a linha do painel Websites sem clique
pub fn site_cat_forcar(cat: usize, row: Option<usize>) {
    let c = cat.min(WEB_CATS_TOTAL - 1);
    *SEL_SITE_CAT.get() = c;
    *SEL_SITE_ROW.get() = row.unwrap_or(usize::MAX);
    // rola a lista para o item escolhido ficar visivel (como se a pessoa tivesse rolado ate ele)
    *WEB_CAT_SCROLL.get() = (c as f32 * WEB_CAT_ROW_H - 117.0).max(0.0);
}
/// teste de foto: escolhe a extensao exibida no painel Extensoes
pub fn ext_sel_forcar(i: usize) {
    *SEL_EXT.get() = i;
}
pub fn abrir_sheet_perfil() {
    let nome = dados::nome_perfil_livre(&t("Profile"));
    *PROF_SHEET.get() = Some(SheetPerfil { nome, icone: 2, cor: 1, fav_modo: 0, fav_pasta: String::new(), erro: String::new() });
    *ICONE_PICKER.get() = 0;
    crate::invalidar();
}
const TRANS_FADE_OUT: u32 = 80;
const TRANS_ALTURA: u32 = 190;
const TRANS_FADE_IN: u32 = 130;

fn agora_ms() -> u32 {
    unsafe { comum::windows::Win32::System::SystemInformation::GetTickCount() }
}
fn altura_janela(h: HWND) -> i32 {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() { r.bottom - r.top } else { 0 }
    }
}
pub fn transicao_ativa() -> bool {
    TRANS.get().is_some()
}
/// true quando o conteudo novo ja esta desenhado (invisivel) e so falta medir a altura da janela
pub fn transicao_precisa_alvo() -> bool {
    matches!(TRANS.get().as_ref(), Some(t) if t.fase == 1 && t.h_para == 0)
}
/// troca o painel da janela de Ajustes com a transicao (some, muda a altura, aparece)
pub fn trocar_painel_ajustes(novo: u8) {
    // a folha de criar perfil pertence ao painel de Perfis: clicar noutra categoria (ou de novo em Perfis) fecha
    *PROF_SHEET.get() = None;
    *ICONE_PICKER.get() = 0;
    let anterior = a().painel;
    if !a().ajustes_janela || app2d::modo_foto() || a().hwnd.0.is_null() {
        a().painel = novo;
        return;
    }
    let agora = agora_ms();
    if let Some(t) = TRANS.get().as_mut() {
        if t.para == novo {
            a().painel = novo;
            return;
        }
        a().painel = novo;
        let de = t.de;
        if t.fase == 0 {
            // ainda aparece o conteudo antigo: so troca o destino e recomeca o esconder
            t.para = novo;
            t.t0 = agora;
        } else {
            // ja esta escondido/mudando de altura: vai direto para a nova altura
            *t = TransAjustes { de, para: novo, fase: 1, t0: agora, h_de: altura_janela(a().hwnd), h_para: 0 };
            *PAINEL_DESENHO.get() = Some(novo);
        }
        *DICA_ESTADO.get() = None;
        *DICA_CAND.get() = None;
        crate::invalidar();
        return;
    }
    if anterior == novo {
        return;
    }
    a().painel = novo;
    *TRANS.get() = Some(TransAjustes { de: anterior, para: novo, fase: 0, t0: agora, h_de: 0, h_para: 0 });
    *PAINEL_DESENHO.get() = Some(anterior);
    *DICA_ESTADO.get() = None;
    *DICA_CAND.get() = None;
    unsafe {
        let _ = comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 12, 16, None);
    }
    crate::invalidar();
}
/// o `ajustar_altura_ajustes` avisa a altura fisica desejada para o painel novo; a animacao comeca aqui
pub fn transicao_definir_alvo(h_para: i32) {
    if let Some(t) = TRANS.get().as_mut() {
        if t.fase == 1 && t.h_para == 0 {
            t.h_de = altura_janela(a().hwnd);
            t.h_para = h_para.max(60);
            t.t0 = agora_ms();
        }
    }
}
/// avanca a transicao (timer de 16 ms da janela). Devolve true enquanto continua.
pub fn transicao_avancar(hwnd: HWND) -> bool {
    let agora = agora_ms();
    let Some(t) = TRANS.get().as_mut() else { return false };
    let mut terminar = false;
    match t.fase {
        0 => {
            let p = (agora.wrapping_sub(t.t0) as f32 / TRANS_FADE_OUT as f32).clamp(0.0, 1.0);
            if p >= 1.0 {
                t.fase = 1;
                t.t0 = agora;
                t.h_para = 0;
                *PAINEL_DESENHO.get() = Some(t.para);
            }
        }
        1 => {
            if t.h_para != 0 {
                let p = (agora.wrapping_sub(t.t0) as f32 / TRANS_ALTURA as f32).clamp(0.0, 1.0);
                let q = p * p * (3.0 - 2.0 * p);
                let h = (t.h_de as f32 + (t.h_para - t.h_de) as f32 * q).round() as i32;
                unsafe {
                    let mut r = RECT::default();
                    if GetWindowRect(hwnd, &mut r).is_ok() {
                        let w = r.right - r.left;
                        let _ = SetWindowPos(hwnd, None, 0, 0, w, h.max(60), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                if p >= 1.0 {
                    t.fase = 2;
                    t.t0 = agora;
                }
            }
        }
        _ => {
            let p = (agora.wrapping_sub(t.t0) as f32 / TRANS_FADE_IN as f32).clamp(0.0, 1.0);
            if p >= 1.0 {
                terminar = true;
            }
        }
    }
    if terminar {
        *TRANS.get() = None;
        *PAINEL_DESENHO.get() = None;
        unsafe {
            let _ = comum::windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, 12);
        }
        crate::invalidar();
        return false;
    }
    crate::invalidar();
    true
}
/// opacidade (0..1) da camada da cor de fundo por cima do conteudo durante a transicao
pub fn transicao_veu() -> Option<f32> {
    let t = TRANS.get().as_ref()?;
    let agora = agora_ms();
    match t.fase {
        0 => Some((agora.wrapping_sub(t.t0) as f32 / TRANS_FADE_OUT as f32).clamp(0.0, 1.0)),
        1 => Some(1.0),
        _ => Some(1.0 - (agora.wrapping_sub(t.t0) as f32 / TRANS_FADE_IN as f32).clamp(0.0, 1.0)),
    }
}

fn ajustes(p: RectF) {
    let e = crate::escuro();
    let inativa = !a().ativo;
    let vidro = a().tema != Tema::Sequoia;
    let golden = a().tema == Tema::Golden;
    *DICA_CAND.get() = None;
    fill(p, aj_fundo(), 0.0);
    // as abas no alto (barra de ícones da janela de Ajustes do Safari).
    // Cada categoria tem largura própria conforme o texto (como nas capturas do Safari do usuário): a
    // pílula clara do item escolhido fica mais comprida em rótulos mais longos ("パスワード" < "セキュリティ").
    let n = PAINEIS.len() as f32;
    let topo = rf(p.left, p.top, p.right, p.top + BARRA_AJUSTES);
    fill(topo, aj_barra(), 0.0);
    fill(rf(p.left, topo.bottom - 1.0, p.right, topo.bottom), col(0.0, 0.0, 0.0, if e { 0.55 } else { 0.1 }), 0.0);
    let destaque = aj_azul();
    let rot_larg = |rot: &str| -> f32 {
        let label = t(rot);
        text_w(tf("ajRotulo"), &label).max(text_w(tf("ajRotuloN"), &label))
    };
    let mut largs: Vec<f32> = PAINEIS.iter().map(|(_, _, rot, _)| (rot_larg(rot) + 24.0).max(48.0)).collect();
    let disponivel = (p.right - p.left - 16.0).max(320.0);
    let soma: f32 = largs.iter().sum();
    // espaçamento entre categorias mais apertado (a janela alargou ~1,5 caractere; o grupo fica centrado)
    let gap = ((disponivel - soma) / (n - 1.0)).clamp(2.0, 5.0);
    if soma + gap * (n - 1.0) > disponivel {
        let k = ((disponivel - gap * (n - 1.0)) / soma).max(0.3);
        for w_ in largs.iter_mut() {
            *w_ *= k;
        }
    }
    let soma2: f32 = largs.iter().sum();
    let grupo = soma2 + gap * (n - 1.0);
    let mut ix = (p.left + p.right) / 2.0 - grupo / 2.0;
    // a pílula clara termina no ponto médio entre o fim do rótulo e a linha divisória (topo.bottom-1):
    // com o rótulo em b.top+25..44 (glifo até ~b.top+40) e a linha em b.top+53, o meio é ~b.top+46.5
    let pill_bottom = topo.bottom - 7.0;
    for (k, (sym, gl, rot, idx)) in PAINEIS.iter().enumerate() {
        let larg = largs[k];
        let b = rf(ix, topo.top, ix + larg, pill_bottom);
        ix += larg + gap;
        let sel = a().painel == *idx;
        if sel {
            // no Tahoe o item escolhido fica numa pílula de vidro branca (claro) ou clara translúcida (escuro)
            let pill = if vidro {
                if e { col(1.0, 1.0, 1.0, 0.12) } else { col(1.0, 1.0, 1.0, 0.72) }
            } else if e {
                col(1.0, 1.0, 1.0, 0.12)
            } else {
                col(0.0, 0.0, 0.0, 0.07)
            };
            fill(b, pill, 8.0);
        } else if quente(&b) && !inativa {
            let hov = if vidro && !e { col(1.0, 1.0, 1.0, 0.45) } else if e { col(1.0, 1.0, 1.0, 0.055) } else { col(0.0, 0.0, 0.0, 0.03) };
            fill(b, hov, 8.0);
        }
        // ícones SF Symbols (barra de ícones dos Ajustes do Safari): selecionado na cor de destaque (cinza sem
        // foco), os demais no cinza claro; glifo de reserva se o SVG faltar
        // sem foco o item selecionado perde o destaque e fica com a mesma cor dos outros itens da barra
        let c_ic_base = if e { rgb(205, 205, 210, 1.0) } else { rgb(90, 90, 95, 1.0) };
        let c_rot_base = if e { rgb(200, 200, 205, 1.0) } else { rgb(60, 60, 65, 1.0) };
        let c_ic = if sel && !inativa { destaque } else { c_ic_base };
        let cx = (b.left + b.right) / 2.0;
        // tamanho óptico medido na captura do Safari (conteúdo do símbolo ≈ 28 px nesta janela de 1040)
        let (iw, ih) = icone_painel(sym);
        let iy = b.top + 14.0 - ih / 2.0;
        let ic = rf(cx - iw / 2.0, iy, cx + iw / 2.0, iy + ih);
        let desenhou = unsafe {
            match rt().CreateSolidColorBrush(&c_ic, None) {
                Ok(br) => comum::simbolo::draw(rt(), sym, ic, &br),
                Err(_) => false,
            }
        };
        if !desenhou {
            glifo(gl, "i12", ic, c_ic);
        }
        let c_rot = if sel && !inativa { destaque } else { c_rot_base };
        text(&t(rot), if sel { tf("ajRotulo") } else { tf("ajRotuloN") }, rf(b.left - 2.0, b.top + 25.0, b.right + 2.0, b.top + 44.0), c_rot);
        hit(b, Acao::PainelAjustes(*idx));
    }
    let corpo = rf(p.left, topo.bottom, p.right, p.bottom);
    push_clip(corpo);
    // Formulário em duas colunas como nos Ajustes do Safari do Mac: rótulos à direita na coluna da esquerda,
    // controles (pop-ups largos, botões, caixas de seleção) na coluna da direita.
    let disp = corpo.right - corpo.left;
    let col_esq = 255.0f32.min((disp - 430.0).max(160.0));
    let col_dir = (disp - 96.0 - col_esq - 14.0).clamp(260.0, 375.0);
    let total = col_esq + 14.0 + col_dir;
    let x_ini = (corpo.left + corpo.right) / 2.0 - total / 2.0;
    let lab_l = x_ini;
    let lab_r = x_ini + col_esq;
    let ctl_l = lab_r + 14.0;
    let ctl_r = ctl_l + col_dir;
    let mut y = corpo.top + 20.0 - a().rolagem;
    let y_ini = y;
    let painel_draw = (*PAINEL_DESENHO.get()).unwrap_or(a().painel);
    let titulo_painel = titulo_ajustes(painel_draw);
    let t_c = aj_texto();
    let t_g = aj_cinza();
    let t_b = destaque;
    // Altura de controles: Tahoe botão/pop-up 24 pt; Sequoia 20 pt (especificação do usuário)
    let alt_ctl: f32 = if vidro { 24.0 } else { 20.0 };
    let pop_h: f32 = if vidro { 24.0 } else { 20.0 };
    // Tahoe: caixas de seleção/radio 16 pt com azul plano; Sequoia: 14 pt com gradiente vertical e bordas
    let cb32 = |cb: RectF| if vidro { inflate(cb, 1.0) } else { cb };
    let caixa_vazia = |cb: RectF| {
        let cb = cb32(cb);
        if vidro {
            // Tahoe: caixa vazia translúcida no escuro / branca no claro, aro de 1 pt
            fill(cb, if e { col(1.0, 1.0, 1.0, 0.12) } else { rgb(255, 255, 255, 1.0) }, 4.0);
            let aro = if e { col(1.0, 1.0, 1.0, 0.18) } else { col(0.0, 0.0, 0.0, 0.28) };
            stroke_rect(inflate(cb, -0.5), aro, 3.5, 1.0);
        } else if e {
            // Sequoia escuro: branco translúcido com gradiente (alpha ~46 → 73 em 14 pt) + sombra preta externa
            stroke_rect(inflate(cb, 0.7), col(0.0, 0.0, 0.0, 0.18), 4.2, 1.4);
            fill_grad_v(cb, 3.8, &[(0.0, col(1.0, 1.0, 1.0, 46.0 / 255.0)), (1.0, col(1.0, 1.0, 1.0, 73.0 / 255.0))]);
        } else {
            // Sequoia claro: face branca; borda superior #BBBBBB, laterais #CFCFCF, inferior #D0D0D0;
            // sombra interna no topo (~5 px)
            fill(cb, rgb(255, 255, 255, 1.0), 3.8);
            fill_grad_v(rf(cb.left + 1.2, cb.top + 1.0, cb.right - 1.2, cb.top + 6.0), 2.0, &[(0.0, col(0.0, 0.0, 0.0, 0.10)), (1.0, col(0.0, 0.0, 0.0, 0.0))]);
            stroke_rect(inflate(cb, -0.5), rgb(207, 207, 207, 1.0), 3.3, 1.0);
            fill(rf(cb.left + 2.0, cb.top + 0.3, cb.right - 2.0, cb.top + 1.2), rgb(187, 187, 187, 1.0), 0.45);
            fill(rf(cb.left + 2.0, cb.bottom - 1.2, cb.right - 2.0, cb.bottom - 0.3), rgb(208, 208, 208, 1.0), 0.45);
        }
    };
    let marca = |cb: RectF| {
        // caixa de seleção dos controles do WacOS. Sem foco o destaque sai: a caixa fica igual à desmarcada,
        // mas o visto fica.
        let cb = cb32(cb);
        if inativa {
            // caixa_vazia já expande para 16 pt no Tahoe; compensa para não expandir duas vezes
            caixa_vazia(if vidro { inflate(cb, -1.0) } else { cb });
        } else if vidro {
            fill(cb, t_b, 4.0);
        } else {
            // Sequoia: azul com gradiente vertical em toda a altura (claro #2891FF→#017AFF; escuro #177AE4→#146DCC)
            let stops: &[(f32, Cor)] = if e {
                &[(0.0, rgb(23, 122, 228, 1.0)), (1.0, rgb(20, 109, 204, 1.0))]
            } else {
                &[(0.0, rgb(40, 145, 255, 1.0)), (1.0, rgb(1, 122, 255, 1.0))]
            };
            fill_grad_v(cb, 3.8, stops);
        }
        let k_ = (cb.right - cb.left) / 14.0;
        let cy_ = (cb.top + cb.bottom) / 2.0;
        // no claro sem foco a caixa fica branca, então o visto usa o cinza do texto para continuar visível;
        // no escuro do Sequoia o visto é #DCEAF9
        let visto = if inativa && !e {
            cinza_c()
        } else if !vidro && e && !inativa {
            rgb(220, 234, 249, 1.0)
        } else {
            rgb(255, 255, 255, 1.0)
        };
        comum::app2d::polyline(
            &[pt(cb.left + 3.36 * k_, cy_ + 0.28 * k_), pt(cb.left + 6.02 * k_, cy_ + 3.08 * k_), pt(cb.left + 10.78 * k_, cy_ - 3.36 * k_)],
            visto,
            1.9 * k_,
            false,
        );
    };
    let botao = |b: RectF, rot: &str, id: u16, cheio: bool| {
        // Tahoe: 24 pt de altura, canto 6 pt, face translúcida sem sombra/borda.
        // Sequoia: 20 pt, canto 5 pt, face plana (claro branco com fios topo/base + sombra; escuro (97,91,89))
        let rad = if vidro { 6.0 } else { 5.0 };
        let hov = quente(&b) && !inativa;
        if vidro {
            let al = if e { 0.12 } else { 0.07 };
            fill(b, if e { col(1.0, 1.0, 1.0, al) } else { col(0.0, 0.0, 0.0, al) }, rad);
            if hov {
                fill(b, if e { col(1.0, 1.0, 1.0, 0.05) } else { col(0.0, 0.0, 0.0, 0.03) }, rad);
            }
        } else if e {
            if inativa {
                fill(b, rgb(70, 63, 62, 1.0), rad);
            } else {
                fill(b, if hov { rgb(120, 115, 114, 1.0) } else { rgb(97, 91, 89, 1.0) }, rad);
                fill(rf(b.left + 3.0, b.top + 0.5, b.right - 3.0, b.top + 1.4), rgb(103, 97, 96, 1.0), 0.0);
                fill(rf(b.left + 3.0, b.bottom - 1.4, b.right - 3.0, b.bottom - 0.5), rgb(37, 30, 29, 1.0), 0.0);
            }
        } else if inativa {
            fill(b, rgb(247, 245, 244, 1.0), rad);
            stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), rgb(223, 219, 218, 1.0), rad - 0.5, 0.8);
        } else {
            // branco com sombra de 1 px; fio superior (223,219,218), laterais claros e inferior (182,179,178)
            fill(rf(b.left, b.top + 0.5, b.right, b.bottom + 1.0), col(0.0, 0.0, 0.0, 0.14), rad);
            fill(b, if hov { rgb(238, 238, 238, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
            stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), rgb(206, 204, 203, 1.0), rad - 0.5, 1.0);
            fill(rf(b.left + 2.0, b.top + 0.4, b.right - 2.0, b.top + 1.25), rgb(223, 219, 218, 1.0), 0.4);
            fill(rf(b.left + 2.0, b.bottom - 1.25, b.right - 2.0, b.bottom - 0.4), rgb(182, 179, 178, 1.0), 0.4);
        }
        if cheio {
            text(rot, tf("ajCorpoC"), b, t_c);
        } else {
            text(rot, tf("ajCorpo"), rf(b.left + 9.0, b.top, b.right - 30.0, b.bottom), t_c);
        }
        hit(b, Acao::Ajuste(id));
    };
    let botao_primario = |b: RectF, rot: &str, id: u16| {
        // botão principal (texto branco). Tahoe: azul de destaque plano, canto 6.
        // Sequoia: azul com gradiente vertical em 20 pt (claro 79,133,251→62,112,250; escuro 56,94,222→50,84,195)
        if inativa {
            botao(b, rot, id, true);
            return;
        }
        let rad = if vidro { 6.0 } else { 5.0 };
        if vidro {
            fill(b, t_b, rad);
        } else {
            let stops: &[(f32, Cor)] = if e {
                &[(0.0, rgb(56, 94, 222, 1.0)), (1.0, rgb(50, 84, 195, 1.0))]
            } else {
                &[(0.0, rgb(79, 133, 251, 1.0)), (1.0, rgb(62, 112, 250, 1.0))]
            };
            fill_grad_v(b, rad, stops);
        }
        if quente(&b) {
            fill(b, col(1.0, 1.0, 1.0, 0.12), rad);
        }
        text(rot, tf("ajCorpoCB"), b, rgb(255, 255, 255, 1.0));
        hit(b, Acao::Ajuste(id));
    };
    let popup_mini = |b: RectF, valor: &str, id: u16, habilitado: bool| {
        let rad = if vidro { 6.0 } else { 5.0 };
        if vidro {
            // Tahoe: sem quadrado azul, só chevrons na cor do texto
            fill(b, if e { col(1.0, 1.0, 1.0, if habilitado { 0.12 } else { 0.06 }) } else { col(0.0, 0.0, 0.0, if habilitado { 0.06 } else { 0.03 }) }, rad);
            if habilitado && quente(&b) && !inativa {
                fill(b, if e { col(1.0, 1.0, 1.0, 0.05) } else { col(0.0, 0.0, 0.0, 0.03) }, rad);
            }
            let c_t = if habilitado { t_c } else { col(t_g.r, t_g.g, t_g.b, 0.7) };
            let cy_ = (b.top + b.bottom) / 2.0;
            let mx = b.right - 14.0;
            text(valor, aj_fonte_texto(valor, b.right - b.left - 34.0), rf(b.left + 9.0, b.top, b.right - 28.0, b.bottom), c_t);
            comum::app2d::polyline(&[pt(mx - 3.6, cy_ - 1.8), pt(mx, cy_ - 4.2), pt(mx + 3.6, cy_ - 1.8)], c_t, 1.3, false);
            comum::app2d::polyline(&[pt(mx - 3.6, cy_ + 1.8), pt(mx, cy_ + 4.2), pt(mx + 3.6, cy_ + 1.8)], c_t, 1.3, false);
        } else {
            // Sequoia: face plana de 20 pt (clara com fios/sombra; escura (97,91,89)) + quadrado azul 16×15
            // à direita (3 pt da borda, gradiente azul + chevrons brancos; cinza quando desabilitado ou sem foco)
            let hov = habilitado && quente(&b) && !inativa;
            if !habilitado {
                fill(b, if e { rgb(70, 63, 62, 1.0) } else { rgb(247, 245, 244, 1.0) }, rad);
                stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), if e { rgb(37, 30, 29, 1.0) } else { rgb(223, 219, 218, 1.0) }, rad - 0.5, 0.8);
            } else if e {
                fill(b, if hov { rgb(120, 115, 114, 1.0) } else { rgb(97, 91, 89, 1.0) }, rad);
                fill(rf(b.left + 3.0, b.top + 0.5, b.right - 3.0, b.top + 1.4), rgb(103, 97, 96, 1.0), 0.0);
                fill(rf(b.left + 3.0, b.bottom - 1.4, b.right - 3.0, b.bottom - 0.5), rgb(37, 30, 29, 1.0), 0.0);
            } else {
                fill(rf(b.left, b.top + 0.5, b.right, b.bottom + 1.0), col(0.0, 0.0, 0.0, 0.14), rad);
                fill(b, if hov { rgb(238, 238, 238, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
                stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), rgb(206, 204, 203, 1.0), rad - 0.5, 1.0);
                fill(rf(b.left + 2.0, b.top + 0.4, b.right - 2.0, b.top + 1.25), rgb(223, 219, 218, 1.0), 0.4);
                fill(rf(b.left + 2.0, b.bottom - 1.25, b.right - 2.0, b.bottom - 0.4), rgb(182, 179, 178, 1.0), 0.4);
            }
            let cy_ = (b.top + b.bottom) / 2.0;
            let sq = rf(b.right - 3.0 - 16.0, cy_ - 7.5, b.right - 3.0, cy_ + 7.5);
            let c_t = if habilitado { t_c } else { col(t_g.r, t_g.g, t_g.b, 0.7) };
            text(valor, aj_fonte_texto(valor, sq.left - b.left - 11.0), rf(b.left + 9.0, b.top, sq.left - 5.0, b.bottom), c_t);
            let azul_ativo = habilitado && a().ativo && !inativa;
            if azul_ativo {
                let stops: &[(f32, Cor)] = if e {
                    &[(0.0, rgb(56, 94, 222, 1.0)), (1.0, rgb(50, 84, 195, 1.0))]
                } else {
                    &[(0.0, rgb(79, 133, 251, 1.0)), (1.0, rgb(62, 112, 250, 1.0))]
                };
                fill_grad_v(sq, 2.5, stops);
            } else {
                fill(sq, if e { col(1.0, 1.0, 1.0, 0.16) } else { col(0.0, 0.0, 0.0, 0.13) }, 2.5);
            }
            let cseta = rgb(255, 255, 255, if azul_ativo { 1.0 } else { 0.82 });
            let mx = (sq.left + sq.right) / 2.0;
            let (w_, gap, hh) = (3.4f32, 1.7f32, 2.2f32);
            comum::app2d::polyline(&[pt(mx - w_, cy_ - gap), pt(mx, cy_ - gap - hh), pt(mx + w_, cy_ - gap)], cseta, 1.4, false);
            comum::app2d::polyline(&[pt(mx - w_, cy_ + gap), pt(mx, cy_ + gap + hh), pt(mx + w_, cy_ + gap)], cseta, 1.4, false);
        }
        if habilitado {
            hit(b, Acao::Ajuste(id));
        }
    };
    let caixa = |y: &mut f32, titulo: &str, linhas: &[Linha]| {
        // O título do próprio painel não se repete no conteúdo (como no Safari do Mac); os demais são cabeçalhos
        // de seção alinhados com a coluna dos controles.
        if !titulo.is_empty() && titulo != titulo_painel {
            *y += 3.0;
            text(titulo, tf("ajCorpoB"), rf(ctl_l, *y, ctl_r, *y + 16.0), t_c);
            *y += 20.0;
        } else if !titulo.is_empty() {
            *y += 2.0;
        }
        for l in linhas {
            let so_bool = l.ctls.len() == 1 && (l.ctls[0].0 == "0" || l.ctls[0].0 == "1");
            let so_popup = l.ctls.len() == 1 && !so_bool && !l.ctls[0].0.starts_with('!');
            let vazio = l.ctls.is_empty();
            // linhas compactas: pop-ups (22 de altura) em passos de 29, caixas em 24, botoes em 30
            let h = if so_popup || so_bool {
                if l.sub.is_empty() {
                    if so_bool { 24.0 } else { 29.0 }
                } else {
                    34.0
                }
            } else if vazio {
                if l.sub.is_empty() { 20.0 } else { 34.0 }
            } else if l.sub.is_empty() {
                30.0
            } else {
                34.0
            };
            let topo_l = *y;
            if so_bool {
                // caixa de seleção com o rótulo à direita (como em "Abrir arquivos seguros" no Safari)
                let (valor, id) = &l.ctls[0];
                let on = valor == "1";
                let cb = rf(ctl_l, topo_l + 5.0, ctl_l + 14.0, topo_l + 19.0);
                if on {
                    marca(cb);
                } else {
                    caixa_vazia(cb);
                }
                let tx = cb.right + 8.0;
                text(&l.rot, aj_fonte_texto(&l.rot, ctl_r - tx - 4.0), rf(tx, topo_l, ctl_r, topo_l + 24.0), t_c);
                if !l.sub.is_empty() {
                    let sw = (ctl_r - tx).max(40.0);
                    let alt = 15.0 * ((text_w(tf("ajWrap"), &l.sub) / sw).ceil().max(1.0));
                    text(&l.sub, tf("ajWrap"), rf(tx, topo_l + 21.0, ctl_r, topo_l + 21.0 + alt), t_g);
                }
                hit(rf(cb.left - 3.0, topo_l, ctl_r, topo_l + h), Acao::Ajuste(*id));
            } else if so_popup {
                let (valor, id) = &l.ctls[0];
                let compacto_abas = matches!(*id, 1000 | 1001);
                let alt_pop = if vidro { 24.0 } else { 20.0 };
                // rótulo alinhado à direita na coluna da esquerda, com dois-pontos como no Safari do Mac
                let rot = if l.rot.ends_with(':') || l.rot.ends_with('：') || l.rot.ends_with('…') || l.rot.ends_with("...") { l.rot.clone() } else { format!("{}:", l.rot) };
                let fonte_rot = aj_fonte_rotulo(&rot, col_esq);
                if l.sub.is_empty() {
                    text(&rot, fonte_rot, rf(lab_l, topo_l, lab_r, topo_l + alt_pop), t_c);
                } else {
                    text(&rot, fonte_rot, rf(lab_l, topo_l + 1.0, lab_r, topo_l + 20.0), t_c);
                    text(&l.sub, tf("ajPeqR"), rf(lab_l, topo_l + 18.0, lab_r, topo_l + 32.0), t_g);
                }
                let larg_ctl = if compacto_abas {
                    // largura do botão de menu na escala de 4K (774 px): 112 px ("自動") e 72 px ("手動");
                    // cresce se o texto do idioma atual não couber
                    let base = if *id == 1000 { 112.0 } else { 72.0 };
                    (text_w(tf("ajCorpo"), valor) + 9.0 + 22.0 + 10.0).max(base).min(ctl_r - ctl_l)
                } else {
                    ctl_r - ctl_l
                };
                let b = rf(ctl_l, topo_l, ctl_l + larg_ctl, topo_l + alt_pop);
                if *id == 41 {
                    // campo do URL inicial: no Sequoia, campo de 5,5 com aro de foco; no Tahoe/Golden, campo
                    // arredondado translúcido como no Safari 26 (aro na cor de destaque quando ativo).
                    // O retângulo fica guardado para o editor em Direct2D desenhar o texto/cursor por cima
                    // (o EDIT nativo do Windows não aparece nesta janela sem superfície de redirecionamento).
                    *HOME_CAMPO_RECT.get() = b;
                    if vidro {
                        let rad = if golden { 11.0 } else { 8.0 };
                        let (fillc, borda, bw_) = if e {
                            (col(1.0, 1.0, 1.0, 0.12), if inativa { col(1.0, 1.0, 1.0, 0.10) } else { t_b }, if inativa { 0.5 } else { 2.0 })
                        } else {
                            (col(0.0, 0.0, 0.0, 0.07), if inativa { col(0.0, 0.0, 0.0, 0.10) } else { t_b }, if inativa { 0.5 } else { 2.0 })
                        };
                        fill(b, fillc, rad);
                        stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), borda, rad - 0.5, bw_);
                    } else {
                        let (fillc, borda, bw_) = if e {
                            (col(1.0, 1.0, 1.0, 0.17), if inativa { col(1.0, 1.0, 1.0, 0.12) } else { t_b }, if inativa { 0.6 } else { 2.0 })
                        } else {
                            (rgb(255, 255, 255, 1.0), if inativa { rgb(196, 196, 198, 1.0) } else { t_b }, if inativa { 0.6 } else { 2.0 })
                        };
                        fill(b, fillc, 5.5);
                        stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), borda, 5.0, bw_);
                    }
                    if let Some(c) = HOME_EDIT.get().as_mut() {
                        let area = home_area();
                        desenha_campo_edicao(c, area, tf("ajCorpo"), t_c, azul());
                    } else {
                        let tx = if vidro { b.left + 10.0 } else { b.left + 9.0 };
                        text(valor, tf("ajCorpo"), rf(tx, b.top, b.right - 9.0, b.bottom), t_c);
                        if !inativa {
                            dica(b, &aj_txt("Homepage address", "ホームページのアドレス"));
                        }
                    }
                    hit(b, Acao::Ajuste(*id));
                } else if vidro {
                    // pop-up do Tahoe/Golden: mesma face dos botões (canto 6 pt, sem sombra/borda, 24 pt de
                    // altura), sem quadrado azul — só as duas setinhas na cor do texto à direita
                    let rad = 6.0;
                    fill(b, if e { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.07) }, rad);
                    if quente(&b) && !inativa {
                        fill(b, if e { col(1.0, 1.0, 1.0, 0.04) } else { col(0.0, 0.0, 0.0, 0.03) }, rad);
                    }
                    let cy_ = (b.top + b.bottom) / 2.0;
                    let (tx, lim) = if l.pasta {
                        let ic = rf(b.left + 8.0, cy_ - 8.0, b.left + 24.0, cy_ + 8.0);
                        let nome_ic = if l.pasta_dl { "folder downloads" } else { "folder default" };
                        if !desenha_icone_wacos(nome_ic, ic, 1.0) {
                            icone_pasta(rf(b.left + 9.0, cy_ - 6.0, b.left + 23.0, cy_ + 6.5), 1.0);
                        }
                        (b.left + 29.0, b.right - 30.0)
                    } else {
                        (b.left + 10.0, b.right - 30.0)
                    };
                    text(valor, aj_fonte_texto(valor, lim - tx - 2.0), rf(tx, b.top, lim, b.bottom), t_c);
                    let mx = b.right - 14.0;
                    let (w_, gap, hh) = (4.2f32, 2.1f32, 2.73f32);
                    comum::app2d::polyline(&[pt(mx - w_, cy_ - gap), pt(mx, cy_ - gap - hh), pt(mx + w_, cy_ - gap)], t_c, 1.4, false);
                    comum::app2d::polyline(&[pt(mx - w_, cy_ + gap), pt(mx, cy_ + gap + hh), pt(mx + w_, cy_ + gap)], t_c, 1.4, false);
                    hit(b, Acao::Ajuste(*id));
                } else {
                    // pop-up do Sequoia (especificação do usuário): face plana de 20 pt, canto 5 pt.
                    // Claro: branca, fio topo (223,219,218) / base (182,179,178) + sombra de 1 px.
                    // Escuro: (97,91,89), brilho interno no topo (103,97,96) e base (37,30,29).
                    // À direita, quadrado azul de 16×15 pt a 3 pt da borda (canto 2,5 concêntrico), com
                    // gradiente azul do botão padrão e dois chevrons brancos; desabilitado ou sem foco fica cinza.
                    let rad = 5.0;
                    let hov = quente(&b) && !inativa;
                    if !e {
                        fill(rf(b.left, b.top + 0.5, b.right, b.bottom + 1.0), col(0.0, 0.0, 0.0, 0.14), rad);
                        fill(b, if hov { rgb(238, 238, 238, 1.0) } else { rgb(255, 255, 255, 1.0) }, rad);
                        stroke_rect(rf(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), rgb(206, 204, 203, 1.0), rad - 0.5, 1.0);
                        fill(rf(b.left + 2.0, b.top + 0.4, b.right - 2.0, b.top + 1.25), rgb(223, 219, 218, 1.0), 0.4);
                        fill(rf(b.left + 2.0, b.bottom - 1.25, b.right - 2.0, b.bottom - 0.4), rgb(182, 179, 178, 1.0), 0.4);
                    } else {
                        fill(b, if hov { rgb(120, 115, 114, 1.0) } else { rgb(97, 91, 89, 1.0) }, rad);
                        fill(rf(b.left + 3.0, b.top + 0.5, b.right - 3.0, b.top + 1.4), rgb(103, 97, 96, 1.0), 0.0);
                        fill(rf(b.left + 3.0, b.bottom - 1.4, b.right - 3.0, b.bottom - 0.5), rgb(37, 30, 29, 1.0), 0.0);
                    }
                    let cy_ = (b.top + b.bottom) / 2.0;
                    let sq = rf(b.right - 3.0 - 16.0, cy_ - 7.5, b.right - 3.0, cy_ + 7.5);
                    let (tx, lim) = if l.pasta {
                        let ic = rf(b.left + 7.0, cy_ - 8.0, b.left + 23.0, cy_ + 8.0);
                        let nome_ic = if l.pasta_dl { "folder downloads" } else { "folder default" };
                        if !desenha_icone_wacos(nome_ic, ic, 1.0) {
                            icone_pasta(rf(b.left + 8.0, cy_ - 6.0, b.left + 22.0, cy_ + 6.5), 1.0);
                        }
                        (b.left + 28.0, sq.left - 5.0)
                    } else {
                        (b.left + 9.0, sq.left - 6.0)
                    };
                    text(valor, aj_fonte_texto(valor, lim - tx - 2.0), rf(tx, b.top, lim, b.bottom), t_c);
                    let azul_ativo = !inativa && a().ativo;
                    if azul_ativo {
                        let stops: &[(f32, Cor)] = if e {
                            &[(0.0, rgb(56, 94, 222, 1.0)), (1.0, rgb(50, 84, 195, 1.0))]
                        } else {
                            &[(0.0, rgb(79, 133, 251, 1.0)), (1.0, rgb(62, 112, 250, 1.0))]
                        };
                        fill_grad_v(sq, 2.5, stops);
                    } else {
                        fill(sq, if e { col(1.0, 1.0, 1.0, 0.16) } else { col(0.0, 0.0, 0.0, 0.13) }, 2.5);
                    }
                    let seta = rgb(255, 255, 255, if azul_ativo { 1.0 } else { 0.82 });
                    let mx = (sq.left + sq.right) / 2.0;
                    let (w_, gap, hh) = (3.4f32, 1.7f32, 2.2f32);
                    comum::app2d::polyline(&[pt(mx - w_, cy_ - gap), pt(mx, cy_ - gap - hh), pt(mx + w_, cy_ - gap)], seta, 1.4, false);
                    comum::app2d::polyline(&[pt(mx - w_, cy_ + gap), pt(mx, cy_ + gap + hh), pt(mx + w_, cy_ + gap)], seta, 1.4, false);
                    hit(b, Acao::Ajuste(*id));
                }
            } else if vazio {
                if l.sub.is_empty() {
                    // linha só de aviso / lista vazia, na coluna dos controles
                    text(&l.rot, tf("ajCorpo"), rf(ctl_l, topo_l, ctl_r, topo_l + 24.0), t_g);
                } else {
                    text(&l.rot, tf("ajCorpoR"), rf(lab_l, topo_l, lab_r, topo_l + 24.0), t_c);
                    text(&l.sub, tf("ajPeqR"), rf(lab_l, topo_l + 21.0, lab_r, topo_l + 40.0), t_g);
                }
            } else {
                // botões de ação (e linhas com vários controles, ex.: extensões): rótulo na coluna da esquerda,
                // controles lado a lado começando na coluna da direita; frases longas (ex.: "Safari não é o
                // navegador padrão") usam o corpo menor para caber sem reticências
                let fonte_rot = aj_fonte_rotulo(&l.rot, col_esq);
                if l.sub.is_empty() {
                    text(&l.rot, fonte_rot, rf(lab_l, topo_l, lab_r, topo_l + 26.0), t_c);
                } else {
                    text(&l.rot, fonte_rot, rf(lab_l, topo_l + 1.0, lab_r, topo_l + 20.0), t_c);
                    text(&l.sub, tf("ajPeqR"), rf(lab_l, topo_l + 18.0, lab_r, topo_l + 32.0), t_g);
                }
                let mut cx = ctl_l;
                for (valor, id) in &l.ctls {
                    if valor == "0" || valor == "1" {
                        let on = valor == "1";
                        let cb = rf(cx, topo_l + 6.0, cx + 14.0, topo_l + 20.0);
                        if on {
                            marca(cb);
                        } else {
                            caixa_vazia(cb);
                        }
                        hit(rf(cb.left - 2.0, topo_l, cb.right + 8.0, topo_l + 27.0), Acao::Ajuste(*id));
                        cx += 22.0;
                    } else {
                        // botões dos Ajustes do WacOS: altura 22 (Sequoia/Golden) ou 24 (Tahoe, cápsula) e
                        // largura = texto + 22 (ou + 28 no Tahoe), mínimo 60
                        let rot = valor.trim_start_matches('!');
                        let (bh, folga) = if vidro { (24.0, 28.0) } else { (22.0, 22.0) };
                        let tw = (text_w(tf("ajCorpoC"), rot) + folga).max(60.0);
                        if cx + tw > ctl_r && cx > ctl_l {
                            cx = ctl_l;
                        }
                        let by = topo_l + (26.0 - bh) / 2.0;
                        botao(rf(cx, by, cx + tw, by + bh), rot, *id, true);
                        cx += tw + 8.0;
                    }
                }
            }
            *y += h;
        }
        *y += 14.0;
    };
    let rotulo_grupo = |y: f32, rot: &str, alt: f32| {
        let r = format!("{rot}:");
        let f = aj_fonte_rotulo(&r, col_esq);
        text(&r, f, rf(lab_l, y, lab_r, y + alt), t_c);
    };
    let linha_check = |y: &mut f32, rot: &str, on: bool, id: u16, bdir: Option<(&str, u16, f32)>| {
        let cb = rf(ctl_l, *y + 5.0, ctl_l + 14.0, *y + 19.0);
        if on {
            marca(cb);
        } else {
            caixa_vazia(cb);
        }
        let tx = cb.right + 8.0;
        let lim = bdir.map(|(_, _, bw)| ctl_r - bw - 10.0).unwrap_or(ctl_r);
        text(rot, aj_fonte_texto(rot, lim - tx - 4.0), rf(tx, *y, lim, *y + 24.0), t_c);
        hit(rf(cb.left - 3.0, *y, lim, *y + 24.0), Acao::Ajuste(id));
        if let Some((brot, bid, bw)) = bdir {
            botao(rf(ctl_r - bw, *y + (24.0 - alt_ctl) / 2.0, ctl_r, *y + (24.0 - alt_ctl) / 2.0 + alt_ctl), brot, bid, true);
        }
        *y += 24.0;
    };
    let check_rot = |y: &mut f32, rot_esq: &str, txt: &str, on: bool, id: u16| {
        // linha de caixa de seleção com o rótulo da coluna da esquerda alinhado à direita, como no Safari do Mac
        if !rot_esq.is_empty() {
            let r = if rot_esq.ends_with(':') || rot_esq.ends_with('：') { rot_esq.to_string() } else { format!("{rot_esq}:") };
            text(&r, aj_fonte_rotulo(&r, col_esq), rf(lab_l, *y, lab_r, *y + 24.0), t_c);
        }
        let cb = rf(ctl_l, *y + 5.0, ctl_l + 14.0, *y + 19.0);
        if on { marca(cb); } else { caixa_vazia(cb); }
        let tx = cb.right + 8.0;
        text(txt, aj_fonte_texto(txt, ctl_r - tx - 4.0), rf(tx, *y, ctl_r, *y + 24.0), t_c);
        hit(rf(cb.left - 3.0, *y, ctl_r, *y + 24.0), Acao::Ajuste(id));
        *y += 24.0;
    };
    let paragrafo = |y: &mut f32, s: &str| {
        // texto explicativo em cinza na coluna dos controles, com quebra automática
        let sw = ctl_r - ctl_l;
        let alt = 15.0 * ((text_w(tf("ajWrap"), s) / (sw - 4.0)).ceil().max(1.0));
        text(s, tf("ajWrap"), rf(ctl_l, *y - 2.0, ctl_r, *y - 2.0 + alt), t_g);
        *y += alt - 2.0;
    };
    let caixa_fundo = |r: RectF| {
        if r.bottom > r.top && r.right > r.left {
            fill(r, if e { col(1.0, 1.0, 1.0, 0.035) } else { col(0.0, 0.0, 0.0, 0.028) }, 8.0);
            stroke_rect(inflate(r, -0.5), if e { col(1.0, 1.0, 1.0, 0.07) } else { col(0.0, 0.0, 0.0, 0.055) }, 8.0, 1.0);
        }
    };
    let nota = |y: &mut f32, s: &str| {
        let w_ = ctl_r - ctl_l;
        let alt = 15.0 * ((text_w(tf("ajWrap"), s) / (w_ - 4.0)).ceil().max(1.0));
        text(s, tf("ajWrap"), rf(ctl_l, *y - 12.0, ctl_r, *y - 12.0 + alt), t_g);
        *y += alt;
    };
    let aj = a().ajustes.clone();
    let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
    match painel_draw {
        0 => {
            // quando o Safari não é o navegador padrão, a mensagem + botão ficam no TOPO do painel
            // (centralizados numa linha, como na captura do Safari 26), e não no fim do formulário
            if !crate::padrao::eh_padrao() {
                let msg = t("Safari is not your default web browser.");
                let rot_b = t("Set Default…");
                let bw = (text_w(tf("ajCorpoC"), &rot_b) + 22.0).max(60.0);
                let tw = text_w(tf("ajCorpo"), &msg);
                let total = tw + 10.0 + bw;
                let x_ = ((corpo.left + corpo.right) / 2.0 - total / 2.0).max(corpo.left + 12.0);
                let by = y + (29.0 - alt_ctl) / 2.0;
                text(&msg, tf("ajCorpo"), rf(x_, by, x_ + tw + 4.0, by + alt_ctl), t_c);
                botao(rf(x_ + tw + 10.0, by, x_ + tw + 10.0 + bw, by + alt_ctl), &rot_b, 10, true);
                y += 29.0 + 22.0;
            }
            let hist = match aj.remover_hist_dias { 1 => t("After one day"), 7 => t("After one week"), 14 => t("After two weeks"), 30 => t("After one month"), 365 => t("After one year"), _ => t("Manually") };
            let pasta = if aj.pasta_downloads.is_empty() { t("Downloads") } else { std::path::Path::new(&aj.pasta_downloads).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
            caixa(
                &mut y,
                &t("General"),
                &[
                    ln(t("Safari opens with"), if aj.abrir_com == "sessao" { t("All windows from last session") } else { t("A new window") }, 13),
                    ln(t("New windows and tabs open with"), match aj.abrir_aba.as_str() { "vazia" => t("Empty Page"), "home" => t("Homepage"), _ => t("Start Page") }, 40),
                    ln(t("Homepage"), if aj.homepage.is_empty() { t("Not Set") } else { aj.homepage.clone() }, 41),
                ],
            );
            caixa(
                &mut y,
                "",
                &[
                    ln(t("Remove history items"), hist, 30),
                    ln(t("Profile"), perfil_exibir(&a().perfil), 11),
                ],
            );
            caixa(
                &mut y,
                "",
                &[
                    ln_pasta(t("File download location"), pasta, 28, aj.pasta_downloads.is_empty()),
                    ln(t("Ask where to save each download"), b(aj.perguntar_download), 29),
                ],
            );
        }
        1 => {
            // Aba Abas como no Safari 26 do Mac: os dois pop-ups do alto, as miniaturas do layout com o
            // papel de parede do tema (Sequoia: entardecer alaranjado; Tahoe: azul; Golden Gate: dourado),
            // as caixas de título/cores e a navegação com as quatro linhas de ajuda dos atalhos com ⌘.
            let op_pag = match aj.paginas_em_abas.as_str() {
                "sempre" => aj_txt("Always", "常に"),
                "nunca" => aj_txt("Never", "常にしない"),
                _ => aj_txt("Automatically", "自動"),
            };
            let op_fechar = match aj.fechar_abas.as_str() {
                "1" => t("After one day"),
                "7" => t("After one week"),
                "30" => t("After one month"),
                _ => t("Manually"),
            };
            caixa(
                &mut y,
                "",
                &[
                    ln(aj_txt("Open pages in tabs instead of windows", "ウインドウの代わりにタブでページを開く"), op_pag, 1000),
                    ln(aj_txt("Automatically close tabs", "自動的にタブを閉じる"), op_fechar, 1001),
                ],
            );
            // Layout de abas: duas miniaturas selecionáveis, como em Aparência dos Ajustes do WacOS e no
            // Safari 26 do Mac: mini janela do Safari, anel na cor de destaque na escolhida e o rótulo
            // embaixo (o escolhido em negrito).
            let rot = {
                let r = t("Tab layout");
                if r.ends_with(':') || r.ends_with('：') || r.ends_with('…') || r.ends_with("...") { r } else { format!("{r}:") }
            };
            let (tw, th, gap) = (72.0f32, 51.0f32, 17.0f32);
            let tx0 = ctl_l;
            let ty = y + 5.0;
            text(&rot, tf("ajCorpoR"), rf(lab_l, ty, lab_r, ty + th), t_c);
            let compacto = aj.layout == "compacto";
            let cor_anel = if inativa { t_g } else { t_b };
            for k in 0..2 {
                let tile_compacto = k == 1;
                let x = tx0 + k as f32 * (tw + gap);
                let t_ = rf(x, ty, x + tw, ty + th);
                // papel de parede da miniatura conforme o tema do WacOS (claro/escuro)
                let stops: &[(f32, Cor)] = match (a().tema, e) {
                    (Tema::Sequoia, false) => &[(0.0, col(0.36, 0.36, 0.68, 1.0)), (0.34, col(0.96, 0.60, 0.44, 1.0)), (0.62, col(0.86, 0.40, 0.27, 1.0)), (1.0, col(0.10, 0.16, 0.44, 1.0))],
                    (Tema::Sequoia, true) => &[(0.0, col(0.20, 0.18, 0.36, 1.0)), (0.34, col(0.62, 0.34, 0.22, 1.0)), (0.62, col(0.46, 0.22, 0.17, 1.0)), (1.0, col(0.06, 0.08, 0.20, 1.0))],
                    (Tema::Tahoe, false) => &[(0.0, col(0.30, 0.54, 0.86, 1.0)), (0.55, col(0.48, 0.72, 0.96, 1.0)), (1.0, col(0.82, 0.92, 0.99, 1.0))],
                    (Tema::Tahoe, true) => &[(0.0, col(0.12, 0.26, 0.46, 1.0)), (0.55, col(0.20, 0.40, 0.64, 1.0)), (1.0, col(0.40, 0.60, 0.82, 1.0))],
                    (Tema::Golden, false) => &[(0.0, col(0.98, 0.80, 0.42, 1.0)), (0.52, col(0.90, 0.56, 0.24, 1.0)), (1.0, col(0.42, 0.24, 0.18, 1.0))],
                    (Tema::Golden, true) => &[(0.0, col(0.58, 0.40, 0.18, 1.0)), (0.52, col(0.44, 0.26, 0.12, 1.0)), (1.0, col(0.16, 0.10, 0.10, 1.0))],
                };
                unsafe {
                    if let Some(lb) = comum::linear(rt(), stops, pt(t_.left, t_.top), pt(t_.right, t_.bottom)) {
                        let br: ID2D1Brush = lb.cast().unwrap();
                        rt().FillRoundedRectangle(&comum::rr(t_, 7.0, 7.0), &br);
                    }
                }
                // mini janela do Safari (clara no modo claro, escura no escuro)
                let w = rf(t_.left + 10.0, t_.top + 10.0, t_.right - 3.0, t_.bottom - 3.0);
                let (wc, wb) = if e { (rgb(40, 40, 42, 1.0), col(1.0, 1.0, 1.0, 0.14)) } else { (rgb(248, 248, 250, 1.0), col(0.0, 0.0, 0.0, 0.12)) };
                fill(w, wc, 4.0);
                stroke_rect(rf(w.left + 0.5, w.top + 0.5, w.right - 0.5, w.bottom - 0.5), wb, 3.5, 0.5);
                let cores = [rgb(255, 95, 87, 1.0), rgb(254, 188, 46, 1.0), rgb(40, 200, 64, 1.0)];
                for (i, c) in cores.into_iter().enumerate() {
                    circle(pt(w.left + 6.0 + i as f32 * 4.2, w.top + 5.5), 1.3, c, true, 0.0);
                }
                let barra = if e { col(1.0, 1.0, 1.0, 0.16) } else { col(0.0, 0.0, 0.0, 0.10) };
                if tile_compacto {
                    // compacto: barra de endereço curta e as abas em pílulas na mesma linha
                    fill(rf(w.left + 18.0, w.top + 3.5, w.right - 19.0, w.top + 8.0), barra, 2.0);
                    fill(rf(w.right - 16.0, w.top + 3.5, w.right - 10.0, w.top + 8.0), barra, 2.0);
                    fill(rf(w.right - 9.0, w.top + 3.5, w.right - 3.0, w.top + 8.0), barra, 2.0);
                } else {
                    // separado: barra de endereço larga e a barra de abas embaixo, com três abas
                    fill(rf(w.left + 18.0, w.top + 3.5, w.right - 3.0, w.top + 8.0), barra, 2.0);
                    let ty2 = w.top + 10.5;
                    fill(rf(w.left + 1.0, ty2, w.right - 1.0, w.bottom - 1.0), if e { rgb(32, 32, 34, 1.0) } else { rgb(242, 242, 245, 1.0) }, 2.5);
                    let ativa = if e { col(1.0, 1.0, 1.0, 0.16) } else { col(0.0, 0.0, 0.0, 0.09) };
                    let apagada = if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.04) };
                    fill(rf(w.left + 2.0, ty2, w.left + 20.0, ty2 + 7.0), ativa, 2.0);
                    fill(rf(w.left + 21.0, ty2, w.left + 35.0, ty2 + 7.0), apagada, 2.0);
                    fill(rf(w.left + 36.0, ty2, w.left + 50.0, ty2 + 7.0), apagada, 2.0);
                }
                stroke_rect(rf(t_.left + 0.5, t_.top + 0.5, t_.right - 0.5, t_.bottom - 0.5), if e { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.1) }, 6.5, 0.5);
                if compacto == tile_compacto {
                    stroke_rect(inflate(t_, 2.0), cor_anel, 9.0, 3.0);
                }
                let rotulo = if tile_compacto { t("Compact") } else { t("Separate") };
                text(&rotulo, if compacto == tile_compacto { tf("ajCorpoCB") } else { tf("ajCorpoC") }, rf(t_.left - 12.0, t_.bottom + 5.0, t_.right + 12.0, t_.bottom + 20.0), t_c);
                let area = rf(t_.left - 4.0, t_.top - 4.0, t_.right + 4.0, t_.bottom + 22.0);
                hit(area, Acao::Ajuste(if tile_compacto { 901 } else { 900 }));
                let dica_txt = if tile_compacto {
                    aj_txt("Shows tabs in the toolbar. The selected tab is the Smart Search field.", "ツールバーにタブを表示します。選択中のタブがスマート検索フィールドです。")
                } else {
                    aj_txt("Show tabs in a separate tab bar under the toolbar.", "ツールバーの下にある単独のタブバーにタブを表示します。")
                };
                dica(area, &dica_txt);
            }
            y = ty + th + 5.0 + 15.0 + 6.0;
            // "タブバーにカラーを表示" aparece no Tahoe/Golden (no Safari 26 do Sequoia atual não existe)
            if vidro {
                caixa(
                    &mut y,
                    "",
                    &[
                        ln(t("Show color in tab bar"), b(aj.cor_na_barra), 3),
                        ln(aj_txt("Always show website titles in tabs", "常にWebサイトのタイトルをタブに表示"), b(aj.titulo_na_aba), 902),
                    ],
                );
            } else {
                caixa(
                    &mut y,
                    "",
                    &[
                        ln(aj_txt("Always show website titles in tabs", "常にWebサイトのタイトルをタブに表示"), b(aj.titulo_na_aba), 902),
                    ],
                );
            }
            // Navegação: linhas compactas de 22 px; rótulo na coluna da esquerda alinhado à primeira linha,
            // caixas na coluna dos controles
            y -= 8.0;
            let nav_lbl = aj_txt("Navigation", "ナビゲーション");
            text(&format!("{nav_lbl}:"), tf("ajCorpoR"), rf(lab_l, y, lab_r, y + 22.0), t_c);
            let navs = [
                (aj_txt("⌘‐click opens a link in a new tab", "⌘＋クリックでリンクを新規タブで開く"), b(aj.cmd_click_nova_aba), 903),
                (aj_txt("When a new tab or window opens, make it active", "新規のタブまたはウインドウを開くときに選択された状態にする"), b(aj.selecionar_nova_aba), 904),
                (aj_txt("Use ⌘‐1 to ⌘‐9 to switch tabs", "⌘＋1から⌘＋9でタブを切り替える"), b(aj.cmd_numero_abas), 905),
            ];
            for (rot_n, valor, id) in &navs {
                let cb = rf(ctl_l, y + 4.0, ctl_l + 14.0, y + 18.0);
                if *valor == "1" {
                    marca(cb);
                } else {
                    caixa_vazia(cb);
                }
                text(rot_n, aj_fonte_texto(rot_n, ctl_r - cb.right - 12.0), rf(cb.right + 8.0, y, ctl_r, y + 22.0), t_c);
                hit(rf(cb.left - 3.0, y, ctl_r, y + 22.0), Acao::Ajuste(*id));
                y += 22.0;
            }
            y += 1.0;
            // Cada linha tem o atalho com dois-pontos alinhado à direita na coluna dos rótulos (o mesmo
            // alinhamento dos rótulos com dois-pontos) e a descrição começando na coluna dos controles.
            let ajuda_atalhos = [
                ("⌘＋クリック:", "⌘ ‐click:", "リンクを新規タブで開きます。", "Opens a link in a new tab."),
                ("⌘ ＋ Shift ＋ クリック:", "⌘ ‐Shift‐click:", "リンクを新規タブで開き、選択された状態にします。", "Opens a link in a new tab and makes it the active tab."),
                ("⌘ ＋ Option ＋ クリック:", "⌘ ‐Option‐click:", "リンクを新規ウインドウで開きます。", "Opens a link in a new window."),
                ("⌘ ＋ Option ＋ Shift ＋ クリック:", "⌘ ‐Option‐Shift‐click:", "リンクを新規ウインドウで開き、選択された状態にします。", "Opens a link in a new window and makes it the active window."),
            ];
            for (jp_pref, en_pref, jp_desc, en_desc) in ajuda_atalhos {
                let pref = if aj_ja() { jp_pref } else { en_pref };
                let desc = if aj_ja() { jp_desc } else { en_desc };
                text(pref, tf("ajCorpoR"), rf(lab_l, y, lab_r, y + 16.0), t_c);
                text(desc, tf("ajCorpo"), rf(ctl_l, y, ctl_r, y + 16.0), t_c);
                y += 16.0;
            }
            y += 6.0;
        }
        2 => {
            // Busca (Safari do Ventura): pop-up compacto do motor, sugestoes do motor e o grupo do
            // Smart Search Field com as opcoes e o botao que leva para Websites.
            caixa(&mut y, "", &[ln(aj_txt("Search engine", "検索エンジン"), dados::nome_motor(&aj.motor).to_string(), 0)]);
            caixa(&mut y, "", &[ln(aj_txt("Include search engine suggestions", "検索エンジンの候補を含める"), b(aj.sugestoes), 14)]);
            rotulo_grupo(y, &aj_txt("Smart Search Field", "スマート検索フィールド"), 24.0);
            linha_check(&mut y, &aj_txt("Include Safari Suggestions", "Safariの検索候補を含める"), aj.sug_safari, 1100, None);
            linha_check(&mut y, &aj_txt("Enable Quick Website Search", "クイックWebサイト検索を有効にする"), aj.busca_rapida, 1101, Some((&aj_txt("Manage Websites…", "Webサイトを管理…"), 1105, 148.0)));
            linha_check(&mut y, &aj_txt("Preload Top Hit in the background", "バックグラウンドでトップヒットを事前に読み込む"), aj.top_hits, 1102, None);
            linha_check(&mut y, &aj_txt("Show Favorites", "お気に入りを表示"), aj.campo_favoritos, 1103, None);
            y += 3.0;
        }
        3 => {
            // Privacidade no Safari do Ventura: rotulos a direita e caixas de selecao na coluna dos controles
            check_rot(&mut y, &aj_txt("Website tracking", "Webサイトによるトラッキング"), &aj_txt("Prevent cross-site tracking", "サイト越えトラッキングを防ぐ"), aj.bloquear_rastreadores, 4);
            y += 8.0;
            check_rot(&mut y, &aj_txt("Hide IP address", "IPアドレスを非公開"), &aj_txt("Hide IP address from trackers", "IPアドレスをトラッカーに非公開"), aj.ip_oculto, 1110);
            {
                let d = aj_txt("IP addresses may be used to identify you, for example with your location. To help protect your privacy, Safari can hide your IP address from known trackers.", "IPアドレスは位置情報などの個人情報を特定するのに使用される場合があります。個人情報を守るために、Safariでは既知のトラッカーに対してIPアドレスを非公開にすることができます。");
                paragrafo(&mut y, &d);
                let lm = aj_txt("Learn more…", "詳しい情報…");
                let bw = text_w(tf("ajCorpo"), &lm) + 4.0;
                text(&lm, tf("ajCorpo"), rf(ctl_l, y, ctl_l + bw, y + 18.0), t_b);
                hit(rf(ctl_l, y, ctl_l + bw, y + 18.0), Acao::Ajuste(1115));
                y += 20.0;
            }
            y += 8.0;
            check_rot(&mut y, &aj_txt("Cookies and website data", "CookieとWebサイトのデータ"), &aj_txt("Block all cookies", "すべてのCookieをブロック"), aj.bloquear_cookies, 1111);
            {
                let rot = aj_txt("Manage Website Data…", "Webサイトデータを管理…");
                let bw = (text_w(tf("ajCorpoC"), &rot) + 22.0).max(60.0);
                let bt = y + (26.0 - alt_ctl) / 2.0;
                botao(rf(ctl_l, bt, ctl_l + bw, bt + alt_ctl), &rot, 1112, true);
                y += 32.0;
            }
            check_rot(&mut y, &aj_txt("Apple Pay and Apple Card", "Apple PayおよびApple Card"), &aj_txt("Allow websites to check for Apple Pay and Apple Card", "Apple PayおよびApple Cardの確認をWebサイトに許可"), aj.apple_pay, 1113);
            {
                let d = aj_txt("You can make purchases on the web using Apple Pay on iPhone or Apple Watch…", "iPhoneまたはApple WatchのApple PayおよびApple Cardを使って支払いを確定することで、Webでの買い物ができます。");
                paragrafo(&mut y, &d);
                y += 2.0;
            }
            y += 10.0;
            check_rot(&mut y, &aj_txt("Web advertising", "Web広告"), &aj_txt("Allow privacy-preserving measurement of ad effectiveness", "広告の有効性のプライバシー保護測定を許可"), aj.medicao_anuncios, 1114);
            {
                let rot = aj_txt("About Safari & Privacy…", "Safariとプライバシーについて…");
                let bw = (text_w(tf("ajCorpoC"), &rot) + 22.0).max(60.0);
                let rr = size().width - 56.0;
                let bt = y + (30.0 - alt_ctl) / 2.0;
                botao(rf(rr - bw, bt, rr, bt + alt_ctl), &rot, 1115, true);
                y += 32.0;
            }
        }
        4 => {
            // Perfis no Safari 26: sem perfis extras, a tela de apresentacao com "Comecar a usar Perfis";
            // com perfis, a lista a esquerda (com + e -) e o editor do perfil a direita (abas Geral/Extensoes,
            // nome, simbolo, cor, favoritos e o que abrem janelas e abas novas).
            let perfis = dados::perfis();
            if !*SEL_PERFIL_INIT.get() {
                *SEL_PERFIL_INIT.get() = true;
                *SEL_PERFIL.get() = perfis.iter().position(|p| *p == a().perfil).unwrap_or(0);
            }
            let sel = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            *SEL_PERFIL.get() = sel;
            if perfis.len() <= 1 {
                let cx = (corpo.left + corpo.right) / 2.0;
                let desenha_sf = |sym: &str, r: RectF, c: Cor| -> bool {
                    unsafe { match rt().CreateSolidColorBrush(&c, None) { Ok(br) => comum::simbolo::draw(rt(), sym, r, &br), Err(_) => false } }
                };
                let c_ic = col(t_g.r, t_g.g, t_g.b, 0.82);
                let iy = y + 4.0;
                // os três com a mesma altura visual (24 px) e centros alinhados, como no Safari do Mac
                desenha_sf("person.fill", rf(cx - 43.0, iy, cx - 19.0, iy + 24.0), c_ic);
                desenha_sf("lanyardcard.fill", rf(cx - 9.0, iy, cx + 9.0, iy + 24.0), c_ic);
                desenha_sf("graduationcap.fill", rf(cx + 17.0, iy, cx + 47.0, iy + 24.0), c_ic);
                y = iy + 46.0;
                let largura = (corpo.right - corpo.left - 140.0).min(540.0);
                let xl = cx - largura / 2.0;
                let xr = cx + largura / 2.0;
                {
                    let par = |y: &mut f32, s: &str| {
                        let alt = 15.0 * ((text_w(tf("ajWrap"), s) / (largura - 8.0)).ceil().max(1.0));
                        text(s, tf("ajWrap"), rf(xl, *y, xr, *y + alt), t_c);
                        *y += alt + 9.0;
                    };
                    par(&mut y, &aj_txt("Profiles let you keep your personal browsing separate from browsing for work, school, or other themes.", "プロファイルを使用すると、個人用の閲覧環境と仕事用や学校用などのテーマ別の閲覧環境を分けることができます。"));
                    par(&mut y, &aj_txt("History, cookies and website data are kept separate for each profile. You can also manage profiles and extensions individually.", "履歴、Cookie、およびWebサイトのデータは、使用しているプロファイルに基づいて分離されます。プロファイルと機能拡張を個別に管理することもできます。"));
                    par(&mut y, &aj_txt("Bookmarks and favorites are created automatically in the “Personal” profile. You can name the second profile, give it an icon and colour, and set a custom Favorites folder.", "ブックマークとお気に入りは、“個人用”プロファイルに自動的に作成されます。2番目のプロファイルには名前を付けるか、アイコンを付けたり色を付けたりすることができます。また、カスタムの“お気に入り”フォルダを設定することもできます。"));
                }
                {
                    let lm = aj_txt("Learn more…", "詳しい情報…");
                    let bw = text_w(tf("ajCorpo"), &lm) + 4.0;
                    text(&lm, tf("ajCorpo"), rf(xl, y - 6.0, xl + bw, y + 10.0), t_b);
                    hit(rf(xl, y - 6.0, xl + bw, y + 12.0), Acao::Ajuste(1360));
                    y += 10.0;
                }
                {
                    let rot = aj_txt("Get Started with Profiles", "プロファイルを使い始める");
                    let bw = (text_w(tf("ajCorpoC"), &rot) + 36.0).max(132.0);
                    let bt = y + 5.0;
                    botao_primario(rf(cx - bw / 2.0, bt, cx + bw / 2.0, bt + alt_ctl), &rot, 1300);
                    y = bt + alt_ctl + 16.0;
                }
                let mut fy = y;
                if !a().chrome_perfis.is_empty() {
                    let rot_imp = aj_txt("Import from Google Chrome…", "Google Chromeから読み込む…");
                    let bwi = (text_w(tf("ajCorpoC"), &rot_imp) + 22.0).min(corpo.right - corpo.left - 80.0).max(60.0);
                    let rr = size().width - 56.0;
                    let bt = fy + (26.0 - alt_ctl) / 2.0;
                    botao(rf(rr - bwi, bt, rr, bt + alt_ctl), &rot_imp, 1370, true);
                    fy += 26.0;
                }
                if !a().aviso_import.is_empty() {
                    let s_ = a().aviso_import.clone();
                    y = fy + 16.0;
                    nota(&mut y, &s_);
                    fy = y;
                }
                y = fy + 4.0;
            } else {
                let top = y;
                let larg = size().width - 48.0;
                let h_b = 300.0f32;
                let be = rf(24.0, top, 24.0 + 206.0, top + h_b);
                let bd = rf(be.right + 10.0, top, 24.0 + larg, top + h_b);
                caixa_fundo(be);
                caixa_fundo(bd);
                let desenha_sf = |sym: &str, r: RectF, c: Cor| -> bool {
                    unsafe { match rt().CreateSolidColorBrush(&c, None) { Ok(br) => comum::simbolo::draw(rt(), sym, r, &br), Err(_) => false } }
                };
                // lista de perfis na caixa da esquerda
                let barra = 24.0;
                let lista = rf(be.left + 2.0, be.top + 3.0, be.right - 2.0, be.bottom - barra - 1.0);
                push_clip(lista);
                let linha_h = 27.0;
                for (i, nome) in perfis.iter().enumerate() {
                    if i >= 9 {
                        break;
                    }
                    let ry = lista.top + i as f32 * linha_h;
                    let rr = rf(be.left + 4.0, ry, be.right - 5.0, ry + 25.0);
                    let escolhido = i == sel;
                    let ativo_ = escolhido && !inativa;
                    if escolhido {
                        fill(rr, if inativa { if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.07) } } else { t_b }, 4.5);
                    } else if quente(&rr) && !inativa {
                        fill(rr, if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.04) }, 4.5);
                    }
                    let meta = dados::perfil_meta(nome);
                    let c_txt = if ativo_ { rgb(255, 255, 255, 1.0) } else { t_c };
                    let ic_r = rf(rr.left + 6.0, ry + 5.0, rr.left + 22.0, ry + 21.0);
                    if !desenha_sf(&meta.icone, ic_r, c_txt) {
                        text(&nome.chars().next().unwrap_or('?').to_string(), tf("ajCorpoCB"), ic_r, c_txt);
                    }
                    let vis = perfil_exibir_lista(nome);
                    text(&vis, aj_fonte_texto(&vis, rr.right - rr.left - 32.0), rf(rr.left + 28.0, ry, rr.right - 4.0, ry + 25.0), c_txt);
                    hit(rr, Acao::Ajuste(1302 + i as u16));
                }
                pop_clip();
                // barra de baixo da lista: + (criar perfil) e - (apagar o selecionado)
                let ry = be.bottom - barra;
                fill(rf(be.left + 1.0, ry, be.right - 1.0, ry + 1.0), if e { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.08) }, 0.0);
                fill(rf(be.left + 1.0, ry + 1.0, be.right - 1.0, be.bottom - 1.0), if e { col(0.0, 0.0, 0.0, 0.15) } else { col(0.0, 0.0, 0.0, 0.035) }, 0.0);
                for (j, gl) in ["+", "−"].iter().enumerate() {
                    let br = rf(be.left + 3.0 + j as f32 * 30.0, ry + 2.0, be.left + 31.0 + j as f32 * 30.0, be.bottom - 3.0);
                    let desab = j == 1 && (perfis[sel] == "Personal" || perfis[sel] == a().perfil);
                    if quente(&br) && !inativa && !desab {
                        fill(br, if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.06) }, 4.0);
                    }
                    text(gl, tf("ajCorpoC"), br, if desab { col(t_g.r, t_g.g, t_g.b, 0.45) } else { t_c });
                    hit(br, Acao::Ajuste(if j == 0 { 1300 } else { 1301 }));
                }
                // abas "Geral" / "Extensoes" por cima da borda de cima da caixa da direita, centradas
                let seg_w = 140.0;
                let seg_h = 24.0;
                let scx = (bd.left + bd.right) / 2.0;
                let seg = rf(scx - seg_w / 2.0, top - 11.0, scx + seg_w / 2.0, top - 11.0 + seg_h);
                fill(seg, if e { col(0.0, 0.0, 0.0, 0.24) } else { col(0.0, 0.0, 0.0, 0.07) }, 6.0);
                let tab = *PROF_TAB.get();
                for j in 0..2u8 {
                    let sr = rf(seg.left + j as f32 * seg_w / 2.0 + 1.5, seg.top + 1.5, seg.left + (j as f32 + 1.0) * seg_w / 2.0 - 1.5, seg.bottom - 1.5);
                    if tab == j {
                        fill(sr, if e { rgb(96, 96, 100, 1.0) } else { rgb(255, 255, 255, 1.0) }, 5.0);
                        if !e {
                            stroke_rect(rf(sr.left + 0.5, sr.top + 0.5, sr.right - 0.5, sr.bottom - 0.5), col(0.0, 0.0, 0.0, 0.08), 4.5, 0.6);
                        }
                    }
                    let rot_t = if j == 0 { aj_txt("General", "一般") } else { aj_txt("Extensions", "機能拡張") };
                    text(&rot_t, if tab == j { tf("ajCorpoCB") } else { tf("ajCorpoC") }, sr, t_c);
                    hit(sr, Acao::Ajuste(1315 + j as u16));
                }
                let nome_sel = &perfis[sel];
                let meta = dados::perfil_meta(nome_sel);
                if tab == 0 {
                    let rl = bd.left + 226.0;
                    let cl = bd.left + 238.0;
                    let cr = (bd.left + 448.0).min(bd.right - 20.0);
                    let mut ry = top + 28.0;
                    let step = 29.0;
                    // Nome: campo de texto (o EDIT nativo do Windows fica por cima quando esta editando)
                    let rot_nome = aj_txt("Name", "名前");
                    text(&format!("{rot_nome}:"), aj_fonte_rotulo(&rot_nome, 200.0), rf(bd.left + 12.0, ry, rl, ry + 24.0), t_c);
                    let f = rf(cl, ry + 1.0, cr, ry + 1.0 + pop_h);
                    fill(f, if e { col(1.0, 1.0, 1.0, 0.10) } else { rgb(255, 255, 255, 1.0) }, if vidro { 11.0 } else { 5.5 });
                    stroke_rect(rf(f.left + 0.5, f.top + 0.5, f.right - 0.5, f.bottom - 0.5), if nome_sel == "Personal" { if e { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.12) } } else { t_b }, if vidro { 10.5 } else { 5.0 }, 1.2);
                    let vis_nome = perfil_exibir(nome_sel);
                    text(&vis_nome, aj_fonte_texto(&vis_nome, f.right - f.left - 18.0), rf(f.left + 9.0, f.top, f.right - 9.0, f.bottom), if nome_sel == "Personal" { t_g } else { t_c });
                    hit(f, Acao::Ajuste(1320));
                    ry += step;
                    // Simbolo: botoes redondos. O escolhido fica com o anel do circulo e o proprio simbolo
                    // na cor de destaque (sem preencher o circulo); "…" (SF Symbol ellipsis) abre o seletor
                    let rot_ic = aj_txt("Symbol", "記号");
                    text(&format!("{rot_ic}:"), aj_fonte_rotulo(&rot_ic, 200.0), rf(bd.left + 12.0, ry, rl, ry + 26.0), t_c);
                    let mut ix = cl;
                    let cur_i = perfil_icone_indice(&meta.icone);
                    let mut visiveis: Vec<usize> = vec![0, 1, 2, 3, 4];
                    if !visiveis.contains(&cur_i) {
                        visiveis.pop();
                        visiveis.push(cur_i);
                    }
                    for k in visiveis.iter() {
                        let cr_ = rf(ix, ry + 2.0, ix + 24.0, ry + 26.0);
                        let escolhido = *k == cur_i;
                        let bg = if e {
                            col(1.0, 1.0, 1.0, if quente(&cr_) { 0.14 } else { 0.08 })
                        } else {
                            col(0.0, 0.0, 0.0, if quente(&cr_) { 0.10 } else { 0.06 })
                        };
                        circle(centro(&cr_), 12.0, bg, true, 0.0);
                        let accent = if inativa { t_g } else { t_b };
                        if escolhido {
                            circle(centro(&cr_), 11.3, accent, false, 1.6);
                        }
                        let cc = if escolhido { accent } else { t_c };
                        if !desenha_sf(PERFIS_ICONES[*k].0, rf(cr_.left + 5.0, cr_.top + 5.0, cr_.right - 5.0, cr_.bottom - 5.0), cc) {
                            text("•", tf("ajCorpoC"), cr_, cc);
                        }
                        hit(cr_, Acao::Ajuste(1750 + *k as u16));
                        ix += 30.0;
                    }
                    {
                        let cr_ = rf(ix, ry + 2.0, ix + 24.0, ry + 26.0);
                        let hov_ = quente(&cr_) && !inativa;
                        let bg_ = if e { col(1.0, 1.0, 1.0, if hov_ { 0.16 } else { 0.10 }) } else { col(0.0, 0.0, 0.0, if hov_ { 0.12 } else { 0.08 }) };
                        circle(centro(&cr_), 12.0, bg_, true, 0.0);
                        let ce = if e { rgb(230, 230, 234, 1.0) } else { rgb(70, 70, 74, 1.0) };
                        if !desenha_sf("ellipsis", rf(cr_.left + 4.0, cr_.top + 8.0, cr_.right - 4.0, cr_.bottom - 8.0), ce) {
                            text("…", tf("ajCorpoCB"), cr_, ce);
                        }
                        *ICONE_PICKER_ANCORA.get() = cr_;
                        hit(cr_, Acao::Ajuste(1327));
                    }
                    ry += step + 2.0;
                    // Cor: amostra da cor do perfil
                    let rot_cor = aj_txt("Colour", "カラー");
                    text(&format!("{rot_cor}:"), aj_fonte_rotulo(&rot_cor, 200.0), rf(bd.left + 12.0, ry, rl, ry + 24.0), t_c);
                    let sw = rf(cl, ry + 1.0, cl + 26.0, ry + 1.0 + pop_h);
                    let c_cor = col(((meta.cor >> 16) & 255) as f32 / 255.0, ((meta.cor >> 8) & 255) as f32 / 255.0, (meta.cor & 255) as f32 / 255.0, 1.0);
                    fill(sw, c_cor, 5.0);
                    stroke_rect(rf(sw.left + 0.5, sw.top + 0.5, sw.right - 0.5, sw.bottom - 0.5), col(0.0, 0.0, 0.0, 0.18), 4.5, 0.8);
                    hit(sw, Acao::Ajuste(1328));
                    ry += step;
                    // pop-ups: Favoritos, o que abre em janelas novas e em abas novas
                    let popup_row = |ry: f32, rot: &str, valor: &str, id: u16| {
                        let rr = format!("{rot}:");
                        text(&rr, aj_fonte_rotulo(&rr, 200.0), rf(bd.left + 12.0, ry, rl, ry + 24.0), t_c);
                        popup_mini(rf(cl, ry, cr, ry + pop_h), valor, id, true);
                    };
                    let fav_nome = if !meta.favoritos.is_empty() { meta.favoritos.clone() } else { aj_txt("Favorites", "お気に入り") };
                    popup_row(ry, &aj_txt("Favorites", "お気に入り"), &fav_nome, 1329);
                    ry += step;
                    let janela = if meta.janela.is_empty() { if aj.abrir_com == "sessao" { "sessao" } else { "inicio" } } else { meta.janela.as_str() };
                    let janela_rot = if janela == "sessao" { aj_txt("All windows from last session", "前回のセッションのすべてのウインドウ") } else { aj_txt("Start Page", "スタートページ") };
                    popup_row(ry, &aj_txt("New windows open with", "新規ウインドウを開く場合"), &janela_rot, 1330);
                    ry += step;
                    let aba = if meta.aba.is_empty() { aj.abrir_aba.as_str() } else { meta.aba.as_str() };
                    let aba_rot = match aba {
                        "vazia" => aj_txt("Empty Page", "空のページ"),
                        "home" => aj_txt("Homepage", "ホームページ"),
                        _ => aj_txt("Start Page", "スタートページ"),
                    };
                    popup_row(ry, &aj_txt("New tabs open with", "新規タブを開く場合"), &aba_rot, 1331);
                } else {
                    // Extensoes do perfil selecionado (le a fotografia real daquele perfil)
                    let mut ey = top + 30.0;
                    text(&aj_txt("Extensions for this profile", "このプロファイルの機能拡張"), tf("ajCorpoB"), rf(bd.left + 18.0, ey, bd.right - 18.0, ey + 20.0), t_c);
                    ey += 24.0;
                    let exts = dados::com_perfil(nome_sel, || crate::extensoes::ler_snapshot_ext());
                    if exts.is_empty() {
                        text(&aj_txt("No Extensions", "機能拡張なし"), tf("ajCorpo"), rf(bd.left + 18.0, ey, bd.right - 18.0, ey + 20.0), t_g);
                        ey += 24.0;
                    } else {
                        for x in exts.iter().take(7) {
                            let cb = rf(bd.left + 18.0, ey + 5.0, bd.left + 32.0, ey + 19.0);
                            if x.ativa { marca(cb); } else { caixa_vazia(cb); }
                            text(&x.nome, aj_fonte_texto(&x.nome, bd.right - bd.left - 64.0), rf(bd.left + 40.0, ey, bd.right - 18.0, ey + 24.0), t_c);
                            ey += 24.0;
                        }
                    }
                    text(&aj_txt("Manage extensions for this profile in its window.", "このプロファイルの機能拡張は、そのプロファイルのウインドウで管理できます。"), tf("ajWrap"), rf(bd.left + 18.0, ey + 6.0, bd.right - 18.0, ey + 40.0), t_g);
                }
                let mut ry_b = top + h_b + 8.0;
                // WacOS: abrir uma janela com o perfil selecionado; e importar do Chrome (se houver perfis)
                let rot_open = aj_txt("Open in New Window", "新規ウインドウで開く");
                let bwo = (text_w(tf("ajCorpoC"), &rot_open) + 22.0).max(60.0);
                let bt = ry_b + (26.0 - alt_ctl) / 2.0;
                botao(rf(24.0, bt, 24.0 + bwo, bt + alt_ctl), &rot_open, 1372, true);
                if !a().chrome_perfis.is_empty() {
                    let rot_imp = aj_txt("Import from Google Chrome…", "Google Chromeから読み込む…");
                    let bwi = (text_w(tf("ajCorpoC"), &rot_imp) + 22.0).max(60.0);
                    let rr = size().width - 56.0;
                    botao(rf(rr - bwi, bt, rr, bt + alt_ctl), &rot_imp, 1370, true);
                }
                ry_b += 26.0;
                if !a().aviso_import.is_empty() {
                    let s_ = a().aviso_import.clone();
                    y = ry_b + 16.0;
                    nota(&mut y, &s_);
                    ry_b = y;
                }
                y = ry_b + 6.0;
            }
        }
        5 => {
            // Extensoes como no Safari 26/Ventura (captura 774x591): duas caixas de 446 px de altura
            // (lista a esquerda 208 px, detalhe a direita), linhas de 40 px com caixa de selecao 14 pt,
            // icone real 24 px na lista e 54 px no detalhe; titulo 15 pt semibold e corpo 13/11 pt.
            // A janela de Ajustes nao tem motor WebView2: le a fotografia real gravada pelo navegador
            // (extensoes_estado.txt) e manda comandos para a janela do perfil.
            let top = y;
            let largura_total = size().width - 40.0;
            let h_b = 446.0;
            let be = rf(20.0, top, 20.0 + 208.0, top + h_b);
            let bd = rf(be.right + 10.0, top, 20.0 + largura_total, top + h_b);
            caixa_fundo(be);
            caixa_fundo(bd);
            let exts = crate::extensoes::ler_snapshot_ext();
            if exts.is_empty() {
                let msg = if a().privado { aj_txt("Extensions are off in Private Browsing", "プライベートブラウズでは機能拡張はオフです") } else { aj_txt("No Extensions", "機能拡張なし") };
                text(&msg, tf("ajCorpoCB"), rf(bd.left + 12.0, bd.top, bd.right - 12.0, bd.bottom), t_c);
            } else {
                let sel = (*SEL_EXT.get()).min(exts.len() - 1);
                *SEL_EXT.get() = sel;
                push_clip(rf(be.left + 2.0, be.top + 4.0, be.right - 2.0, be.bottom - 4.0));
                for (i, x) in exts.iter().take(11).enumerate() {
                    let ry = be.top + 4.0 + i as f32 * 40.0;
                    let rr = rf(be.left + 1.0, ry, be.right - 3.0, ry + 39.0);
                    let escolhido = i == sel;
                    let ativo_ = escolhido && !inativa;
                    if escolhido {
                        fill(rr, if inativa { if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.07) } } else { t_b }, 5.0);
                    } else if quente(&rr) && !inativa {
                        fill(rr, if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.04) }, 5.0);
                    }
                    let c_txt = if ativo_ { rgb(255, 255, 255, 1.0) } else { t_c };
                    // caixa de selecao 14 pt a esquerda (liga/desliga)
                    let cb = rf(rr.left + 14.0, ry + 13.0, rr.left + 28.0, ry + 27.0);
                    if x.ativa {
                        if ativo_ {
                            fill(cb, rgb(255, 255, 255, 1.0), 3.5);
                            comum::app2d::polyline(&[pt(cb.left + 3.36, ry + 20.28), pt(cb.left + 6.02, ry + 23.08), pt(cb.left + 10.78, ry + 16.64)], t_b, 1.9, false);
                        } else {
                            marca(cb);
                        }
                    } else if ativo_ {
                        stroke_rect(inflate(cb, -0.5), rgb(255, 255, 255, 0.85), 3.0, 1.0);
                    } else {
                        caixa_vazia(cb);
                    }
                    // icone real 24 px (PNG do manifest); letra inicial se nao houver
                    let ir = rf(rr.left + 34.0, ry + 8.0, rr.left + 58.0, ry + 32.0);
                    let mut pintou = false;
                    if let Some(png) = &x.icone {
                        if let Some(b) = bitmap((chave_dom(&x.id), 3), png) {
                            desenha_bmp(&b, ir, 1.0);
                            pintou = true;
                        }
                    }
                    if !pintou {
                        fill(ir, if ativo_ { rgb(255, 255, 255, 0.22) } else if e { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.06) }, 5.0);
                        text(&x.nome.chars().next().unwrap_or('?').to_string(), tf("ajCorpoCB"), ir, c_txt);
                    }
                    let tx_nome = rr.left + 66.0;
                    text(&x.nome, aj_fonte_texto(&x.nome, rr.right - tx_nome - 4.0), rf(tx_nome, ry, rr.right - 4.0, ry + 39.0), c_txt);
                    hit(rr, Acao::Ajuste(1180 + i as u16));
                    hit(rf(cb.left - 3.0, ry, cb.right + 4.0, ry + 39.0), Acao::Ajuste(1460 + i as u16));
                }
                pop_clip();
                let x = &exts[sel];
                push_clip(rf(bd.left + 2.0, bd.top + 2.0, bd.right - 2.0, bd.bottom - 2.0));
                // detalhe: icone 54 px, titulo 15 pt semibold, versao/provedor 11 pt, descricao 13 pt
                let icx = rf(bd.left + 12.0, bd.top + 14.0, bd.left + 66.0, bd.top + 68.0);
                let mut pintou_ic = false;
                if let Some(png) = &x.icone {
                    if let Some(b) = bitmap((chave_dom(&x.id), 3), png) {
                        desenha_bmp(&b, icx, 1.0);
                        pintou_ic = true;
                    }
                }
                if !pintou_ic {
                    fill(icx, if e { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.06) }, 11.0);
                    text(&x.nome.chars().next().unwrap_or('?').to_string(), tf("ajTitulo15B"), icx, t_c);
                }
                let tx = icx.right + 12.0;
                // titulo 15 pt semibold; versao/provedor 11 pt cinza na mesma linha (ou na linha de baixo se nao couber)
                let nome_w = text_w(tf("ajTitulo15B"), &x.nome);
                text(&x.nome, tf("ajTitulo15B"), rf(tx, icx.top - 2.0, bd.right - 14.0, icx.top + 18.0), t_c);
                let mut sub = String::new();
                if !x.versao.is_empty() {
                    sub.push_str(&format!("{} {}", t("Version"), x.versao));
                }
                if !x.autor.is_empty() {
                    if !sub.is_empty() {
                        sub.push(' ');
                    }
                    sub.push_str(&format!("({}: {})", aj_txt("Provided by", "提供元"), x.autor));
                }
                let disp = bd.right - 14.0 - tx;
                let mut linha_desc = icx.top + 23.0;
                if !sub.is_empty() {
                    if nome_w + 8.0 + text_w(tf("ajPeqL"), &sub) <= disp {
                        text(&sub, tf("ajPeqL"), rf(tx + nome_w + 8.0, icx.top - 1.0, bd.right - 14.0, icx.top + 19.0), t_g);
                    } else {
                        text(&sub, aj_fonte_texto(&sub, disp), rf(tx, icx.top + 18.0, bd.right - 14.0, icx.top + 33.0), t_g);
                        linha_desc = icx.top + 38.0;
                    }
                }
                let mut abaixo = linha_desc;
                if !x.descricao.is_empty() {
                    let wdesc = disp;
                    let alt_d = 17.0 * ((text_w(tf("wrap"), &x.descricao) / (wdesc - 2.0)).ceil().max(1.0)).min(3.0);
                    text(&x.descricao, tf("wrap"), rf(tx, linha_desc, bd.right - 14.0, linha_desc + alt_d), t_c);
                    abaixo = linha_desc + alt_d;
                }
                let mut bx = bd.left + 12.0;
                let by = abaixo.max(icx.top + 44.0) + 8.0;
                let rot_del = if x.ativa { aj_txt("Uninstall", "アンインストール") } else { aj_txt("Remove", "削除") };
                let bw_del = (text_w(tf("ajCorpoC"), &rot_del) + 22.0).max(60.0);
                botao(rf(bx, by, bx + bw_del, by + alt_ctl), &rot_del, 1410 + sel as u16, true);
                bx += bw_del + 8.0;
                if x.opcoes.is_some() {
                    let rot_op = aj_txt("Options…", "オプション…");
                    let bw_op = (text_w(tf("ajCorpoC"), &rot_op) + 22.0).max(60.0);
                    botao(rf(bx, by, bx + bw_op, by + alt_ctl), &rot_op, 1440 + sel as u16, true);
                }
                // separador e permissoes reais do manifest
                let sep = by + alt_ctl + 10.0;
                fill(rf(bd.left + 12.0, sep, bd.right - 12.0, sep + 1.0), if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.08) }, 0.0);
                let mut py = sep + 10.0;
                text(&aj_txt("Permissions:", "アクセス権:"), tf("ajCorpoB"), rf(bd.left + 14.0, py, bd.right - 14.0, py + 18.0), t_c);
                py += 24.0;
                let ps = ext_permissoes_agrupadas(&x.pasta);
                if ps.is_empty() {
                    text(&aj_txt("No special permissions", "特別なアクセス権はありません。"), tf("ajCorpo"), rf(bd.left + 14.0, py, bd.right - 14.0, py + 20.0), t_g);
                } else {
                    for (titulo, desc) in ps.iter().take(4) {
                        if py + 34.0 > bd.bottom - 6.0 {
                            break;
                        }
                        text(&format!("• {titulo}"), tf("ajCorpoB"), rf(bd.left + 14.0, py, bd.right - 14.0, py + 18.0), t_c);
                        py += 19.0;
                        let wd = bd.right - 14.0 - (bd.left + 24.0);
                        let alt_d = 15.0 * ((text_w(tf("ajWrap"), desc) / (wd - 2.0)).ceil().max(1.0));
                        let mostra_ate = (bd.bottom - 6.0).max(py);
                        if py + 14.0 <= mostra_ate {
                            text(desc, tf("ajWrap"), rf(bd.left + 24.0, py, bd.right - 14.0, (py + alt_d).min(mostra_ate)), t_g);
                        }
                        py += alt_d + 10.0;
                    }
                }
                pop_clip();
            }
            y = top + h_b + 8.0;
            // rodape igual ao do Safari (referencia): caixa de selecao a esquerda, botao de acao a direita
            // encostado no "?" de ajuda
            let cb = rf(20.0, y + 5.0, 34.0, y + 19.0);
            if aj.compartilhar_dispositivos { marca(cb); } else { caixa_vazia(cb); }
            let rot_sh = aj_txt("Share across devices", "デバイス間で共有");
            text(&rot_sh, tf("ajCorpo"), rf(cb.right + 8.0, y, 320.0, y + 24.0), t_c);
            hit(rf(cb.left - 3.0, y, 320.0, y + 24.0), Acao::Ajuste(1171));
            let bot = aj_txt("Add Extension…", "機能拡張を追加…");
            let bw = (text_w(tf("ajCorpoC"), &bot) + 22.0).max(60.0);
            let rr = size().width - 56.0;
            let bt = y + (26.0 - alt_ctl) / 2.0;
            botao(rf(rr - bw, bt, rr, bt + alt_ctl), &bot, 1172, true);
            y += 26.0;
            if !a().aviso_ext.is_empty() {
                let s_ = a().aviso_ext.clone();
                y += 16.0;
                nota(&mut y, &s_);
            }
        }
        6 => {
            let vin = dados::vinculo();
            let ligado = !vin.pasta.is_empty();
            let quando = if vin.ultimo > 0 { format!("{} {}", t("Last synced:"), data_de(vin.ultimo)) } else { String::new() };
            caixa(
                &mut y,
                &t("Sync with Google Chrome"),
                &[
                    Linha { rot: t("Chrome profile"), sub: quando, icone: None, ctls: vec![(if ligado { vin.nome.clone() } else { t("None") }, 19)], pasta: false, pasta_dl: false },
                    ln(t("Bookmarks"), b(vin.favoritos), 20),
                    ln(t("History"), b(vin.historico), 21),
                    ln(t("Extensions"), b(vin.extensoes), 22),
                    ln(t("Sync now"), if ligado { format!("!{}", t("Sync Now")) } else { String::new() }, 23),
                ],
            );
            if !a().aviso_import.is_empty() {
                let s_ = format!("{} {}", t("Synced:"), a().aviso_import);
                nota(&mut y, &s_);
            }
            nota(&mut y, &t("Safari brings what's new in the linked Chrome profile every time it opens: bookmarks, sites visited and extensions. Nothing is deleted and nothing is sent back to Chrome. Passwords and cookies stay in Chrome."));
        }
        8 => {
            rotulo_grupo(y, &aj_txt("AutoFill web forms", "自動入力Webフォーム"), 26.0);
            let ed = aj_txt("Edit…", "編集…");
            linha_check(&mut y, &aj_txt("Using information from my contacts", "連絡先の情報を使用"), aj.autofill_contatos, 1120, Some((&ed, 1121, 64.0)));
            linha_check(&mut y, &aj_txt("User names and passwords", "ユーザ名とパスワード"), aj.autofill_senhas, 32, Some((&ed, 1122, 64.0)));
            linha_check(&mut y, &aj_txt("Credit cards", "クレジットカード"), aj.autofill_cartoes, 1123, Some((&ed, 1124, 64.0)));
            linha_check(&mut y, &aj_txt("Other forms", "その他のフォーム"), aj.autofill_geral, 33, Some((&ed, 1125, 64.0)));
            y += 4.0;
        }
        9 => {
            // Senhas: duas caixas como no Safari do Ventura (lista a esquerda, detalhe a direita) e as
            // acoes que o WacOS ja tem para as senhas guardadas pelo motor.
            let top = y;
            let larg = size().width - 48.0;
            let bx_e = rf(24.0, top, 24.0 + 236.0, top + 350.0);
            let bx_d = rf(24.0 + 236.0 + 10.0, top, 24.0 + larg, top + 350.0);
            caixa_fundo(bx_e);
            caixa_fundo(bx_d);
            let pesq = rf(bx_e.left + 10.0, bx_e.top + 10.0, bx_e.right - 10.0, bx_e.top + 32.0);
            fill(pesq, if e { col(0.0, 0.0, 0.0, 0.25) } else { col(1.0, 1.0, 1.0, 0.75) }, 5.0);
            stroke_rect(rf(pesq.left + 0.5, pesq.top + 0.5, pesq.right - 0.5, pesq.bottom - 0.5), t_g, 5.0, 0.8);
            text(&aj_txt("Search", "検索"), tf("ajCorpo"), rf(pesq.left + 9.0, pesq.top, pesq.right - 8.0, pesq.bottom), t_g);
            text(aj_txt("Security Recommendations", "セキュリティに関する勧告").as_str(), tf("ajPeqL"), rf(bx_e.left + 10.0, bx_e.top + 40.0, bx_e.right - 10.0, bx_e.top + 56.0), t_g);
            text(aj_txt("No Saved Passwords", "保存済みパスワードなし").as_str(), tf("ajCorpo"), rf(bx_e.left + 10.0, bx_e.top + 64.0, bx_e.right - 10.0, bx_e.top + 82.0), t_g);
            text(aj_txt("All Passwords", "すべてのパスワード").as_str(), tf("ajPeqL"), rf(bx_e.left + 10.0, bx_e.top + 92.0, bx_e.right - 10.0, bx_e.top + 108.0), t_g);
            let pe = rf(bx_e.left, bx_e.bottom - 24.0, bx_e.right, bx_e.bottom);
            fill(pe, if e { col(0.0, 0.0, 0.0, 0.15) } else { col(0.0, 0.0, 0.0, 0.04) }, 0.0);
            for (i, g_) in ["+", "−", "…"].iter().enumerate() {
                text(g_, tf("ajCorpoC"), rf(pe.left + i as f32 * 34.0, pe.top, pe.left + (i + 1) as f32 * 34.0, pe.bottom), t_c);
            }
            let ph = aj_txt("Search for or select an account to show details.", "詳細を表示するアカウントを検索または選択してください。");
            text(&ph, tf("ajCorpoC"), rf(bx_d.left + 16.0, bx_d.top, bx_d.right - 16.0, bx_d.bottom), t_g);
            y = top + 350.0 + 10.0;
            linha_check(&mut y, &aj_txt("Detect compromised passwords", "漏洩の危険があるパスワードを検出"), aj.alerta_vazamento, 1151, None);
            y += 14.0;
            nota(&mut y, &aj_txt("On Mac, passwords are securely monitored and Safari can warn you when a password appears in known data leaks.", "Macでは、パスワードを安全に監視して、既知の漏洩データの中にそのパスワードが存在する場合に警告することができます。"));
            caixa(&mut y, "", &[
                ln(aj_txt("Offer to save passwords", "パスワードの保存を提案"), b(aj.autofill_senhas), 32),
                ln(aj_txt("Remove all saved passwords", "保存済みのパスワードをすべて削除"), format!("!{}", t("Remove All…")), 34),
                ln(aj_txt("Remove all AutoFill data", "自動入力データをすべて削除"), format!("!{}", t("Remove All…")), 35),
            ]);
        }
        10 => {
            check_rot(&mut y, &aj_txt("Fraudulent sites", "詐欺サイト"), &aj_txt("Warn when visiting a fraudulent website", "詐欺Webサイトを閲覧しようとしたときに警告"), aj.aviso_fraude, 36);
            y += 10.0;
            check_rot(&mut y, &aj_txt("Web content", "Webコンテンツ"), &aj_txt("Enable JavaScript", "JavaScriptを有効にする"), aj.javascript, 37);
            y += 4.0;
        }
        11 => {
            // Websites no Safari 26 (capturas do usuario em 773x521): a caixa da esquerda tem o cabecalho
            // de secao "General" (nao clicavel, 11 pt cinza) e categorias com os icones reais do Safari
            // (28 px) em linhas de 39 px, com barra de rolagem; a direita, "Currently Open Websites" e
            // "Configured Websites", ligados aos dados reais do perfil.
            let cats: [(&str, &str, &str, u32); WEB_CATS_TOTAL] = [
                ("Reader", "リーダー", "▤", 0x2C2C2E),
                ("Content Blockers", "コンテンツブロッカー", "✓", 0x34C759),
                ("Auto-Play", "自動再生", "▶", 0xFF9F0A),
                ("Page Zoom", "ページの拡大/縮小", "+", 0xFF9F0A),
                ("Camera", "カメラ", "●", 0x8E8E93),
                ("Microphone", "マイク", "●", 0x8E8E93),
                ("Screen Sharing", "画面共有", "▢", 0x32ADE6),
                ("Location", "位置情報", "➤", 0x0A84FF),
                ("Downloads", "ダウンロード", "↓", 0x5E5CE6),
                ("Notifications", "通知", "●", 0xFF453A),
                ("Pop-up Windows", "ポップアップウインドウ", "▣", 0x8E8E93),
                ("Lockdown Mode", "ロックダウンモード", "✋", 0x0A84FF),
                ("Open Links With Profile", "プロファイルでリンクを開く", "⇥", 0x0A84FF),
            ];
            let ncats = web_cats_visiveis();
            let sel = (*SEL_SITE_CAT.get()).min(ncats - 1);
            *SEL_SITE_CAT.get() = sel;
            let top = y;
            let largura_total = size().width - 40.0;
            let h_b = 368.0;
            let be = rf(20.0, top, 20.0 + 240.0, top + h_b);
            let bd = rf(be.right + 3.0, top, 20.0 + largura_total, top + h_b);
            caixa_fundo(be);
            caixa_fundo(bd);
            // cabecalho de secao "General" (como no Safari 26): nao e item, nao recebe clique
            text(&aj_txt("General", "一般"), tf("ajPeqL"), rf(be.left + 15.0, be.top + 6.0, be.right - 10.0, be.top + 21.0), t_g);
            // lista rolavel de categorias: linhas de 39 px, icones de 28 px, texto 13 pt
            let view_top = be.top + 24.0;
            let view_bottom = be.bottom - 3.0;
            let view_h = view_bottom - view_top;
            let content_h = ncats as f32 * WEB_CAT_ROW_H;
            let max_scroll = (content_h - view_h).max(0.0);
            let scroll = (*WEB_CAT_SCROLL.get()).clamp(0.0, max_scroll);
            *WEB_CAT_SCROLL.get() = scroll;
            push_clip(rf(be.left + 2.0, view_top, be.right - 21.0, view_bottom));
            for (i, (en, jp, glyph, cor)) in cats.iter().take(ncats).enumerate() {
                let ry = view_top + i as f32 * WEB_CAT_ROW_H - scroll;
                if ry + 38.0 < view_top || ry > view_bottom {
                    continue;
                }
                let rr = rf(be.left + 1.0, ry, be.right - 21.0, ry + 38.0);
                let escolhido = i == sel;
                let ativo_ = escolhido && !inativa;
                if escolhido {
                    fill(rr, if inativa { if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.07) } } else { t_b }, 5.0);
                } else if quente(&rr) && !inativa {
                    fill(rr, if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.04) }, 5.0);
                }
                // icone real do Safari (PNG 64 px @2x desenhado a 28 px); se faltar, quadrado colorido + glyph
                let ic = rf(rr.left + 15.0, ry + 5.0, rr.left + 43.0, ry + 33.0);
                let bmp = WEB_ICONES.get(i).and_then(|png| bitmap((0x7FFF_FFE0 + i as u32, 9), png));
                if let Some(bmp) = bmp {
                    desenha_bmp(&bmp, ic, 1.0);
                } else {
                    let cg = col((cor >> 16 & 255) as f32 / 255.0, (cor >> 8 & 255) as f32 / 255.0, (cor & 255) as f32 / 255.0, 1.0);
                    fill(ic, cg, 7.0);
                    text(glyph, tf("ajCorpoCB"), ic, rgb(255, 255, 255, 1.0));
                }
                let nome = aj_txt(en, jp);
                let c_txt = if ativo_ { rgb(255, 255, 255, 1.0) } else { t_c };
                let tx = rr.left + 55.0;
                text(&nome, aj_fonte_texto(&nome, rr.right - tx - 4.0), rf(tx, ry, rr.right - 4.0, ry + 38.0), c_txt);
                hit(rr, Acao::Ajuste(1700 + i as u16));
            }
            pop_clip();
            // barra de rolagem (trilho discreto + polegar de 8 px), como na captura
            if max_scroll > 0.5 {
                let scx = be.right - 13.0;
                let track = rf(scx - 7.0, view_top + 2.0, scx + 7.0, view_bottom - 2.0);
                fill(track, if e { col(1.0, 1.0, 1.0, 0.04) } else { col(0.0, 0.0, 0.0, 0.035) }, 7.0);
                let th = ((view_h / content_h) * (track.bottom - track.top)).clamp(44.0, track.bottom - track.top);
                let ty = track.top + (scroll / max_scroll) * ((track.bottom - track.top) - th);
                fill(rf(scx - 4.0, ty, scx + 4.0, ty + th), if e { col(1.0, 1.0, 1.0, 0.34) } else { col(0.0, 0.0, 0.0, 0.30) }, 4.0);
            }
            let desc_ = match sel {
                0 => aj_txt("Use Reader automatically on the websites below:", "以下のWebサイトで自動的にリーダーを使用:"),
                1 => aj_txt("Use content blockers on the websites below:", "以下のWebサイトでコンテンツブロッカーを使用:"),
                2 => aj_txt("Allow Auto-Play on the websites below:", "以下のWebサイトで自動再生を使用:"),
                3 => aj_txt("Use page zoom on the websites below:", "以下のWebサイトでページの拡大/縮小を使用:"),
                4 => aj_txt("Allow the websites below to use the camera:", "以下のWebサイトでカメラを使用:"),
                5 => aj_txt("Allow the websites below to use the microphone:", "以下のWebサイトでマイクを使用:"),
                6 => aj_txt("Allow the websites below to share the screen:", "以下のWebサイトで画面共有を許可:"),
                7 => aj_txt("Allow the websites below to use your location:", "以下のWebサイトで位置情報を使用:"),
                8 => aj_txt("Allow websites to download files using the settings below:", "以下の設定を使用してWebサイトでのダウンロードを許可:"),
                9 => aj_txt("Allow the websites below to send notifications:", "以下のWebサイトで通知を許可:"),
                10 => aj_txt("Block or allow pop-up windows on the websites below:", "以下のWebサイトでポップアップウインドウを制御:"),
                11 => aj_txt("To enable Lockdown Mode protection for selected websites, turn on Lockdown Mode on this Mac:", "選択したWebサイトに対してロックダウンモード保護機能を有効にするには、このMacでロックダウンモードをオンにします："),
                _ => aj_txt("Open links from the websites below with a profile:", "以下のWebサイトのリンクを開くプロファイル:"),
            };
            let extra_desc = if sel == WEB_CAT_LOCKDOWN { 20.0 } else { 0.0 };
            if sel == WEB_CAT_LOCKDOWN {
                text(&desc_, tf("wrap"), rf(bd.left + 20.0, bd.top + 14.0, bd.right - 20.0, bd.top + 52.0), t_c);
            } else {
                text(&desc_, aj_fonte_texto(&desc_, bd.right - bd.left - 40.0), rf(bd.left + 20.0, bd.top + 14.0, bd.right - 20.0, bd.top + 34.0), t_c);
            }
            // Notifications: abaixo da lista fica o checkbox que permite/desliga o proprio pedido de permissao
            let extra_notif = if sel == 9 { 24.0 } else { 0.0 };
            let lista = rf(bd.left + 20.0, bd.top + 43.0 + extra_desc, bd.right - 20.0, bd.bottom - 50.0 - extra_notif);
            fill(lista, if e { col(0.0, 0.0, 0.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.02) }, 4.0);
            stroke_rect(inflate(lista, -0.5), if e { col(1.0, 1.0, 1.0, 0.07) } else { col(0.0, 0.0, 0.0, 0.10) }, 4.0, 1.0);
            let linhas = web_linhas_cat(sel);
            let n_ab = linhas.iter().filter(|(_, a)| *a).count();
            let sel_idx = *SEL_SITE_ROW.get();
            let tem_sel = sel_idx < linhas.len();
            if !tem_sel {
                *SEL_SITE_ROW.get() = usize::MAX;
            }
            if linhas.is_empty() {
                // lista vazia: mensagem centralizada em cinza, como "設定済みWebサイトなし" no Safari 26
                let cy = (lista.top + lista.bottom) / 2.0;
                text(&aj_txt("No Configured Websites", "設定済みWebサイトなし"), tf("ajCorpoC"), rf(lista.left + 10.0, cy - 10.0, lista.right - 10.0, cy + 10.0), t_g);
            } else {
                push_clip(rf(lista.left + 2.0, lista.top + 2.0, lista.right - 2.0, lista.bottom - 2.0));
                let pop_w = web_pop_w(sel);
                let desenha = |i: usize, ry: f32, linhas: &Vec<(String, bool)>| {
                    let site = &linhas[i].0;
                    let escolhido = tem_sel && i == sel_idx;
                    let ativo_ = escolhido && !inativa;
                    let rr = rf(lista.left + 4.0, ry, lista.right - 4.0, ry + 27.0);
                    if escolhido {
                        fill(rr, if inativa { if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.07) } } else { t_b }, 4.5);
                    } else if quente(&rr) && !inativa {
                        fill(rr, if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.04) }, 4.5);
                    }
                    let c_txt = if ativo_ { rgb(255, 255, 255, 1.0) } else { t_c };
                    let lim_txt = rr.right - pop_w - 8.0;
                    // ícone do site (16 px) antes do domínio, como no Safari 26; globo cinza quando o site
                    // ainda não tem favicon gravado em icones\<domínio>.png
                    let ic = rf(rr.left + 18.0, ry + 5.5, rr.left + 34.0, ry + 21.5);
                    if let Some(b) = icone_do_site(site, None) {
                        desenha_bmp(&b, ic, 1.0);
                    } else {
                        let cg = if ativo_ { rgb(255, 255, 255, 0.92) } else { t_g };
                        if !globe_wacos(ic, cg) {
                            glifo("\u{E774}", "i14", ic, cg);
                        }
                    }
                    let tx_site = rr.left + 38.0;
                    text(site, aj_fonte_texto(site, lim_txt - tx_site - 2.0), rf(tx_site, ry, lim_txt, ry + 27.0), c_txt);
                    hit(rf(rr.left, ry, rr.right - pop_w - 4.0, ry + 27.0), Acao::Ajuste(1620 + i as u16));
                    let valor = web_site_valor(sel, site, &aj);
                    let pt_ = ry + (27.0 - pop_h) / 2.0;
                    popup_mini(rf(rr.right - 4.0 - pop_w, pt_, rr.right - 4.0, pt_ + pop_h), &valor, 1500 + i as u16, true);
                };
                let mut usados = 0usize;
                let mut ry = lista.top + 4.0;
                if n_ab > 0 {
                    text(&aj_txt("Currently Open Websites", "現在開いているWebサイト"), tf("ajPeqL"), rf(lista.left + 10.0, ry, lista.right - 10.0, ry + 16.0), t_g);
                    ry = lista.top + 35.0;
                    let mostrar = n_ab.min(4);
                    for i in 0..mostrar {
                        desenha(i, ry, &linhas);
                        ry += 29.0;
                        usados += 1;
                    }
                }
                let n_conf = linhas.len() - n_ab;
                let mostrar_conf = n_conf.min(9usize.saturating_sub(usados));
                if mostrar_conf > 0 {
                    if n_ab > 0 {
                        ry += 6.0;
                    }
                    text(&aj_txt("Configured Websites", "設定済みのWebサイト"), tf("ajPeqL"), rf(lista.left + 10.0, ry, lista.right - 10.0, ry + 16.0), t_g);
                    ry += 31.0;
                    for j in 0..mostrar_conf {
                        let idx = n_ab + j;
                        desenha(idx, ry, &linhas);
                        ry += 29.0;
                    }
                }
                pop_clip();
            }
            // rodape da caixa da direita: botao Excluir e o padrao dos outros sites (centro a 28 px do fundo)
            let centro_rod = bd.bottom - 28.0;
            let by_del = centro_rod - alt_ctl / 2.0;
            let by_pop = centro_rod - pop_h / 2.0;
            if sel == 9 {
                let y_n = by_del - 26.0;
                let cb = rf(bd.left + 20.0, y_n + 5.0, bd.left + 34.0, y_n + 19.0);
                if aj.notificacoes_perguntar { marca(cb); } else { caixa_vazia(cb); }
                let rot_n = aj_txt("Allow websites to ask for permission to send notifications", "Webサイトによる通知の送信許可の要求を許可");
                text(&rot_n, aj_fonte_texto(&rot_n, bd.right - 20.0 - (cb.right + 8.0) - 2.0), rf(cb.right + 8.0, y_n, bd.right - 20.0, y_n + 24.0), t_c);
                hit(rf(cb.left - 3.0, y_n, bd.right - 20.0, y_n + 24.0), Acao::Ajuste(1382));
            }
            let configurado = tem_sel && web_site_configurado(sel, &linhas[sel_idx].0);
            let rot_del = aj_txt("Remove", "削除");
            let bw_del = (text_w(tf("ajCorpoC"), &rot_del) + 24.0).max(52.0);
            if configurado {
                botao(rf(bd.left + 20.0, by_del, bd.left + 20.0 + bw_del, by_del + alt_ctl), &rot_del, 1380, true);
            } else {
                let rad_ = if vidro { alt_ctl / 2.0 } else { 5.5 };
                fill(rf(bd.left + 20.0, by_del, bd.left + 20.0 + bw_del, by_del + alt_ctl), if e { col(1.0, 1.0, 1.0, 0.06) } else { col(0.0, 0.0, 0.0, 0.035) }, rad_);
                text(&rot_del, tf("ajCorpoC"), rf(bd.left + 20.0, by_del, bd.left + 20.0 + bw_del, by_del + alt_ctl), col(t_g.r, t_g.g, t_g.b, 0.65));
            }
            // Lockdown Mode nao tem pop-up de padrao (so o botao Excluir, como na captura do Safari 26)
            if sel != WEB_CAT_LOCKDOWN {
                let pw_d = web_pop_w_default(sel);
                let bp = rf(bd.right - 28.0 - pw_d, by_pop, bd.right - 28.0, by_pop + pop_h);
                let rot_ = aj_txt("Default setting for other websites:", "これ以外のWebサイトでのデフォルト設定:");
                let espaco = (bp.left - 10.0) - (bd.left + 20.0 + bw_del + 12.0);
                let label_r = bp.left - 10.0;
                let tx_l = (label_r - text_w(tf("ajCorpoR"), &rot_) - 16.0).max(bd.left + 20.0 + bw_del + 10.0);
                text(&rot_, aj_fonte_rotulo(&rot_, espaco), rf(tx_l, centro_rod - 10.0, label_r, centro_rod + 10.0), t_c);
                popup_mini(bp, &web_default_label(sel, &aj), 1381, web_cat_default_habilitado(sel));
            }
            y = top + h_b + 8.0;
            let cb = rf(20.0, y + 5.0, 34.0, y + 19.0);
            if aj.compartilhar_dispositivos { marca(cb); } else { caixa_vazia(cb); }
            let rot_sh = aj_txt("Share across devices", "デバイス間で共有");
            text(&rot_sh, tf("ajCorpo"), rf(cb.right + 8.0, y, 320.0, y + 24.0), t_c);
            let hit_sh = rf(cb.left - 3.0, y + 1.0, cb.right + 8.0 + text_w(tf("ajCorpo"), &rot_sh) + 4.0, y + 23.0);
            hit(hit_sh, Acao::Ajuste(1173));
            dica(hit_sh, &aj_txt("Reader, Content Blockers and Auto-Play are shared across your devices. Page Zoom is shared only between Mac and iPad. Camera, Microphone, Screen Sharing and Location are never shared.", "リーダー、コンテンツブロッカー、自動再生はデバイス間で共有されます。ページの拡大/縮小はMacとiPadの間でのみ共有されます。カメラ、マイク、画面共有、位置情報は共有されません。"));
            y += 34.0;
        }
        _ => {
            let zoom = format!("{}%", (aj.zoom * 100.0).round() as i32);
            check_rot(&mut y, &aj_txt("Smart Search Field", "スマート検索フィールド"), &aj_txt("Show full website address", "Webサイトの完全なアドレスを表示"), aj.endereco_completo, 24);
            y += 10.0;
            // Acessibilidade: caixa com o pop-up do tamanho minimo e a ajuda do Tab
            {
                let rot = aj_txt("Accessibility", "アクセシビリティ");
                let rr = format!("{rot}:");
                text(&rr, aj_fonte_rotulo(&rr, col_esq), rf(lab_l, y, lab_r, y + 24.0), t_c);
                let cb = rf(ctl_l, y + 5.0, ctl_l + 14.0, y + 19.0);
                if aj.fonte_minima_ativa { marca(cb); } else { caixa_vazia(cb); }
                let t1 = format!("{}:", aj_txt("Never use a font size smaller than", "これより小さいフォントサイズを使わない"));
                let tx = cb.right + 8.0;
                let bt_p = rf(ctl_r - 44.0, y + (24.0 - alt_ctl) / 2.0, ctl_r, y + (24.0 - alt_ctl) / 2.0 + alt_ctl);
                text(&t1, aj_fonte_texto(&t1, bt_p.left - tx - 8.0), rf(tx, y, bt_p.left - 6.0, y + 24.0), t_c);
                hit(rf(cb.left - 3.0, y, bt_p.left - 4.0, y + 24.0), Acao::Ajuste(1130));
                botao(bt_p, &aj.fonte_minima.to_string(), 1131, true);
                y += 24.0;
                linha_check(&mut y, &aj_txt("Press Tab to highlight each item on a web page", "Tabキーを押したときにWebページ上の各項目を強調表示"), aj.tab_realce, 1132, None);
                text(&aj_txt("Option+Tab highlights only text fields and pop-up menus.", "Option+Tabキーで各項目を強調表示します。"), tf("ajPeqL"), rf(ctl_l, y - 3.0, ctl_r, y + 13.0), t_g);
                y += 17.0;
                if !vidro {
                    linha_check(&mut y, &aj_txt("Show colour in compact tab bar", "コンパクトなタブバーでカラーを表示"), aj.cor_na_barra, 3, None);
                }
                y += 8.0;
            }
            check_rot(&mut y, &aj_txt("Reading List", "リーディングリスト"), &aj_txt("Save articles for offline reading automatically", "記事をオフラインで読むために自動的に保存"), aj.leitura_offline, 31);
            y += 8.0;
            let folha = if aj.folha_estilo.is_empty() { aj_txt("None", "未選択") } else { aj.folha_estilo.clone() };
            let cod = match aj.codificacao.as_str() {
                "utf-8" => "Unicode (UTF-8)".to_string(),
                "latin1" => "Western (Windows Latin 1)".to_string(),
                _ => "日本語 (Shift JIS)".to_string(),
            };
            caixa(&mut y, "", &[
                ln(aj_txt("Style sheet", "スタイルシート"), folha, 1133),
                ln(aj_txt("Default encoding", "デフォルトのエンコーディング"), cod, 1134),
                ln(aj_txt("Default page zoom", "デフォルトのページ拡大率"), zoom, 25),
            ]);
            {
                let rot = aj_txt("Proxies", "プロキシ");
                let rr = format!("{rot}:");
                text(&rr, aj_fonte_rotulo(&rr, col_esq), rf(lab_l, y, lab_r, y + 26.0), t_c);
                let br = aj_txt("Change Settings…", "設定を変更…");
                let bw = (text_w(tf("ajCorpoC"), &br) + 22.0).max(60.0);
                botao(rf(ctl_l, y + (26.0 - alt_ctl) / 2.0, ctl_l + bw, y + (26.0 - alt_ctl) / 2.0 + alt_ctl), &br, 1135, true);
                y += 30.0;
            }
            y += 2.0;
            linha_check(&mut y, &aj_txt("Show Develop menu in menu bar", "メニューバーに“開発”メニューを表示"), aj.menu_develop, 26, None);
            y += 2.0;
        }
    }
    a().rolagem_total = (y - y_ini + 40.0 - (corpo.bottom - corpo.top)).max(0.0);
    pop_clip();
    // Botão "?" de ajuda no canto inferior direito, como no Safari 26 do Mac
    let sz = size();
    // círculo de 24 px (um pouco maior que os 20 px anteriores) com o centro a 30 px da direita e de baixo
    let ajuda = rf(sz.width - 42.0, sz.height - 42.0, sz.width - 18.0, sz.height - 18.0);
    let hov_aj = quente(&ajuda) && !inativa;
    if !e {
        fill(rf(ajuda.left, ajuda.top + 0.8, ajuda.right, ajuda.bottom + 1.3), col(0.0, 0.0, 0.0, 0.10), 12.0);
        fill(ajuda, rgb(255, 255, 255, if hov_aj { 1.0 } else { 0.96 }), 12.0);
    } else {
        circle(centro(&ajuda), 12.0, if hov_aj { col(1.0, 1.0, 1.0, 0.20) } else { col(1.0, 1.0, 1.0, 0.12) }, true, 0.0);
    }
    text("?", tf("ajAjuda"), ajuda, if e { rgb(235, 235, 238, 1.0) } else { rgb(90, 90, 94, 1.0) });
    hit(ajuda, Acao::AjudaAjustes);
    dica(ajuda, &aj_txt("Help", "ヘルプ"));
    // transicao de painel: veu da cor do fundo cobre o conteudo enquanto ele some/muda de altura/aparece
    if let Some(veu) = transicao_veu() {
        let f = aj_fundo();
        fill(corpo, col(f.r, f.g, f.b, veu.clamp(0.0, 1.0)), 0.0);
    }
    // A janela de Ajustes cresce/encolhe para caber no painel atual (como no Safari do Mac)
    crate::ajustar_altura_ajustes(20.0 + (y - y_ini) + 10.0);
    // folha de criar perfil (como no Safari 26): modal sobre o painel de Perfis
    if a().painel == 4 {
        if let Some(sh) = PROF_SHEET.get().clone() {
            let sz_ = size();
            // a janela atras da folha escurece (como no Safari do Mac ao abrir "Criar Perfil")
            fill(rf(0.0, 0.0, sz_.width, sz_.height), col(0.0, 0.0, 0.0, if e { 0.46 } else { 0.30 }), 0.0);
            // bloqueia cliques no conteudo atras da folha (o ultimo hit registrado ganha)
            hit(rf(0.0, topo.bottom, sz_.width, sz_.height), Acao::Ajuste(1390));
            let sw_ = 336.0;
            let sh_ = 216.0;
            let sx_ = ((sz_.width - sw_) / 2.0).round();
            let sy_ = (topo.bottom + ((sz_.height - topo.bottom - sh_) / 2.0).max(6.0)).round();
            let shr = rf(sx_, sy_, sx_ + sw_, sy_ + sh_);
            sombra(shr, 12.0, 3.0);
            fill(shr, if e { rgb(52, 52, 54, 1.0) } else { rgb(238, 238, 240, 1.0) }, 12.0);
            stroke_rect(rf(shr.left + 0.5, shr.top + 0.5, shr.right - 0.5, shr.bottom - 0.5), if e { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.14) }, 11.5, 1.0);
            if e {
                fill(rf(shr.left + 12.0, shr.top + 0.8, shr.right - 12.0, shr.top + 1.6), col(1.0, 1.0, 1.0, 0.06), 0.0);
            }
            let label_r = sx_ + 112.0;
            let field_l = sx_ + 124.0;
            let field_r = sx_ + 296.0;
            let desenha_sf = |sym: &str, r: RectF, c: Cor| -> bool {
                unsafe { match rt().CreateSolidColorBrush(&c, None) { Ok(br) => comum::simbolo::draw(rt(), sym, r, &br), Err(_) => false } }
            };
            let mut qy = sy_ + 14.0;
            // Nome
            let rot_nome = aj_txt("Name", "名前");
            text(&format!("{rot_nome}:"), aj_fonte_rotulo(&rot_nome, 200.0), rf(sx_ + 10.0, qy, label_r, qy + 24.0), t_c);
            let fn_ = rf(field_l, qy + 1.0, field_r, qy + 23.0);
            fill(fn_, if e { col(0.0, 0.0, 0.0, 0.22) } else { rgb(255, 255, 255, 1.0) }, if vidro { 11.0 } else { 5.5 });
            stroke_rect(rf(fn_.left + 0.5, fn_.top + 0.5, fn_.right - 0.5, fn_.bottom - 0.5), if inativa { t_g } else { t_b }, if vidro { 10.5 } else { 5.0 }, 2.0);
            text(&sh.nome, aj_fonte_texto(&sh.nome, fn_.right - fn_.left - 18.0), rf(fn_.left + 9.0, fn_.top, fn_.right - 9.0, fn_.bottom), t_c);
            hit(fn_, Acao::Ajuste(1355));
            qy += 30.0;
            // Simbolo
            let rot_ic = aj_txt("Symbol", "記号");
            text(&format!("{rot_ic}:"), aj_fonte_rotulo(&rot_ic, 200.0), rf(sx_ + 10.0, qy, label_r, qy + 26.0), t_c);
            let mut vis: Vec<usize> = vec![0, 1, 2, 3, 4];
            if !vis.contains(&sh.icone) {
                vis[4] = sh.icone.min(PERFIS_ICONES.len() - 1);
            }
            let mut ix = field_l;
            for k in vis.iter() {
                let cr_ = rf(ix, qy + 1.0, ix + 24.0, qy + 25.0);
                let escolhido = *k == sh.icone;
                // o escolhido tem o anel do circulo e o simbolo na cor de destaque; o circulo nao enche
                let bg = if e {
                    col(1.0, 1.0, 1.0, if quente(&cr_) { 0.18 } else { 0.12 })
                } else {
                    col(0.0, 0.0, 0.0, if quente(&cr_) { 0.14 } else { 0.09 })
                };
                circle(centro(&cr_), 12.0, bg, true, 0.0);
                let accent = if inativa { t_g } else { t_b };
                if escolhido {
                    circle(centro(&cr_), 11.3, accent, false, 1.6);
                }
                let cc = if escolhido { accent } else if e { rgb(230, 230, 234, 1.0) } else { rgb(70, 70, 74, 1.0) };
                if !desenha_sf(PERFIS_ICONES[*k].0, rf(cr_.left + 5.0, cr_.top + 5.0, cr_.right - 5.0, cr_.bottom - 5.0), cc) {
                    text("•", tf("ajCorpoC"), cr_, cc);
                }
                hit(cr_, Acao::Ajuste(1770 + *k as u16));
                ix += 27.0;
            }
            {
                let cr_ = rf(ix, qy + 1.0, ix + 24.0, qy + 25.0);
                let hov_ = quente(&cr_) && !inativa;
                circle(centro(&cr_), 12.0, if e { col(1.0, 1.0, 1.0, if hov_ { 0.18 } else { 0.12 }) } else { col(0.0, 0.0, 0.0, if hov_ { 0.14 } else { 0.09 }) }, true, 0.0);
                let ce = if e { rgb(230, 230, 234, 1.0) } else { rgb(70, 70, 74, 1.0) };
                if !desenha_sf("ellipsis", rf(cr_.left + 4.0, cr_.top + 8.0, cr_.right - 4.0, cr_.bottom - 8.0), ce) {
                    text("…", tf("ajCorpoCB"), cr_, ce);
                }
                *ICONE_PICKER_ANCORA.get() = cr_;
                hit(cr_, Acao::Ajuste(1350));
            }
            qy += 32.0;
            // Cor
            let rot_cor = aj_txt("Colour", "カラー");
            text(&format!("{rot_cor}:"), aj_fonte_rotulo(&rot_cor, 200.0), rf(sx_ + 10.0, qy, label_r, qy + 24.0), t_c);
            let sw = rf(field_l, qy + 1.0, field_l + 30.0, qy + 23.0);
            let cor_ = PERFIS_CORES[sh.cor.min(PERFIS_CORES.len() - 1)];
            fill(sw, col(((cor_ >> 16) & 255) as f32 / 255.0, ((cor_ >> 8) & 255) as f32 / 255.0, (cor_ & 255) as f32 / 255.0, 1.0), 5.0);
            stroke_rect(rf(sw.left + 0.5, sw.top + 0.5, sw.right - 0.5, sw.bottom - 0.5), col(0.0, 0.0, 0.0, 0.20), 4.5, 0.8);
            hit(sw, Acao::Ajuste(1351));
            qy += 30.0;
            // Favoritos: criar nova pasta (radio) ou usar pasta existente (radio + pop-up)
            {
                let rot0 = aj_txt("Create a new bookmarks folder", "新規ブックマークフォルダを作成");
                let rot1 = aj_txt("Use an existing folder:", "既存のフォルダを使用:");
                // os dois rotulos do mesmo grupo usam SEMPRE a mesma fonte (a que couber nos dois textos),
                // para um nao ficar menor que o outro quando o texto e mais longo
                let rot_x = field_l + 22.0;
                let rot_r = field_r + 32.0;
                let f_radio = if text_w(tf("ajCorpo"), &rot0) >= text_w(tf("ajCorpo"), &rot1) {
                    aj_fonte_texto(&rot0, rot_r - rot_x)
                } else {
                    aj_fonte_texto(&rot1, rot_r - rot_x)
                };
                // rádio: Tahoe 16 pt azul plano; Sequoia 14 pt com gradiente azul vertical (on) e face branca/translúcida (off)
                let desenha_radio = |cr: RectF, on: bool, inativa: bool| {
                    let c = centro(&cr);
                    let rr = if vidro { 8.0 } else { 7.0 };
                    let ponto = if vidro { 3.5 } else { 3.0 };
                    if on {
                        if inativa {
                            circle(c, rr, t_g, true, 0.0);
                        } else if vidro {
                            circle(c, rr, t_b, true, 0.0);
                        } else {
                            let stops: &[(f32, Cor)] = if e {
                                &[(0.0, rgb(23, 122, 228, 1.0)), (1.0, rgb(20, 109, 204, 1.0))]
                            } else {
                                &[(0.0, rgb(40, 145, 255, 1.0)), (1.0, rgb(1, 122, 255, 1.0))]
                            };
                            fill_grad_v_ellipse(c, rr, rr, stops);
                        }
                        circle(c, ponto, if e && inativa { rgb(60, 60, 63, 1.0) } else { rgb(255, 255, 255, 1.0) }, true, 0.0);
                    } else if vidro {
                        circle(c, rr, if e { col(1.0, 1.0, 1.0, 0.25) } else { col(0.0, 0.0, 0.0, 0.28) }, false, 1.2);
                    } else if e {
                        fill_grad_v_ellipse(c, rr, rr, &[(0.0, col(1.0, 1.0, 1.0, 46.0 / 255.0)), (1.0, col(1.0, 1.0, 1.0, 73.0 / 255.0))]);
                        circle(c, rr, col(1.0, 1.0, 1.0, 0.16), false, 1.0);
                    } else {
                        circle(c, rr, rgb(255, 255, 255, 1.0), true, 0.0);
                        circle(c, rr, rgb(187, 187, 187, 1.0), false, 1.2);
                    }
                };
                let c_r = rf(field_l, qy + 2.0, field_l + 16.0, qy + 18.0);
                let on0 = sh.fav_modo == 0;
                desenha_radio(c_r, on0, inativa);
                text(&rot0, f_radio, rf(rot_x, qy, rot_r, qy + 20.0), t_c);
                hit(rf(field_l - 2.0, qy, field_r + 40.0, qy + 20.0), Acao::Ajuste(1352));
                qy += 22.0;
                let on1 = sh.fav_modo == 1;
                let c_r = rf(field_l, qy + 2.0, field_l + 16.0, qy + 18.0);
                desenha_radio(c_r, on1, inativa);
                text(&rot1, f_radio, rf(rot_x, qy, rot_r, qy + 20.0), t_c);
                hit(rf(field_l - 2.0, qy, field_r + 40.0, qy + 20.0), Acao::Ajuste(1353));
                qy += 20.0;
                // pop-up da pasta existente (desabilitado quando "criar nova pasta" esta escolhido)
                let bp = rf(field_l, qy + 2.0, field_r, qy + 24.0);
                let hab = on1 && !inativa;
                fill(bp, if e { col(1.0, 1.0, 1.0, if hab { 0.12 } else { 0.06 }) } else { col(0.0, 0.0, 0.0, if hab { 0.06 } else { 0.035 }) }, 5.5);
                let rot_p = if sh.fav_modo == 1 && !sh.fav_pasta.is_empty() { sh.fav_pasta.clone() } else { aj_txt("Favorites", "お気に入り") };
                // pop-up de pasta: dentro do Safari o icone de pasta e o SF Symbol "folder" (pasta do WacOS);
                // desabilitado fica cinza, como o controle
                let bp_cy = (bp.top + bp.bottom) / 2.0;
                let cor_f = if hab { t_b } else { col(t_g.r, t_g.g, t_g.b, 0.75) };
                if !simbolo_wacos("folder", rf(bp.left + 6.0, bp_cy - 8.0, bp.left + 22.0, bp_cy + 8.0), cor_f) {
                    if !desenha_icone_wacos("folder default", rf(bp.left + 7.0, bp_cy - 8.0, bp.left + 23.0, bp_cy + 8.0), if hab { 1.0 } else { 0.45 }) {
                        icone_pasta(rf(bp.left + 8.0, bp_cy - 6.0, bp.left + 22.0, bp_cy + 6.5), if hab { 1.0 } else { 0.45 });
                    }
                }
                text(&rot_p, aj_fonte_texto(&rot_p, bp.right - bp.left - 56.0), rf(bp.left + 28.0, bp.top, bp.right - 28.0, bp.bottom), if hab { t_c } else { col(t_c.r, t_c.g, t_c.b, 0.45) });
                let cc_p = if hab { t_c } else { col(t_c.r, t_c.g, t_c.b, 0.45) };
                let cy_p = (bp.top + bp.bottom) / 2.0;
                let mx_p = bp.right - 14.0;
                comum::app2d::polyline(&[pt(mx_p - 3.6, cy_p - 1.7), pt(mx_p, cy_p - 1.7 - 2.4), pt(mx_p + 3.6, cy_p - 1.7)], cc_p, 1.3, false);
                comum::app2d::polyline(&[pt(mx_p - 3.6, cy_p + 1.7), pt(mx_p, cy_p + 1.7 + 2.4), pt(mx_p + 3.6, cy_p + 1.7)], cc_p, 1.3, false);
                hit(bp, Acao::Ajuste(1354));
            }
            // botoes: Cancelar e Criar Perfil (principal, azul de destaque)
            let rot_ok = aj_txt("Create Profile", "プロファイルを作成");
            let rot_cancel = aj_txt("Cancel", "キャンセル");
            let ok_w = (text_w(tf("ajCorpoC"), &rot_ok) + 30.0).max(96.0);
            let cancel_w = (text_w(tf("ajCorpoC"), &rot_cancel) + 26.0).max(76.0);
            let by_ = sy_ + sh_ - 12.0 - alt_ctl;
            let ok_r = sx_ + sw_ - 18.0;
            let ok_b = rf(ok_r - ok_w, by_, ok_r, by_ + alt_ctl);
            let cancel_b = rf(ok_b.left - 8.0 - cancel_w, by_, ok_b.left - 8.0, by_ + alt_ctl);
            botao(cancel_b, &rot_cancel, 1356, true);
            botao_primario(ok_b, &rot_ok, 1357);
            if !sh.erro.is_empty() {
                text(&sh.erro, aj_fonte_texto(&sh.erro, cancel_b.left - sx_ - 18.0), rf(sx_ + 14.0, by_ + 2.0, cancel_b.left - 8.0, by_ + 22.0), if e { rgb(255, 120, 112, 1.0) } else { rgb(200, 45, 40, 1.0) });
            }
        }
    }
    // seletor de simbolos do perfil (popover aberto pelo botao "…"): desenhado por cima da folha/editor
    if *ICONE_PICKER.get() != 0 && a().painel == 4 {
        desenhar_picker_icones();
    }
    if !transicao_ativa() && dica_fim() {
        desenhar_dica();
    }
}

/// popover com todos os simbolos de perfil, aberto pelo botao "…" (SF Symbol ellipsis) da folha de
/// criar perfil ou do editor. Grade de 6 colunas; o escolhido tem o anel e o simbolo na cor de destaque.
fn desenhar_picker_icones() {
    let sz = size();
    let e = crate::escuro();
    let inativa = !a().ativo;
    let t_b = if inativa { aj_cinza() } else { aj_azul() };
    // clicar fora fecha o seletor (o hit e registrado antes das celulas, que ficam por cima)
    hit(rf(0.0, 0.0, sz.width, sz.height), Acao::Ajuste(1790));
    let anc = *ICONE_PICKER_ANCORA.get();
    let cols = 6usize;
    let n = PERFIS_ICONES.len();
    let rows = n.div_ceil(cols);
    let cw = 28.0;
    let pad = 10.0;
    let w = cols as f32 * cw + pad * 2.0;
    let h = rows as f32 * cw + pad * 2.0;
    let x = (anc.right - w).max(10.0).min((sz.width - w - 10.0).max(10.0));
    let mut y = anc.bottom + 6.0;
    if y + h > sz.height - 8.0 {
        y = (anc.top - 6.0 - h).max(36.0);
    }
    let p = rf(x, y, x + w, y + h);
    sombra(p, 10.0, 2.0);
    fill(p, if e { rgb(52, 52, 54, 1.0) } else { rgb(242, 242, 244, 1.0) }, 10.0);
    stroke_rect(rf(p.left + 0.5, p.top + 0.5, p.right - 0.5, p.bottom - 0.5), if e { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.14) }, 9.5, 1.0);
    let alvo = *ICONE_PICKER.get();
    let sel = if alvo == 1 {
        PROF_SHEET.get().as_ref().map(|s| s.icone)
    } else {
        let perfis = dados::perfis();
        let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
        perfis.get(i).map(|nome| perfil_icone_indice(&dados::perfil_meta(nome).icone))
    };
    for (idx, (sym, _nome)) in PERFIS_ICONES.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let cell = rf(p.left + pad + c as f32 * cw, p.top + pad + r as f32 * cw, p.left + pad + (c as f32 + 1.0) * cw, p.top + pad + (r as f32 + 1.0) * cw);
        let cr_ = rf(cell.left + 2.0, cell.top + 2.0, cell.right - 2.0, cell.bottom - 2.0);
        let escolhido = sel == Some(idx);
        let hov = quente(&cr_);
        circle(centro(&cr_), 12.0, if e { col(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.12 }) } else { col(0.0, 0.0, 0.0, if hov { 0.14 } else { 0.09 }) }, true, 0.0);
        if escolhido {
            circle(centro(&cr_), 11.3, t_b, false, 1.6);
        }
        let cc = if escolhido { t_b } else if e { rgb(230, 230, 234, 1.0) } else { rgb(70, 70, 74, 1.0) };
        let ok = unsafe {
            match rt().CreateSolidColorBrush(&cc, None) {
                Ok(br) => comum::simbolo::draw(rt(), sym, rf(cr_.left + 5.0, cr_.top + 5.0, cr_.right - 5.0, cr_.bottom - 5.0), &br),
                Err(_) => false,
            }
        };
        if !ok {
            text("•", tf("ajCorpoC"), cr_, cc);
        }
        hit(cell, Acao::Ajuste(1800 + idx as u16));
    }
}

pub fn mudar_ajuste(k: u16, r: RectF) {
    let aj = &mut a().ajustes;
    match k {
        0 => {
            let atual = aj.motor.clone();
            let itens: Vec<Item> = dados::MOTORES.iter().enumerate().map(|(i, m)| Item::new(m.1, i as i32 + 1).checked(m.0 == atual)).collect();
            let id = menu_em(r, &itens);
            if id > 0 {
                a().ajustes.motor = dados::MOTORES[(id - 1) as usize].0.into();
            }
        }
        1 => {
            let c = aj.layout == "compacto";
            let id = menu_em(r, &[Item::new(t("Separate"), 1).checked(!c), Item::new(t("Compact"), 2).checked(c)]);
            if id > 0 {
                a().ajustes.layout = if id == 2 { "compacto".into() } else { "separado".into() };
            }
        }
        900 => a().ajustes.layout = "separado".into(),
        901 => a().ajustes.layout = "compacto".into(),
        902 => aj.titulo_na_aba = !aj.titulo_na_aba,
        903 => aj.cmd_click_nova_aba = !aj.cmd_click_nova_aba,
        904 => aj.selecionar_nova_aba = !aj.selecionar_nova_aba,
        905 => aj.cmd_numero_abas = !aj.cmd_numero_abas,
        1000 => {
            let atual = aj.paginas_em_abas.clone();
            let opts = [("auto", aj_txt("Automatically", "自動")), ("sempre", aj_txt("Always", "常に")), ("nunca", aj_txt("Never", "常にしない"))];
            let itens: Vec<Item> = opts.iter().enumerate().map(|(i, (k, l))| Item::new(l.clone(), i as i32 + 1).checked(atual == *k)).collect();
            let id = menu_em(r, &itens);
            if id > 0 {
                a().ajustes.paginas_em_abas = opts[(id - 1) as usize].0.into();
            }
        }
        1001 => {
            let atual = aj.fechar_abas.clone();
            let opts = [("manual", t("Manually")), ("1", t("After one day")), ("7", t("After one week")), ("30", t("After one month"))];
            let itens: Vec<Item> = opts.iter().enumerate().map(|(i, (k, l))| Item::new(l.clone(), i as i32 + 1).checked(atual == *k)).collect();
            let id = menu_em(r, &itens);
            if id > 0 {
                a().ajustes.fechar_abas = opts[(id - 1) as usize].0.into();
            }
        }
        1100 => aj.sug_safari = !aj.sug_safari,
        1101 => aj.busca_rapida = !aj.busca_rapida,
        1102 => aj.top_hits = !aj.top_hits,
        1103 => aj.campo_favoritos = !aj.campo_favoritos,
        1105 => { trocar_painel_ajustes(11); a().rolagem = 0.0; }
        1110 => aj.ip_oculto = !aj.ip_oculto,
        1111 => aj.bloquear_cookies = !aj.bloquear_cookies,
        1112 => { trocar_painel_ajustes(11); a().rolagem = 0.0; }
        1113 => aj.apple_pay = !aj.apple_pay,
        1114 => aj.medicao_anuncios = !aj.medicao_anuncios,
        1115 => crate::abrir_janela(if aj_ja() { "https://www.apple.com/jp/privacy/" } else { "https://www.apple.com/privacy/" }),
        1120 => aj.autofill_contatos = !aj.autofill_contatos,
        1121 => { trocar_painel_ajustes(4); a().rolagem = 0.0; a().chrome_perfis = crate::chrome::perfis(); }
        1122 => { trocar_painel_ajustes(9); a().rolagem = 0.0; }
        1123 => aj.autofill_cartoes = !aj.autofill_cartoes,
        1124 => { trocar_painel_ajustes(9); a().rolagem = 0.0; }
        1125 => { trocar_painel_ajustes(4); a().rolagem = 0.0; a().chrome_perfis = crate::chrome::perfis(); }
        1130 => aj.fonte_minima_ativa = !aj.fonte_minima_ativa,
        1131 => {
            const Z: [i32; 7] = [9, 10, 11, 12, 14, 18, 24];
            let itens: Vec<Item> = Z.iter().enumerate().map(|(i, z)| Item::new(z.to_string(), i as i32 + 1).checked(*z == aj.fonte_minima)).collect();
            let id = menu_em(r, &itens);
            if id > 0 { a().ajustes.fonte_minima = Z[(id - 1) as usize]; }
        }
        1132 => aj.tab_realce = !aj.tab_realce,
        1133 => {
            let opts = [("", "未選択"), ("custom", "ユーザースタイルシート…")];
            let itens: Vec<Item> = opts.iter().enumerate().map(|(i, (k, l))| Item::new(*l, i as i32 + 1).checked(aj.folha_estilo == *k)).collect();
            let id = menu_em(r, &itens);
            if id > 0 { a().ajustes.folha_estilo = opts[(id - 1) as usize].0.into(); }
        }
        1134 => {
            let opts = [("shift_jis", "日本語 (Shift JIS)"), ("utf-8", "Unicode (UTF-8)"), ("latin1", "Western (Windows Latin 1)")];
            let itens: Vec<Item> = opts.iter().enumerate().map(|(i, (k, l))| Item::new(l.clone(), i as i32 + 1).checked(aj.codificacao == *k)).collect();
            let id = menu_em(r, &itens);
            if id > 0 { a().ajustes.codificacao = opts[(id - 1) as usize].0.into(); }
        }
        1135 => { let _ = std::process::Command::new("explorer.exe").arg("ms-settings:network-proxy").spawn(); }
        1151 => aj.alerta_vazamento = !aj.alerta_vazamento,
        1171 | 1173 => aj.compartilhar_dispositivos = !aj.compartilhar_dispositivos,
        1172 => {
            let itens = [
                Item::new(aj_txt("Get Extensions from the Chrome Web Store", "Chromeウェブストアから機能拡張を入手"), 1),
                Item::new(aj_txt("Load Extension from Folder…", "フォルダから機能拡張を読み込む…"), 2),
                Item::new(aj_txt("Import Extensions from Google Chrome", "Google Chromeから機能拡張を読み込む"), 3),
            ];
            let id = menu_em(r, &itens);
            match id {
                1 => crate::abrir_janela("https://chromewebstore.google.com/category/extensions"),
                2 => {
                    // a janela de Ajustes nao tem motor: escolhe a pasta e manda a janela do navegador instalar
                    if let Some(p) = crate::extensoes::escolher_pasta_pub() {
                        if std::path::Path::new(&p).join("manifest.json").is_file() {
                            dados::enfileirar_cmd_ext(&a().perfil, &format!("addfolder\t{p}"));
                            a().aviso_ext = aj_txt("The extension will be added in a browser window of this profile.", "機能拡張は、このプロファイルのブラウザウインドウで追加されます。");
                        } else {
                            let _ = message_box(&t("This folder doesn't have a manifest.json."), "Safari", MB_OK | MB_ICONWARNING);
                        }
                    }
                }
                3 => { trocar_painel_ajustes(4); a().rolagem = 0.0; a().chrome_perfis = crate::chrome::perfis(); }
                _ => {}
            }
        }
        1180..=1199 => *SEL_EXT.get() = (k - 1180) as usize,
        2 => aj.sempre_barra_abas = !aj.sempre_barra_abas,
        3 => aj.cor_na_barra = !aj.cor_na_barra,
        4 => aj.bloquear_rastreadores = !aj.bloquear_rastreadores,
        5 => aj.barra_favoritos = !aj.barra_favoritos,
        6 => aj.inicial_frequentes = !aj.inicial_frequentes,
        7 => aj.inicial_privacidade = !aj.inicial_privacidade,
        8 => aj.inicial_leitura = !aj.inicial_leitura,
        10 => crate::padrao::tornar_padrao(),
        11 => menu_perfis(r),
        12 => crate::comando(cmd::LIMPAR_HIST),
        1300 => {
            // "+" da lista ou "Comecar a usar Perfis": abre a folha de criar perfil
            abrir_sheet_perfil();
        }
        1301 => {
            // "-": apaga o perfil selecionado (menos o Personal e o desta janela)
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                if nome != "Personal" && *nome != a().perfil {
                    let q = format!("{} “{}”?", aj_txt("Delete the profile", "プロファイルを削除"), nome);
                    if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK && dados::remover_perfil(nome) {
                        *SEL_PERFIL.get() = i.saturating_sub(1).min(dados::perfis().len().saturating_sub(1));
                    }
                }
            }
        }
        1302..=1311 => {
            let perfis = dados::perfis();
            let i = (k - 1302) as usize;
            if i < perfis.len() {
                *SEL_PERFIL.get() = i;
            }
        }
        1315 => *PROF_TAB.get() = 0,
        1316 => *PROF_TAB.get() = 1,
        1320 => {
            // nome do perfil selecionado (o EDIT do Windows fica por cima do campo enquanto digita)
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i).cloned() {
                if nome != "Personal" {
                    let old = nome.clone();
                    field_open(rf(r.left + 6.0, r.top + 2.0, r.right - 6.0, r.bottom - 2.0), &nome, 13.0, false, move |texto, tecla| {
                        if tecla == 0x1B {
                            return;
                        }
                        let novo = texto.trim().to_string();
                        if novo == old {
                            return;
                        }
                        if !dados::renomear_perfil(&old, &novo) {
                            crate::invalidar();
                            return;
                        }
                        if a().perfil == old {
                            a().perfil = novo.clone();
                            dados::usar_perfil(&novo);
                        }
                        let perfis = dados::perfis();
                        *SEL_PERFIL.get() = perfis.iter().position(|p| *p == novo).unwrap_or(0);
                        crate::invalidar();
                    });
                }
            }
        }
        1750..=1766 => {
            // simbolos do editor do perfil (atalhos visiveis + atual)
            let idx = (k - 1750) as usize;
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                if idx < PERFIS_ICONES.len() {
                    let mut m = dados::perfil_meta(nome);
                    m.icone = PERFIS_ICONES[idx].0.to_string();
                    dados::salvar_perfil_meta(nome, &m);
                }
            }
            *ICONE_PICKER.get() = 0;
        }
        1327 | 1350 => {
            // botao "…" (SF Symbol ellipsis): abre/fecha o seletor de simbolos (popover com todos eles)
            let alvo = if k == 1350 { 1u8 } else { 2u8 };
            let atual = *ICONE_PICKER.get();
            *ICONE_PICKER.get() = if atual == alvo { 0 } else { alvo };
        }
        1790 => *ICONE_PICKER.get() = 0,
        1800..=1829 => {
            // celula do seletor de simbolos: aplica no alvo que abriu o seletor e fecha
            let idx = (k - 1800) as usize;
            if idx < PERFIS_ICONES.len() {
                match *ICONE_PICKER.get() {
                    1 => {
                        if let Some(s) = PROF_SHEET.get().as_mut() {
                            s.icone = idx;
                        }
                    }
                    2 => {
                        let perfis = dados::perfis();
                        let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
                        if let Some(nome) = perfis.get(i) {
                            let mut m = dados::perfil_meta(nome);
                            m.icone = PERFIS_ICONES[idx].0.to_string();
                            dados::salvar_perfil_meta(nome, &m);
                        }
                    }
                    _ => {}
                }
            }
            *ICONE_PICKER.get() = 0;
        }
        1328 => {
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                let cur = perfil_cor_indice(dados::perfil_meta(nome).cor);
                let nomes = [aj_txt("Green", "グリーン"), aj_txt("Blue", "ブルー"), aj_txt("Pink", "ピンク"), aj_txt("Purple", "パープル"), aj_txt("Orange", "オレンジ"), aj_txt("Red", "レッド"), aj_txt("Yellow", "イエロー"), aj_txt("Grey", "グレー"), aj_txt("Blue", "ブルー"), aj_txt("Teal", "ティール")];
                let itens: Vec<Item> = PERFIS_CORES.iter().enumerate().map(|(j, _)| Item::new(nomes[j.min(nomes.len() - 1)].clone(), j as i32 + 1).checked(j == cur)).collect();
                let id = menu_em(r, &itens);
                if id > 0 {
                    let mut m = dados::perfil_meta(nome);
                    m.cor = PERFIS_CORES[(id - 1) as usize];
                    dados::salvar_perfil_meta(nome, &m);
                }
            }
        }
        1329 => {
            // pasta de favoritos do perfil
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                let mut ops: Vec<String> = vec![aj_txt("Favorites", "お気に入り")];
                for p in dados::pastas(&a().favoritos) {
                    if !ops.contains(&p) {
                        ops.push(p);
                    }
                }
                let cur = dados::perfil_meta(nome).favoritos;
                let itens: Vec<Item> = ops.iter().enumerate().map(|(j, p)| Item::new(p.clone(), j as i32 + 1).checked(*p == cur || (cur.is_empty() && j == 0))).collect();
                let id = menu_em(r, &itens);
                if id > 0 {
                    let mut m = dados::perfil_meta(nome);
                    m.favoritos = ops[(id - 1) as usize].clone();
                    dados::salvar_perfil_meta(nome, &m);
                }
            }
        }
        1330 => {
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                let mut m = dados::perfil_meta(nome);
                let cur = if m.janela.is_empty() { if aj.abrir_com == "sessao" { "sessao" } else { "inicio" } } else { m.janela.as_str() };
                let itens = [
                    Item::new(aj_txt("Start Page", "スタートページ"), 1).checked(cur == "inicio"),
                    Item::new(aj_txt("All windows from last session", "前回のセッションのすべてのウインドウ"), 2).checked(cur == "sessao"),
                ];
                let id = menu_em(r, &itens);
                if id > 0 {
                    let v = if id == 2 { "sessao" } else { "inicio" };
                    m.janela = v.into();
                    dados::salvar_perfil_meta(nome, &m);
                    if *nome == a().perfil {
                        a().ajustes.abrir_com = if v == "sessao" { "sessao".into() } else { "nova".into() };
                    }
                }
            }
        }
        1331 => {
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                let mut m = dados::perfil_meta(nome);
                let cur = if m.aba.is_empty() { aj.abrir_aba.clone() } else { m.aba.clone() };
                let itens = [
                    Item::new(aj_txt("Start Page", "スタートページ"), 1).checked(cur == "inicio"),
                    Item::new(aj_txt("Empty Page", "空のページ"), 2).checked(cur == "vazia"),
                    Item::new(aj_txt("Homepage", "ホームページ"), 3).checked(cur == "home"),
                ];
                let id = menu_em(r, &itens);
                if id > 0 {
                    let v = ["inicio", "vazia", "home"][(id - 1) as usize];
                    m.aba = v.into();
                    dados::salvar_perfil_meta(nome, &m);
                    if *nome == a().perfil {
                        a().ajustes.abrir_aba = v.into();
                    }
                }
            }
        }
        1351 => {
            if let Some(s) = PROF_SHEET.get().as_mut() {
                let nomes = [aj_txt("Green", "グリーン"), aj_txt("Blue", "ブルー"), aj_txt("Pink", "ピンク"), aj_txt("Purple", "パープル"), aj_txt("Orange", "オレンジ"), aj_txt("Red", "レッド"), aj_txt("Yellow", "イエロー"), aj_txt("Grey", "グレー"), aj_txt("Blue", "ブルー"), aj_txt("Teal", "ティール")];
                let itens: Vec<Item> = PERFIS_CORES.iter().enumerate().map(|(j, _)| Item::new(nomes[j.min(nomes.len() - 1)].clone(), j as i32 + 1).checked(j == s.cor)).collect();
                let id = menu_em(r, &itens);
                if id > 0 {
                    s.cor = (id - 1) as usize;
                }
            }
        }
        1770..=1786 => {
            // simbolos da folha de criar perfil (atalhos visiveis + atual)
            let j = (k - 1770) as usize;
            if let Some(s) = PROF_SHEET.get().as_mut() {
                if j < PERFIS_ICONES.len() {
                    s.icone = j;
                }
            }
            *ICONE_PICKER.get() = 0;
        }
        1352 => {
            if let Some(s) = PROF_SHEET.get().as_mut() {
                s.fav_modo = 0;
            }
        }
        1353 => {
            if let Some(s) = PROF_SHEET.get().as_mut() {
                s.fav_modo = 1;
                if s.fav_pasta.is_empty() {
                    s.fav_pasta = aj_txt("Favorites", "お気に入り");
                }
            }
        }
        1354 => {
            // pasta existente para os favoritos do perfil novo (so quando "usar pasta existente" esta escolhido)
            if PROF_SHEET.get().as_ref().is_some_and(|s| s.fav_modo == 1) {
                let mut ops: Vec<String> = Vec::new();
                for p in dados::pastas(&a().favoritos) {
                    if !ops.contains(&p) {
                        ops.push(p);
                    }
                }
                if ops.is_empty() {
                    ops.push(aj_txt("Favorites", "お気に入り"));
                }
                if let Some(s) = PROF_SHEET.get().as_mut() {
                    let cur = s.fav_pasta.clone();
                    let itens: Vec<Item> = ops.iter().enumerate().map(|(j, p)| Item::new(p.clone(), j as i32 + 1).checked(*p == cur)).collect();
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        s.fav_pasta = ops[(id - 1) as usize].clone();
                    }
                }
            }
        }
        1355 => {
            // campo de nome da folha de criar perfil
            if let Some(s) = PROF_SHEET.get().as_ref() {
                let inicial = s.nome.clone();
                field_open(rf(r.left + 6.0, r.top + 2.0, r.right - 6.0, r.bottom - 2.0), &inicial, 13.0, false, move |texto, tecla| {
                    if tecla == 0x1B {
                        return;
                    }
                    if let Some(s) = PROF_SHEET.get().as_mut() {
                        s.nome = texto;
                        s.erro.clear();
                    }
                    crate::invalidar();
                });
            }
        }
        1356 => {
            *PROF_SHEET.get() = None;
            *ICONE_PICKER.get() = 0;
        }
        1357 => {
            // "Criar Perfil": valida o nome, grava o perfil e os dados visuais, seleciona o perfil novo
            let mut criado: Option<String> = None;
            let mut erro = String::new();
            if let Some(s) = PROF_SHEET.get().as_ref() {
                let nome = s.nome.trim().to_string();
                if !dados::nome_perfil_valido(&nome) {
                    erro = aj_txt("Enter a valid name.", "有効な名前を入力してください。");
                } else if nome == "Personal" || dados::perfis().iter().any(|p| p == &nome) {
                    erro = aj_txt("This name is already in use.", "この名前はすでに使われています。");
                } else {
                    let real = dados::criar_perfil(&nome);
                    let fav = if s.fav_modo == 1 { if s.fav_pasta.is_empty() { aj_txt("Favorites", "お気に入り") } else { s.fav_pasta.clone() } } else { real.clone() };
                    let m = dados::PerfilMeta {
                        icone: PERFIS_ICONES[s.icone.min(PERFIS_ICONES.len() - 1)].0.to_string(),
                        cor: PERFIS_CORES[s.cor.min(PERFIS_CORES.len() - 1)],
                        favoritos: fav,
                        janela: String::new(),
                        aba: String::new(),
                    };
                    dados::salvar_perfil_meta(&real, &m);
                    criado = Some(real);
                }
            }
            *ICONE_PICKER.get() = 0;
            if let Some(real) = criado {
                let perfis = dados::perfis();
                *SEL_PERFIL.get() = perfis.iter().position(|p| *p == real).unwrap_or(0);
                *PROF_TAB.get() = 0;
                *PROF_SHEET.get() = None;
            } else if let Some(s) = PROF_SHEET.get().as_mut() {
                s.erro = erro;
            }
        }
        1360 => {
            crate::abrir_janela(if aj_ja() { "https://support.apple.com/ja-jp/guide/safari/ibrw1c8ab8f5/mac" } else { "https://support.apple.com/guide/safari/ibrw1c8ab8f5/mac" });
        }
        1370 => {
            // importar de um perfil do Google Chrome: escolhe o perfil e depois "neste perfil" ou "como perfil novo"
            let cp = a().chrome_perfis.clone();
            if !cp.is_empty() {
                let itens: Vec<Item> = cp.iter().enumerate().map(|(i, c)| Item::new(if c.email.is_empty() { c.nome.clone() } else { format!("{} — {}", c.nome, c.email) }, i as i32 + 1)).collect();
                let id = menu_em(r, &itens);
                if id > 0 {
                    importar_chrome((id - 1) as usize, r);
                }
            }
        }
        1372 => {
            // abrir uma janela com o perfil selecionado no painel Perfis
            let perfis = dados::perfis();
            let i = (*SEL_PERFIL.get()).min(perfis.len().saturating_sub(1));
            if let Some(nome) = perfis.get(i) {
                abrir_perfil(nome);
            }
        }
        1390 => {}
        // ---- Extensoes (a janela de Ajustes le a fotografia e manda comandos para a janela do perfil)
        1410..=1421 => {
            let i = (k - 1410) as usize;
            let exts = crate::extensoes::ler_snapshot_ext();
            if let Some(x) = exts.get(i) {
                let q = format!("{} “{}”?", t("Remove the extension"), x.nome);
                if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK {
                    crate::extensoes::remover_do_snapshot_ext(&x.id);
                    dados::enfileirar_cmd_ext(&a().perfil, &format!("remove\t{}", x.id));
                }
            }
        }
        1440..=1451 => {
            let i = (k - 1440) as usize;
            let exts = crate::extensoes::ler_snapshot_ext();
            if let Some(x) = exts.get(i) {
                dados::enfileirar_cmd_ext(&a().perfil, &format!("opcoes\t{}", x.id));
            }
        }
        1460..=1471 => {
            let i = (k - 1460) as usize;
            let exts = crate::extensoes::ler_snapshot_ext();
            if let Some(x) = exts.get(i) {
                let id = x.id.clone();
                crate::extensoes::alternar_snapshot_ext(&id);
                dados::enfileirar_cmd_ext(&a().perfil, &format!("toggle\t{id}"));
            }
        }
        // ---- Websites (regras explicitas por dominio + padrao global; tudo salvo no perfil)
        // indices: 0 Reader, 1 Content Blockers, 2 Auto-Play, 3 Page Zoom, 4 Camera, 5 Microphone,
        // 6 Screen Sharing, 7 Location, 8 Downloads, 9 Notifications, 10 Pop-up Windows,
        // 11 Lockdown Mode, 12 Open Links With Profile
        1700..=1712 => {
            *SEL_SITE_CAT.get() = (k - 1700) as usize;
            *SEL_SITE_ROW.get() = usize::MAX;
        }
        1500..=1599 => {
            // pop-up de um site: escolhe o novo valor e grava (ou remove a regra se voltar ao padrao)
            let i = (k - 1500) as usize;
            let cat = (*SEL_SITE_CAT.get()).min(web_cats_visiveis() - 1);
            let linhas = web_linhas_cat(cat);
            if let Some((dom, _)) = linhas.get(i).cloned() {
                match cat {
                    0 => {
                        let on = dados::leitor_sites().iter().any(|x| x == &dom);
                        let itens = [Item::new(aj_txt("On", "オン"), 1).checked(on), Item::new(aj_txt("Off", "オフ"), 2).checked(!on)];
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            dados::guardar_leitor_site(&dom, id == 1);
                        }
                    }
                    1 => {
                        let pad = aj.bloquear_rastreadores;
                        let on = dados::bloqueador_ativo(&dom, pad);
                        let itens = [Item::new(aj_txt("On", "オン"), 1).checked(on), Item::new(aj_txt("Off", "オフ"), 2).checked(!on)];
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let novo = id == 1;
                            if novo == pad {
                                dados::guardar_bloqueador_site(&dom, None);
                            } else {
                                dados::guardar_bloqueador_site(&dom, Some(novo));
                            }
                        }
                    }
                    2 => {
                        let pad = aj.autoplay_padrao.clone();
                        let cur = dados::autoplay_modo(&dom, &pad);
                        let itens = [
                            Item::new(web_autoplay_label("all"), 1).checked(cur == "all"),
                            Item::new(web_autoplay_label("sound"), 2).checked(cur == "sound"),
                            Item::new(web_autoplay_label("none"), 3).checked(cur == "none"),
                        ];
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let novo = ["all", "sound", "none"][(id - 1) as usize];
                            if novo == pad {
                                dados::guardar_autoplay_site(&dom, None);
                            } else {
                                dados::guardar_autoplay_site(&dom, Some(novo));
                            }
                        }
                    }
                    3 => {
                        let pad = aj.zoom;
                        let cur = dados::zoom_sites().into_iter().find(|(d, _)| *d == dom).map(|(_, z)| z).unwrap_or(pad);
                        let itens: Vec<Item> = ZOOM_NIVEIS.iter().enumerate().map(|(j, z)| Item::new(web_zoom_label(*z), j as i32 + 1).checked((*z - cur).abs() < 0.005)).collect();
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let z = ZOOM_NIVEIS[(id - 1) as usize];
                            if (z - pad).abs() < 0.005 {
                                dados::remover_zoom(&dom);
                                aplicar_zoom_dominio(&dom, pad);
                            } else {
                                dados::guardar_zoom_site(&dom, z);
                                aplicar_zoom_dominio(&dom, z);
                            }
                        }
                    }
                    4..=9 => {
                        let tp = web_cat_tipo(cat);
                        let pad = dados::permissao_padrao(tp);
                        let cur = dados::permissao_estado(&dom, tp).unwrap_or_else(|| pad.clone());
                        let mut itens = vec![Item::new(web_perm_padrao_label("ask"), 1).checked(cur == "ask")];
                        if cat != 6 {
                            itens.push(Item::new(web_perm_padrao_label("allow"), 2).checked(cur == "allow"));
                        }
                        itens.push(Item::new(web_perm_padrao_label("deny"), 3).checked(cur == "deny"));
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let novo = match (cat == 6, id) {
                                (true, 1) => "ask",
                                (true, _) => "deny",
                                (false, 1) => "ask",
                                (false, 2) => "allow",
                                _ => "deny",
                            };
                            if novo == pad {
                                dados::guardar_permissao_site(&dom, tp, None);
                            } else {
                                dados::guardar_permissao_site(&dom, tp, Some(novo));
                            }
                        }
                    }
                    10 => {
                        let pad = aj.bloquear_popups.clone();
                        let cur = dados::popup_modo(&dom, &pad);
                        let itens = [
                            Item::new(web_popup_label("notify"), 1).checked(cur == "notify"),
                            Item::new(web_popup_label("deny"), 2).checked(cur == "deny"),
                            Item::new(web_popup_label("allow"), 3).checked(cur == "allow"),
                        ];
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let novo = ["notify", "deny", "allow"][(id - 1) as usize];
                            if novo == pad {
                                dados::guardar_popup_site(&dom, None);
                            } else {
                                dados::guardar_popup_site(&dom, Some(novo));
                            }
                        }
                    }
                    12 => {
                        let atual = a().perfil.clone();
                        let perfis = dados::perfis();
                        let mut ops: Vec<(String, String)> = vec![(String::new(), aj_txt("Current Profile", "現在のプロファイル"))];
                        for p in perfis {
                            if p != atual {
                                ops.push((p.clone(), perfil_exibir(&p)));
                            }
                        }
                        let cur = dados::rota_site(&dom).unwrap_or_default();
                        let itens: Vec<Item> = ops.iter().enumerate().map(|(j, (chave, rot))| Item::new(rot.clone(), j as i32 + 1).checked(*chave == cur)).collect();
                        let id = menu_em(r, &itens);
                        if id > 0 {
                            let chave = &ops[(id - 1) as usize].0;
                            if chave.is_empty() {
                                dados::guardar_rota_site(&dom, None);
                            } else {
                                dados::guardar_rota_site(&dom, Some(chave));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        1620..=1699 => {
            *SEL_SITE_ROW.get() = (k - 1620) as usize;
        }
        1382 => {
            aj.notificacoes_perguntar = !aj.notificacoes_perguntar;
        }
        1380 => {
            // botao Excluir: tira a regra explicita do dominio selecionado (volta ao padrao da categoria)
            let cat = (*SEL_SITE_CAT.get()).min(web_cats_visiveis() - 1);
            let linhas = web_linhas_cat(cat);
            let idx = *SEL_SITE_ROW.get();
            if let Some((dom, _)) = linhas.get(idx).cloned() {
                match cat {
                    0 => dados::guardar_leitor_site(&dom, false),
                    1 => dados::guardar_bloqueador_site(&dom, None),
                    2 => dados::guardar_autoplay_site(&dom, None),
                    3 => {
                        dados::remover_zoom(&dom);
                        aplicar_zoom_dominio(&dom, aj.zoom);
                    }
                    4..=9 => {
                        let tp = web_cat_tipo(cat);
                        dados::guardar_permissao_site(&dom, tp, None);
                    }
                    10 => dados::guardar_popup_site(&dom, None),
                    12 => dados::guardar_rota_site(&dom, None),
                    _ => {}
                }
                let n = web_linhas_cat(cat).len();
                *SEL_SITE_ROW.get() = if n == 0 { usize::MAX } else { idx.min(n - 1) };
            }
        }
        1381 => {
            // pop-up "Default setting for other websites": muda so o padrao; regras explicitas ficam como estao
            let cat = (*SEL_SITE_CAT.get()).min(web_cats_visiveis() - 1);
            match cat {
                1 => {
                    let cur = aj.bloquear_rastreadores;
                    let itens = [Item::new(aj_txt("On", "オン"), 1).checked(cur), Item::new(aj_txt("Off", "オフ"), 2).checked(!cur)];
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        aj.bloquear_rastreadores = id == 1;
                    }
                }
                2 => {
                    let cur = aj.autoplay_padrao.clone();
                    let itens = [
                        Item::new(web_autoplay_label("all"), 1).checked(cur == "all"),
                        Item::new(web_autoplay_label("sound"), 2).checked(cur == "sound"),
                        Item::new(web_autoplay_label("none"), 3).checked(cur == "none"),
                    ];
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        aj.autoplay_padrao = ["all", "sound", "none"][(id - 1) as usize].into();
                    }
                }
                3 => {
                    let cur = aj.zoom;
                    let itens: Vec<Item> = ZOOM_NIVEIS.iter().enumerate().map(|(j, z)| Item::new(web_zoom_label(*z), j as i32 + 1).checked((*z - cur).abs() < 0.005)).collect();
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        let z = ZOOM_NIVEIS[(id - 1) as usize];
                        aj.zoom = z;
                        aplicar_zoom_padrao(z);
                    }
                }
                4..=9 => {
                    let tp = web_cat_tipo(cat);
                    let cur = dados::permissao_padrao(tp);
                    let mut itens = vec![Item::new(web_perm_padrao_label("ask"), 1).checked(cur == "ask")];
                    if cat != 6 {
                        itens.push(Item::new(web_perm_padrao_label("allow"), 2).checked(cur == "allow"));
                    }
                    itens.push(Item::new(web_perm_padrao_label("deny"), 3).checked(cur == "deny"));
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        let valor = match (cat == 6, id) {
                            (true, 1) => "ask",
                            (true, _) => "deny",
                            (false, 1) => "ask",
                            (false, 2) => "allow",
                            _ => "deny",
                        };
                        dados::guardar_permissao_padrao(tp, valor);
                    }
                }
                10 => {
                    let cur = aj.bloquear_popups.clone();
                    let itens = [
                        Item::new(web_popup_label("notify"), 1).checked(cur == "notify"),
                        Item::new(web_popup_label("deny"), 2).checked(cur == "deny"),
                        Item::new(web_popup_label("allow"), 3).checked(cur == "allow"),
                    ];
                    let id = menu_em(r, &itens);
                    if id > 0 {
                        aj.bloquear_popups = ["notify", "deny", "allow"][(id - 1) as usize].into();
                    }
                }
                _ => {}
            }
        }
        13 => {
            let s_ = aj.abrir_com == "sessao";
            let id = menu_em(r, &[Item::new(t("A new window"), 1).checked(!s_), Item::new(t("All windows from last session"), 2).checked(s_)]);
            if id > 0 {
                a().ajustes.abrir_com = if id == 2 { "sessao".into() } else { "nova".into() };
            }
        }
        14 => aj.sugestoes = !aj.sugestoes,
        15 => abrir_perfil(&novo_perfil(None)),
        16 => {
            a().vista = Vista::Pagina;
            crate::nova_aba(Some("https://chromewebstore.google.com/category/extensions"), true);
        }
        17 => crate::extensoes::carregar_de_pasta(),
        18 => {
            trocar_painel_ajustes(4);
            a().rolagem = 0.0;
            a().chrome_perfis = crate::chrome::perfis();
        }
        19 => {
            let cp = crate::chrome::perfis();
            let vin = dados::vinculo();
            let mut itens = vec![Item::new(t("None"), 1).checked(vin.pasta.is_empty()), Item::sep()];
            for (i, c) in cp.iter().enumerate() {
                itens.push(Item::new(c.nome.clone(), 10 + i as i32).checked(c.pasta == vin.pasta));
            }
            let id = menu_em(r, &itens);
            let mut v = vin.clone();
            if id == 1 {
                v.pasta.clear();
                v.nome.clear();
                dados::salvar_vinculo(&v);
            } else if id >= 10 {
                if let Some(c) = cp.get((id - 10) as usize) {
                    v.pasta = c.pasta.clone();
                    v.nome = c.nome.clone();
                    v.ultimo = 0;
                    dados::salvar_vinculo(&v);
                    crate::comando(cmd::SINCRONIZAR);
                }
            }
        }
        20 | 21 | 22 => {
            let mut v = dados::vinculo();
            match k {
                20 => v.favoritos = !v.favoritos,
                21 => v.historico = !v.historico,
                _ => v.extensoes = !v.extensoes,
            }
            dados::salvar_vinculo(&v);
        }
        23 => crate::comando(cmd::SINCRONIZAR),
        24 => aj.endereco_completo = !aj.endereco_completo,
        25 => {
            let atual = aj.zoom;
            let itens: Vec<Item> = ZOOM_NIVEIS.iter().enumerate().map(|(i, z)| Item::new(web_zoom_label(*z), i as i32 + 1).checked((*z - atual).abs() < 0.005)).collect();
            let id = menu_em(r, &itens);
            if id > 0 {
                let z = ZOOM_NIVEIS[(id - 1) as usize];
                a().ajustes.zoom = z;
                aplicar_zoom_padrao(z);
            }
        }
        26 => aj.menu_develop = !aj.menu_develop,
        28 => {
            let id = menu_em(r, &[Item::new(t("Downloads"), 1).checked(aj.pasta_downloads.is_empty()), Item::new(t("Other…"), 2).checked(!aj.pasta_downloads.is_empty())]);
            if id == 1 {
                a().ajustes.pasta_downloads.clear();
            } else if id == 2 {
                if let Some(p) = crate::extensoes::escolher_pasta_pub() {
                    a().ajustes.pasta_downloads = p;
                }
            }
        }
        29 => aj.perguntar_download = !aj.perguntar_download,
        30 => {
            const D: [(i64, &str); 6] = [(1, "After one day"), (7, "After one week"), (14, "After two weeks"), (30, "After one month"), (365, "After one year"), (0, "Manually")];
            let atual = aj.remover_hist_dias;
            let itens: Vec<Item> = D.iter().enumerate().map(|(i, (d, n))| Item::new(t(n), i as i32 + 1).checked(*d == atual)).collect();
            let id = menu_em(r, &itens);
            if id > 0 {
                a().ajustes.remover_hist_dias = D[(id - 1) as usize].0;
                dados::podar_historico(a().ajustes.remover_hist_dias);
            }
        }
        31 => aj.leitura_offline = !aj.leitura_offline,
        32 | 33 => {
            if k == 32 {
                aj.autofill_senhas = !aj.autofill_senhas;
            } else {
                aj.autofill_geral = !aj.autofill_geral;
            }
            crate::web::aplicar_seguranca();
        }
        34 | 35 => {
            let q = if k == 34 { t("Remove all saved passwords from Safari?") } else { t("Remove all AutoFill data from Safari?") };
            if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK {
                crate::web::limpar_senhas(k == 34);
            }
        }
        36 => aj.aviso_fraude = !aj.aviso_fraude,
        37 => {
            aj.javascript = !aj.javascript;
            crate::web::aplicar_seguranca();
        }
        38 => {
            aj.bloquear_popups = if aj.bloquear_popups == "allow" { "notify".into() } else { "allow".into() };
        }
        39 => aj.inicial_favoritos = !aj.inicial_favoritos,
        40 => {
            let atual = aj.abrir_aba.clone();
            let id = menu_em(r, &[Item::new(t("Start Page"), 1).checked(atual == "inicio"), Item::new(t("Empty Page"), 2).checked(atual == "vazia"), Item::new(t("Homepage"), 3).checked(atual == "home")]);
            if id > 0 {
                a().ajustes.abrir_aba = ["inicio", "vazia", "home"][(id - 1) as usize].into();
            }
        }
        41 => {
            // "ホームページ" (General): campo editavel direto, como no Safari do Mac. O texto e o cursor
            // sao desenhados pelo proprio app em Direct2D (HOME_EDIT), com o endereco atual selecionado;
            // Enter normaliza e grava (vazio = "未設定"), Esc/clicar fora cancela.
            let _ = r;
            home_edit_abrir();
        }
        600..=699 => {
            if let Some(x) = a().extensoes.get((k - 600) as usize).cloned() {
                let ps = crate::extensoes::permissoes(&x.pasta);
                let mut itens = vec![Item::new(format!("{} {}", x.nome, x.versao), 0).disabled(true), Item::sep(), Item::new(t("This extension can:"), 0).disabled(true)];
                if ps.is_empty() {
                    itens.push(Item::new(t("No special permissions"), 0).disabled(true));
                }
                for p in ps.iter().take(30) {
                    itens.push(Item::new(format!("• {p}"), 0).disabled(true));
                }
                if x.opcoes.is_some() {
                    itens.push(Item::sep());
                    itens.push(Item::new(t("Options…"), 1));
                }
                if menu_em(r, &itens) == 1 {
                    if let Some(i) = a().extensoes.iter().position(|e| e.id == x.id) {
                        crate::extensoes::abrir_opcoes(i);
                    }
                }
            }
        }
        300..=399 => {
            let mut v = dados::permissoes();
            let i = (k - 300) as usize;
            if i < v.len() {
                let id = menu_em(r, &[Item::new(t("Allow"), 1).checked(v[i].2), Item::new(t("Deny"), 2).checked(!v[i].2), Item::sep(), Item::new(t("Ask"), 3)]);
                match id {
                    1 => v[i].2 = true,
                    2 => v[i].2 = false,
                    3 => {
                        v.remove(i);
                    }
                    _ => {}
                }
                dados::salvar_permissoes(&v);
            }
        }
        400..=499 => {
            if let Some((d, _)) = dados::zoom_sites().get((k - 400) as usize) {
                dados::remover_zoom(d);
            }
        }
        500..=599 => {
            if let Some(d) = dados::leitor_sites().get((k - 500) as usize).cloned() {
                dados::alternar_leitor_site(&d);
            }
        }
        27 => {
            a().vista = Vista::Ajustes;
            a().painel = 5;
        }
        100..=139 => crate::extensoes::ativar((k - 100) as usize),
        140..=179 => {
            let i = (k - 140) as usize;
            if let Some(x) = a().extensoes.get(i) {
                let q = format!("{} “{}”?", t("Remove the extension"), x.nome);
                if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK {
                    crate::extensoes::remover(i);
                }
            }
        }
        180..=199 => importar_chrome((k - 180) as usize, r),
        220..=299 => {
            if let Some(x) = a().extensoes.get((k - 220) as usize) {
                let mut v = dados::extensoes_ocultas();
                if v.contains(&x.id) {
                    v.retain(|y| *y != x.id);
                } else {
                    v.push(x.id.clone());
                }
                dados::salvar_extensoes_ocultas(&v);
            }
        }
        200..=219 => {
            if let Some(p) = dados::perfis().get((k - 200) as usize) {
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                shell_open(&exe, Some(&format!("--perfil \"{p}\"")));
            }
        }
        _ => {}
    }
    dados::salvar_ajustes(&a().ajustes);
    // avisa as janelas do navegador (outro processo) para aplicarem os ajustes na hora
    crate::avisar_ajustes_mudou();
    crate::reconstruir_menu();
    crate::posicionar();
    crate::invalidar();
}

// ------------------------------------------------------------------ Histórico
static RET_BUSCA_HIST: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));
pub fn editar_busca_historico(_r: RectF) {
    let r = *RET_BUSCA_HIST.get();
    let ft = a().filtro.clone();
    field_open(rf(r.left + 26.0, r.top + 2.0, r.right - 6.0, r.bottom - 2.0), &ft, 13.0, false, |texto, _tecla| {
        a().filtro = texto;
        crate::invalidar();
    });
}

fn historico(p: RectF) {
    let e = crate::escuro();
    fill(p, fundo_pagina(), 0.0);
    push_clip(p);
    let w_ = (p.right - p.left - 60.0).min(760.0);
    let x0 = (p.left + p.right) / 2.0 - w_ / 2.0;
    let mut y = p.top + 24.0 - a().rolagem;
    let y_ini = y;
    text(&t("History"), tf("titulo"), rf(x0, y, x0 + w_ - 160.0, y + 32.0), texto_c());
    // a busca (como o campo "Buscar" do Histórico do Safari)
    let bb = rf(x0 + w_ - 400.0, y + 4.0, x0 + w_ - 160.0, y + 28.0);
    fill(bb, if e { rgb(58, 58, 62, 1.0) } else { rgb(255, 255, 255, 1.0) }, if liquid() { 12.0 } else { 6.0 });
    stroke_rect(bb, col(0.0, 0.0, 0.0, 0.1), if liquid() { 12.0 } else { 6.0 }, 0.5);
    icone_lupa(rf(bb.left + 4.0, bb.top, bb.left + 24.0, bb.bottom), cinza_c());
    if app2d::s().field.h.0.is_null() {
        let ft = a().filtro.clone();
        text(if ft.is_empty() { t("Search History") } else { ft }.as_str(), tf("corpo"), rf(bb.left + 26.0, bb.top, bb.right - 6.0, bb.bottom), if a().filtro.is_empty() { cinza_c() } else { texto_c() });
    }
    *RET_BUSCA_HIST.get() = bb;
    hit(bb, Acao::BuscaHistorico);
    let lim = rf(x0 + w_ - 150.0, y + 4.0, x0 + w_, y + 28.0);
    fill(lim, if e { rgb(70, 70, 74, 1.0) } else { rgb(255, 255, 255, 1.0) }, if liquid() { 12.0 } else { 6.0 });
    stroke_rect(lim, col(0.0, 0.0, 0.0, 0.1), if liquid() { 12.0 } else { 6.0 }, 0.5);
    text(&t("Clear History…"), tf("corpoC"), lim, texto_c());
    hit(lim, Acao::LimparHistorico);
    y += 48.0;
    let filtro = a().filtro.to_lowercase();
    let hist: Vec<(usize, dados::Link)> = a().historico.iter().cloned().enumerate().filter(|(_, l)| filtro.is_empty() || l.titulo.to_lowercase().contains(&filtro) || l.url.to_lowercase().contains(&filtro)).collect();
    if hist.is_empty() {
        text(&t("No History"), tf("corpoC"), rf(x0, y + 40.0, x0 + w_, y + 70.0), cinza_c());
    }
    let mut dia_atual = i64::MIN;
    let fuso = fuso_local();
    for (i, l) in hist.iter().take(600).map(|(i, l)| (*i, l)) {
        let dia = (l.quando + fuso).div_euclid(86400);
        if dia != dia_atual {
            dia_atual = dia;
            y += 6.0;
            let hoje = (dados::agora() + fuso).div_euclid(86400);
            let nome = if dia == hoje {
                t("Today")
            } else if dia == hoje - 1 {
                t("Yesterday")
            } else {
                data_de(l.quando + fuso)
            };
            text(&nome, tf("corpoB"), rf(x0, y, x0 + w_, y + 24.0), texto_c());
            y += 28.0;
        }
        let r = rf(x0, y, x0 + w_, y + 28.0);
        if y > p.top - 30.0 && y < p.bottom + 30.0 {
            if quente(&r) {
                fill(r, col(0.0, 0.0, 0.0, if e { 0.0 } else { 0.05 }), 6.0);
                if e {
                    fill(r, col(1.0, 1.0, 1.0, 0.08), 6.0);
                }
            }
            let hm = (l.quando + fuso).rem_euclid(86400);
            text(&format!("{:02}:{:02}", hm / 3600, hm % 3600 / 60), tf("peq"), rf(r.left + 8.0, r.top, r.left + 48.0, r.bottom), cinza_c());
            let ic = rf(r.left + 54.0, r.top + 6.0, r.left + 70.0, r.top + 22.0);
            if let Some(b) = icone_do_site(&l.url, None) {
                desenha_bmp(&b, ic, 1.0);
            } else if !globe_wacos(ic, cinza_c()) {
                glifo("\u{E774}", "i12", ic, cinza_c());
            }
            text(&if l.titulo.is_empty() { l.url.clone() } else { l.titulo.clone() }, tf("corpo"), rf(r.left + 78.0, r.top, r.right - 200.0, r.bottom), texto_c());
            text(&dados::dominio(&l.url), tf("corpoR"), rf(r.right - 196.0, r.top, r.right - 8.0, r.bottom), cinza_c());
            hit(r, Acao::Link(3, i));
        }
        y += 28.0;
    }
    a().rolagem_total = (y - y_ini + 40.0 - (p.bottom - p.top)).max(0.0);
    pop_clip();
}
fn fuso_local() -> i64 {
    use comum::windows::Win32::System::Time::*;
    let mut tz = TIME_ZONE_INFORMATION::default();
    let r = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = tz.Bias + if r == 2 { tz.DaylightBias } else { 0 };
    -(bias as i64) * 60
}
fn data_de(s: i64) -> String {
    // dias desde 1970 -> data civil
    let z = s.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let st = comum::windows::Win32::Foundation::SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
    comum::idioma::date(&st, 1)
}

// ------------------------------------------------------------------ pintura
/// o canto da janela (pt): Sequoia ~10, Tahoe 26 (janela com barra de ferramentas), Golden Gate 16 (MEDIDAS.md)
pub fn raio_janela() -> f32 {
    // especificação: Sequoia 10 (janela pequena 8); Tahoe com barra de ferramentas 26 / só barra de
    // título 16; Golden Gate 16. A janela de Ajustes é a janela pequena / só de barra de título.
    if a().ajustes_janela {
        match a().tema {
            // Sequoia é fixo (10) em qualquer tipo de janela; Tahoe com NSToolbar tem 26 e sem (Ajustes) 16
            Tema::Sequoia => 10.0,
            Tema::Tahoe => 16.0,
            Tema::Golden => 16.0,
        }
    } else {
        match a().tema {
            Tema::Sequoia => 10.0,
            Tema::Tahoe => 26.0,
            Tema::Golden => 16.0,
        }
    }
}
fn com_cantos() -> bool {
    !a().tela_cheia && unsafe { !comum::windows::Win32::UI::WindowsAndMessaging::IsZoomed(a().hwnd).as_bool() }
}
/// PNG -> px × px BGRA pré-multiplicado (ícones nos menus)
pub fn png_bgra(png: &[u8], px: u32) -> Option<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let st = wic.CreateStream().ok()?;
        st.InitializeFromMemory(png).ok()?;
        let dec = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()?;
        let fr = dec.GetFrame(0).ok()?;
        let sc_ = wic.CreateBitmapScaler().ok()?;
        sc_.Initialize(&fr, px, px, WICBitmapInterpolationModeFant).ok()?;
        let cv = wic.CreateFormatConverter().ok()?;
        cv.Initialize(&sc_, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut buf = vec![0u8; (px * px * 4) as usize];
        cv.CopyPixels(std::ptr::null(), px * 4, &mut buf).ok()?;
        Some(buf)
    }
}

fn draw_geo(g: &ID2D1PathGeometry, c: Cor, w_: f32) {
    unsafe {
        if let Ok(b) = rt().CreateSolidColorBrush(&c, None) {
            rt().DrawGeometry(g, &b, w_, None);
        }
    }
}
fn push_geo_layer(g: &ID2D1PathGeometry) {
    unsafe {
        let Ok(layer) = rt().CreateLayer(None) else { return };
        let gm: ID2D1Geometry = match comum::windows::core::Interface::cast(g) {
            Ok(x) => x,
            Err(_) => return,
        };
        let p = D2D1_LAYER_PARAMETERS {
            contentBounds: comum::windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
            geometricMask: std::mem::ManuallyDrop::new(Some(gm)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: comum::windows::Foundation::Numerics::Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        rt().PushLayer(&p, &layer);
        let _ = std::mem::ManuallyDrop::into_inner(p.geometricMask);
        *CAMADA.get() = true;
    }
}
fn pop_geo_layer() {
    if std::mem::replace(CAMADA.get(), false) {
        unsafe { rt().PopLayer() };
    }
}
static CAMADA: Global<bool> = Global::new(false);

/// o fio de 1 px em volta da janela (no Mac: escuro por fora e, no escuro, um brilho claro por dentro)
fn borda_janela(l: &Layout) {
    // tudo em pixel físico: o fio ocupa exatamente a 1ª coluna/linha de pixels (e o brilho do escuro a 2ª), que é
    // a margem que a página (janela do motor, posta em pixels) deixa livre. Em pontos (0,5 pt / 1 pt) o fio caía
    // entre dois pixels com escala acima de 100% e ficava desalinhado com a borda da página
    let s_ = sc();
    let px = 1.0 / s_;
    let rr = (raio_janela() * s_).round();
    let e = crate::escuro();
    unsafe {
        if let Some(g) = comum::squircle::squircle(d2d(), rf(0.5 * px, 0.5 * px, l.w - 0.5 * px, l.h - 0.5 * px), (rr - 0.5) * px) {
            draw_geo(&g, if e { col(0.0, 0.0, 0.0, 0.85) } else { col(0.0, 0.0, 0.0, 0.22) }, px);
        }
        if e {
            if let Some(g) = comum::squircle::squircle(d2d(), rf(1.5 * px, 1.5 * px, l.w - 1.5 * px, l.h - 1.5 * px), (rr - 1.5) * px) {
                draw_geo(&g, col(1.0, 1.0, 1.0, 0.13), px);
            }
        }
    }
}

// ------------------------------------------------------------------ vidro (Liquid Glass)
// Tahoe e Sequoia: a janela desenha numa swap chain da Composição (comum::tahoe::Gfx, por cima das janelas-filhas:
// por baixo, o alvo do vidro (tahoe::frame) falhava com DCOMPOSITION_ERROR_WINDOW_ALREADY_COMPOSED e a lateral ficava transparente) e
// o vidro desfocado do papel de parede (tahoe::frame) aparece onde a barra lateral fica transparente (set_panel),
// como no Finder e nos Ajustes. Golden Gate: a barra lateral é quase chapada (macOS 27), sem vidro.
static GFX: Global<Option<comum::tahoe::Gfx>> = Global::new(None);
static VIDRO_FALHOU: Global<bool> = Global::new(false);
/// a janela desenha sempre pela Composição (em todos os temas): trocar de caminho ao mudar de tema deixava a
/// imagem velha da Composição por cima e a barra "travava" ao voltar para o Golden Gate
fn quer_vidro() -> bool {
    !app2d::modo_foto() && !*VIDRO_FALHOU.get()
}
/// o vidro de verdade na barra lateral: Tahoe e Sequoia (no Golden Gate ela é quase chapada).
/// Sequoia: translúcido só com a janela ativa (vidro da Composição, de volta ao material de origem);
/// inativa, cai na cor opaca. Tahoe mantém o vidro sempre.
pub fn vidro_ativo() -> bool {
    GFX.get().is_some() && quer_vidro() && a().tema != Tema::Golden && (a().tema != Tema::Sequoia || a().ativo)
}
/// o tamanho da swap chain segue a janela (WM_SIZE)
pub fn vidro_tamanho() {
    if let Some(g) = GFX.get().as_mut() {
        let mut r = RECT::default();
        unsafe {
            let _ = comum::windows::Win32::UI::WindowsAndMessaging::GetClientRect(a().hwnd, &mut r);
        }
        if r.right > 0 && r.bottom > 0 {
            g.resize(r.right as u32, r.bottom as u32);
        }
    }
}
/// tema mudou: liga/desliga o vidro
pub fn vidro_tema() {
    let h = a().hwnd;
    if GFX.get().is_some() {
        comum::tahoe::frame(h, true);
        comum::tahoe::size_estilo(h, crate::escuro(), false, a().tema == Tema::Sequoia);
        if !vidro_ativo() {
            comum::tahoe::set_panel(h, rf(0.0, 0.0, 0.0, 0.0), 0.0);
        }
    }
}
/// apaga (deixa transparente) uma área já pintada: ali aparece o vidro de baixo
fn furar(r: RectF, rad: f32) {
    unsafe {
        let Ok(dc) = comum::windows::core::Interface::cast::<ID2D1DeviceContext>(rt()) else { return };
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
        fill(r, col(0.0, 0.0, 0.0, 0.0), rad);
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
    }
}

pub fn pintar() {
    if quer_vidro() {
        let h = a().hwnd;
        if GFX.get().is_none() {
            // A swap chain fica sempre por cima das janelas-filhas: o vidro da Composição (Tahoe e, de
            // volta à origem, também Sequoia) aparece pelo furo da barra lateral. Trocas de tema em tempo
            // real funcionam sem recriar a swap chain.
            match comum::tahoe::Gfx::init(h) {
                Some(g) => {
                    *GFX.get() = Some(g);
                    // o quadro do DWM na janela inteira: senão a superfície do Windows aparecia numa coluna de 1 px
                    // na borda (a "linha vazando" embaixo da barra), como o Arquivador faz com o vidro
                    unsafe {
                        let _ = comum::windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(h, &comum::windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
                    }
                    comum::tahoe::frame(h, true);
                    comum::tahoe::size_estilo(h, crate::escuro(), false, a().tema == Tema::Sequoia);
                    vidro_tamanho();
                }
                None => *VIDRO_FALHOU.get() = true,
            }
        }
        if let Some(g) = GFX.get().as_ref() {
            if g.minimizada() {
                return; // ao restaurar, o WM_SIZE pede o quadro de novo
            }
            if let Some(dc) = g.begin(sc() * 96.0) {
                let alvo: Option<ID2D1RenderTarget> = comum::windows::core::Interface::cast(&dc).ok();
                let pincel = unsafe { dc.CreateSolidColorBrush(&col(0.0, 0.0, 0.0, 1.0), None) }.ok();
                if let (Some(alvo), Some(pincel)) = (alvo, pincel) {
                    app2d::s().rt = Some(alvo);
                    app2d::s().br = Some(pincel);
                    corpo();
                    let _ = g.end();
                    return;
                }
                let _ = g.end();
            }
        }
    }
    if !begin_paint() {
        return;
    }
    corpo();
    end_paint();
}

fn corpo() {
    a().hits.clear();
    // os cantos: fora da curva fica transparente (na janela o recorte já corta; na foto vira o canto de verdade)
    // Em Sequoia (DWM acrílico) o recorte e o fio são os do próprio DWM: nada de máscara D2D nem borda própria,
    // senão a curva de 10 pt do D2D briga com a curva do DWM e sobra folga/borda cortada no canto.
    // A janela de Ajustes passa pelo MESMO caminho da janela normal (máscara de canto, fio da borda, cores
    // de fundo/barra); antes ela retornava antes disso e o canto/borda/cores ficavam diferentes do normal.
    let cantos = com_cantos();
    let mascara = if cantos {
        let l0 = layout();
        clear(col(0.0, 0.0, 0.0, 0.0));
        unsafe { comum::squircle::squircle(d2d(), rf(0.0, 0.0, l0.w, l0.h), (raio_janela() * sc()).round() / sc()) }
    } else {
        None
    };
    if let Some(g) = &mascara {
        push_geo_layer(g);
    }
    let l = layout();
    if mascara.is_some() {
        fill(rf(0.0, 0.0, l.w, l.h), fundo_pagina(), 0.0);
    } else {
        clear(fundo_pagina());
    }
    if a().ajustes_janela {
        // janela própria de Ajustes (Safari > Ajustes… / Cmd+,): faixa de título com as bolinhas e o nome,
        // e o painel de Ajustes (o mesmo desenho da página de Ajustes) no resto da janela
        let e = crate::escuro();
        let ht = altura_titulo_ajustes();
        fill(rf(0.0, 0.0, l.w, l.h), aj_fundo(), 0.0);
        let topo = rf(0.0, 0.0, l.w, ht);
        fill(topo, aj_barra(), 0.0);
        // sem fio entre a barra de titulo e a barra de categorias (o titulo e as abas formam um bloco so)
        text(&titulo_ajustes(a().painel), tf("tituloJanela"), rf(0.0, 0.0, l.w, ht - 2.0), aj_texto_titulo());
        semaforos_ajustes(if a().tema == Tema::Sequoia { 25.5 } else { 16.0 });
        // (Tahoe sem NSToolbar: centro (16,16); Sequoia fixo (25.5,25.5))
        ajustes(rf(0.0, ht, l.w, l.h));
        if mascara.is_some() {
            pop_geo_layer();
            borda_janela(&l);
        }
        return;
    }
    // Swap chain por cima das janelas-filhas: com a página viva do WebView2 na frente (não é a Página Inicial, não
    // há sugestões/foto/erro), a área dela vira um furo transparente para o motor aparecer por baixo; o fundo
    // opaco acima só existe para os casos desenhados pelo próprio Safari.
    if quer_vidro() && GFX.get().is_some() && a().vista == Vista::Pagina && !a().cur().inicio && a().sugestoes.is_empty() && !a().erro_motor && !app2d::modo_foto() {
        furar(l.pagina, 0.0);
    }
    let p = l.pagina;
    // área da página
    let pv = anim("vista");
    let escala_vista = pv < 1.0 && a().vista != Vista::Pagina;
    if escala_vista {
        let k = 0.94 + 0.06 * pv;
        let (cx, cy) = ((l.barra.left + l.w) / 2.0, (BARRA + l.h) / 2.0);
        unsafe {
            rt().SetTransform(&comum::windows::Foundation::Numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx * (1.0 - k), M32: cy * (1.0 - k) });
        }
    }
    match a().vista {
        Vista::VisaoAbas => visao_abas(rf(l.barra.left, BARRA, l.w, l.h)),
        Vista::Ajustes => ajustes(rf(l.barra.left, BARRA, l.w, l.h)),
        Vista::Historico => historico(rf(l.barra.left, BARRA, l.w, l.h)),
        Vista::Favoritos => editar_favoritos(rf(l.barra.left, BARRA, l.w, l.h)),
        Vista::Pagina => {
            let tb = a().cur();
            let (inicio, id, mini) = (tb.inicio, tb.id, tb.miniatura.clone());
            if inicio {
                pagina_inicial(p);
            } else if !a().sugestoes.is_empty() && !app2d::modo_foto() {
                // digitando no campo: a página vira a imagem dela (a janela-filha não deixa nada por cima)
                match mini.and_then(|png| bitmap((id, 1), &png)) {
                    Some(b) => desenha_bmp(&b, rf(p.left, p.top, p.left + unsafe { b.GetSize() }.width, p.top + unsafe { b.GetSize() }.height), 1.0),
                    None => fill(p, fundo_pagina(), 0.0),
                }
            } else if a().erro_motor {
                fill(p, fundo_pagina(), 0.0);
                text(&t("Safari can't open pages because the Microsoft Edge WebView2 Runtime isn't installed."), tf("corpoC"), rf(p.left, p.top + 80.0, p.right, p.top + 110.0), cinza_c());
            } else if app2d::modo_foto() {
                // a janela-filha do WebView2 não entra na foto: a imagem da página vem do motor (DevTools)
                if let Some(b) = mini.and_then(|png| bitmap((id, 1), &png)) {
                    desenha_bmp(&b, rf(p.left, p.top, p.left + unsafe { b.GetSize() }.width, p.top + unsafe { b.GetSize() }.height), 1.0);
                } else {
                    fill(p, rgb(255, 255, 255, 1.0), 0.0);
                }
            }
        }
    }
    if escala_vista {
        unsafe {
            rt().SetTransform(&comum::windows::Foundation::Numerics::Matrix3x2::identity());
        }
    }
    let fv = anim_suave("vista");
    if fv < 1.0 && a().vista != Vista::Pagina {
        fill(rf(l.barra.left, BARRA, l.w, l.h), col(fundo_pagina().r, fundo_pagina().g, fundo_pagina().b, 1.0 - fv), 0.0);
    }
    barra_busca(&l);
    faixa_loja(&l);
    barra_favoritos(&l);
    barra_abas(&l);
    barra(&l);
    lateral(&l);
    lista_sugestoes();
    if mascara.is_some() {
        pop_geo_layer();
        borda_janela(&l);
    }
}

/// WM_CTLCOLOREDIT: o campo de texto (endereço ou busca na página) com o fundo do campo desenhado
pub fn cor_campo(dc: HDC) -> LRESULT {
    let c = *COR_CAMPO.get();
    let priv_ = a().privado && a().busca.is_none();
    let to = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let r = field_colors(dc, colorref(to(c.r), to(c.g), to(c.b)));
    let fundo = if priv_ { c } else { c };
    unsafe {
        SetTextColor(dc, if luminancia(fundo) < 0.5 { COLORREF(0x00F0F0F0) } else { COLORREF(0x001F1D1D) });
    }
    r
}

pub fn ret_campo() -> RectF {
    *RET_CAMPO.get()
}

pub fn abrir_campo_endereco() {
    let r = *RET_CAMPO.get();
    if r.right <= r.left {
        return;
    }
    let url = if a().cur().inicio || a().vista != Vista::Pagina { String::new() } else { a().cur().url.clone() };
    let campo = rf(r.left + 34.0, r.top + 2.0, r.right - 34.0, r.bottom - 2.0);
    // as sugestões usam o histórico; a página atual vira imagem para ficar por baixo da lista
    a().historico = dados::historico();
    a().sugestoes.clear();
    a().sug_sel = -1;
    *LEN_ANTES.get() = url.chars().count();
    {
        let t = a().cur();
        if let (Some(wv), false) = (t.wv.clone(), t.inicio) {
            crate::web::capturar(t.id, &wv);
        }
    }
    let _ = campo;
    field_close();
    let n = url.chars().count();
    *CAMPO.get() = Some(Campo { txt: url.chars().collect(), cur: n, anc: 0, rol: 0.0, arrastando: false });
    unsafe {
        let _ = comum::windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(a().hwnd);
        comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 9, 530, None);
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
}

// ------------------------------------------------------------------ o campo de endereço desenhado pelo Safari
// (o campo do Windows tinha a seleção azul-forte e a fonte GDI; este segue o Safari: seleção clara, cursor que pisca)
pub struct Campo {
    txt: Vec<char>,
    cur: usize,
    anc: usize,
    rol: f32,
    arrastando: bool,
}
static CAMPO: Global<Option<Campo>> = Global::new(None);
static PISCA: Global<u32> = Global::new(0);
static LEN_ANTES: Global<usize> = Global::new(0);

/// foto: o campo aberto com o texto e a parte completada selecionada
pub fn campo_foto(s: &str, digitado: usize) {
    let txt: Vec<char> = s.chars().collect();
    let n = txt.len();
    *CAMPO.get() = Some(Campo { txt, cur: n, anc: digitado.min(n), rol: 0.0, arrastando: false });
}
pub fn campo_ativo() -> bool {
    CAMPO.get().is_some()
}
fn campo_texto() -> String {
    CAMPO.get().as_ref().map(|c| c.txt.iter().collect()).unwrap_or_default()
}
/// teste: põe um texto no campo como se tivesse sido digitado
pub fn campo_definir(s: &str) {
    if let Some(c) = CAMPO.get().as_mut() {
        c.txt = s.chars().collect();
        c.cur = c.txt.len();
        c.anc = c.cur;
    }
    endereco_mudou();
}
/// fecha o campo: Enter vai para o endereço (ou a sugestão escolhida); Esc e clique fora só fecham
pub fn fechar_campo(tecla: i32) {
    let Some(c) = CAMPO.get().take() else { return };
    unsafe {
        let _ = comum::windows::Win32::UI::WindowsAndMessaging::KillTimer(a().hwnd, 9);
    }
    let texto: String = c.txt.iter().collect();
    a().editando = false;
    let escolhida = if a().sug_sel >= 0 { a().sugestoes.get(a().sug_sel as usize).cloned() } else { None };
    a().sugestoes.clear();
    a().sug_sel = -1;
    if tecla == 0x0D {
        match escolhida {
            Some(sg) => crate::ir_para(&sg.url),
            None => crate::ir_para(&texto),
        }
    } else if let Some(wv) = a().abas.get(a().atual).filter(|t| !t.inicio).and_then(|t| t.ctl.clone()) {
        // devolve o foco à página
        unsafe {
            let _ = wv.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
    crate::posicionar();
    crate::invalidar();
}
fn sel(c: &Campo) -> (usize, usize) {
    (c.cur.min(c.anc), c.cur.max(c.anc))
}
fn apagar_sel(c: &mut Campo) -> bool {
    let (i, j) = sel(c);
    if i == j {
        return false;
    }
    c.txt.drain(i..j);
    c.cur = i;
    c.anc = i;
    true
}
fn mudou() {
    *PISCA.get() = crate::tick();
    endereco_mudou();
    crate::invalidar();
}
/// WM_CHAR com o campo aberto
pub fn caracter(ch: u32) -> bool {
    let Some(c) = CAMPO.get().as_mut() else { return false };
    let Some(ch) = char::from_u32(ch) else { return true };
    if ch < ' ' || ch == '\u{7f}' {
        return true; // Enter, Esc, Backspace e os Ctrl+letra vêm pelo WM_KEYDOWN
    }
    apagar_sel(c);
    c.txt.insert(c.cur, ch);
    c.cur += 1;
    c.anc = c.cur;
    mudou();
    true
}
/// WM_KEYDOWN com o campo aberto: true = tratada aqui
pub fn tecla_campo(vk: u16) -> bool {
    let ctrl = crate::ctrl_pressionado();
    let shift = unsafe { (comum::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) as u16 & 0x8000) != 0 };
    match vk {
        0x0D => {
            fechar_campo(0x0D);
            return true;
        }
        0x1B => {
            fechar_campo(0x1B);
            return true;
        }
        0x09 => {
            fechar_campo(0);
            return true;
        }
        0x26 | 0x28 if !a().sugestoes.is_empty() => {
            let n = a().sugestoes.len() as i32;
            let s_ = a().sug_sel;
            a().sug_sel = if vk == 0x28 { (s_ + 1).min(n - 1) } else { (s_ - 1).max(-1) };
            crate::invalidar();
            return true;
        }
        _ => {}
    }
    let Some(c) = CAMPO.get().as_mut() else { return false };
    let n = c.txt.len();
    // o começo da palavra antes/depois (Ctrl+setas, Ctrl+Backspace)
    let palavra_esq = |c: &Campo| {
        let mut k = c.cur;
        while k > 0 && !c.txt[k - 1].is_alphanumeric() {
            k -= 1;
        }
        while k > 0 && c.txt[k - 1].is_alphanumeric() {
            k -= 1;
        }
        k
    };
    let palavra_dir = |c: &Campo| {
        let mut k = c.cur;
        while k < c.txt.len() && !c.txt[k].is_alphanumeric() {
            k += 1;
        }
        while k < c.txt.len() && c.txt[k].is_alphanumeric() {
            k += 1;
        }
        k
    };
    match vk {
        0x25 | 0x27 | 0x24 | 0x23 => {
            let (i, j) = sel(c);
            let novo = match vk {
                0x25 if !shift && i != j => i,
                0x27 if !shift && i != j => j,
                0x25 if ctrl => palavra_esq(c),
                0x27 if ctrl => palavra_dir(c),
                0x25 => c.cur.saturating_sub(1),
                0x27 => (c.cur + 1).min(n),
                0x24 => 0,
                _ => n,
            };
            c.cur = novo;
            if !shift {
                c.anc = novo;
            }
        }
        0x08 => {
            if !apagar_sel(c) && c.cur > 0 {
                let ini = if ctrl { palavra_esq(c) } else { c.cur - 1 };
                c.txt.drain(ini..c.cur);
                c.cur = ini;
                c.anc = ini;
            }
            mudou();
            return true;
        }
        0x2E => {
            if !apagar_sel(c) && c.cur < n {
                let fim = if ctrl { palavra_dir(c) } else { c.cur + 1 };
                c.txt.drain(c.cur..fim);
            }
            mudou();
            return true;
        }
        _ if ctrl => match vk as u8 {
            b'A' => {
                c.anc = 0;
                c.cur = n;
            }
            b'C' | b'X' => {
                let (i, j) = sel(c);
                if i != j {
                    let s: String = c.txt[i..j].iter().collect();
                    clipboard_set_text(a().hwnd, &s);
                    if vk as u8 == b'X' {
                        apagar_sel(c);
                        mudou();
                    }
                }
                return true;
            }
            b'V' => {
                if let Some(s) = clipboard_get_text(a().hwnd) {
                    apagar_sel(c);
                    let s: Vec<char> = s.chars().filter(|ch| *ch != '\r' && *ch != '\n').collect();
                    let k = s.len();
                    for (q, ch) in s.into_iter().enumerate() {
                        c.txt.insert(c.cur + q, ch);
                    }
                    c.cur += k;
                    c.anc = c.cur;
                    mudou();
                }
                return true;
            }
            // os atalhos do Safari (Ctrl+T, Ctrl+W...) seguem para a janela
            _ => return false,
        },
        _ => return false,
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
    true
}
/// a posição do caractere mais perto de x (pt) dentro do campo
fn indice_em(x: f32) -> usize {
    let Some(c) = CAMPO.get().as_ref() else { return 0 };
    let r = area_texto();
    let f = tf("campoL");
    let alvo = x - r.left + c.rol;
    let mut ant = 0.0;
    for k in 1..=c.txt.len() {
        let s: String = c.txt[..k].iter().collect();
        let w = text_w(f, &s);
        if alvo < (ant + w) / 2.0 {
            return k - 1;
        }
        ant = w;
    }
    c.txt.len()
}
fn area_texto() -> RectF {
    let r = *RET_CAMPO.get();
    rf(r.left + 34.0, r.top, r.right - 34.0, r.bottom)
}
/// clique dentro do campo aberto: põe o cursor (Shift estende; duplo seleciona tudo)
pub fn clique_campo(x: f32, shift: bool, duplo: bool) {
    let k = indice_em(x);
    if let Some(c) = CAMPO.get().as_mut() {
        if duplo {
            c.anc = 0;
            c.cur = c.txt.len();
        } else {
            c.cur = k;
            if !shift {
                c.anc = k;
            }
            c.arrastando = true;
        }
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
}
pub fn arrastar_campo(x: f32, solto: bool) {
    let k = indice_em(x);
    if let Some(c) = CAMPO.get().as_mut() {
        if c.arrastando {
            c.cur = k;
        }
        if solto {
            c.arrastando = false;
        }
    }
    crate::invalidar();
}
pub fn campo_contem(x: f32, y: f32) -> bool {
    let r = *RET_CAMPO.get();
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
/// o texto, a seleção (azul-clara, como no Mac) e o cursor de um campo em edição, dentro da área `r`
fn desenha_campo_edicao(c: &mut Campo, r: RectF, f: &IDWriteTextFormat, cor_texto: Cor, cor_cursor: Cor) {
    let larg = |k: usize| -> f32 {
        if k == 0 {
            0.0
        } else {
            text_w(f, &c.txt[..k].iter().collect::<String>())
        }
    };
    // rola para o cursor ficar à vista
    let xc = larg(c.cur);
    let w = r.right - r.left;
    if xc - c.rol > w - 4.0 {
        c.rol = xc - w + 4.0;
    }
    if xc - c.rol < 0.0 {
        c.rol = xc;
    }
    push_clip(r);
    let (i, j) = sel(c);
    let cy = (r.top + r.bottom) / 2.0;
    if i != j {
        let (x0, x1) = (r.left + larg(i) - c.rol, r.left + larg(j) - c.rol);
        let cor_sel = match (semaforo::grafite(), crate::escuro()) {
            (true, true) => rgb(88, 92, 100, 1.0),
            (true, false) => rgb(208, 211, 216, 1.0),
            (false, true) => rgb(63, 99, 139, 1.0),
            (false, false) => rgb(179, 215, 255, 1.0),
        };
        fill(rf(x0, cy - 9.0, x1, cy + 9.0), cor_sel, 3.0);
    }
    let s: String = c.txt.iter().collect();
    text(&s, f, rf(r.left - c.rol, r.top, r.left - c.rol + 4000.0, r.bottom), cor_texto);
    // o cursor pisca (e fica aceso logo depois de digitar)
    let t = crate::tick().wrapping_sub(*PISCA.get());
    if i == j && (t / 530) % 2 == 0 {
        let x = r.left + xc - c.rol;
        fill(rf(x, cy - 8.5, x + 1.5, cy + 8.5), cor_cursor, 0.75);
    }
    pop_clip();
}
/// o texto, a seleção (azul-clara, como no Mac) e o cursor do campo de endereço
fn desenhar_campo_aberto(cor_texto: Cor) {
    let Some(c) = CAMPO.get().as_mut() else { return };
    let r = area_texto();
    desenha_campo_edicao(c, r, tf("campoL"), cor_texto, azul());
}

// ------------------------------------------------------------------ campo Homepage dos Ajustes (edição no próprio Direct2D)
// O EDIT nativo do Windows (app2d::field_open) não fica visível na janela de Ajustes do Safari (a janela
// desenha em Direct2D sem superfície de redirecionamento), então o campo Homepage tem o próprio editor:
// o texto, a seleção e o cursor são desenhados junto com o resto da janela.
static HOME_EDIT: Global<Option<Campo>> = Global::new(None);
/// retângulo do campo Homepage na última pintura da janela de Ajustes
static HOME_CAMPO_RECT: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));
fn home_area() -> RectF {
    let r = *HOME_CAMPO_RECT.get();
    rf(r.left + 10.0, r.top, r.right - 10.0, r.bottom)
}
pub fn home_edit_ativo() -> bool {
    HOME_EDIT.get().is_some()
}
/// abre a edição do campo Homepage com o endereço atual inteiro selecionado
pub fn home_edit_abrir() {
    let atual = a().ajustes.homepage.clone();
    let n = atual.chars().count();
    *HOME_EDIT.get() = Some(Campo { txt: atual.chars().collect(), cur: n, anc: 0, rol: 0.0, arrastando: false });
    unsafe {
        let _ = comum::windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(a().hwnd);
        comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 9, 530, None);
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
}
/// fecha a edição do campo Homepage: Enter normaliza e grava; Esc/clicar fora cancela
pub fn home_edit_fechar(tecla: i32) {
    let Some(c) = HOME_EDIT.get().take() else { return };
    unsafe {
        let _ = comum::windows::Win32::UI::WindowsAndMessaging::KillTimer(a().hwnd, 9);
    }
    if tecla == 0x0D {
        let texto: String = c.txt.iter().collect();
        let s = texto.trim().to_string();
        let u = if s.is_empty() {
            String::new()
        } else if s.contains("://") || s.starts_with("about:") || s.starts_with("file:") {
            s
        } else if s.contains(' ') {
            dados::para_url(&s, &a().ajustes.motor)
        } else {
            format!("https://{s}")
        };
        a().ajustes.homepage = u;
        dados::salvar_ajustes(&a().ajustes);
        crate::avisar_ajustes_mudou();
    }
    crate::invalidar();
}
pub fn home_edit_contem(x: f32, y: f32) -> bool {
    in_rect(&*HOME_CAMPO_RECT.get(), x, y)
}
/// WM_CHAR com o campo Homepage aberto
pub fn home_edit_caracter(ch: u32) -> bool {
    let Some(c) = HOME_EDIT.get().as_mut() else { return false };
    let Some(ch) = char::from_u32(ch) else { return true };
    if ch < ' ' || ch == '\u{7f}' {
        return true;
    }
    apagar_sel(c);
    c.txt.insert(c.cur, ch);
    c.cur += 1;
    c.anc = c.cur;
    *PISCA.get() = crate::tick();
    crate::invalidar();
    true
}
/// WM_KEYDOWN com o campo Homepage aberto: true = tratada aqui
pub fn home_edit_tecla(vk: u16) -> bool {
    let ctrl = crate::ctrl_pressionado();
    let shift = unsafe { (comum::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) as u16 & 0x8000) != 0 };
    match vk {
        0x0D => {
            home_edit_fechar(0x0D);
            return true;
        }
        0x1B => {
            home_edit_fechar(0x1B);
            return true;
        }
        0x09 => {
            home_edit_fechar(0);
            return true;
        }
        _ => {}
    }
    let Some(c) = HOME_EDIT.get().as_mut() else { return false };
    let n = c.txt.len();
    let palavra_esq = |c: &Campo| {
        let mut k = c.cur;
        while k > 0 && !c.txt[k - 1].is_alphanumeric() {
            k -= 1;
        }
        while k > 0 && c.txt[k - 1].is_alphanumeric() {
            k -= 1;
        }
        k
    };
    let palavra_dir = |c: &Campo| {
        let mut k = c.cur;
        while k < c.txt.len() && !c.txt[k].is_alphanumeric() {
            k += 1;
        }
        while k < c.txt.len() && c.txt[k].is_alphanumeric() {
            k += 1;
        }
        k
    };
    match vk {
        0x25 | 0x27 | 0x24 | 0x23 => {
            let (i, j) = sel(c);
            let novo = match vk {
                0x25 if !shift && i != j => i,
                0x27 if !shift && i != j => j,
                0x25 if ctrl => palavra_esq(c),
                0x27 if ctrl => palavra_dir(c),
                0x25 => c.cur.saturating_sub(1),
                0x27 => (c.cur + 1).min(n),
                0x24 => 0,
                _ => n,
            };
            c.cur = novo;
            if !shift {
                c.anc = novo;
            }
        }
        0x08 => {
            if !apagar_sel(c) && c.cur > 0 {
                let ini = if ctrl { palavra_esq(c) } else { c.cur - 1 };
                c.txt.drain(ini..c.cur);
                c.cur = ini;
                c.anc = ini;
            }
        }
        0x2E => {
            if !apagar_sel(c) && c.cur < n {
                let fim = if ctrl { palavra_dir(c) } else { c.cur + 1 };
                c.txt.drain(c.cur..fim);
            }
        }
        _ if ctrl => match vk as u8 {
            b'A' => {
                c.anc = 0;
                c.cur = n;
            }
            b'C' | b'X' => {
                let (i, j) = sel(c);
                if i != j {
                    let s: String = c.txt[i..j].iter().collect();
                    clipboard_set_text(a().hwnd, &s);
                    if vk as u8 == b'X' {
                        apagar_sel(c);
                    }
                }
                return true;
            }
            b'V' => {
                if let Some(s) = clipboard_get_text(a().hwnd) {
                    apagar_sel(c);
                    let s: Vec<char> = s.chars().filter(|ch| *ch != '\r' && *ch != '\n').collect();
                    let k = s.len();
                    for (q, ch) in s.into_iter().enumerate() {
                        c.txt.insert(c.cur + q, ch);
                    }
                    c.cur += k;
                    c.anc = c.cur;
                }
                return true;
            }
            _ => return false,
        },
        _ => return false,
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
    true
}
/// clique dentro do campo Homepage em edição: põe o cursor (duplo seleciona tudo)
pub fn home_edit_clique(x: f32, shift: bool, duplo: bool) {
    let area = home_area();
    let f = tf("ajCorpo");
    let Some(c) = HOME_EDIT.get().as_mut() else { return };
    let mut k = c.txt.len();
    if duplo {
        c.anc = 0;
        c.cur = c.txt.len();
    } else {
        let mut ant = 0.0f32;
        k = c.txt.len();
        for i in 1..=c.txt.len() {
            let w = text_w(f, &c.txt[..i].iter().collect::<String>()) - c.rol;
            if x < area.left + (ant + w) / 2.0 {
                k = i - 1;
                break;
            }
            ant = w;
        }
        c.cur = k;
        if !shift {
            c.anc = k;
        }
    }
    *PISCA.get() = crate::tick();
    crate::invalidar();
}

/// uma linha da lista de sugestões: 0 principal resultado, 1 buscar no motor, 2 favorito/histórico
#[derive(Clone, Debug)]
pub struct Sugestao {
    pub tipo: u8,
    pub titulo: String,
    pub url: String,
}

/// EN_CHANGE do campo de endereço: refaz as sugestões e completa o domínio (como o Safari)
pub fn endereco_mudou() {
    if !campo_ativo() {
        return;
    }
    let texto = campo_texto();
    let q = texto.trim().to_string();
    let cresceu = texto.chars().count() > *LEN_ANTES.get();
    *LEN_ANTES.get() = texto.chars().count();
    a().sug_sel = -1;
    if q.is_empty() {
        a().sugestoes.clear();
        crate::posicionar();
        crate::invalidar();
        return;
    }
    if !a().ajustes.sugestoes {
        a().sugestoes.clear();
        return;
    }
    let links = dados::sugestoes(&q, &a().favoritos, &a().historico, 7);
    let ql = q.to_lowercase();
    let mut v = Vec::new();
    let topo = links.first().filter(|l| {
        let d = dados::dominio(&l.url).to_lowercase();
        d.trim_start_matches("www.").starts_with(&ql) || d.starts_with(&ql)
    });
    if let Some(l) = topo {
        v.push(Sugestao { tipo: 0, titulo: if l.titulo.is_empty() { dados::dominio(&l.url) } else { l.titulo.clone() }, url: l.url.clone() });
    }
    v.push(Sugestao { tipo: 1, titulo: q.clone(), url: dados::url_de_busca(&q, &a().ajustes.motor) });
    for l in links.iter().skip(if topo.is_some() { 1 } else { 0 }) {
        v.push(Sugestao { tipo: 2, titulo: if l.titulo.is_empty() { dados::dominio(&l.url) } else { l.titulo.clone() }, url: l.url.clone() });
    }
    // completa o domínio do principal resultado enquanto digita (só ao acrescentar letras, nunca ao apagar)
    if cresceu && !q.contains(' ') && !q.contains('/') {
        if let Some(l) = topo {
            let d = dados::dominio(&l.url);
            let d = d.trim_start_matches("www.");
            let dl = d.to_lowercase();
            if dl.starts_with(&ql) && dl.len() > ql.len() {
                // o resto do domínio entra selecionado: continuar digitando substitui, Enter aceita
                let completo = format!("{}{}", texto.trim_start(), &d[ql.len()..]);
                if let Some(c) = CAMPO.get().as_mut() {
                    let ini = texto.trim_start().chars().count();
                    c.txt = completo.chars().collect();
                    c.anc = c.txt.len();
                    c.cur = ini;
                    // a seleção vai do fim digitado ao fim do domínio
                    std::mem::swap(&mut c.anc, &mut c.cur);
                    c.anc = ini;
                    c.cur = c.txt.len();
                    *LEN_ANTES.get() = ini;
                }
            }
        }
    }
    if a().sugestoes.is_empty() {
        animar("sug", 170);
    }
    a().sugestoes = v;
    crate::posicionar();
    crate::invalidar();
}

/// a lista de sugestões embaixo do campo (por cima da página, que fica como imagem enquanto se digita)
fn lista_sugestoes() {
    if a().sugestoes.is_empty() || !a().editando {
        return;
    }
    let campo = *RET_CAMPO.get();
    let e = crate::escuro();
    let larg = (campo.right - campo.left).max(420.0);
    let x0 = ((campo.left + campo.right) / 2.0 - larg / 2.0).max(8.0);
    let linha_h = 30.0;
    let cab_h = 24.0;
    // as linhas e os cabeçalhos
    let mut itens: Vec<(Option<String>, Option<usize>)> = Vec::new();
    let mut ultimo = 255u8;
    for (k, sg) in a().sugestoes.iter().enumerate() {
        let tipo = if sg.tipo == 1 { 1 } else { sg.tipo };
        if tipo != ultimo {
            let cab = match tipo {
                0 => t("Top Hit"),
                1 => format!("{} {}", dados::nome_motor(&a().ajustes.motor), t("Search")),
                _ => t("Bookmarks and History"),
            };
            itens.push((Some(cab), None));
            ultimo = tipo;
        }
        itens.push((None, Some(k)));
    }
    let altura: f32 = itens.iter().map(|x| if x.0.is_some() { cab_h } else { linha_h }).sum::<f32>() + 12.0;
    let caixa = rf(x0, campo.bottom + 6.0, x0 + larg, campo.bottom + 6.0 + altura);
    let abre = anim("sug");
    push_clip(rf(caixa.left - 30.0, caixa.top - 10.0, caixa.right + 30.0, caixa.top + (altura + 40.0) * abre));
    let rad = if a().tema == Tema::Sequoia { 10.0 } else { 16.0 };
    sombra(caixa, rad, 2.0);
    fill(caixa, if e { rgb(44, 44, 46, 0.98) } else { rgb(250, 250, 252, 0.98) }, rad);
    stroke_rect(inflate(caixa, -0.5), if e { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.1) }, rad - 0.5, 1.0);
    let mut y = caixa.top + 6.0;
    for (cab, k) in itens {
        if let Some(c) = cab {
            text(&c, tf("latB"), rf(caixa.left + 16.0, y, caixa.right - 16.0, y + cab_h), cinza_c());
            y += cab_h;
            continue;
        }
        let k = k.unwrap_or(0);
        let sg = a().sugestoes[k].clone();
        let r = rf(caixa.left + 6.0, y, caixa.right - 6.0, y + linha_h);
        let sel = a().sug_sel == k as i32 || (a().sug_sel < 0 && quente(&r));
        if sel {
            fill(r, azul(), 7.0);
        }
        let tc = if sel { rgb(255, 255, 255, 1.0) } else { texto_c() };
        let t2 = if sel { rgb(255, 255, 255, 0.8) } else { cinza_c() };
        let ic = rf(r.left + 10.0, r.top + 7.0, r.left + 26.0, r.top + 23.0);
        if sg.tipo == 1 {
            icone_lupa(ic, tc);
            text(&sg.titulo, tf("corpo"), rf(ic.right + 10.0, r.top, r.right - 10.0, r.bottom), tc);
        } else {
            if let Some(b) = icone_do_site(&sg.url, None) {
                desenha_bmp(&b, ic, 1.0);
            } else if !globe_wacos(ic, t2) {
                glifo("\u{E774}", "i12", ic, t2);
            }
            let tw = text_w(tf("corpo"), &sg.titulo).min((r.right - r.left) * 0.6);
            text(&sg.titulo, tf("corpo"), rf(ic.right + 10.0, r.top, ic.right + 10.0 + tw, r.bottom), tc);
            let d = dados::dominio(&sg.url);
            text(&format!("— {}", d.trim_start_matches("www.")), tf("corpo"), rf(ic.right + 16.0 + tw, r.top, r.right - 10.0, r.bottom), t2);
        }
        hit(r, Acao::Sugestao(k));
        y += linha_h;
    }
    pop_clip();
}

pub fn editar_busca() {
    let r = *RET_BUSCA.get();
    if r.right <= r.left {
        // a barra ainda não foi desenhada: desenha e abre
        crate::invalidar();
        unsafe {
            let _ = comum::windows::Win32::Graphics::Gdi::UpdateWindow(a().hwnd);
        }
    }
    let r = *RET_BUSCA.get();
    if r.right <= r.left {
        return;
    }
    let texto = a().busca.as_ref().map(|b| b.texto.clone()).unwrap_or_default();
    field_open(rf(r.left + 26.0, r.top + 2.0, r.right - 84.0, r.bottom - 2.0), &texto, 13.0, false, |texto, tecla| {
        if tecla == 0x0D {
            crate::busca_mudou(texto, true);
            // o campo fecha com o Enter; reabre para continuar buscando (Enter = próxima)
            if a().busca.is_some() {
                editar_busca();
            }
        } else if tecla == 0x1B {
            crate::comando(cmd::BUSCAR);
        }
    });
}

// ------------------------------------------------------------------ menus (vidro do WacOS)
fn menu_em(r: RectF, itens: &[Item]) -> i32 {
    let s_ = sc();
    let p = to_screen(a().hwnd, (r.left * s_) as i32, ((r.bottom + 4.0) * s_) as i32);
    let id = mostrar_menu(p, itens);
    *ULTIMO_MENU.get() = id;
    crate::invalidar();
    id
}
static ULTIMO_MENU: Global<i32> = Global::new(0);
fn menu_ultimo() -> i32 {
    *ULTIMO_MENU.get()
}

/// abre um menu de vidro vigiando os cliques na página: a página é uma janela do motor (outro processo) e o laço do
/// menu não via o clique, então o menu não fechava ao clicar nela
pub fn mostrar_menu(p: POINT, itens: &[Item]) -> i32 {
    *BOTAO_ANTES.get() = true;
    unsafe {
        comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 6, 30, None);
    }
    let id = ctxmenu::show_items(a().hwnd, p, itens);
    unsafe {
        let _ = comum::windows::Win32::UI::WindowsAndMessaging::KillTimer(a().hwnd, 6);
    }
    id
}
/// timer 6: botão apertado em cima da janela do Safari (fora do menu) fecha o menu aberto
static BOTAO_ANTES: Global<bool> = Global::new(true);
pub fn vigiar_menu() {
    use comum::windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
    use comum::windows::Win32::UI::WindowsAndMessaging::*;
    if !ctxmenu::is_open() {
        return;
    }
    unsafe {
        let apertado = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0);
        // só um clique NOVO fecha: o botão ainda apertado do clique que abriu o menu fechava ele na hora
        let antes = std::mem::replace(BOTAO_ANTES.get(), apertado);
        if !apertado || antes {
            return;
        }
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        let w = WindowFromPoint(c);
        if !w.0.is_null() && GetAncestor(w, GA_ROOT) == a().hwnd {
            ctxmenu::close();
        }
    }
}

pub fn menu_pagina(r: RectF) {
    let leitor = a().cur().leitor;
    let z = (a().cur().zoom * 100.0).round() as i32;
    let titulo = a().cur().titulo.clone();
    let dom = dados::dominio(&a().cur().url);
    let aj = a().ajustes.clone();
    let mut itens = vec![
        Item::new(if titulo.is_empty() { dados::dominio(&a().cur().url) } else { titulo.chars().take(48).collect::<String>() }, 0).disabled(true),
        Item::new(if leitor { t("Hide Reader") } else { t("Show Reader") }, 1).shortcut("Ctrl+Shift+R"),
    ];
    if leitor {
        // o menu do Leitor: fonte, tamanho e tema
        let fontes = [("sistema", "San Francisco"), ("newyork", "New York"), ("georgia", "Georgia"), ("palatino", "Palatino")];
        itens.push(Item::new(t("Font"), 0).sub(fontes.iter().enumerate().map(|(i, (k, n))| Item::new(*n, 30 + i as i32).checked(aj.leitor_fonte == *k)).collect()));
        let temas = [("auto", t("Automatic")), ("branco", t("White")), ("sepia", t("Sepia")), ("cinza", t("Gray")), ("preto", t("Black"))];
        itens.push(Item::new(t("Theme"), 0).sub(temas.iter().enumerate().map(|(i, (k, n))| Item::new(n.clone(), 40 + i as i32).checked(aj.leitor_tema == *k)).collect()));
        itens.push(Item::new(t("Bigger Text"), 20));
        itens.push(Item::new(t("Smaller Text"), 21));
    }
    itens.push(Item::new(t("Use Reader Automatically on This Website"), 22).checked(dados::leitor_sites().contains(&dom)).disabled(dom.is_empty()));
    itens.push(Item::new(t("Listen to Page"), 23));
    itens.push(Item::sep());
    itens.push(Item::new(t("Picture in Picture"), 24));
    itens.push(Item::new(t("Video Viewer"), 25));
    itens.push(Item::sep());
    itens.extend(vec![
        Item::new(t("Show Highlights"), 2),
        Item::sep(),
        Item::new(format!("{} ({z}%)", t("Zoom")), 0).disabled(true),
        Item::new(t("Zoom In"), 3).shortcut("Ctrl++"),
        Item::new(t("Zoom Out"), 4).shortcut("Ctrl+-"),
        Item::new(t("Actual Size"), 5).shortcut("Ctrl+0"),
        Item::sep(),
        Item::new(t("Find…"), 6).shortcut("Ctrl+F"),
        Item::new(t("Hide Distracting Items…"), 9),
        Item::new(t("Privacy Report"), 7),
        Item::new(t("Show Page Source"), 8).shortcut("Ctrl+Alt+U"),
    ]);
    let wv = a().cur().wv.clone();
    let reaplicar = |wv: &Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2>| {
        dados::salvar_ajustes(&a().ajustes);
        if let Some(w) = wv {
            crate::web::leitor(w, true, crate::escuro());
        }
    };
    match menu_em(r, &itens) {
        x @ 30..=33 => {
            a().ajustes.leitor_fonte = ["sistema", "newyork", "georgia", "palatino"][(x - 30) as usize].into();
            reaplicar(&wv);
        }
        x @ 40..=44 => {
            a().ajustes.leitor_tema = ["auto", "branco", "sepia", "cinza", "preto"][(x - 40) as usize].into();
            reaplicar(&wv);
        }
        20 | 21 => {
            let d = if menu_ultimo() == 20 { 2 } else { -2 };
            a().ajustes.leitor_tam = (a().ajustes.leitor_tam + d).clamp(14, 36);
            reaplicar(&wv);
        }
        22 => dados::alternar_leitor_site(&dom),
        23 => {
            if let Some(w) = &wv {
                crate::web::ouvir(w);
            }
        }
        24 | 25 => {
            if let Some(w) = &wv {
                crate::web::video(w, menu_ultimo() == 24);
            }
        }
        1 => crate::comando(cmd::LEITOR),
        2 => {
            if let Some(wv) = a().cur().wv.clone() {
                crate::web::destaques(&wv, |s| {
                    *DESTAQUES.get() = s;
                    unsafe {
                        let _ = comum::windows::Win32::UI::WindowsAndMessaging::PostMessageW(a().hwnd, crate::WM_CMD, WPARAM(cmd_destaques() as usize), LPARAM(0));
                    }
                });
            }
        }
        3 => crate::comando(cmd::ZOOM_MAIS),
        4 => crate::comando(cmd::ZOOM_MENOS),
        5 => crate::comando(cmd::ZOOM_REAL),
        6 => crate::comando(cmd::BUSCAR),
        7 => {
            let (total, por, sites) = dados::privacidade();
            let mut s = format!("{} {} {}\n{} {}", t("In the last 30 days, Safari has prevented"), total, t("trackers from profiling you."), sites, t("websites contacted trackers"));
            for (n, c) in por.iter().take(5) {
                s.push_str(&format!("\n• {n} ({c})"));
            }
            message_box(&s, &t("Privacy Report"), MB_OK | MB_ICONINFORMATION);
        }
        8 => crate::comando(cmd::CODIGO),
        9 => {
            // Ocultar Itens que Distraem: clique no que quiser esconder (o próximo clique na página some com o elemento)
            if let Some(wv) = a().cur().wv.clone() {
                crate::web::script(&wv, "(function(){var h=function(e){e.preventDefault();e.stopPropagation();var t=e.target;t.style.transition='opacity .35s,transform .35s';t.style.opacity='0';t.style.transform='scale(.9)';setTimeout(function(){t.style.display='none';},360);document.removeEventListener('click',h,true);document.body.style.cursor='';};document.addEventListener('click',h,true);document.body.style.cursor='crosshair';})()", |_| {});
            }
        }
        _ => {}
    }
}
static DESTAQUES: Global<String> = Global::new(String::new());
pub const fn cmd_destaques() -> u16 {
    720
}
pub fn mostrar_destaques() {
    let s = DESTAQUES.get().clone();
    let r = *RET_CAMPO.get();
    let mut itens = vec![Item::new(t("Highlights"), 0).disabled(true)];
    if s.trim().is_empty() {
        itens.push(Item::new(t("No highlights on this page."), 0).disabled(true));
    }
    for l in s.lines().filter(|l| !l.trim().is_empty()).take(6) {
        let l: String = l.chars().take(70).collect();
        itens.push(Item::new(l, 1));
    }
    if menu_em(r, &itens) == 1 {
        clipboard_set_text(a().hwnd, &s);
    }
}

pub fn menu_compartilhar() {
    let (titulo, url) = (a().cur().titulo.clone(), a().cur().url.clone());
    if url.is_empty() {
        return;
    }
    let l = layout();
    let r = rf(l.w - 130.0, 8.0, l.w - 90.0, 44.0);
    let itens = vec![
        Item::new(if titulo.is_empty() { dados::dominio(&url) } else { titulo.chars().take(44).collect::<String>() }, 0).disabled(true),
        Item::sep(),
        Item::new(t("Email This Page"), 1),
        Item::new(t("Email Link to This Page"), 2),
        Item::new(t("Notes"), 7),
        Item::new(t("Reminders"), 8),
        Item::new(t("Add to Reading List"), 3),
        Item::new(t("Add Bookmark"), 4),
        Item::sep(),
        Item::new(t("Copy"), 5),
        Item::new(t("Print…"), 6),
    ];
    match menu_em(r, &itens) {
        1 | 2 => {
            let corpo = if titulo.is_empty() { url.clone() } else { format!("{titulo}\n{url}") };
            shell_open(&format!("mailto:?subject={}&body={}", dados::codifica(&titulo).replace('+', "%20"), dados::codifica(&corpo).replace('+', "%20")), None);
        }
        3 => crate::comando(cmd::ADD_LEITURA),
        4 => crate::comando(cmd::ADD_FAVORITO),
        5 => {
            clipboard_set_text(a().hwnd, &url);
        }
        6 => crate::comando(cmd::IMPRIMIR),
        7 | 8 => {
            // Notas e Lembretes do WacOS recebem o link pela área de transferência e abrem
            clipboard_set_text(a().hwnd, &format!("{titulo}\n{url}"));
            let exe = exe_dir().join(if menu_compartilhar_alvo_notas() { nomes::EXE_NOTES } else { nomes::EXE_REMINDERS });
            if exe.exists() {
                shell_open(&exe.to_string_lossy(), None);
            }
        }
        _ => {}
    }
}
fn menu_compartilhar_alvo_notas() -> bool {
    true
}

pub fn menu_downloads() {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation;
    let l = layout();
    let r = rf(l.w - 170.0, 8.0, l.w - 130.0, 44.0);
    let mut itens = vec![Item::new(t("Downloads"), 0).disabled(true)];
    let mb = |b: i64| if b >= 1 << 20 { format!("{:.1} MB", b as f64 / 1048576.0) } else { format!("{} KB", (b / 1024).max(1)) };
    // cada download com as ações dele (abrir, mostrar no Finder, pausar/continuar, cancelar, tirar da lista)
    for (i, d) in a().downloads.iter().enumerate().rev().take(12) {
        let nome = std::path::Path::new(&d.caminho).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let estado = match d.estado {
            1 => mb(d.total.max(d.recebido)),
            2 => t("Stopped"),
            _ if d.pausado => format!("{} — {}", t("Paused"), mb(d.recebido)),
            _ => format!("{} {} {}", mb(d.recebido), t("of"), if d.total > 0 { mb(d.total) } else { "?".into() }),
        };
        let base = 1000 + i as i32 * 10;
        let mut sub = Vec::new();
        if d.estado == 1 {
            sub.push(Item::new(t("Open"), base + 1));
        }
        sub.push(Item::new(t("Show in Finder"), base + 2));
        if d.estado == 0 {
            sub.push(if d.pausado { Item::new(t("Resume"), base + 4) } else { Item::new(t("Pause"), base + 3) });
            sub.push(Item::new(t("Cancel"), base + 5));
        }
        sub.push(Item::sep());
        sub.push(Item::new(t("Remove from List"), base + 6));
        itens.push(Item::new(format!("{nome} — {estado}"), 0).sub(sub));
    }
    if a().downloads.is_empty() {
        itens.push(Item::new(t("No Items"), 0).disabled(true));
    }
    itens.push(Item::sep());
    itens.push(Item::new(t("Clear"), 1).disabled(a().downloads.iter().all(|d| d.estado == 0)));
    let mostrar = |caminho: &str| {
        let pasta = std::path::Path::new(caminho).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let finder = exe_dir().join(nomes::EXE_FINDER);
        if finder.exists() && !pasta.is_empty() {
            shell_open(&finder.to_string_lossy(), Some(&format!("\"{pasta}\"")));
        } else if !caminho.is_empty() {
            shell_open("explorer.exe", Some(&format!("/select,\"{caminho}\"")));
        }
    };
    let id = menu_em(r, &itens);
    match id {
        1 => a().downloads.retain(|d| d.estado == 0),
        x if x >= 1000 => {
            let (i, k) = (((x - 1000) / 10) as usize, (x - 1000) % 10);
            let Some(d) = a().downloads.get_mut(i) else { return };
            let op: Option<ICoreWebView2DownloadOperation> = d.op.clone();
            unsafe {
                match k {
                    1 => {
                        shell_open(&d.caminho.clone(), None);
                    }
                    2 => mostrar(&d.caminho.clone()),
                    3 => {
                        if let Some(o) = op {
                            let _ = o.Pause();
                            d.pausado = true;
                        }
                    }
                    4 => {
                        if let Some(o) = op {
                            let _ = o.Resume();
                            d.pausado = false;
                            let _ = comum::windows::Win32::UI::WindowsAndMessaging::SetTimer(a().hwnd, 2, 500, None);
                        }
                    }
                    5 => {
                        if let Some(o) = op {
                            let _ = o.Cancel();
                        }
                    }
                    6 => {
                        a().downloads.remove(i);
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    crate::invalidar();
}

// ------------------------------------------------------------------ favoritos: pastas e Editar Favoritos
/// o menu com os favoritos de uma pasta (Página Inicial, barra de favoritos, barra lateral)
pub fn menu_pasta(k: usize, r: RectF) {
    let pastas = dados::pastas(&a().favoritos);
    let Some(p) = pastas.get(k).cloned() else { return };
    let mut itens: Vec<Item> = Vec::new();
    for (i, f) in a().favoritos.iter().enumerate() {
        if f.pasta == p {
            itens.push(Item::new(f.titulo.clone(), 10 + i as i32));
        }
    }
    itens.push(Item::sep());
    itens.push(Item::new(t("Open in New Tabs"), 1));
    match menu_em(r, &itens) {
        1 => {
            let urls: Vec<String> = a().favoritos.iter().filter(|f| f.pasta == p).map(|f| f.url.clone()).collect();
            for u in urls {
                crate::nova_aba(Some(&u), false);
            }
        }
        x if x >= 10 => {
            if let Some(f) = a().favoritos.get((x - 10) as usize) {
                crate::ir_para(&f.url.clone());
            }
        }
        _ => {}
    }
    crate::invalidar();
}

fn salvar_favs() {
    dados::salvar_favoritos(&a().favoritos);
    crate::reconstruir_menu();
    crate::invalidar();
}

/// Editar Favoritos: renomear, mover, apagar, subir
pub fn editar_favorito(op: u8, i: usize, r: RectF) {
    if i >= a().favoritos.len() {
        return;
    }
    match op {
        0 => crate::ir_para(&a().favoritos[i].url.clone()),
        1 => {
            let titulo = a().favoritos[i].titulo.clone();
            field_open(rf(r.left, r.top + 4.0, r.right, r.bottom - 4.0), &titulo, 13.0, false, move |texto, tecla| {
                if tecla == 0x0D && !texto.trim().is_empty() {
                    if let Some(f) = a().favoritos.get_mut(i) {
                        f.titulo = texto.trim().to_string();
                    }
                    salvar_favs();
                }
            });
        }
        2 => {
            let pastas = dados::pastas(&a().favoritos);
            let atual = a().favoritos[i].pasta.clone();
            let mut itens = vec![Item::new(t("Favorites"), 1).checked(atual.is_empty()), Item::sep()];
            for (k, p) in pastas.iter().enumerate() {
                itens.push(Item::new(p.clone(), 10 + k as i32).checked(*p == atual));
            }
            match menu_em(r, &itens) {
                1 => a().favoritos[i].pasta.clear(),
                x if x >= 10 => {
                    if let Some(p) = pastas.get((x - 10) as usize) {
                        a().favoritos[i].pasta = p.clone();
                    }
                }
                _ => return,
            }
            salvar_favs();
        }
        3 => {
            a().favoritos.remove(i);
            salvar_favs();
        }
        4 => {
            // sobe dentro da mesma pasta
            let p = a().favoritos[i].pasta.clone();
            if let Some(j) = (0..i).rev().find(|j| a().favoritos[*j].pasta == p) {
                a().favoritos.swap(i, j);
                salvar_favs();
            }
        }
        _ => {}
    }
}

pub fn favoritos_geral(op: u8, r: RectF) {
    match op {
        0 => {
            // a pasta nova aparece com um favorito de exemplo? Não: pasta vazia não existe no arquivo, então ela
            // nasce com a página atual dentro (ou fica para o próximo favorito movido para ela)
            let mut n = 1;
            let pastas = dados::pastas(&a().favoritos);
            while pastas.contains(&format!("{} {n}", t("New Folder"))) {
                n += 1;
            }
            let nome = format!("{} {n}", t("New Folder"));
            let (tt, u) = (a().cur().titulo.clone(), a().cur().url.clone());
            if u.is_empty() {
                message_box(&t("Open a page first: the new folder starts with it."), "Safari", MB_OK | MB_ICONINFORMATION);
                return;
            }
            a().favoritos.push(dados::Link { titulo: if tt.is_empty() { dados::dominio(&u) } else { tt }, url: u, pasta: nome, ..Default::default() });
            salvar_favs();
        }
        1 => crate::comando(cmd::IMPORTAR_HTML),
        2 => crate::comando(cmd::EXPORTAR_HTML),
        x if (10..30).contains(&x) => {
            let pastas = dados::pastas(&a().favoritos);
            let Some(p) = pastas.get((x - 10) as usize).cloned() else { return };
            let p0 = p.clone();
            field_open(rf(r.left, r.top + 2.0, r.right, r.bottom - 2.0), &p0, 14.0, true, move |texto, tecla| {
                let novo = texto.trim().to_string();
                if tecla == 0x0D && !novo.is_empty() {
                    for f in a().favoritos.iter_mut() {
                        if f.pasta == p {
                            f.pasta = novo.clone();
                        }
                    }
                    salvar_favs();
                }
            });
        }
        x if (30..50).contains(&x) => {
            let pastas = dados::pastas(&a().favoritos);
            let Some(p) = pastas.get((x - 30) as usize).cloned() else { return };
            let q = format!("{} “{}”?", t("Delete the folder and its bookmarks"), p);
            if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK {
                a().favoritos.retain(|f| f.pasta != p);
                salvar_favs();
            }
        }
        _ => {}
    }
}

/// a tela Editar Favoritos (como a do Safari: lista com as pastas)
fn editar_favoritos(p: RectF) {
    let e = crate::escuro();
    fill(p, fundo_pagina(), 0.0);
    push_clip(p);
    let w_ = (p.right - p.left - 60.0).min(780.0);
    let x0 = (p.left + p.right) / 2.0 - w_ / 2.0;
    let mut y = p.top + 24.0 - a().rolagem;
    let y_ini = y;
    text(&t("Bookmarks"), tf("titulo"), rf(x0, y, x0 + w_ * 0.4, y + 32.0), texto_c());
    // botões: pasta nova, importar, exportar
    let mut bx = x0 + w_;
    for (rot, op) in [(t("Export…"), 2u8), (t("Import…"), 1), (t("New Folder"), 0)] {
        let tw = text_w(tf("corpoC"), &rot) + 26.0;
        let b = rf(bx - tw, y + 4.0, bx, y + 28.0);
        fill(b, if e { rgb(70, 70, 74, 1.0) } else { rgb(255, 255, 255, 1.0) }, if liquid() { 12.0 } else { 6.0 });
        stroke_rect(b, col(0.0, 0.0, 0.0, 0.1), if liquid() { 12.0 } else { 6.0 }, 0.5);
        text(&rot, tf("corpoC"), b, texto_c());
        hit(b, Acao::FavGeral(op));
        bx = b.left - 8.0;
    }
    y += 50.0;
    let favs = a().favoritos.clone();
    let mut grupos: Vec<(String, Option<usize>)> = vec![(t("Favorites"), None)];
    for (k, pn) in dados::pastas(&favs).into_iter().enumerate() {
        grupos.push((pn, Some(k)));
    }
    for (nome, k) in grupos {
        let cab = rf(x0, y, x0 + w_, y + 30.0);
        if k.is_some() {
            let ic_cab = rf(cab.left + 1.0, cab.top + 6.0, cab.left + 19.0, cab.top + 24.0);
            if !simbolo_wacos("folder", ic_cab, azul()) {
                if !desenha_icone_wacos("folder default", ic_cab, 1.0) {
                    glifo("\u{E8B7}", "i14", rf(cab.left, cab.top, cab.left + 22.0, cab.bottom), azul());
                }
            }
        } else {
            glifo("\u{E734}", "i14", rf(cab.left, cab.top, cab.left + 22.0, cab.bottom), azul());
        }
        text(&nome, tf("corpoB"), rf(cab.left + 28.0, cab.top, cab.right - 160.0, cab.bottom), texto_c());
        if let Some(k) = k {
            let ren = rf(cab.right - 150.0, cab.top + 4.0, cab.right - 72.0, cab.bottom - 4.0);
            let del = rf(cab.right - 66.0, cab.top + 4.0, cab.right, cab.bottom - 4.0);
            for (b, rot) in [(ren, t("Rename")), (del, t("Delete"))] {
                if quente(&b) {
                    fill(b, col(0.0, 0.0, 0.0, if e { 0.3 } else { 0.06 }), 6.0);
                }
                text(&rot, tf("peqC"), b, azul());
            }
            hit(ren, Acao::FavGeral(10 + k as u8));
            hit(del, Acao::FavGeral(30 + k as u8));
        }
        y += 32.0;
        let pasta = if k.is_some() { nome.clone() } else { String::new() };
        let lista: Vec<(usize, dados::Link)> = favs.iter().enumerate().filter(|(_, f)| f.pasta == pasta).map(|(i, f)| (i, f.clone())).collect();
        let c = rf(x0, y, x0 + w_, y + (lista.len().max(1) as f32) * 36.0);
        fill(c, if e { rgb(44, 44, 46, 1.0) } else { rgb(255, 255, 255, 1.0) }, if liquid() { 12.0 } else { 9.0 });
        stroke_rect(c, col(0.0, 0.0, 0.0, if e { 0.3 } else { 0.07 }), if liquid() { 12.0 } else { 9.0 }, 0.5);
        if lista.is_empty() {
            text(&t("No Items"), tf("corpo"), rf(c.left + 14.0, c.top, c.right, c.bottom), cinza_c());
        }
        for (n, (i, f)) in lista.iter().enumerate() {
            let lr = rf(c.left, c.top + n as f32 * 36.0, c.right, c.top + (n + 1) as f32 * 36.0);
            if n > 0 {
                fill(rf(lr.left + 14.0, lr.top, lr.right - 14.0, lr.top + 0.5), col(0.0, 0.0, 0.0, if e { 0.4 } else { 0.08 }), 0.0);
            }
            let ic = rf(lr.left + 12.0, lr.top + 10.0, lr.left + 28.0, lr.top + 26.0);
            match icone_do_site(&f.url, None) {
                Some(b) => desenha_bmp(&b, ic, 1.0),
                None => {
                    if !globe_wacos(ic, cinza_c()) {
                        glifo("\u{E774}", "i12", ic, cinza_c());
                    }
                }
            }
            let corpo_r = rf(ic.right + 10.0, lr.top, lr.right - 250.0, lr.bottom);
            text(&f.titulo, tf("corpo"), rf(corpo_r.left, lr.top, corpo_r.left + (corpo_r.right - corpo_r.left) * 0.5, lr.bottom), texto_c());
            text(&f.url, tf("peq"), rf(corpo_r.left + (corpo_r.right - corpo_r.left) * 0.5 + 8.0, lr.top, corpo_r.right, lr.bottom), cinza_c());
            hit(corpo_r, Acao::Fav(0, *i));
            // ações: subir, renomear, mover, apagar
            let mut bx = lr.right - 10.0;
            for (rot, op) in [(t("Delete"), 3u8), (t("Move…"), 2), (t("Rename"), 1), ("↑".to_string(), 4)] {
                let tw = text_w(tf("peqC"), &rot) + 14.0;
                let b = rf(bx - tw, lr.top + 7.0, bx, lr.bottom - 7.0);
                if quente(&b) {
                    fill(b, col(0.0, 0.0, 0.0, if e { 0.3 } else { 0.06 }), 6.0);
                }
                text(&rot, tf("peqC"), b, if op == 3 { rgb(255, 59, 48, 1.0) } else { azul() });
                hit(if op == 1 { rf(corpo_r.left, lr.top, b.right, lr.bottom) } else { b }, Acao::Fav(op, *i));
                bx = b.left - 4.0;
            }
        }
        y = c.bottom + 24.0;
    }
    a().rolagem_total = (y - y_ini + 40.0 - (p.bottom - p.top)).max(0.0);
    pop_clip();
}

/// renomear o grupo atual: o campo aparece na linha do grupo, na barra lateral
fn renomear_grupo() {
    a().ajustes.barra_lateral = true;
    a().secao = Secao::Grupos;
    a().secao_aberta = true;
    crate::posicionar();
    crate::invalidar();
    unsafe {
        let _ = comum::windows::Win32::Graphics::Gdi::UpdateWindow(a().hwnd);
    }
    let r = *RET_GRUPO.get();
    if r.right <= r.left {
        return;
    }
    let atual = a().grupo.clone();
    let a0 = atual.clone();
    field_open(rf(r.left + 42.0, r.top + 3.0, r.right - 6.0, r.bottom - 3.0), &a0, 13.0, false, move |texto, tecla| {
        let novo = texto.trim().to_string();
        if tecla == 0x0D && !novo.is_empty() && novo != atual {
            let mut g = dados::grupos();
            if let Some(x) = g.iter_mut().find(|x| x.0 == atual) {
                x.0 = novo.clone();
            }
            dados::salvar_grupos(&g);
            a().grupo = novo;
            crate::reconstruir_menu();
        }
        crate::invalidar();
    });
}
static RET_GRUPO: Global<RectF> = Global::new(rf(0.0, 0.0, 0.0, 0.0));

pub fn menu_grupos(r: RectF) {
    let n = a().abas.len();
    let mut itens = vec![
        Item::new(if n == 1 { t("1 Tab") } else { format!("{n} {}", t("Tabs")) }, 0).checked(!a().privado && a().grupo.is_empty()),
        Item::new(t("Private"), 1).checked(a().privado),
        Item::sep(),
    ];
    let perfis = dados::perfis();
    for (i, p) in perfis.iter().enumerate() {
        itens.push(Item::new(perfil_exibir(p), 10 + i as i32).checked(*p == a().perfil && !a().privado));
    }
    // os Grupos de Abas guardados
    let grupos = dados::grupos();
    if !a().privado {
        itens.push(Item::sep());
        for (i, (g, us)) in grupos.iter().enumerate().take(40) {
            itens.push(Item::new(format!("{g} ({})", us.len()), 100 + i as i32).checked(*g == a().grupo));
        }
    }
    itens.push(Item::sep());
    itens.push(Item::new(t("New Empty Tab Group"), 2).disabled(a().privado));
    itens.push(Item::new(format!("{} ({n})", t("New Tab Group with These Tabs")), 3).disabled(a().privado));
    if !a().grupo.is_empty() {
        itens.push(Item::new(t("Rename Tab Group…"), 4));
        itens.push(Item::new(t("Delete Tab Group"), 5));
    }
    match menu_em(r, &itens) {
        0 if !a().grupo.is_empty() => crate::trocar_grupo(usize::MAX),
        1 if !a().privado => crate::comando(cmd::JANELA_PRIVADA),
        2 | 3 => {
            // um nome novo ("Grupo de Abas 2"...); a janela passa para ele (vazio ou com as abas abertas)
            let mut k = grupos.len() + 1;
            let base = t("Tab Group");
            while grupos.iter().any(|g| g.0 == format!("{base} {k}")) {
                k += 1;
            }
            let nome = format!("{base} {k}");
            let mut g = grupos.clone();
            if menu_ultimo() == 3 {
                crate::guardar_grupo_atual();
                g.push((nome.clone(), a().abas.iter().filter(|t| !t.inicio && !t.fixada).map(|t| t.url.clone()).collect()));
                dados::salvar_grupos(&g);
                // as abas já estão na janela: só muda o grupo
                if a().grupo.is_empty() {
                    dados::salvar_abas_sem_grupo(&[]);
                }
                a().grupo = nome;
                crate::reconstruir_menu();
            } else {
                g.push((nome, Vec::new()));
                dados::salvar_grupos(&g);
                crate::trocar_grupo(g.len() - 1);
            }
        }
        4 => renomear_grupo(),
        5 => {
            let q = format!("{} “{}”?", t("Delete the tab group"), a().grupo);
            if message_box(&q, "Safari", MB_OKCANCEL | MB_ICONQUESTION) == IDOK {
                let nome = a().grupo.clone();
                let mut g = dados::grupos();
                g.retain(|x| x.0 != nome);
                dados::salvar_grupos(&g);
                a().grupo.clear();
                crate::trocar_grupo(usize::MAX);
            }
        }
        x if x >= 100 => crate::trocar_grupo((x - 100) as usize),
        x if x >= 10 => {
            if let Some(p) = perfis.get((x - 10) as usize) {
                if *p != a().perfil {
                    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    shell_open(&exe, Some(&format!("--perfil \"{p}\"")));
                }
            }
        }
        _ => {}
    }
}

/// cria um perfil (nome dado ou "Profile N") e abre a janela dele; devolve o nome
fn novo_perfil(nome: Option<&str>) -> String {
    let mut v = dados::perfis();
    let base = nome.map(str::to_string).unwrap_or_else(|| t("Profile"));
    let mut nome_ = if nome.is_some() && !v.contains(&base) { base.clone() } else { String::new() };
    let mut k = v.len() + 1;
    while nome_.is_empty() || v.contains(&nome_) {
        nome_ = format!("{base} {k}");
        k += 1;
    }
    v.push(nome_.clone());
    dados::salvar_perfis(&v);
    nome_
}
fn abrir_perfil(p: &str) {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    shell_open(&exe, Some(&format!("--perfil \"{p}\"")));
}

/// Ajustes > Perfis > Importar…: para este perfil ou como um perfil novo do Safari
fn importar_chrome(i: usize, r: RectF) {
    let Some(c) = a().chrome_perfis.get(i).cloned() else { return };
    let itens = [
        Item::new(format!("{} “{}”", t("Import into This Profile"), perfil_exibir(&a().perfil)), 1),
        Item::new(format!("{} “{}”", t("Import as a New Profile"), c.nome), 2),
    ];
    let id = menu_em(r, &itens);
    if id <= 0 {
        return;
    }
    let cursor = unsafe { SetCursor(LoadCursorW(None, IDC_WAIT).unwrap_or_default()) };
    if id == 1 {
        let destino = a().perfil.clone();
        let res = crate::chrome::importar(&c, &destino, true, true, true);
        a().favoritos = dados::favoritos();
        a().historico = dados::historico();
        crate::extensoes::instalar_pendentes();
        a().aviso_import = crate::resumo_import(&res);
    } else {
        let destino = novo_perfil(Some(&c.nome));
        let res = crate::chrome::importar(&c, &destino, true, true, true);
        a().aviso_import = format!("{} — {}", crate::resumo_import(&res), destino);
        abrir_perfil(&destino);
    }
    unsafe {
        SetCursor(cursor);
    }
    crate::reconstruir_menu();
}

pub fn menu_extensao(i: usize, r: RectF) {
    let Some(x) = a().extensoes.get(i).cloned() else { return };
    let itens = [
        Item::new(x.nome.clone(), 0).disabled(true),
        Item::sep(),
        Item::new(t("Options…"), 1).disabled(x.opcoes.is_none()),
        Item::new(t("Hide in Toolbar"), 5),
        Item::new(t("Turn Off"), 2),
        Item::new(t("Remove"), 3),
        Item::sep(),
        Item::new(t("Manage Extensions…"), 4),
    ];
    match menu_em(r, &itens) {
        1 => crate::extensoes::abrir_opcoes(i),
        2 => crate::extensoes::ativar(i),
        3 => mudar_ajuste(140 + i as u16, r),
        4 => crate::comando(cmd::EXTENSOES),
        5 => mudar_ajuste(220 + i as u16, r),
        _ => {}
    }
}

pub fn menu_perfis(r: RectF) {
    let perfis = dados::perfis();
    let mut itens: Vec<Item> = perfis.iter().enumerate().map(|(i, p)| Item::new(perfil_exibir(p), 10 + i as i32).checked(*p == a().perfil)).collect();
    itens.push(Item::sep());
    itens.push(Item::new(t("New Profile…"), 1));
    match menu_em(r, &itens) {
        1 => {
            // "Novo Perfil…": como no Safari 26, abre os Ajustes do Safari no painel Perfis com a folha
            // "Criar Perfil" (em vez de criar um perfil as cegas); se os Ajustes ja estiverem abertos,
            // pede para a janela deles abrir a folha (cada janela de Ajustes e um processo proprio)
            if let Some(h) = crate::achar_janela_ajustes() {
                unsafe {
                    let _ = ShowWindow(h, SW_RESTORE);
                    let _ = SetForegroundWindow(h);
                    let _ = PostMessageW(h, crate::WM_PEDIR_PERFIL, WPARAM(4), LPARAM(1));
                }
            } else {
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                shell_open(&exe, Some(&format!("--janela-ajustes --painel 4 --novo-perfil --perfil \"{}\"", a().perfil)));
            }
        }
        x if x >= 10 => {
            if let Some(p) = perfis.get((x - 10) as usize) {
                if *p != a().perfil {
                    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    shell_open(&exe, Some(&format!("--perfil \"{p}\"")));
                }
            }
        }
        _ => {}
    }
}

pub fn menu_aba(i: usize) {
    let Some(tb) = a().abas.get(i) else { return };
    let url = tb.url.clone();
    let r = a().hits.iter().find(|(_, ac)| *ac == Acao::Aba(i)).map(|x| x.0).unwrap_or(rf(0.0, 0.0, 0.0, 0.0));
    let itens = vec![
        Item::new(t("New Tab"), 1),
        Item::new(t("Duplicate Tab"), 2).disabled(url.is_empty()),
        Item::new(t("Move Tab to New Window"), 3).disabled(url.is_empty()),
        Item::sep(),
        Item::new(t("Copy Link"), 4).disabled(url.is_empty()),
        Item::new(t("Add to Reading List"), 5).disabled(url.is_empty()),
        Item::sep(),
        Item::new(t("Close Tab"), 6),
        Item::new(t("Close Other Tabs"), 7).disabled(a().abas.len() < 2),
    ];
    match menu_em(r, &itens) {
        1 => crate::comando(cmd::NOVA_ABA),
        2 => {
            crate::nova_aba(Some(&url), true);
        }
        3 => {
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            shell_open(&exe, Some(&format!("\"{url}\"")));
            crate::fechar_aba(i);
        }
        4 => {
            clipboard_set_text(a().hwnd, &url);
        }
        5 => {
            let titulo = a().abas[i].titulo.clone();
            if !a().leitura.iter().any(|f| f.url == url) {
                a().leitura.insert(0, dados::Link { titulo, url, quando: dados::agora(), ..Default::default() });
                dados::salvar_leitura(&a().leitura);
            }
        }
        6 => crate::fechar_aba(i),
        7 => {
            let id = a().abas[i].id;
            while a().abas.len() > 1 {
                let k = if a().abas[0].id == id { 1 } else { 0 };
                crate::fechar_aba(k);
            }
        }
        _ => {}
    }
}

static FUNDO_INICIAL: Global<Option<Vec<u8>>> = Global::new(None);
pub fn menu_personalizar(r: RectF) {
    let aj = a().ajustes.clone();
    let itens = vec![
        Item::new(t("Favorites"), 8).checked(aj.inicial_favoritos),
        Item::new(t("Frequently Visited"), 1).checked(aj.inicial_frequentes),
        Item::new(t("Privacy Report"), 2).checked(aj.inicial_privacidade),
        Item::new(t("Reading List"), 3).checked(aj.inicial_leitura),
        Item::new(t("Recently Closed Tabs"), 5).checked(aj.inicial_fechadas),
        Item::sep(),
        Item::new(t("Choose Background Image…"), 6),
        Item::new(t("Remove Background Image"), 7).disabled(aj.fundo_inicial.is_empty()),
        Item::sep(),
        Item::new(t("Safari Settings…"), 4),
    ];
    match menu_em(rf(r.left - 150.0, r.top - 190.0, r.right, r.top - 190.0), &itens) {
        1 => a().ajustes.inicial_frequentes = !aj.inicial_frequentes,
        2 => a().ajustes.inicial_privacidade = !aj.inicial_privacidade,
        3 => a().ajustes.inicial_leitura = !aj.inicial_leitura,
        4 => crate::comando(cmd::AJUSTES),
        5 => a().ajustes.inicial_fechadas = !aj.inicial_fechadas,
        8 => a().ajustes.inicial_favoritos = !aj.inicial_favoritos,
        6 => {
            if let Some(f) = pick_file(false, &[(t("Images").as_str(), "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp"), ("*", "*.*")], None, None) {
                a().ajustes.fundo_inicial = f;
                FUNDO_INICIAL.get().take();
                a().bitmaps.remove(&(0x7FFF_FFF1, 3));
            }
        }
        7 => {
            a().ajustes.fundo_inicial.clear();
            FUNDO_INICIAL.get().take();
            a().bitmaps.remove(&(0x7FFF_FFF1, 3));
        }
        _ => {}
    }
    dados::salvar_ajustes(&a().ajustes);
    crate::invalidar();
}

/// clique num favorito, frequente, item da lista de leitura ou do histórico
pub fn abrir_link(k: u8, i: usize, direito: bool) {
    let lista = match k {
        0 | 4 => a().favoritos.clone(),
        1 => dados::frequentes(&a().historico, 12).into_iter().filter(|l| !a().favoritos.iter().any(|f| dados::dominio(&f.url) == dados::dominio(&l.url))).collect(),
        2 => a().leitura.clone(),
        5 => a().fechadas.iter().rev().zip(a().fechadas_titulos.iter().rev()).map(|(u, t)| dados::Link { titulo: t.clone(), url: u.clone(), ..Default::default() }).collect(),
        _ => a().historico.clone(),
    };
    let Some(l) = lista.get(i).cloned() else { return };
    if direito {
        let (x, y) = a().mouse;
        let r = rf(x, y, x, y);
        let mut itens = vec![Item::new(t("Open in New Tab"), 1), Item::new(t("Copy Link"), 2)];
        if k == 2 {
            itens.push(Item::sep());
            itens.push(Item::new(if l.lido { t("Mark as Unread") } else { t("Mark as Read") }, 4));
            if !l.offline.is_empty() && std::path::Path::new(&l.offline).is_file() {
                itens.push(Item::new(t("Open Saved Copy"), 5));
            }
        }
        if k == 0 || k == 2 || k == 4 {
            itens.push(Item::sep());
            itens.push(Item::new(t("Remove"), 3));
        }
        if k == 3 {
            itens.push(Item::sep());
            itens.push(Item::new(t("Delete from History"), 6));
        }
        match menu_em(r, &itens) {
            1 => {
                crate::nova_aba(Some(&l.url), false);
            }
            2 => {
                clipboard_set_text(a().hwnd, &l.url);
            }
            4 => {
                if let Some(x) = a().leitura.iter_mut().find(|x| x.url == l.url) {
                    x.lido = !x.lido;
                }
                dados::salvar_leitura(&a().leitura);
            }
            5 => crate::ir_para(&format!("file:///{}", l.offline.replace('\\', "/"))),
            6 => {
                dados::apagar_do_historico(&l.url);
                a().historico = dados::historico();
                crate::reconstruir_menu();
            }
            3 => {
                if k == 2 {
                    if !l.offline.is_empty() {
                        let _ = std::fs::remove_file(&l.offline);
                    }
                    a().leitura.retain(|x| x.url != l.url);
                    dados::salvar_leitura(&a().leitura);
                } else {
                    a().favoritos.retain(|x| x.url != l.url);
                    dados::salvar_favoritos(&a().favoritos);
                    crate::reconstruir_menu();
                }
            }
            _ => {}
        }
        crate::invalidar();
        return;
    }
    // Lista de Leitura: abrir marca como lido
    if k == 2 {
        if let Some(x) = a().leitura.iter_mut().find(|x| x.url == l.url) {
            x.lido = true;
        }
        dados::salvar_leitura(&a().leitura);
    }
    // Abas Fechadas Recentemente: reabrir tira da lista
    if k == 5 {
        if let Some(pos) = a().fechadas.iter().rposition(|u| *u == l.url) {
            a().fechadas.remove(pos);
            if pos < a().fechadas_titulos.len() {
                a().fechadas_titulos.remove(pos);
            }
        }
        crate::nova_aba(Some(&l.url), true);
        crate::reconstruir_menu();
        crate::invalidar();
        return;
    }
    if crate::ctrl_pressionado() {
        crate::nova_aba(Some(&l.url), false);
        crate::invalidar();
        return;
    }
    crate::ir_para(&l.url);
}

// ------------------------------------------------------------------ prévia da aba (passar o mouse)
static PREVIA: Global<(Option<usize>, u32, HWND)> = Global::new((None, 0, HWND(std::ptr::null_mut())));
pub fn esconder_previa() {
    let p = PREVIA.get();
    p.0 = None;
    if !p.2 .0.is_null() {
        unsafe {
            let _ = comum::windows::Win32::UI::WindowsAndMessaging::ShowWindow(p.2, comum::windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        }
    }
}
/// a aba sob o mouse (não a ativa) mostra a imagem dela depois de meio segundo, como no Safari
fn previa_aba() {
    use comum::windows::Win32::UI::WindowsAndMessaging::*;
    let alvo = a().hits.iter().rev().find(|(r, ac)| matches!(ac, Acao::Aba(_)) && quente(r)).map(|(r, ac)| (*r, if let Acao::Aba(i) = ac { *i } else { 0 }));
    let Some((r, i)) = alvo.filter(|(_, i)| *i != a().atual && a().arrastando.is_none() && !app2d::modo_foto()) else {
        esconder_previa();
        return;
    };
    let p = PREVIA.get();
    let agora = crate::tick();
    if p.0 != Some(i) {
        esconder_previa();
        p.0 = Some(i);
        p.1 = agora;
        unsafe {
            SetTimer(a().hwnd, 8, 560, None);
        }
        return;
    }
    if agora.wrapping_sub(p.1) < 520 {
        return;
    }
    let Some(png) = a().abas.get(i).and_then(|t| t.miniatura.clone()) else { return };
    let s_ = sc();
    let (w, h) = ((260.0 * s_) as i32, (170.0 * s_) as i32);
    let Some(mut px) = png_bgra_wh(&png, w as u32, h as u32) else { return };
    // cantos arredondados (alfa pré-multiplicado: fora do canto tudo zero)
    let rad = 10.0 * s_;
    for y in 0..h {
        for x in 0..w {
            let dx = if (x as f32) < rad { rad - x as f32 } else if (x as f32) > w as f32 - rad { x as f32 - (w as f32 - rad) } else { 0.0 };
            let dy = if (y as f32) < rad { rad - y as f32 } else if (y as f32) > h as f32 - rad { y as f32 - (h as f32 - rad) } else { 0.0 };
            if dx * dx + dy * dy > rad * rad {
                let k = ((y * w + x) * 4) as usize;
                px[k..k + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    unsafe {
        if p.2 .0.is_null() {
            let cls = wz("SafariPrevia");
            let inst: HINSTANCE = comum::windows::Win32::System::LibraryLoader::GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(previa_proc), hInstance: inst, lpszClassName: pc(&cls), ..Default::default() });
            p.2 = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, pc(&cls), None, WS_POPUP, 0, 0, w, h, a().hwnd, None, inst, None).unwrap_or_default();
        }
        if p.2 .0.is_null() {
            return;
        }
        let pt0 = to_screen(a().hwnd, ((r.left + r.right) / 2.0 * s_) as i32 - w / 2, ((r.bottom + 6.0) * s_) as i32);
        let dc = comum::windows::Win32::Graphics::Gdi::GetDC(None);
        let mem = comum::windows::Win32::Graphics::Gdi::CreateCompatibleDC(dc);
        let bi = comum::windows::Win32::Graphics::Gdi::BITMAPINFO {
            bmiHeader: comum::windows::Win32::Graphics::Gdi::BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        if let Ok(dib) = comum::windows::Win32::Graphics::Gdi::CreateDIBSection(dc, &bi, comum::windows::Win32::Graphics::Gdi::DIB_RGB_COLORS, &mut bits, None, 0) {
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
            let velho = comum::windows::Win32::Graphics::Gdi::SelectObject(mem, dib);
            let bl = comum::windows::Win32::Graphics::Gdi::BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let sz = SIZE { cx: w, cy: h };
            let src = POINT::default();
            let _ = UpdateLayeredWindow(p.2, dc, Some(&pt0), Some(&sz), mem, Some(&src), COLORREF(0), Some(&bl), ULW_ALPHA);
            comum::windows::Win32::Graphics::Gdi::SelectObject(mem, velho);
            let _ = comum::windows::Win32::Graphics::Gdi::DeleteObject(dib);
        }
        let _ = comum::windows::Win32::Graphics::Gdi::DeleteDC(mem);
        comum::windows::Win32::Graphics::Gdi::ReleaseDC(None, dc);
        let _ = ShowWindow(p.2, SW_SHOWNOACTIVATE);
    }
}

extern "system" fn previa_proc(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { comum::windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(h, m, w_, l) }
}
/// PNG -> w × h BGRA pré-multiplicado (cobre, cortando o excesso)
pub fn png_bgra_wh(png: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let st = wic.CreateStream().ok()?;
        st.InitializeFromMemory(png).ok()?;
        let dec = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()?;
        let fr = dec.GetFrame(0).ok()?;
        let (mut iw, mut ih) = (0u32, 0u32);
        fr.GetSize(&mut iw, &mut ih).ok()?;
        // escala para cobrir e recorta o alto da página (a parte de cima é a que importa)
        let k = (w as f32 / iw.max(1) as f32).max(h as f32 / ih.max(1) as f32);
        let (sw, sh) = (((iw as f32 * k).ceil() as u32).max(w), ((ih as f32 * k).ceil() as u32).max(h));
        let scl = wic.CreateBitmapScaler().ok()?;
        scl.Initialize(&fr, sw, sh, WICBitmapInterpolationModeFant).ok()?;
        let cv = wic.CreateFormatConverter().ok()?;
        cv.Initialize(&scl, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let rc = WICRect { X: ((sw - w) / 2) as i32, Y: 0, Width: w as i32, Height: h as i32 };
        cv.CopyPixels(&rc, w * 4, &mut buf).ok()?;
        Some(buf)
    }
}
