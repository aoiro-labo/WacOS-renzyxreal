//! Ponte entre os Ajustes do Safari e `comum::controls::d2d` (peças do AppKit: caixa de seleção,
//! rádio, botão, pop-up). A biblioteca rasteriza cada peça e a desenha como bitmap Direct2D em
//! cache; aqui ficam só o tema do Safari (que no modo foto pode ser forçado por `--estilo`), o
//! estado da janela/ponteiro e o retângulo de 14 pt usado pelo layout dos Ajustes. O texto
//! localizado continua sendo desenhado pelo Safari com as fontes DirectWrite da janela.

use comum::controls::{d2d, ControlState, ControlTheme, Generation, Mode};
use comum::{app2d, in_rect, RectF};

use crate::{a, Tema};

/// Tema dos controles a partir do estado atual do Safari (tema forçado ou do WacOS, claro/escuro
/// e a cor de destaque de Ajustes > Aparência).
pub fn tema() -> ControlTheme {
    let ger = match a().tema {
        Tema::Sequoia => Generation::Sequoia,
        Tema::Tahoe => Generation::Tahoe,
        Tema::Golden => Generation::GoldenGate,
    };
    let modo = if crate::escuro() { Mode::Dark } else { Mode::Light };
    ControlTheme::wacos(ger, modo, d2d::acento_sistema())
}

/// Caixa de seleção: `x, y` é o canto superior esquerdo da caixa de 14 pt usada pelo layout dos
/// Ajustes (no Tahoe/Golden Gate a caixa de 16 pt é centrada nesse mesmo ponto).
pub fn caixa(x: f32, y: f32, marcada: bool, inativa: bool) {
    let t = tema();
    let tam = d2d::checkbox_size(&t);
    let bx = x - (tam - 14.0) / 2.0;
    let by = y - (tam - 14.0) / 2.0;
    let estado = if inativa { ControlState::Inactive } else { ControlState::Normal };
    d2d::checkbox(app2d::rt(), &t, bx, by, marcada, estado);
}

/// Botão de rádio centrado em (cx, cy).
pub fn radio(cx: f32, cy: f32, marcada: bool, inativa: bool) {
    let t = tema();
    let estado = if inativa { ControlState::Inactive } else { ControlState::Normal };
    d2d::radio(app2d::rt(), &t, cx, cy, marcada, estado);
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
    d2d::button(app2d::rt(), &t, b, primario, estado);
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
    d2d::popup(app2d::rt(), &t, b, estado);
}
