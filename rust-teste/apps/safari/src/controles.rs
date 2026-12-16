//! Ponte entre os Ajustes do Safari e a biblioteca `comum::controls` (peças do AppKit: caixa de
//! seleção, rádio, botão, pop-up). Cada peça é rasterizada num `Canvas` transparente com
//! supersampling, virando um bitmap Direct2D em cache (alinhado ao pt a 100%) e desenhada no
//! retângulo pedido; o texto localizado continua sendo desenhado pelo Safari com as fontes
//! DirectWrite da janela (por isso as funções desenham só o corpo das peças).
//!
//! A aparência segue o tema do WacOS (Sequoia / Tahoe / Golden Gate), claro/escuro e a cor de
//! destaque de Ajustes > Aparência, exatamente como o restante da janela.

use std::cell::RefCell;
use std::collections::HashMap;

use comum::controls::*;
use comum::windows::core::Interface;
use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::{app2d, in_rect, rf, RectF};

use crate::{a, Tema};

/// margem (pt) em volta da peça para sombras/contornos que ultrapassam o retângulo
const MARGEM: f32 = 4.0;
/// supersampling do canvas da peça (o downscale é por média de área)
const SS: usize = 4;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Chave {
    tipo: u8,
    ger: u8,
    escuro: bool,
    acento: (u8, u8, u8),
    estado: u8,
    flags: u8,
    w: u32,
    h: u32,
}

struct Cache {
    rt: usize,
    mapa: HashMap<Chave, ID2D1Bitmap>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache { rt: 0, mapa: HashMap::new() });
}

/// Tema dos controles a partir do estado atual do Safari/WacOS.
pub fn tema() -> ControlTheme {
    let ger = match a().tema {
        Tema::Sequoia => Generation::Sequoia,
        Tema::Tahoe => Generation::Tahoe,
        Tema::Golden => Generation::GoldenGate,
    };
    let modo = if crate::escuro() { Mode::Dark } else { Mode::Light };
    ControlTheme::wacos(ger, modo, acento())
}

/// Cor de destaque de Ajustes > Aparência (mesma leitura de `aj_azul()`).
fn acento() -> Accent {
    let d = comum::ajustes::setting("destaque", "multicor");
    match d.as_str() {
        "roxo" => Accent::Purple,
        "rosa" => Accent::Pink,
        "vermelho" => Accent::Red,
        "laranja" => Accent::Orange,
        "amarelo" => Accent::Yellow,
        "verde" => Accent::Green,
        "grafite" => Accent::Graphite,
        "lavanda" => Accent::Custom((0x98, 0xA8, 0xD9)),
        _ => {
            if comum::semaforo::grafite() {
                Accent::Custom((118, 126, 140))
            } else {
                Accent::Blue
            }
        }
    }
}

fn cod_estado(e: ControlState) -> u8 {
    match e {
        ControlState::Normal => 0,
        ControlState::Pressed => 1,
        ControlState::Disabled => 2,
        ControlState::Inactive => 3,
    }
}

/// Devolve (ou cria) o bitmap da peça para o render target atual.
fn bitmap(chave: Chave, w: f32, h: f32, desenhar: impl FnOnce(&mut Canvas)) -> Option<ID2D1Bitmap> {
    let rt = app2d::rt();
    let rtp = rt.as_raw() as usize;
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.rt != rtp {
            cache.mapa.clear();
            cache.rt = rtp;
        }
        if let Some(b) = cache.mapa.get(&chave) {
            return Some(b.clone());
        }
        let cw = (w + 2.0 * MARGEM).ceil().max(1.0) as usize;
        let ch = (h + 2.0 * MARGEM).ceil().max(1.0) as usize;
        let mut canvas = Canvas::new_transparent(cw, ch, SS);
        desenhar(&mut canvas);
        let px = canvas.downscale_premult_bgra();
        let bp = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let b = unsafe {
            rt.CreateBitmap(
                D2D_SIZE_U { width: cw as u32, height: ch as u32 },
                Some(px.as_ptr() as *const _),
                (cw * 4) as u32,
                &bp,
            )
            .ok()?
        };
        cache.mapa.insert(chave, b.clone());
        Some(b)
    })
}

