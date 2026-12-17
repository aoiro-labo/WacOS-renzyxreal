//! Real-window drawing for the controls library: renders a part on a
//! transparent supersampled `Canvas` at the render target's DPI and blits it
//! into any `ID2D1RenderTarget` as a cached `ID2D1Bitmap`.
//!
//! The caller supplies the `ControlTheme` (see `tema_wacos` for the WacOS
//! system theme/appearance/accent) and the part state; the controls are drawn
//! without labels so each app keeps its own text/fonts/icons on top:
//!
//! ```ignore
//! let tema = comum::controls::d2d::tema_wacos(dark);
//! let r = rf(x, y, x + 112.0, y + 24.0);
//! comum::controls::d2d::popup(rt, &tema, r, ControlState::Normal);
//! ```
//!
//! Bitmaps are cached per render target pointer, theme, state and size, so a
//! repaint only calls `DrawBitmap`. Call `limpar_cache()` if a render target
//! is destroyed and a new one may reuse the same address (app2d does this on
//! `D2DERR_RECREATE_TARGET`).

use std::cell::RefCell;
use std::collections::HashMap;

use super::canvas::Canvas;
use super::parts::{
    button_face, button_rounded as canvas_button_rounded, button_textured as canvas_button_textured,
    checkbox_value_state, combo_box as canvas_combo_box, date_field as canvas_date_field,
    help_button as canvas_help_button, popup_face, progress as canvas_progress,
    radio_value_state, search_field as canvas_search_field, slider_state_anim as canvas_slider_state_anim,
    stepper_state, switch_mini_pos_press_anim_state, switch_pos_press_anim_state, switch_size_for,
    text_field as canvas_text_field, ToggleState, StepperPress,
};
use super::theme::{Accent, ControlState, ControlTheme, Generation, Mode};
use crate::windows::core::Interface;
use crate::windows::Win32::Graphics::Direct2D::Common::*;
use crate::windows::Win32::Graphics::Direct2D::*;
use crate::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use crate::{rf, RectF};

/// Margin (pt) around a part for shadows/outlines that spill past its box.
const MARGEM: f32 = 4.0;
/// Downscale block: output resolution = ss / GRUPO px per pt.
const GRUPO: usize = 4;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Chave {
    tipo: u8,
    rt: usize,
    ger: u8,
    escuro: bool,
    acento: (u8, u8, u8),
    estado: u8,
    flags: u8,
    pos: u8,
    /// Quantized press/lens spring (-0.12..=1.15 mapped to 0..=255).
    press: u8,
    /// Quantized slider velocity stretch (-0.04..=0.04) / switch lens wobble (-0.26..=0.26).
    estica: i16,
    /// Quantized value (0..=65535) of sliders/progress bars; part of the key so the bitmap follows changes.
    valor: u16,
    ss: u8,
    w: u32,
    h: u32,
    /// Hash of any text drawn inside the part (fields, rounded/textured labels).
    texto: u64,
}

thread_local! {
    static CACHE: RefCell<HashMap<Chave, ID2D1Bitmap>> = RefCell::new(HashMap::new());
}

/// Drops every cached control bitmap. Call when a render target is destroyed
/// (a new target could reuse the same pointer).
pub fn limpar_cache() {
    CACHE.with(|c| c.borrow_mut().clear());
}

/// Accent selected in Ajustes > Aparencia (`destaque`), or Blue/Graphite default.
pub fn acento_sistema() -> Accent {
    let d = crate::ajustes::setting("destaque", "multicor");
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
            if crate::semaforo::grafite() {
                Accent::Custom((118, 126, 140))
            } else {
                Accent::Blue
            }
        }
    }
}

/// WacOS style theme for the current system theme (Ajustes > Aparencia) and
/// the given appearance. Leopard has no dedicated control generation yet and
/// falls back to Sequoia.
pub fn tema_wacos(dark: bool) -> ControlTheme {
    let ger = match crate::tema::atual() {
        crate::tema::Tema::Tahoe => Generation::Tahoe,
        crate::tema::Tema::GoldenGate => Generation::GoldenGate,
        crate::tema::Tema::Sequoia | crate::tema::Tema::Leopard => Generation::Sequoia,
    };
    ControlTheme::wacos(ger, if dark { Mode::Dark } else { Mode::Light }, acento_sistema())
}

pub fn checkbox_size(tema: &ControlTheme) -> f32 {
    if tema.generation == Generation::Sequoia { 14.0 } else { 16.0 }
}