fn pintar(b: &ID2D1Bitmap, x: f32, y: f32, w: f32, h: f32) {
    let cw = (w + 2.0 * MARGEM).ceil().max(1.0);
    let ch = (h + 2.0 * MARGEM).ceil().max(1.0);
    let dst = rf(x - MARGEM, y - MARGEM, x - MARGEM + cw, y - MARGEM + ch);
    unsafe {
        app2d::rt().DrawBitmap(b, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
    }
}

fn quant(v: f32) -> u32 {
    (v * 4.0).round().max(1.0) as u32
}

fn key_base(tipo: u8, t: &ControlTheme, estado: ControlState, flags: u8, w: f32, h: f32) -> Chave {
    let ac = t.wacos_flat();
    Chave {
        tipo,
        ger: match t.generation {
            Generation::Sequoia => 0,
            Generation::Tahoe => 1,
            Generation::GoldenGate => 2,
        },
        escuro: t.dark(),
        acento: ac,
        estado: cod_estado(estado),
        flags,
        w: quant(w),
        h: quant(h),
    }
}

/// Caixa de seleção: `x, y` é o canto superior esquerdo da caixa de 14 pt usada pelo layout dos
/// Ajustes (no Tahoe/Golden Gate a caixa de 16 pt é centrada nesse mesmo ponto).
pub fn caixa(x: f32, y: f32, marcada: bool, inativa: bool) {
    let t = tema();
    let tam = if t.generation == Generation::Sequoia { 14.0 } else { 16.0 };
    let bx = x - (tam - 14.0) / 2.0;
    let by = y - (tam - 14.0) / 2.0;
    let estado = if inativa { ControlState::Inactive } else { ControlState::Normal };
    let chave = key_base(1, &t, estado, marcada as u8, tam, tam);
    if let Some(b) = bitmap(chave, tam, tam, |c| checkbox_state(c, MARGEM, MARGEM, marcada, estado, &t)) {
        pintar(&b, bx, by, tam, tam);
    }
}

/// Botão de rádio centrado em (cx, cy).
pub fn radio(cx: f32, cy: f32, marcada: bool, inativa: bool) {
    let t = tema();
    let tam = if t.generation == Generation::Sequoia { 14.0 } else { 16.0 };
    let bx = cx - tam / 2.0;
    let by = cy - tam / 2.0;
    let estado = if inativa { ControlState::Inactive } else { ControlState::Normal };
    let chave = key_base(2, &t, estado, marcada as u8, tam, tam);
    if let Some(b) = bitmap(chave, tam, tam, |c| radio_state(c, MARGEM, MARGEM, marcada, estado, &t)) {
        pintar(&b, bx, by, tam, tam);
    }
}

/// Corpo de botão (sem texto). `quente` = ponteiro sobre o botão; `ativo` = janela com foco.
/// Botão principal sem foco vira botão normal (como no Safari).
pub fn botao(b: RectF, primario: bool, quente: bool, ativo: bool) {
    let t = tema();
    let estado = if !ativo {
        ControlState::Inactive
    } else if quente {
        ControlState::Pressed
    } else {
        ControlState::Normal
    };
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let chave = key_base(3, &t, estado, primario as u8, w, h);
    if let Some(bm) = bitmap(chave, w, h, |c| button_face(c, MARGEM, MARGEM, w, h, primario, estado, &t)) {
        pintar(&bm, b.left, b.top, w, h);
    }
}

/// Corpo de pop-up (sem texto/ícone): face + segmento azul/chevrons.
pub fn popup(b: RectF, habilitado: bool) {
    let t = tema();
    let (mx, my) = a().mouse;
    let estado = if !habilitado {
        ControlState::Disabled
    } else if !a().ativo {
        ControlState::Inactive
    } else if in_rect(&b, mx, my) {
        ControlState::Pressed
    } else {
        ControlState::Normal
    };
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let chave = key_base(4, &t, estado, 0, w, h);
    if let Some(bm) = bitmap(chave, w, h, |c| popup_face(c, MARGEM, MARGEM, w, h, estado, &t)) {
        pintar(&bm, b.left, b.top, w, h);
    }
}