pub fn radio_size(tema: &ControlTheme) -> f32 {
    checkbox_size(tema)
}

/// Regular/large switch size: Sequoia 38×21, Tahoe 44×20, Golden Gate 54×24.
pub fn switch_size(tema: &ControlTheme) -> (f32, f32) {
    switch_size_for(tema, false)
}

/// Mini/small switch size: Sequoia 26×15, Tahoe/Golden Gate 36×16.
pub fn switch_size_mini(tema: &ControlTheme) -> (f32, f32) {
    switch_size_for(tema, true)
}

fn quant(v: f32) -> u32 {
    (v * 4.0).round().max(1.0) as u32
}

fn quant_press(p: f32) -> u8 {
    (((p + 0.12) / 1.27).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn quant_estica(e: f32) -> i16 {
    ((e / 0.04).clamp(-1.0, 1.0) * 127.0).round() as i16
}

fn quant_balanco(b: f32) -> i16 {
    ((b / 0.26).clamp(-1.0, 1.0) * 127.0).round() as i16
}

fn chave(tipo: u8, tema: &ControlTheme, estado: ControlState, flags: u8, w: f32, h: f32) -> Chave {
    Chave {
        tipo,
        rt: 0,
        ger: match tema.generation {
            Generation::Sequoia => 0,
            Generation::Tahoe => 1,
            Generation::GoldenGate => 2,
        },
        escuro: tema.dark(),
        acento: tema.wacos_flat(),
        estado: match estado {
            ControlState::Normal => 0,
            ControlState::Pressed => 1,
            ControlState::Disabled => 2,
            ControlState::Inactive => 3,
        },
        flags,
        pos: 0,
        press: 0,
        estica: 0,
        valor: 0,
        ss: 0,
        w: quant(w),
        h: quant(h),
        texto: 0,
    }
}

fn hash_texto(partes: &[&str]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in partes {
        p.hash(&mut h);
        0u8.hash(&mut h);
    }
    h.finish()
}

fn blit(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, x: f32, y: f32, w: f32, h: f32, margem: f32) {
    let cw = (w + 2.0 * margem).ceil().max(1.0);
    let ch = (h + 2.0 * margem).ceil().max(1.0);
    let dst = rf(x - margem, y - margem, x - margem + cw, y - margem + ch);
    unsafe {
        rt.DrawBitmap(b, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
    }
}

/// Renders (or reuses) the bitmap of one part and blits it at (x, y, w, h) DIPs.
/// `pintar` draws the part at (origem, origem) on the canvas.
fn desenhar(
    rt: &ID2D1RenderTarget,
    mut k: Chave,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    margem: f32,
    pintar: impl FnOnce(&mut Canvas, f32),
) -> bool {
    if w <= 0.0 || h <= 0.0 {
        return false;
    }
    let (mut dx, mut dy) = (96.0f32, 96.0f32);
    unsafe {
        rt.GetDpi(&mut dx, &mut dy);
    }
    let escala = (dx / 96.0).max(0.5);
    let ss = ((GRUPO as f32) * escala).round().clamp(GRUPO as f32, 24.0) as usize;
    k.ss = ss as u8;
    k.rt = rt.as_raw() as usize;
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(b) = cache.get(&k) {
            blit(rt, b, x, y, w, h, margem);
            return true;
        }
        let cw_pt = (w + 2.0 * margem).ceil().max(1.0) as usize;
        let ch_pt = (h + 2.0 * margem).ceil().max(1.0) as usize;
        let mut canvas = Canvas::new_transparent_escala(cw_pt, ch_pt, ss, GRUPO);
        pintar(&mut canvas, margem);
        let px = canvas.downscale_premult_bgra();
        let (pw, ph) = (canvas.pixels_w(), canvas.pixels_h());
        let bp = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let Ok(b) = (unsafe {
            rt.CreateBitmap(
                D2D_SIZE_U { width: pw as u32, height: ph as u32 },
                Some(px.as_ptr() as *const _),
                (pw * 4) as u32,
                &bp,
            )
        }) else {
            return false;
        };
        if cache.len() >= 1024 {
            cache.clear();
        }
        cache.insert(k, b.clone());
        blit(rt, &b, x, y, w, h, margem);
        true
    })
}

/// Checkbox whose top-left corner is (x, y); size is `checkbox_size(tema)` (14 Sequoia, 16 Tahoe/Golden Gate).
pub fn checkbox(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, marcada: bool, estado: ControlState) {
    let tam = checkbox_size(tema);
    let k = chave(1, tema, estado, marcada as u8, tam, tam);
    let valor = if marcada { ToggleState::On } else { ToggleState::Off };
    desenhar(rt, k, x, y, tam, tam, MARGEM, |c, o| {
        checkbox_value_state(c, o, o, valor, estado, tema)
    });
}

/// Radio button centered on (cx, cy); size is `radio_size(tema)`.
pub fn radio(rt: &ID2D1RenderTarget, tema: &ControlTheme, cx: f32, cy: f32, marcada: bool, estado: ControlState) {
    let tam = radio_size(tema);
    let k = chave(2, tema, estado, marcada as u8, tam, tam);
    let valor = if marcada { ToggleState::On } else { ToggleState::Off };
    desenhar(rt, k, cx - tam / 2.0, cy - tam / 2.0, tam, tam, MARGEM, |c, o| {
        radio_value_state(c, o, o, valor, estado, tema)
    });
}

/// Button chrome without label. `estado`: Normal, Pressed (hover/held), Disabled or Inactive (window without focus).
pub fn button(rt: &ID2D1RenderTarget, tema: &ControlTheme, r: RectF, primario: bool, estado: ControlState) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let k = chave(3, tema, estado, primario as u8, w, h);
    desenhar(rt, k, r.left, r.top, w, h, MARGEM, |c, o| {
        button_face(c, o, o, w, h, primario, estado, tema)
    });
}

/// Popup chrome without label/icon: face + right segment/chevrons.
pub fn popup(rt: &ID2D1RenderTarget, tema: &ControlTheme, r: RectF, estado: ControlState) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let k = chave(4, tema, estado, 0, w, h);
    desenhar(rt, k, r.left, r.top, w, h, MARGEM, |c, o| {
        popup_face(c, o, o, w, h, estado, tema)
    });
}

/// Switch at (x, y) with the size returned by `switch_size(tema)`.
pub fn switch(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, estado: ControlState) {
    switch_pos(rt, tema, x, y, ligado, if ligado { 1.0 } else { 0.0 }, estado);
}

/// Margin needed by the Liquid Glass knob lens and its soft drop shadow.
fn margem_chave(tema: &ControlTheme) -> f32 {
    if tema.generation == Generation::Sequoia { MARGEM } else { 30.0 }
}

/// Animated switch: `pos` is the knob position 0 (off side) ..= 1 (on side), as produced by the
/// app's toggle animation (e.g. `if on { t } else { 1.0 - t }`). Track color cross-fades with `pos`.
/// Static callers can just use `switch`, or pass 1.0 / 0.0 here.
pub fn switch_pos(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, estado: ControlState) {
    let press = if estado == ControlState::Pressed { 1.0 } else { 0.0 };
    switch_pos_press(rt, tema, x, y, ligado, pos, press, estado);
}

/// Animated switch with the Liquid Glass press/lens spring (`press`: 0 resting
/// frosted pill, 1 held clear lens, may overshoot). While pressed or
/// travelling the knob swells into a refracting pill.
pub fn switch_pos_press(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, press: f32, estado: ControlState) {
    switch_pos_press_anim(rt, tema, x, y, ligado, pos, press, 0.0, estado);
}

/// Animated switch with press spring and movement wobble (`balanco`: -0.26..=0.26
/// horizontal stretch of the lens, negative squashes it and makes it taller).
pub fn switch_pos_press_anim(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, press: f32, balanco: f32, estado: ControlState) {
    let (w, h) = switch_size(tema);
    let pos = pos.clamp(0.0, 1.0);
    let mut k = chave(5, tema, estado, ligado as u8, w, h);
    k.pos = (pos * 127.0).round() as u8;
    k.press = quant_press(press);
    k.estica = quant_balanco(balanco);
    let m = margem_chave(tema);
    desenhar(rt, k, x, y, w, h, m, |c, o| {
        switch_pos_press_anim_state(c, o, o, ligado, pos, press, balanco, estado, tema)
    });
}

/// Mini switch (26×15 on Sequoia; 36×16 on Tahoe/Golden Gate), for regular Settings rows.
pub fn switch_mini(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, estado: ControlState) {
    switch_mini_pos(rt, tema, x, y, ligado, if ligado { 1.0 } else { 0.0 }, estado);
}

/// Animated mini switch; `pos` is the knob position 0 (off side) ..= 1 (on side).
pub fn switch_mini_pos(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, estado: ControlState) {
    let press = if estado == ControlState::Pressed { 1.0 } else { 0.0 };
    switch_mini_pos_press(rt, tema, x, y, ligado, pos, press, estado);
}

/// Animated mini switch with the Liquid Glass press/lens spring.
pub fn switch_mini_pos_press(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, press: f32, estado: ControlState) {
    switch_mini_pos_press_anim(rt, tema, x, y, ligado, pos, press, 0.0, estado);
}

/// Animated mini switch with press spring and movement wobble (`balanco`).
pub fn switch_mini_pos_press_anim(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, ligado: bool, pos: f32, press: f32, balanco: f32, estado: ControlState) {
    let (w, h) = switch_size_mini(tema);
    let pos = pos.clamp(0.0, 1.0);
    // flag 0x80 distinguishes the mini bitmap from the regular one in the cache
    let mut k = chave(5, tema, estado, (ligado as u8) | 0x80, w, h);
    k.pos = (pos * 127.0).round() as u8;
    k.press = quant_press(press);
    k.estica = quant_balanco(balanco);
    let m = margem_chave(tema);
    desenhar(rt, k, x, y, w, h, m, |c, o| {
        switch_mini_pos_press_anim_state(c, o, o, ligado, pos, press, balanco, estado, tema)
    });
}

/// Slider: track from (x, y) to (x + w, y + track height), value 0..=1.
/// State-aware variant (pressed expands the Tahoe/Golden Gate glass knob,
/// disabled/inactive attenuate it).
pub fn slider_state(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32, valor: f32,
                   estado: ControlState) {
    let press = if estado == ControlState::Pressed { 1.0 } else { 0.0 };
    slider_state_anim(rt, tema, x, y, w, valor, press, 0.0, estado);
}

/// Slider with the Liquid Glass press spring (`press`: 0 resting frosted pill,
/// 1 held clear expanding lens, may overshoot) and velocity squash/stretch
/// (`stretch`: -0.04..=0.04, applied to the lens only while it grows).
pub fn slider_state_anim(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32, valor: f32,
                         press: f32, stretch: f32, estado: ControlState) {
    let th = if tema.generation == Generation::Sequoia { 4.0 } else { 6.0 };
    let v = valor.clamp(0.0, 1.0);
    let mut k = chave(6, tema, estado, 0, w, th);
    // o valor faz parte da chave de cache: sem isso o bitmap do primeiro valor (ex.: 100%) ficava preso e o
    // botão não acompanhava o arrasto nem mudanças externas
    k.valor = (v * 65535.0).round() as u16;
    k.press = quant_press(press);
    k.estica = quant_estica(stretch);
    // The clear lens (29x23 at most), its lead/shift and the soft drop shadow
    // need room on every side.
    let m = if tema.generation == Generation::Sequoia { 12.0 } else { 24.0 };
    desenhar(rt, k, x, y, w, th, m, |c, o| {
        canvas_slider_state_anim(c, o, o, w, v, press, stretch, estado, 0, tema)
    });
}

/// Slider (idle state), 0..=1.
pub fn slider(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32, valor: f32) {
    slider_state(rt, tema, x, y, w, valor, ControlState::Normal);
}

/// Progress bar at (x, y) with width w and value 0..=1; height is 6 pt (10 on Golden Gate).
pub fn progress(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32, valor: f32) {
    let h = if tema.generation == Generation::GoldenGate { 10.0 } else { 6.0 };
    let v = valor.clamp(0.0, 1.0);
    let mut k = chave(7, tema, ControlState::Normal, 0, w, h);
    k.valor = (v * 65535.0).round() as u16;
    desenhar(rt, k, x, y, w, h, MARGEM, |c, o| {
        canvas_progress(c, o, o, w, v, tema)
    });
}

// ---- Catalog parts (fields, stepper, help, rounded/textured buttons, tab view) ----

fn tamanho(parte: &str, tema: &ControlTheme) -> (f32, f32) {
    super::parts::intrinsic_size(parte, tema)
}

/// Text field at (x, y) with width w; height comes from the generation (21.5 Sequoia, 24 Tahoe/GG).
pub fn text_field(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                  texto: &str, placeholder: &str, estado: ControlState) {
    let (_, h) = tamanho("text_field", tema);
    let mut k = chave(8, tema, estado, 0, w, h);
    k.texto = hash_texto(&[texto, placeholder]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_text_field(c, o, o, w, texto, placeholder, estado, tema)
    });
}

/// Search field at (x, y) with width w; height 21.5 Sequoia, 26 Tahoe, 24 Golden Gate.
pub fn search_field(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                    texto: &str, placeholder: &str, estado: ControlState) {
    let (_, h) = tamanho("search_field", tema);
    let mut k = chave(9, tema, estado, 0, w, h);
    k.texto = hash_texto(&[texto, placeholder]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_search_field(c, o, o, w, texto, placeholder, estado, tema)
    });
}

/// Combo box at (x, y) with width w; height 21.5 on every generation.
pub fn combo_box(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                 texto: &str, estado: ControlState) {
    let (_, h) = tamanho("combo_box", tema);
    let mut k = chave(10, tema, estado, 0, w, h);
    k.texto = hash_texto(&[texto]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_combo_box(c, o, o, w, texto, estado, tema)
    });
}

/// Date field at (x, y) with width w; height 23 Sequoia, 20 Tahoe/GG.
pub fn date_field(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                  texto: &str, estado: ControlState) {
    let (_, h) = tamanho("date_field", tema);
    let mut k = chave(11, tema, estado, 0, w, h);
    k.texto = hash_texto(&[texto]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_date_field(c, o, o, w, texto, estado, tema)
    });
}

/// Stepper at top-left (x, y): 15x21.5 Sequoia, 20x24 Tahoe/GG.
pub fn stepper(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32,
               press: StepperPress, estado: ControlState) {
    let (w, h) = tamanho("stepper", tema);
    let flag = match press { StepperPress::None => 0, StepperPress::Up => 1, StepperPress::Down => 2 };
    let mut k = chave(12, tema, estado, flag, w, h);
    k.pos = flag;
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| stepper_state(c, o, o, press, estado, tema));
}

/// Help button ("?") at top-left (x, y): 21x21 Sequoia, 24x24 Tahoe/GG.
pub fn help_button(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, estado: ControlState) {
    let (w, h) = tamanho("help_button", tema);
    let k = chave(13, tema, estado, 0, w, h);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| canvas_help_button(c, o, o, estado, tema));
}

/// Rounded bezel button with label; height 18 Sequoia, 24 Tahoe/GG.
pub fn button_rounded(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                      label: &str, estado: ControlState) {
    let (_, h) = tamanho("button_rounded", tema);
    let mut k = chave(14, tema, estado, 0, w, h);
    k.texto = hash_texto(&[label]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_button_rounded(c, o, o, w, label, estado, tema)
    });
}

/// Textured button with label; height 20 on every generation.
pub fn button_textured(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32,
                       label: &str, estado: ControlState) {
    let (_, h) = tamanho("button_textured", tema);
    let mut k = chave(15, tema, estado, 0, w, h);
    k.texto = hash_texto(&[label]);
    desenhar(rt, k, x, y, w, h, 1.0, |c, o| {
        canvas_button_textured(c, o, o, w, label, estado, tema)
    });
}

/// Tab view frame + tab strip centered on its top edge.
pub fn tab_view(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, w: f32, h: f32,
                labels: &[&str], selected: usize) {
    let mut k = chave(16, tema, ControlState::Normal, 0, w, h);
    k.pos = selected.min(255) as u8;
    k.texto = hash_texto(labels);
    let sel = selected;
    let labs: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
    desenhar(rt, k, x, y, w, h, 1.0, move |c, o| {
        let refs: Vec<&str> = labs.iter().map(|s| s.as_str()).collect();
        super::parts::tab_view(c, o, o, w, h, &refs, sel, tema)
    });
}

/// Segmented control (content style) with explicit segment width.
pub fn segmented(rt: &ID2D1RenderTarget, tema: &ControlTheme, x: f32, y: f32, seg_w: f32,
                 labels: &[&str], selected: usize, estado: ControlState) {
    if labels.is_empty() {
        return;
    }
    let (_, h) = tamanho("segmented", tema);
    let w = seg_w * labels.len() as f32;
    let mut k = chave(17, tema, estado, 0, w, h);
    k.pos = selected.min(255) as u8;
    k.texto = hash_texto(labels);
    let labs: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
    desenhar(rt, k, x, y, w, h, 1.0, move |c, o| {
        let refs: Vec<&str> = labs.iter().map(|s| s.as_str()).collect();
        super::parts::segmented_state(c, o, o, seg_w, &refs, selected, super::parts::SegmentedStyle::Content, estado, tema)
    });
}
