//! Fundos animados do app Tempo no estilo do app da Apple, reconstruidos apenas com numeros e
//! procedimentos (pacote de porte v5 em dwtest/weather/port): gradientes de ceu por condicao e
//! dia/noite, sol com brilho/raios/flares, lua com mares e terminador suave, estrelas com
//! distribuicao de magnitude, meteoro, nuvens procedurais (value-noise fBm com warp duplo e
//! billow, iluminacao por heightfield, AO, sombra azulada e silver lining, normalizacao gama da
//! media de alpha), chuva/neve em planos de profundidade, neblina em estratos, tempestade com
//! raio fractal e transicao easeInOut de 1 s. Nenhuma textura ou simbolo da Apple e usado.

use std::collections::HashMap;
use std::sync::OnceLock;

use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::weather_sky_data as data;
use crate::{col, ell, pt, Cor, Ponto, RectF};

pub fn windows_reduces_motion() -> bool {
    let mut enabled = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION, 0, Some((&mut enabled as *mut BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    !enabled.as_bool()
}

// Espaco de desenho do Mica: 640 x 1136, y para cima, origem embaixo a esquerda.
const DW: f32 = 640.0;
const DH: f32 = 1136.0;
/// resolucao dos sprites gerados em relacao ao espaco de desenho (o pacote de referencia usa 0.75)
const GEN: f32 = 0.5;
/// fator para compensar gradientes calculados em GEN em vez de 0.75 (referencia)
const GRADK: f32 = 0.75 / GEN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sky {
    Clear,
    Clouds(u8),
    Fog,
    Drizzle,
    FreezingDrizzle,
    FreezingRain,
    Rain(u8),
    Sleet,
    Snow(u8),
    Storm,
    Hail,
    Unknown,
}

impl Sky {
    pub fn from_code(code: i32) -> Self {
        match code {
            0 => Self::Clear,
            1 => Self::Clouds(1),
            2 => Self::Clouds(2),
            3 => Self::Clouds(3),
            45 | 48 => Self::Fog,
            51 | 53 | 55 => Self::Drizzle,
            56 | 57 => Self::FreezingDrizzle,
            61 | 80 => Self::Rain(1),
            63 | 81 => Self::Rain(2),
            65 | 82 => Self::Rain(3),
            66 | 67 => Self::FreezingRain,
            68 | 69 => Self::Sleet,
            71 | 77 | 85 => Self::Snow(1),
            73 | 75 | 86 => Self::Snow(2),
            95 => Self::Storm,
            96 | 99 => Self::Hail,
            _ => Self::Unknown,
        }
    }

    pub fn moves(self, day: bool) -> bool {
        self != Self::Unknown && !(self == Self::Clear && day)
    }

    fn grad(self, day: bool) -> data::Grad {
        let (name, d): (&str, Option<bool>) = match self {
            Self::Clear => ("clear", Some(day)),
            Self::Clouds(1) => ("mostlyClear", Some(day)),
            Self::Clouds(2) => ("partlyCloudy", Some(day)),
            Self::Clouds(_) => ("cloudy", Some(day)),
            Self::Fog => ("foggy", Some(day)),
            Self::Drizzle => ("drizzle", Some(day)),
            Self::FreezingDrizzle => ("freezingDrizzle", Some(day)),
            Self::FreezingRain => ("freezingRain", Some(day)),
            Self::Rain(1) => ("rain", Some(day)),
            Self::Rain(2) => ("rain", Some(day)),
            Self::Rain(_) => ("heavyRain", Some(day)),
            Self::Sleet => ("sleet", Some(day)),
            Self::Snow(1) => ("flurries", Some(day)),
            Self::Snow(_) => ("snow", Some(day)),
            Self::Storm => ("thunderstorms", Some(day)),
            Self::Hail => ("hail", Some(day)),
            Self::Unknown => ("default", None),
        };
        let key = match d {
            Some(true) => format!("{name}|True"),
            Some(false) => format!("{name}|False"),
            None => format!("{name}|None"),
        };
        data::gradient(&key).or_else(|| data::gradient("default|None")).unwrap_or(data::Grad {
            top: [0.15, 0.24, 0.36],
            middle: [0.24, 0.36, 0.48],
            bottom: [0.30, 0.42, 0.52],
            middle_pos: 0.6,
        })
    }

    pub fn colors(self, day: bool) -> (Cor, Cor) {
        let g = self.grad(day);
        (col(g.top[0], g.top[1], g.top[2], 1.0), col(g.middle[0], g.middle[1], g.middle[2], 1.0))
    }
}

// ---------------------------------------------------------------- aleatoriedade / ruido

#[inline]
fn hsh(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}
#[inline]
fn h2(i: u32, salt: u32) -> f32 {
    hsh(i.wrapping_mul(0x9e37_79b1) ^ salt.wrapping_mul(0x85eb_ca6b))
}
fn rng_next(s: &mut u64) -> f32 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *s = x;
    ((x >> 40) as f32) / 16_777_216.0
}
fn rng_normal(s: &mut u64) -> f32 {
    let u1 = rng_next(s).max(1e-6);
    let u2 = rng_next(s);
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}
#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// value noise com interpolacao smoothstep (intervalo [0,1]), como no pacote v5
fn value_noise(rng: &mut u64, w: usize, h: usize, cells_x: usize, cells_y: Option<usize>) -> Vec<f32> {
    let cx = cells_x.max(1);
    let cy = cells_y.unwrap_or(((cx as f32 * h as f32 / w as f32).round() as usize).max(1)).max(1);
    let mut g = vec![0f32; (cy + 1) * (cx + 1)];
    for v in g.iter_mut() {
        *v = rng_next(rng);
    }
    let mut xi = vec![0usize; w];
    let mut xf = vec![0f32; w];
    for (x, (xi, xf)) in xi.iter_mut().zip(xf.iter_mut()).enumerate() {
        let v = if w > 1 { x as f32 * cx as f32 / (w - 1) as f32 } else { 0.0 };
        let i = (v as usize).min(cx - 1);
        *xi = i;
        *xf = smoothstep(0.0, 1.0, v - i as f32);
    }
    let mut yi = vec![0usize; h];
    let mut yf = vec![0f32; h];
    for (y, (yi, yf)) in yi.iter_mut().zip(yf.iter_mut()).enumerate() {
        let v = if h > 1 { y as f32 * cy as f32 / (h - 1) as f32 } else { 0.0 };
        let i = (v as usize).min(cy - 1);
        *yi = i;
        *yf = smoothstep(0.0, 1.0, v - i as f32);
    }
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        let y0 = yi[y];
        let fy = yf[y];
        for x in 0..w {
            let x0 = xi[x];
            let fx = xf[x];
            let top = g[y0 * (cx + 1) + x0] * (1.0 - fx) + g[y0 * (cx + 1) + x0 + 1] * fx;
            let bot = g[(y0 + 1) * (cx + 1) + x0] * (1.0 - fx) + g[(y0 + 1) * (cx + 1) + x0 + 1] * fx;
            out[y * w + x] = top * (1.0 - fy) + bot * fy;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn fbm(rng: &mut u64, w: usize, h: usize, cells_x: usize, octaves: usize, warp: f32, billow: f32, aniso: f32) -> Vec<f32> {
    let n = w * h;
    let mut sx = vec![0usize; n];
    let mut sy = vec![0usize; n];
    for y in 0..h {
        for x in 0..w {
            sx[y * w + x] = x;
            sy[y * w + x] = y;
        }
    }
    if warp > 0.0 {
        let (mut wx, mut wy) = (vec![0f32; n], vec![0f32; n]);
        let a = value_noise(rng, w, h, (cells_x / 2).max(2), None);
        let b = value_noise(rng, w, h, (cells_x / 2).max(2), None);
        let c = value_noise(rng, w, h, cells_x, None);
        let d = value_noise(rng, w, h, cells_x, None);
        for i in 0..n {
            wx[i] = (a[i] - 0.5) * w as f32 * warp + (c[i] - 0.5) * w as f32 * warp * 0.35;
            wy[i] = (b[i] - 0.5) * h as f32 * warp * 1.3 + (d[i] - 0.5) * h as f32 * warp * 0.45;
        }
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let px = ((x as f32 + wx[i]).clamp(0.0, (w - 1) as f32)) as usize;
                let py = ((y as f32 + wy[i]).clamp(0.0, (h - 1) as f32)) as usize;
                sx[i] = px;
                sy[i] = py;
            }
        }
    }
    let mut total = vec![0f32; n];
    let (mut amp, mut norm) = (1.0f32, 0.0f32);
    for o in 0..octaves {
        let cx = (cells_x << o).max(2);
        let cy = ((cx as f32 * h as f32 / w as f32 / aniso) as usize).max(2);
        let layer = value_noise(rng, w, h, cx, Some(cy));
        for i in 0..n {
            let mut l = layer[sy[i] * w + sx[i]];
            if o >= 1 && billow > 0.0 {
                l = l * (1.0 - billow) + (1.0 - (2.0 * l - 1.0).abs()) * billow;
            }
            total[i] += amp * l;
        }
        norm += amp;
        amp *= 0.52;
    }
    for v in total.iter_mut() {
        let l = *v / norm;
        *v = (0.5 + (l - 0.5) * 1.32).clamp(0.0, 1.0);
    }
    total
}

fn box_blur(a: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 || w < 2 || h < 2 {
        return;
    }
    let mut tmp = vec![0f32; w * h];
    let div = (2 * r + 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for k in -(r as isize)..=(r as isize) {
                let xx = (x as isize + k).clamp(0, w as isize - 1) as usize;
                s += a[y * w + xx];
            }
            tmp[y * w + x] = s / div;
        }
    }
    for x in 0..w {
        for y in 0..h {
            let mut s = 0.0;
            for k in -(r as isize)..=(r as isize) {
                let yy = (y as isize + k).clamp(0, h as isize - 1) as usize;
                s += tmp[yy * w + x];
            }
            a[y * w + x] = s / div;
        }
    }
}

fn gblur(a: &mut [f32], w: usize, h: usize, radius: f32) {
    if radius < 0.4 {
        return;
    }
    let r = ((radius * 0.75).round() as usize).max(1);
    box_blur(a, w, h, r);
    box_blur(a, w, h, r);
}

/// gradientes (gx, gy) como np.gradient (diferencas centrais, bordas de um lado)
fn grad_of(a: &[f32], w: usize, h: usize) -> (Vec<f32>, Vec<f32>) {
    let mut gx = vec![0f32; w * h];
    let mut gy = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            gx[i] = if x == 0 {
                if w > 1 { a[i + 1] - a[i] } else { 0.0 }
            } else if x == w - 1 {
                a[i] - a[i - 1]
            } else {
                (a[i + 1] - a[i - 1]) * 0.5
            };
            gy[i] = if y == 0 {
                if h > 1 { a[i + w] - a[i] } else { 0.0 }
            } else if y == h - 1 {
                a[i] - a[i - w]
            } else {
                (a[i + w] - a[i - w]) * 0.5
            };
        }
    }
    (gx, gy)
}

// ---------------------------------------------------------------- campos de nuvem (alpha + altura)

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum FieldKey {
    CumOne = 0,
    CumTwo = 1,
    CumThree = 2,
    CumFar = 3,
    Fringe = 4,
    CirrusThin = 5,
    CirrusStreak = 6,
    Stratus = 7,
    Blanket = 8,
    LowPatch = 9,
    RainDeck = 10,
    SnowDeck = 11,
    FogTop = 12,
    FogMid = 13,
    FogLow = 14,
    FogPatch = 15,
    ThunderFlick = 16,
}
const NFIELDS: usize = 17;

struct Field {
    w: usize,
    h: usize,
    alpha: Vec<f32>,
    height: Vec<f32>,
}
static FIELDS: [OnceLock<Field>; NFIELDS] = [const { OnceLock::new() }; NFIELDS];

#[derive(Clone, Copy, PartialEq)]
enum Profile {
    Cumulus,
    Cirrus,
    Fringe,
    Blanket,
    Patch,
    Flat,
}

fn build_field(key: FieldKey) -> Field {
    // (wd, hd, perfil, media_alvo, cells, aniso, soft, seed)
    let (wd, hd, prof, mean_target, cells, aniso, soft, seed): (f32, f32, Profile, f32, usize, f32, f32, u64) = match key {
        FieldKey::CumOne => (768.0, 384.0, Profile::Cumulus, 0.3753, 5, 1.0, 0.30, 0x1111),
        FieldKey::CumTwo => (768.0, 384.0, Profile::Cumulus, 0.1954, 5, 1.0, 0.30, 0x2222),
        FieldKey::CumThree => (1024.0, 512.0, Profile::Cumulus, 0.2492, 5, 1.0, 0.30, 0x3333),
        FieldKey::CumFar => (1250.0, 430.0, Profile::Cumulus, 0.2492, 4, 1.0, 0.42, 0x3a3a),
        FieldKey::Fringe => (256.0, 256.0, Profile::Fringe, 0.0348, 4, 1.0, 0.30, 0x5555),
        FieldKey::CirrusThin => (980.0, 260.0, Profile::Cirrus, 0.035, 4, 3.6, 0.55, 0x4441),
        FieldKey::CirrusStreak => (860.0, 300.0, Profile::Cirrus, 0.035, 4, 3.8, 0.50, 0x4442),
        FieldKey::Stratus => (1500.0, 1250.0, Profile::Blanket, 0.5722, 5, 1.6, 0.50, 0x6661),
        FieldKey::Blanket => (1792.0, 384.0, Profile::Blanket, 0.5722, 8, 1.0, 0.30, 0x6662),
        FieldKey::LowPatch => (1300.0, 700.0, Profile::Patch, 0.2442, 4, 2.0, 0.55, 0x7771),
        FieldKey::RainDeck => (1600.0, 760.0, Profile::Blanket, 0.5722, 6, 1.0, 0.30, 0x8881),
        FieldKey::SnowDeck => (1600.0, 700.0, Profile::Blanket, 0.5722, 6, 1.0, 0.30, 0x8882),
        FieldKey::FogTop => (1500.0, 620.0, Profile::Patch, 0.2442, 3, 5.0, 0.50, 0x9991),
        FieldKey::FogMid => (1500.0, 620.0, Profile::Patch, 0.2442, 4, 4.0, 0.50, 0x9992),
        FieldKey::FogLow => (1500.0, 620.0, Profile::Patch, 0.2442, 5, 3.2, 0.50, 0x9993),
        FieldKey::FogPatch => (512.0, 512.0, Profile::Patch, 0.2442, 4, 2.2, 0.50, 0x9994),
        FieldKey::ThunderFlick => (480.0, 480.0, Profile::Flat, 1.0, 6, 1.0, 0.30, 0xaaaa),
    };
    let w = ((wd * GEN).round() as usize).max(8);
    let h = ((hd * GEN).round() as usize).max(8);
    let mut rng = seed | 1;
    let n = fbm(&mut rng, w, h, cells, 6, 0.14, 0.35, aniso);
    let profv4 = match prof {
        Profile::Cumulus => [0.06f32, 0.35, 0.53, 0.06],
        Profile::Cirrus => [0.49, 0.31, 0.11, 0.09],
        Profile::Fringe => [0.11, 0.44, 0.32, 0.13],
        Profile::Blanket => [0.30, 0.30, 0.23, 0.17],
        Profile::Patch => [0.13, 0.44, 0.15, 0.28],
        Profile::Flat => [0.25, 0.25, 0.25, 0.25],
    };
    let mut profv = vec![0f32; h];
    for (y, pv) in profv.iter_mut().enumerate() {
        let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
        // np.interp(t, [0.125,0.375,0.625,0.875], profv4)
        let v = if t <= 0.125 {
            profv4[0]
        } else if t <= 0.375 {
            profv4[0] + (profv4[1] - profv4[0]) * (t - 0.125) / 0.25
        } else if t <= 0.625 {
            profv4[1] + (profv4[2] - profv4[1]) * (t - 0.375) / 0.25
        } else if t <= 0.875 {
            profv4[2] + (profv4[3] - profv4[2]) * (t - 0.625) / 0.25
        } else {
            profv4[3]
        };
        *pv = v;
    }
    let pmax = profv.iter().cloned().fold(0f32, f32::max).max(1e-6);
    for v in profv.iter_mut() {
        *v /= pmax;
    }
    let mut density = vec![0f32; w * h];
    for y in 0..h {
        let vv = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
        let ey = match prof {
            Profile::Blanket => 1.0 - vv.powf(2.6),
            Profile::Flat => (std::f32::consts::PI * vv).sin().max(0.0).powf(0.6) * ((1.0 - vv) / 0.30).clamp(0.0, 1.0),
            _ => (std::f32::consts::PI * vv).sin().max(0.0).powf(0.42),
        };
        for x in 0..w {
            let u = if w > 1 { x as f32 / (w - 1) as f32 } else { 0.0 };
            let ex = if prof == Profile::Blanket { 1.0 } else { (std::f32::consts::PI * u).sin().max(0.0).powf(0.45) };
            density[y * w + x] = n[y * w + x] * (0.35 + 0.65 * profv[y]) * ex * ey;
        }
    }
    let mut alpha = vec![0f32; w * h];
    let hi = 0.14 + soft + 0.34;
    for (i, d) in density.iter().enumerate() {
        alpha[i] = smoothstep(0.14, hi, *d).powf(1.12);
    }
    let br = (w as f32 / if matches!(prof, Profile::Blanket | Profile::Patch) { 70.0 } else { 110.0 }).max(1.0);
    gblur(&mut alpha, w, h, br);
    // normalizacao gama para a media alvo
    let target = mean_target.min(0.88);
    let (mut lo, mut high) = (0.15f32, 6.0f32);
    for _ in 0..26 {
        let g = (lo + high) * 0.5;
        let m = alpha.iter().map(|a| a.powf(g)).sum::<f32>() / alpha.len() as f32;
        if m > target {
            lo = g;
        } else {
            high = g;
        }
    }
    let g = (lo + high) * 0.5;
    for a in alpha.iter_mut() {
        *a = a.powf(g);
    }
    Field { w, h, alpha, height: density }
}

fn field_of(key: FieldKey) -> &'static Field {
    FIELDS[key as usize].get_or_init(|| build_field(key))
}

// ---------------------------------------------------------------- sprites coloridos (RGBA premult)

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Spr {
    FarDay = 0,
    FarNight,
    OneDay,
    OneNight,
    TwoDay,
    TwoNight,
    ThreeDay,
    ThreeNight,
    FringeDay,
    FringeNight,
    CirrusThinDay,
    CirrusThinNight,
    CirrusStreakDay,
    CirrusStreakNight,
    StratusDay,
    StratusNight,
    BlanketDay,
    BlanketNight,
    LowPatchDay,
    LowPatchNight,
    RainDeckDay,
    RainDeckNight,
    RainFarDay,
    RainFarNight,
    RainOneDay,
    RainOneNight,
    RainTwoDay,
    RainTwoNight,
    RainThreeDay,
    RainThreeNight,
    RainFringeDay,
    RainFringeNight,
    SnowDeckDay,
    SnowDeckNight,
    FogTopDay,
    FogMidDay,
    FogLowDay,
    FogTopNight,
    FogMidNight,
    FogLowNight,
    FogPatchDay,
    FogPatchNight,
    ThunderFlicker,
}
const NSPR: usize = 43;

struct LayerSpec {
    field: FieldKey,
    tone: [f32; 3],
    shade: f32,
    light: [f32; 2],
    rim: f32,
    opacity: f32,
}
const LIGHT_DEFAULT: [f32; 2] = [-0.35, -1.0];
const LIGHT_NIGHT: [f32; 2] = [0.25, -1.0];
const T_ONE: [f32; 3] = [0.655, 0.678, 0.690];
const T_TWO: [f32; 3] = [0.694, 0.714, 0.729];
const T_THREE: [f32; 3] = [0.706, 0.726, 0.741];
const T_FRINGE: [f32; 3] = [0.902, 0.926, 0.949];
const T_CIRRUS: [f32; 3] = [1.0, 1.0, 1.0];
const T_CB: [f32; 3] = [0.635, 0.667, 0.682];
const T_PATCH: [f32; 3] = [1.0, 1.0, 1.0];
// fator noturno (o pacote v5 usa ~0.43-0.48 com deslocamento para o azul)
const NIGHT: [f32; 3] = [0.42, 0.45, 0.50];

fn mul3(t: [f32; 3], k: f32) -> [f32; 3] {
    [t[0] * k, t[1] * k, t[2] * k]
}
fn muln(t: [f32; 3], k: [f32; 3]) -> [f32; 3] {
    [t[0] * k[0], t[1] * k[1], t[2] * k[2]]
}
fn clamp3(t: [f32; 3]) -> [f32; 3] {
    [t[0].min(1.0), t[1].min(1.0), t[2].min(1.0)]
}

impl Spr {
    fn spec(self) -> LayerSpec {
        let d = |field, tone: [f32; 3], shade, rim, opacity| LayerSpec { field, tone, shade, light: LIGHT_DEFAULT, rim, opacity };
        let cum_day = |field, tone, opacity| LayerSpec { field, tone, shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity };
        let cum_night = |field, tone| LayerSpec { field, tone, shade: 0.20, light: LIGHT_NIGHT, rim: 0.35, opacity: 1.0 };
        match self {
            Spr::FarDay => LayerSpec { field: FieldKey::CumFar, tone: clamp3(mul3(T_THREE, 1.12)), shade: 0.10, light: LIGHT_DEFAULT, rim: 0.15, opacity: 0.55 },
            Spr::FarNight => LayerSpec { field: FieldKey::CumFar, tone: clamp3(muln(mul3(T_THREE, 1.12), NIGHT)), shade: 0.10, light: LIGHT_NIGHT, rim: 0.15, opacity: 0.55 },
            Spr::OneDay => cum_day(FieldKey::CumOne, T_ONE, 1.0),
            Spr::OneNight => cum_night(FieldKey::CumOne, muln(T_ONE, NIGHT)),
            Spr::TwoDay => cum_day(FieldKey::CumTwo, T_TWO, 1.0),
            Spr::TwoNight => cum_night(FieldKey::CumTwo, muln(T_TWO, NIGHT)),
            Spr::ThreeDay => cum_day(FieldKey::CumThree, T_THREE, 1.0),
            Spr::ThreeNight => cum_night(FieldKey::CumThree, muln(T_THREE, NIGHT)),
            Spr::FringeDay => LayerSpec { field: FieldKey::Fringe, tone: T_FRINGE, shade: 0.16, light: LIGHT_DEFAULT, rim: 0.05, opacity: 0.34 },
            Spr::FringeNight => LayerSpec { field: FieldKey::Fringe, tone: muln(T_FRINGE, NIGHT), shade: 0.16, light: LIGHT_NIGHT, rim: 0.05, opacity: 0.34 },
            Spr::CirrusThinDay => d(FieldKey::CirrusThin, T_CIRRUS, 0.0, 0.0, 0.16),
            Spr::CirrusThinNight => d(FieldKey::CirrusThin, mul3(T_CIRRUS, 0.55), 0.0, 0.0, 0.16),
            Spr::CirrusStreakDay => d(FieldKey::CirrusStreak, T_CIRRUS, 0.0, 0.0, 0.38),
            Spr::CirrusStreakNight => d(FieldKey::CirrusStreak, mul3(T_CIRRUS, 0.62), 0.0, 0.0, 0.38),
            Spr::StratusDay => d(FieldKey::Stratus, T_CB, 0.14, 0.10, 0.62),
            Spr::StratusNight => d(FieldKey::Stratus, muln(T_CB, NIGHT), 0.14, 0.10, 0.62),
            Spr::BlanketDay => d(FieldKey::Blanket, T_CB, 0.16, 0.12, 1.0),
            Spr::BlanketNight => d(FieldKey::Blanket, muln(T_CB, NIGHT), 0.16, 0.12, 1.0),
            Spr::LowPatchDay => d(FieldKey::LowPatch, T_PATCH, 0.10, 0.0, 0.06),
            Spr::LowPatchNight => d(FieldKey::LowPatch, mul3(T_PATCH, 0.45), 0.10, 0.0, 0.06),
            Spr::RainDeckDay => LayerSpec { field: FieldKey::RainDeck, tone: mul3(T_CB, 0.82), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.08, opacity: 0.85 },
            Spr::RainDeckNight => LayerSpec { field: FieldKey::RainDeck, tone: muln(mul3(T_CB, 0.82), NIGHT), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.08, opacity: 0.85 },
            Spr::RainFarDay => LayerSpec { field: FieldKey::CumFar, tone: clamp3(mul3(T_THREE, 1.12 * 0.80)), shade: 0.10, light: LIGHT_DEFAULT, rim: 0.15, opacity: 0.55 },
            Spr::RainFarNight => LayerSpec { field: FieldKey::CumFar, tone: clamp3(muln(mul3(T_THREE, 1.12 * 0.80), NIGHT)), shade: 0.10, light: LIGHT_DEFAULT, rim: 0.15, opacity: 0.55 },
            Spr::RainOneDay => LayerSpec { field: FieldKey::CumOne, tone: mul3(T_ONE, 0.80), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainOneNight => LayerSpec { field: FieldKey::CumOne, tone: muln(mul3(T_ONE, 0.80), NIGHT), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainTwoDay => LayerSpec { field: FieldKey::CumTwo, tone: mul3(T_TWO, 0.80), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainTwoNight => LayerSpec { field: FieldKey::CumTwo, tone: muln(mul3(T_TWO, 0.80), NIGHT), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainThreeDay => LayerSpec { field: FieldKey::CumThree, tone: mul3(T_THREE, 0.80), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainThreeNight => LayerSpec { field: FieldKey::CumThree, tone: muln(mul3(T_THREE, 0.80), NIGHT), shade: 0.20, light: LIGHT_DEFAULT, rim: 0.35, opacity: 1.0 },
            Spr::RainFringeDay => LayerSpec { field: FieldKey::Fringe, tone: mul3(T_FRINGE, 0.80), shade: 0.16, light: LIGHT_DEFAULT, rim: 0.05, opacity: 0.34 },
            Spr::RainFringeNight => LayerSpec { field: FieldKey::Fringe, tone: muln(mul3(T_FRINGE, 0.80), NIGHT), shade: 0.16, light: LIGHT_DEFAULT, rim: 0.05, opacity: 0.34 },
            Spr::SnowDeckDay => LayerSpec { field: FieldKey::SnowDeck, tone: clamp3(mul3(T_CB, 1.12)), shade: 0.10, light: LIGHT_DEFAULT, rim: 0.10, opacity: 0.38 },
            Spr::SnowDeckNight => LayerSpec { field: FieldKey::SnowDeck, tone: muln(clamp3(mul3(T_CB, 1.12)), NIGHT), shade: 0.10, light: LIGHT_DEFAULT, rim: 0.10, opacity: 0.38 },
            Spr::FogTopDay => LayerSpec { field: FieldKey::FogTop, tone: mul3(T_PATCH, 0.90), shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.20 },
            Spr::FogMidDay => LayerSpec { field: FieldKey::FogMid, tone: mul3(T_PATCH, 0.90), shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.23 },
            Spr::FogLowDay => LayerSpec { field: FieldKey::FogLow, tone: mul3(T_PATCH, 0.90), shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.26 },
            Spr::FogTopNight => LayerSpec { field: FieldKey::FogTop, tone: [0.50, 0.56, 0.64], shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.20 },
            Spr::FogMidNight => LayerSpec { field: FieldKey::FogMid, tone: [0.50, 0.56, 0.64], shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.23 },
            Spr::FogLowNight => LayerSpec { field: FieldKey::FogLow, tone: [0.50, 0.56, 0.64], shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.26 },
            Spr::FogPatchDay => LayerSpec { field: FieldKey::FogPatch, tone: mul3(T_PATCH, 0.90), shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.17 },
            Spr::FogPatchNight => LayerSpec { field: FieldKey::FogPatch, tone: [0.50, 0.56, 0.64], shade: 0.06, light: LIGHT_DEFAULT, rim: 0.0, opacity: 0.17 },
            Spr::ThunderFlicker => LayerSpec { field: FieldKey::ThunderFlick, tone: [0.070, 0.075, 0.085], shade: 0.12, light: LIGHT_DEFAULT, rim: 0.35, opacity: 0.30 },
        }
    }
}

struct Rgba {
    w: usize,
    h: usize,
    px: Vec<u8>,
}
static RGBAS: [OnceLock<Rgba>; NSPR] = [const { OnceLock::new() }; NSPR];

fn bake_sprite(key: FieldKey, tone: [f32; 3], shade: f32, light: [f32; 2], rim: f32, opacity: f32) -> Rgba {
    let f = field_of(key);
    let (w, h) = (f.w, f.h);
    let n = w * h;
    let mut tone_r = vec![tone[0]; n];
    let mut tone_g = vec![tone[1]; n];
    let mut tone_b = vec![tone[2]; n];
    if shade > 0.0 {
        let mut ht = f.height.clone();
        gblur(&mut ht, w, h, 2.0 / 0.75 * GEN);
        let (gx, gy) = grad_of(&ht, w, h);
        let (mut lx, mut ly) = (light[0], light[1]);
        let ln = (lx * lx + ly * ly).sqrt().max(1e-6);
        lx /= ln;
        ly /= ln;
        let (ax, ay) = grad_of(&f.alpha, w, h);
        let (lit, shadow) = ([tone[0] * 1.06, tone[1] * 1.06, tone[2] * 1.06], [tone[0] * 0.62, tone[1] * 0.68, tone[2] * 0.82]);
        for y in 0..h {
            let rows = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
            for x in 0..w {
                let i = y * w + x;
                let diffuse = (0.5 - (gx[i] * lx + gy[i] * ly) * 9.0 * GRADK).clamp(0.0, 1.0);
                let thick = f.alpha[i].clamp(0.0, 1.0);
                let mixv = (diffuse * 0.75 + (1.0 - rows) * 0.25).clamp(0.0, 1.0);
                let ao = 1.0 - shade * thick * rows.powf(1.3);
                let mut r = (shadow[0] + (lit[0] - shadow[0]) * mixv) * ao;
                let mut g = (shadow[1] + (lit[1] - shadow[1]) * mixv) * ao;
                let mut b = (shadow[2] + (lit[2] - shadow[2]) * mixv) * ao;
                if rim > 0.0 {
                    let edge = (-(ax[i] * lx + ay[i] * ly) * 3.2 * GRADK).clamp(0.0, 1.0) * (1.0 - thick);
                    r += edge * rim * 0.55;
                    g += edge * rim * 0.58;
                    b += edge * rim * 0.62;
                }
                tone_r[i] = r.clamp(0.0, 1.0);
                tone_g[i] = g.clamp(0.0, 1.0);
                tone_b[i] = b.clamp(0.0, 1.0);
            }
        }
    }
    let mut px = vec![0u8; n * 4];
    for i in 0..n {
        let a = (f.alpha[i] * opacity).clamp(0.0, 1.0);
        if a <= 0.002 {
            continue;
        }
        let j = i * 4;
        px[j] = (tone_b[i] * a * 255.0 + 0.5) as u8;
        px[j + 1] = (tone_g[i] * a * 255.0 + 0.5) as u8;
        px[j + 2] = (tone_r[i] * a * 255.0 + 0.5) as u8;
        px[j + 3] = (a * 255.0 + 0.5) as u8;
    }
    Rgba { w, h, px }
}

fn rgba_of(spr: Spr) -> &'static Rgba {
    RGBAS[spr as usize].get_or_init(|| {
        let sp = spr.spec();
        bake_sprite(sp.field, sp.tone, sp.shade, sp.light, sp.rim, sp.opacity)
    })
}

fn field_dims(key: FieldKey) -> (f32, f32) {
    match key {
        FieldKey::CumOne | FieldKey::CumTwo => (768.0, 384.0),
        FieldKey::CumThree => (1024.0, 512.0),
        FieldKey::CumFar => (1250.0, 430.0),
        FieldKey::Fringe => (256.0, 256.0),
        FieldKey::CirrusThin => (980.0, 260.0),
        FieldKey::CirrusStreak => (860.0, 300.0),
        FieldKey::Stratus => (1500.0, 1250.0),
        FieldKey::Blanket => (1792.0, 384.0),
        FieldKey::LowPatch => (1300.0, 700.0),
        FieldKey::RainDeck => (1600.0, 760.0),
        FieldKey::SnowDeck => (1600.0, 700.0),
        FieldKey::FogTop | FieldKey::FogMid | FieldKey::FogLow => (1500.0, 620.0),
        FieldKey::FogPatch => (512.0, 512.0),
        FieldKey::ThunderFlick => (480.0, 480.0),
    }
}

// ---------------------------------------------------------------- recursos especiais (lua, nuvem de tempestade)

static MOON_BUF: OnceLock<Rgba> = OnceLock::new();
static THUNDER_BUF: OnceLock<Rgba> = OnceLock::new();

fn moon_buf() -> &'static Rgba {
    MOON_BUF.get_or_init(|| {
        // bitmap 180x180 no espaco de desenho (escala 1:1): disco com 45.45 de raio
        let w = 180usize;
        let h = 180usize;
        let disk_r = 180.0 * 0.505 * 0.5;
        let phase = 0.68f32;
        let mut rng: u64 = 0x51a7_c0de_1234_5678;
        let maria = fbm(&mut rng, w, h, 7, 4, 0.05, 0.15, 1.0);
        let craters = fbm(&mut rng, w, h, 26, 3, 0.0, 0.55, 1.0);
        let mut px = vec![0u8; w * h * 4];
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        for y in 0..h {
            for x in 0..w {
                let xl = x as f32 - cx;
                let yl = y as f32 - cy;
                let r = (xl * xl + yl * yl).sqrt();
                let edge = smoothstep(disk_r, disk_r - 1.2, r);
                if edge <= 0.001 {
                    continue;
                }
                let albedo = 0.94 - smoothstep(0.52, 0.78, maria[y * w + x]) * 0.20 - smoothstep(0.62, 0.9, craters[y * w + x]) * 0.10;
                let limb = 1.0 - 0.22 * (r / disk_r.max(1.0)).powf(2.5);
                let term = -(2.0 * phase - 1.0) * (disk_r * disk_r - yl * yl).max(0.0).sqrt();
                let lit = smoothstep(-disk_r * 0.045, disk_r * 0.045, xl - term);
                let term_shade = 0.88 + 0.12 * smoothstep(0.0, disk_r * 0.55, (xl - term).abs());
                let k = albedo * limb * term_shade;
                let lit_c = [0.94 * k, 0.95 * k, 0.93 * k];
                let dark = [0.09, 0.10, 0.13];
                // final = img*(1-A) + RGB; A = edge*(1-0.45*(1-lit)); RGB = edge*((1-lit)*D*0.55 + lit*lit_c)
                let a = edge * (1.0 - 0.45 * (1.0 - lit));
                let rgb = [
                    edge * ((1.0 - lit) * dark[0] * 0.55 + lit * lit_c[0]),
                    edge * ((1.0 - lit) * dark[1] * 0.55 + lit * lit_c[1]),
                    edge * ((1.0 - lit) * dark[2] * 0.55 + lit * lit_c[2]),
                ];
                let j = (y * w + x) * 4;
                px[j] = (rgb[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                px[j + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                px[j + 2] = (rgb[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                px[j + 3] = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        Rgba { w, h, px }
    })
}

fn thunder_buf() -> &'static Rgba {
    THUNDER_BUF.get_or_init(|| {
        // campo da nuvem escura em quadro inteiro (640x1136) em GEN
        let w = ((DW * GEN).round() as usize).max(8);
        let h = ((DH * GEN).round() as usize).max(8);
        let mut rng: u64 = 0x7777_3333_1111_5555;
        let field = fbm(&mut rng, w, h, 6, 6, 0.10, 0.45, 1.0);
        let e1 = value_noise(&mut rng, w, 4, 7, Some(1));
        let e2 = value_noise(&mut rng, w, 4, 23, Some(1));
        let mut alpha = vec![0f32; w * h];
        for x in 0..w {
            let edge_y = 0.40 + e1[x] * 0.16 + e2[x] * 0.07;
            for y in 0..h {
                let vv = y as f32 / (h - 1).max(1) as f32;
                let i = y * w + x;
                let a = smoothstep(0.06, -0.05, vv - edge_y + (field[i] - 0.5) * 0.16);
                alpha[i] = (a * (0.82 + 0.35 * field[i])).clamp(0.0, 1.0);
            }
        }
        gblur(&mut alpha, w, h, 2.2 / 0.75 * GEN);
        let mut hf = field.clone();
        gblur(&mut hf, w, h, 2.0 / 0.75 * GEN);
        let (gx, gy) = grad_of(&hf, w, h);
        let base = [0.051f32, 0.051, 0.063];
        let lit = [base[0] * 2.6 + 0.02, base[1] * 2.6 + 0.025, base[2] * 2.6 + 0.04];
        let mut px = vec![0u8; w * h * 4];
        for y in 0..h {
            let vv = y as f32 / (h - 1).max(1) as f32;
            for x in 0..w {
                let i = y * w + x;
                let a = alpha[i];
                if a <= 0.002 {
                    continue;
                }
                let diffuse = (0.5 - gy[i] * 5.0 * GRADK).clamp(0.0, 1.0);
                // nota: gx nao e usado no calculo original (so gy)
                let _ = gx[i];
                let m = diffuse * 0.55 * (1.0 - vv);
                let r = (base[0] + (lit[0] - base[0]) * m).clamp(0.0, 1.0);
                let g = (base[1] + (lit[1] - base[1]) * m).clamp(0.0, 1.0);
                let b = (base[2] + (lit[2] - base[2]) * m).clamp(0.0, 1.0);
                let j = i * 4;
                px[j] = (b * a * 255.0 + 0.5) as u8;
                px[j + 1] = (g * a * 255.0 + 0.5) as u8;
                px[j + 2] = (r * a * 255.0 + 0.5) as u8;
                px[j + 3] = (a * 255.0 + 0.5) as u8;
            }
        }
        Rgba { w, h, px }
    })
}

// ---------------------------------------------------------------- estado por janela

const KEY_THUNDER: u16 = 200;

#[derive(Default)]
pub struct SkyPhotos {
    source: Option<ID2D1RenderTarget>,
    bitmaps: HashMap<u16, Option<ID2D1Bitmap>>,
    last: Option<(Sky, bool)>,
    prev: Option<(Sky, bool)>,
    t_change: f32,
}

#[derive(Clone, Copy)]
struct Canvas {
    area: RectF,
    s: f32,
    x0: f32,
}
impl Canvas {
    #[inline]
    fn x(&self, xd: f32) -> f32 {
        self.x0 + xd * self.s
    }
    #[inline]
    fn y(&self, yd: f32) -> f32 {
        self.area.top + (DH - yd) * self.s
    }
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

impl SkyPhotos {
    fn make_bitmap(target: &ID2D1RenderTarget, b: &Rgba) -> Option<ID2D1Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        unsafe {
            target
                .CreateBitmap(D2D_SIZE_U { width: b.w as u32, height: b.h as u32 }, Some(b.px.as_ptr() as *const _), (b.w * 4) as u32, &props)
                .ok()
        }
    }

    fn bitmap_key(&mut self, target: &ID2D1RenderTarget, key: u16, make: impl FnOnce() -> &'static Rgba) -> Option<ID2D1Bitmap> {
        if self.source.as_ref() != Some(target) {
            self.bitmaps.clear();
            self.source = Some(target.clone());
        }
        if !self.bitmaps.contains_key(&key) {
            let b = Self::make_bitmap(target, make());
            self.bitmaps.insert(key, b);
        }
        self.bitmaps.get(&key).and_then(|o| o.clone())
    }

    fn draw_rgba(
        &mut self,
        target: &ID2D1RenderTarget,
        cv: &Canvas,
        key: u16,
        make: impl FnOnce() -> &'static Rgba,
        cx_d: f32,
        top_y_d: f32,
        w_d: f32,
        h_d: f32,
        opacity: f32,
    ) {
        if let Some(bmp) = self.bitmap_key(target, key, make) {
            let l = cv.x(cx_d) - w_d * cv.s * 0.5;
            let t = cv.y(top_y_d);
            let dst = crate::rf(l, t, l + w_d * cv.s, t + h_d * cv.s);
            if dst.right <= cv.area.left || dst.left >= cv.area.right || dst.bottom <= cv.area.top || dst.top >= cv.area.bottom {
                return;
            }
            unsafe {
                let _ = target.DrawBitmap(&bmp, Some(&dst), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    fn spr(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, spr: Spr, cx_d: f32, top_y_d: f32) {
        let (w_d, h_d) = field_dims(spr.spec().field);
        self.draw_rgba(target, cv, spr as u16, || rgba_of(spr), cx_d, top_y_d, w_d, h_d, 1.0);
    }

    fn spr_sized(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, spr: Spr, cx_d: f32, top_y_d: f32, w_d: f32, h_d: f32, opacity: f32) {
        self.draw_rgba(target, cv, spr as u16, || rgba_of(spr), cx_d, top_y_d, w_d, h_d, opacity);
    }

    pub fn draw(&mut self, target: &ID2D1RenderTarget, area: RectF, sky: Sky, day: bool, seconds: f32, _wind: f32) {
        if area.right <= area.left || area.bottom <= area.top {
            return;
        }
        let secs = if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
        match self.last {
            None => self.last = Some((sky, day)),
            Some(old) if old != (sky, day) => {
                if secs > 0.0 {
                    self.prev = Some(old);
                    self.t_change = secs;
                } else {
                    self.prev = None;
                }
                self.last = Some((sky, day));
            }
            _ => {}
        }
        let mut k = 1.0f32;
        if self.prev.is_some() {
            if secs <= self.t_change {
                self.prev = None;
            } else {
                let u = ((secs - self.t_change) / 1.0).clamp(0.0, 1.0);
                if u >= 1.0 {
                    self.prev = None;
                } else {
                    k = ease_in_out(u);
                }
            }
        }
        let w = area.right - area.left;
        let h = area.bottom - area.top;
        let s = if h < 240.0 || w < 420.0 { (w / DW).max(0.02) } else { 1.0 };
        let x0 = if w <= DW * s { area.left } else { area.left + (w - DW * s) * 0.5 };
        let cv = Canvas { area, s, x0 };
        unsafe {
            let _ = target.PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        if k < 1.0 {
            if let Some((ps, pd)) = self.prev {
                self.scene(target, &cv, ps, pd, secs);
                unsafe {
                    let lp = D2D1_LAYER_PARAMETERS {
                        contentBounds: area,
                        geometricMask: std::mem::ManuallyDrop::new(None),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_ALIASED,
                        maskTransform: crate::mat::ident(),
                        opacity: k,
                        opacityBrush: std::mem::ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS_NONE,
                    };
                    let _ = target.PushLayer(&lp, None);
                    self.scene(target, &cv, sky, day, secs);
                    let _ = target.PopLayer();
                }
            } else {
                self.scene(target, &cv, sky, day, secs);
            }
        } else {
            self.scene(target, &cv, sky, day, secs);
        }
        unsafe {
            let _ = target.PopAxisAlignedClip();
        }
    }

    fn scene(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, sky: Sky, day: bool, secs: f32) {
        if matches!(sky, Sky::Storm | Sky::Hail) {
            self.thunderstorm(target, cv, secs);
            if sky == Sky::Hail {
                snow(target, cv, secs, 0.22);
            }
            return;
        }
        let g = sky.grad(day);
        draw_gradient(target, cv, &g);
        match sky {
            Sky::Clear => {
                if day {
                    sun(target, cv);
                    self.spr(target, cv, Spr::CirrusThinDay, 380.0, 1080.0);
                } else {
                    stars(target, cv, secs, &STARS_CLEAR, 8.0);
                    meteor(target, cv, secs);
                    moon(target, cv);
                }
            }
            Sky::Clouds(1) => {
                if day {
                    sun(target, cv);
                    self.spr(target, cv, Spr::CirrusThinDay, 380.0, 1080.0);
                } else {
                    stars(target, cv, secs, &STARS_PARTLY, 1.5);
                    moon(target, cv);
                    self.spr(target, cv, Spr::CirrusThinNight, 380.0, 1080.0);
                }
            }
            Sky::Clouds(2) => {
                if day {
                    sun(target, cv);
                    self.spr(target, cv, Spr::CirrusStreakDay, 250.0, 1210.0);
                    self.spr(target, cv, Spr::CirrusStreakDay, 480.0, 1160.0);
                    self.cumulus_stack(target, cv, StackSet::day(), [1100.0, 1200.0, 1280.0]);
                } else {
                    stars(target, cv, secs, &STARS_PARTLY, 1.5);
                    self.spr(target, cv, Spr::CirrusStreakNight, 250.0, 1210.0);
                    self.spr(target, cv, Spr::CirrusStreakNight, 480.0, 1160.0);
                    self.cumulus_stack(target, cv, StackSet::night(), [1100.0, 1200.0, 1280.0]);
                }
            }
            Sky::Clouds(_) => {
                if day {
                    self.spr(target, cv, Spr::StratusDay, 320.0, 1250.0);
                    self.spr(target, cv, Spr::BlanketDay, 320.0, 1140.0);
                    self.cumulus_stack(target, cv, StackSet::day(), [1200.0, 1200.0, 1400.0]);
                    self.spr(target, cv, Spr::LowPatchDay, 300.0, 760.0);
                } else {
                    self.spr(target, cv, Spr::StratusNight, 320.0, 1250.0);
                    self.spr(target, cv, Spr::BlanketNight, 320.0, 1140.0);
                    self.cumulus_stack(target, cv, StackSet::night(), [1200.0, 1200.0, 1400.0]);
                    self.spr(target, cv, Spr::LowPatchNight, 300.0, 760.0);
                }
            }
            Sky::Fog => fog(self, target, cv, day, secs),
            Sky::Drizzle => {
                self.rain_deck(target, cv, day, 0.62);
                rain(target, cv, secs, 0.40);
            }
            Sky::Rain(1) => {
                self.rain_deck(target, cv, day, 0.72);
                rain(target, cv, secs, 0.62);
            }
            Sky::Rain(2) => {
                self.rain_deck(target, cv, day, 1.0);
                rain(target, cv, secs, 1.0);
            }
            Sky::Rain(_) => {
                self.rain_deck(target, cv, day, 1.0);
                rain(target, cv, secs, 1.35);
            }
            Sky::FreezingDrizzle => {
                self.rain_deck(target, cv, day, 0.6);
                rain(target, cv, secs, 0.32);
                snow(target, cv, secs, 0.18);
            }
            Sky::FreezingRain => {
                self.rain_deck(target, cv, day, 0.85);
                rain(target, cv, secs, 0.72);
                snow(target, cv, secs, 0.22);
            }
            Sky::Sleet => {
                self.rain_deck(target, cv, day, 0.8);
                rain(target, cv, secs, 0.5);
                snow(target, cv, secs, 0.4);
            }
            Sky::Snow(1) => {
                self.spr(target, cv, if day { Spr::SnowDeckDay } else { Spr::SnowDeckNight }, 320.0, 1240.0);
                snow(target, cv, secs, 0.55);
            }
            Sky::Snow(_) => {
                self.spr(target, cv, if day { Spr::SnowDeckDay } else { Spr::SnowDeckNight }, 320.0, 1240.0);
                snow(target, cv, secs, 1.0);
            }
            Sky::Storm | Sky::Hail | Sky::Unknown => {}
        }
    }

    fn rain_deck(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, day: bool, intensity: f32) {
        // cloud deck (opacidade ja embutida no sprite; a intensidade ajusta o desenho)
        let deck = if day { Spr::RainDeckDay } else { Spr::RainDeckNight };
        self.spr_sized(target, cv, deck, 320.0, 1240.0, 1600.0, 760.0, (0.55 + 0.45 * intensity).min(1.0));
        let st = if day { StackSet::rain_day() } else { StackSet::rain_night() };
        self.cumulus_stack(target, cv, st, [1220.0, 1260.0, 1380.0]);
    }

    fn cumulus_stack(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, st: StackSet, tops: [f32; 3]) {
        // camada distante primeiro (mais clara e plana)
        self.spr(target, cv, st.far, 300.0, tops[2] + 60.0);
        let specs: [(Spr, f32, f32, f32, f32); 3] =
            [(st.one, 768.0, 384.0, 210.0, tops[0]), (st.two, 768.0, 384.0, 470.0, tops[1]), (st.three, 1024.0, 512.0, 320.0, tops[2])];
        let mults = [0.86f32, 0.72, 0.94];
        for (li, (sp, w_d, h_d, cx, top)) in specs.into_iter().enumerate() {
            self.spr(target, cv, sp, cx, top);
            let fs = [1.0f32, 0.75, 1.5][li];
            for (j, dxf) in [-0.28f32, 0.05, 0.32].iter().enumerate() {
                let sc = fs * mults[(li + j) % 3];
                let fw = 256.0 * sc;
                self.spr_sized(target, cv, st.fringe, cx + w_d * dxf, top - h_d * 0.55, fw, fw, 1.0);
            }
        }
    }

    fn thunderstorm(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32) {
        fill_rect(target, cv.area, col(0.3332, 0.4052, 0.4575, 1.0));
        unsafe {
            let t1 = col(0.357, 0.376, 0.392, 0.0);
            let t2 = col(0.357, 0.376, 0.392, 0.142);
            let t3 = col(0.357, 0.376, 0.392, 0.376);
            let t4 = col(0.357, 0.376, 0.392, 0.62);
            let stops = [(0.0, t1), (0.35, t2), (0.7, t3), (1.0, t4)];
            if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.y(664.0)), pt(cv.area.left, cv.y(0.0))) {
                target.FillRectangle(&cv.area, &br);
            }
        }
        // nuvem escura de quadro inteiro
        self.draw_rgba(target, cv, KEY_THUNDER, thunder_buf, 320.0, DH, DW, DH, 1.0);
        // ciclo de raio: 6 s, com pulsos de intensidade
        let phase = (secs + 0.10).rem_euclid(6.0);
        let gauss = |x: f32, c: f32, s: f32| -> f32 { (-((x - c) / s).powi(2)).exp() };
        let inten = (gauss(phase, 0.10, 0.045) + 0.7 * gauss(phase, 0.28, 0.05) + 0.35 * gauss(phase, 0.42, 0.04)).clamp(0.0, 1.2);
        for i in 0..6 {
            let op = (1.0 + 0.8 * inten * if i % 2 == 0 { 1.0 } else { 0.35 }).min(1.8);
            self.spr_sized(target, cv, Spr::ThunderFlicker, 90.0 + i as f32 * 95.0, 1140.0, 480.0, 480.0, op);
        }
        if inten > 0.02 {
            let cyc = ((secs + 0.10) / 6.0).floor() as u32;
            lightning(target, cv, cyc, inten);
        }
        // clarao na tela (mais forte no topo) + flash permanente de 0.045
        unsafe {
            let a0 = 0.045 + 0.09 * inten;
            let stops = [(0.0, col(0.90, 0.94, 1.0, a0)), (0.35, col(0.90, 0.94, 1.0, 0.02 + 0.02 * inten)), (1.0, col(0.90, 0.94, 1.0, 0.0))];
            if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.area.top), pt(cv.area.left, cv.area.bottom)) {
                target.FillRectangle(&cv.area, &br);
            }
        }
        rain(target, cv, secs, 0.55);
    }
}

struct StackSet {
    far: Spr,
    one: Spr,
    two: Spr,
    three: Spr,
    fringe: Spr,
}
impl StackSet {
    fn day() -> Self {
        Self { far: Spr::FarDay, one: Spr::OneDay, two: Spr::TwoDay, three: Spr::ThreeDay, fringe: Spr::FringeDay }
    }
    fn night() -> Self {
        Self { far: Spr::FarNight, one: Spr::OneNight, two: Spr::TwoNight, three: Spr::ThreeNight, fringe: Spr::FringeNight }
    }
    fn rain_day() -> Self {
        Self { far: Spr::RainFarDay, one: Spr::RainOneDay, two: Spr::RainTwoDay, three: Spr::RainThreeDay, fringe: Spr::RainFringeDay }
    }
    fn rain_night() -> Self {
        Self { far: Spr::RainFarNight, one: Spr::RainOneNight, two: Spr::RainTwoNight, three: Spr::RainThreeNight, fringe: Spr::RainFringeNight }
    }
}

// ---------------------------------------------------------------- primitivas de desenho

fn lin_brush(target: &ID2D1RenderTarget, stops: &[(f32, Cor)], a: Ponto, b: Ponto) -> Option<ID2D1LinearGradientBrush> {
    unsafe {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        // interpolacao direta nos valores sRGB (o pacote de porte interpola os numeros linearmente)
        let gs = target.CreateGradientStopCollection(&st, D2D1_GAMMA_1_0, D2D1_EXTEND_MODE_CLAMP).ok()?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: a, endPoint: b };
        target.CreateLinearGradientBrush(&props, None, &gs).ok()
    }
}

fn rad_brush(target: &ID2D1RenderTarget, stops: &[(f32, Cor)], center: Ponto, radius: f32) -> Option<ID2D1RadialGradientBrush> {
    unsafe {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
        let gs = target.CreateGradientStopCollection(&st, D2D1_GAMMA_1_0, D2D1_EXTEND_MODE_CLAMP).ok()?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center, gradientOriginOffset: pt(0.0, 0.0), radiusX: radius, radiusY: radius };
        target.CreateRadialGradientBrush(&props, None, &gs).ok()
    }
}

fn solid(target: &ID2D1RenderTarget, c: Cor) -> Option<ID2D1SolidColorBrush> {
    unsafe { target.CreateSolidColorBrush(&c, None).ok() }
}

fn fill_rect(target: &ID2D1RenderTarget, r: RectF, c: Cor) {
    if let Some(br) = solid(target, c) {
        unsafe {
            let _ = target.FillRectangle(&r, &br);
        }
    }
}

fn fill_poly(target: &ID2D1RenderTarget, br: &ID2D1Brush, pts: &[Ponto]) {
    if pts.len() < 3 {
        return;
    }
    unsafe {
        let Ok(f) = target.GetFactory() else { return };
        let Ok(g) = f.CreatePathGeometry() else { return };
        if let Ok(sk) = g.Open() {
            sk.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
            for p in &pts[1..] {
                sk.AddLine(*p);
            }
            sk.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sk.Close();
            let _ = target.FillGeometry(&g, br, None);
        }
    }
}

fn draw_gradient(target: &ID2D1RenderTarget, cv: &Canvas, g: &data::Grad) {
    let top = col(g.top[0], g.top[1], g.top[2], 1.0);
    let mid = col(g.middle[0], g.middle[1], g.middle[2], 1.0);
    let bot = col(g.bottom[0], g.bottom[1], g.bottom[2], 1.0);
    let stops = [(0.0, top), (g.middle_pos.clamp(0.01, 0.99), mid), (1.0, bot)];
    if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.y(DH)), pt(cv.area.left, cv.y(0.0))) {
        unsafe {
            let _ = target.FillRectangle(&cv.area, &br);
        }
    } else {
        fill_rect(target, cv.area, top);
    }
}

// ---------------------------------------------------------------- sol, lua, estrelas, meteoro

fn sun(target: &ID2D1RenderTarget, cv: &Canvas) {
    unsafe {
        let c = pt(cv.x(0.0), cv.y(DH));
        // brilho: exp(-r/95)*0.58 + exp(-r/32)*0.88 + ray_glow
        let rad = 430.0 * cv.s;
        let a = |r: f32| -> f32 { (((-r / 95.0).exp() * 0.58 + (-r / 32.0).exp() * 0.88) * 0.98).min(1.0) };
        let pos = |r: f32| r / 430.0;
        let stops = [
            (0.0, col(1.0, 0.98, 0.90, a(0.0))),
            (pos(30.0), col(1.0, 0.98, 0.90, a(30.0))),
            (pos(60.0), col(1.0, 0.98, 0.90, a(60.0))),
            (pos(95.0), col(1.0, 0.98, 0.90, a(95.0))),
            (pos(140.0), col(1.0, 0.98, 0.90, a(140.0))),
            (pos(200.0), col(1.0, 0.98, 0.90, a(200.0))),
            (pos(290.0), col(1.0, 0.98, 0.90, a(290.0))),
            (1.0, col(1.0, 0.98, 0.90, 0.0)),
        ];
        if let Some(br) = rad_brush(target, &stops, c, rad) {
            let _ = target.FillEllipse(&ell(c, rad, rad), &br);
        }
        // raios: cunhas estreitas com brilho que desvanece com a distancia (ruido angular deterministico)
        {
            let mut seed: u64 = 0x5a17_9001 | 1;
            for _k in 0..14 {
                let u = rng_next(&mut seed);
                let ang0 = (5.0 + u * 80.0).to_radians();
                let len = (320.0 + rng_next(&mut seed) * 260.0) * cv.s;
                let wd = 0.012 + rng_next(&mut seed) * 0.022;
                let l = len.min(560.0 * cv.s);
                let p1 = pt(c.x + l * (ang0 - wd).cos(), c.y + l * (ang0 - wd).sin());
                let p2 = pt(c.x + l * (ang0 + wd).cos(), c.y + l * (ang0 + wd).sin());
                let stops = [
                    (0.0, col(1.0, 0.98, 0.92, 0.0)),
                    (0.12, col(1.0, 0.98, 0.92, 0.045)),
                    (0.5, col(1.0, 0.98, 0.92, 0.022)),
                    (1.0, col(1.0, 0.98, 0.92, 0.0)),
                ];
                let mid = pt(c.x + l * 0.5 * ang0.cos(), c.y + l * 0.5 * ang0.sin());
                if let Some(br) = lin_brush(target, &stops, c, mid) {
                    fill_poly(target, &br, &[c, p1, p2]);
                }
            }
        }
        // fantasmas de flare: heptagonos sem contorno, bem suaves (dois aneis para simular blur)
        let sizes = [120.0f32, 72.0, 150.0, 58.0, 92.0];
        for alpha_layer in [(1.28f32, 0.012f32), (1.0f32, 0.022f32)] {
            let fill = solid(target, col(1.0, 1.0, 1.0, alpha_layer.1));
            for (i, sd) in sizes.iter().enumerate() {
                let k = (i + 1) as f32;
                let cx = cv.x(120.0 + 78.0 * k);
                let cy = cv.y(1016.0 - 62.0 * k);
                let r = sd * 0.5 * cv.s * alpha_layer.0;
                let mut pts = Vec::with_capacity(7);
                for j in 0..7 {
                    let ang = 2.0 * std::f32::consts::PI * j as f32 / 7.0 + 0.4;
                    pts.push(pt(cx + r * ang.cos(), cy + r * ang.sin()));
                }
                if let Some(b) = &fill {
                    fill_poly(target, b, &pts);
                }
            }
        }
    }
}

fn moon(target: &ID2D1RenderTarget, cv: &Canvas) {
    unsafe {
        let cx_d = 500.0f32;
        let cy_d = 985.0f32;
        let sprite_d = 180.0f32;
        let phase = 0.68f32;
        let glow_r = sprite_d * 0.73 / 2.0;
        let cx = cv.x(cx_d);
        let cy = cv.y(cy_d);
        let c = pt(cx, cy);
        let max_r = glow_r * 2.2;
        let ga = |r: f32| -> f32 {
            ((-(r / (glow_r * 0.42)).powi(2)).exp() * 0.20 + (-(r / (glow_r * 1.15)).powi(2)).exp() * 0.05) * phase
        };
        let stops = [
            (0.0, col(0.82, 0.88, 1.0, ga(0.0))),
            (0.2, col(0.82, 0.88, 1.0, ga(max_r * 0.2))),
            (0.4, col(0.82, 0.88, 1.0, ga(max_r * 0.4))),
            (0.6, col(0.82, 0.88, 1.0, ga(max_r * 0.6))),
            (0.8, col(0.82, 0.88, 1.0, ga(max_r * 0.8))),
            (1.0, col(0.82, 0.88, 1.0, 0.0)),
        ];
        if let Some(br) = rad_brush(target, &stops, c, max_r * cv.s) {
            let _ = target.FillEllipse(&ell(c, max_r * cv.s, max_r * cv.s), &br);
        }
        // disco (bitmap 180x180 com mares, craters e terminador suave)
        let b = moon_buf();
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        if let Ok(bmp) = target.CreateBitmap(D2D_SIZE_U { width: b.w as u32, height: b.h as u32 }, Some(b.px.as_ptr() as *const _), (b.w * 4) as u32, &props) {
            let l = ox_center(cv, cx_d, sprite_d);
            let t = cv.y(cy_d + sprite_d * 0.5);
            let dst = crate::rf(l, t, l + sprite_d * cv.s, t + sprite_d * cv.s);
            let _ = target.DrawBitmap(&bmp, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
    }
}

#[inline]
fn ox_center(cv: &Canvas, cx_d: f32, w_d: f32) -> f32 {
    cv.x(cx_d) - w_d * cv.s * 0.5
}

struct StarCell {
    birth: f32,
    rgb: [f32; 3],
    op: f32,
    scale0: f32,
}
const STARS_CLEAR: [StarCell; 4] = [
    StarCell { birth: 1.6, rgb: [1.0, 0.9935, 0.9737], op: 0.6439, scale0: 0.6 },
    StarCell { birth: 0.8, rgb: [0.8005, 0.901, 1.0], op: 0.61, scale0: 0.6 },
    StarCell { birth: 0.4, rgb: [0.8784, 0.9412, 1.0], op: 0.7565, scale0: 0.6 },
    StarCell { birth: 0.2, rgb: [0.8784, 0.9412, 1.0], op: 0.7565, scale0: 1.2 },
];
const STARS_PARTLY: [StarCell; 2] = [
    StarCell { birth: 0.8, rgb: [0.8005, 0.901, 1.0], op: 0.61, scale0: 0.6 },
    StarCell { birth: 0.4, rgb: [0.8784, 0.9412, 1.0], op: 0.7565, scale0: 0.6 },
];

fn stars(target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, cells: &[StarCell], drift: f32) {
    unsafe {
        for (ci, cell) in cells.iter().enumerate() {
            let Some(br) = solid(target, col(cell.rgb[0], cell.rgb[1], cell.rgb[2], 1.0)) else { continue };
            let n = (cell.birth * 6.0 * 64.0) as usize;
            let salt = 1000 + ci as u32 * 97;
            let frame = (secs * 6.0).floor() as u32;
            for i in 0..n {
                let id = salt + i as u32;
                let by = h2(id, 29) * DH;
                let dist = DH - by;
                let a_fall = (1.0 - dist / 750.0).max(0.0);
                if a_fall <= 0.01 {
                    continue;
                }
                let bx = h2(id, 17) * DW;
                let x = (bx + secs * drift).rem_euclid(DW);
                let mag = h2(id, 47).powf(2.6);
                let tw = 0.80 + 0.20 * h2(id ^ frame.wrapping_mul(0x9e37_79b9), 53);
                let a = (cell.op * a_fall * (0.22 + 0.95 * mag) * tw).clamp(0.0, 1.0);
                if a < 0.015 {
                    continue;
                }
                let px = cv.x(x);
                let py = cv.y(by);
                if mag > 0.93 {
                    // halo suave + cruz de difracao
                    let r = ((2.2 * cell.scale0 + 1.2) * cv.s).max(1.0);
                    let _ = br.SetOpacity((a * 0.55).min(1.0));
                    let _ = target.FillEllipse(&ell(pt(px, py), r, r), &br);
                    let arm = r * 3.2;
                    let _ = br.SetOpacity((a * 0.38).min(1.0));
                    let _ = target.DrawLine(pt(px - arm, py), pt(px + arm, py), &br, (1.0 * cv.s).max(0.8), None);
                    let _ = target.DrawLine(pt(px, py - arm), pt(px, py + arm), &br, (1.0 * cv.s).max(0.8), None);
                }
                let _ = br.SetOpacity((a * 1.05).min(1.0));
                let rr = (0.62 * cell.scale0).max(0.5) * cv.s;
                let _ = target.FillEllipse(&ell(pt(px, py), rr, rr), &br);
            }
        }
    }
}

fn meteor(target: &ID2D1RenderTarget, cv: &Canvas, secs: f32) {
    // ciclo de 9 s; durante 0.6 s um meteoro cruza 20 graus a direita de baixo para cima
    let t = secs.rem_euclid(9.0);
    let dur = 0.6f32;
    let start = 3.2f32;
    if t < start || t > start + dur {
        return;
    }
    let u = (t - start) / dur;
    let (dx, dy) = (20.0f32.to_radians().sin(), 20.0f32.to_radians().cos());
    // cabeca no ponto medido (215, 1010) com deslocamento ao longo da direcao
    let (bx, by) = (215.0f32, 1010.0f32);
    let hx = bx + dx * 90.0 * u;
    let hy = by - dy * 90.0 * u;
    let trail = 300.0f32;
    if let Some(br) = solid(target, col(240.0 / 255.0, 244.0 / 255.0, 1.0, 1.0)) {
        unsafe {
            let seg = 40;
            for i in 0..seg {
                let t0 = i as f32 / seg as f32;
                let t1 = (i + 1) as f32 / seg as f32;
                let a = 0.75 * (1.0 - t0).powf(1.9) * (1.0 - u * 0.45);
                let _ = br.SetOpacity(a.clamp(0.0, 1.0));
                let p0 = pt(cv.x(hx - dx * trail * t0), cv.y(hy + dy * trail * t0));
                let p1 = pt(cv.x(hx - dx * trail * t1), cv.y(hy + dy * trail * t1));
                let _ = target.DrawLine(p0, p1, &br, ((3.2 * (1.0 - t0) + 0.6).max(0.8)) * cv.s, None);
            }
        }
    }
    if let Some(br) = solid(target, col(1.0, 1.0, 1.0, 0.9 * (1.0 - u * 0.4))) {
        unsafe {
            let _ = target.FillEllipse(&ell(pt(cv.x(hx), cv.y(hy)), 2.6 * cv.s, 2.6 * cv.s), &br);
        }
    }
}

// ---------------------------------------------------------------- neblina, chuva, neve, raio

fn fog(photos: &mut SkyPhotos, target: &ID2D1RenderTarget, cv: &Canvas, day: bool, secs: f32) {
    let (top, mid, low, patch) = if day {
        (Spr::FogTopDay, Spr::FogMidDay, Spr::FogLowDay, Spr::FogPatchDay)
    } else {
        (Spr::FogTopNight, Spr::FogMidNight, Spr::FogLowNight, Spr::FogPatchNight)
    };
    // estratos horizontais em 3 profundidades
    photos.spr(target, cv, top, 320.0, 1280.0);
    photos.spr(target, cv, mid, 320.0, 1050.0);
    photos.spr(target, cv, low, 320.0, 820.0);
    // ~6 manchas (celulas medidas), deriva lenta para a esquerda
    for i in 0..6u32 {
        let sc = 1.5 + (h2(i, 401) * 1.5 - 0.75);
        let base_cx = -80.0 + h2(i, 402) * 800.0;
        let top_y = 620.0 + h2(i, 403) * 660.0;
        let cx = ((base_cx - secs * 14.0 + 110.0).rem_euclid(910.0)) - 80.0;
        let bob = (secs * 0.05 + i as f32).sin() * 7.0;
        let mult = 0.9 + 0.2 * h2(i, 404);
        photos.spr_sized(target, cv, patch, cx, top_y + bob, 512.0 * sc, 512.0 * sc, mult);
    }
    // nevoa de profundidade: quadro inferior mais claro
    unsafe {
        let c = if day { [0.86f32, 0.88, 0.89] } else { [0.52, 0.57, 0.64] };
        let (a0, a1) = if day { (0.075f32, 0.30f32) } else { (0.05, 0.18) };
        let stops = [(0.0, col(c[0], c[1], c[2], a0)), (1.0, col(c[0], c[1], c[2], a1))];
        if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.y(DH)), pt(cv.area.left, cv.y(0.0))) {
            target.FillRectangle(&cv.area, &br);
        }
    }
    fill_rect(target, cv.area, col(0.0, 0.0, 0.0, 0.06));
}

#[inline]
fn density(cv: &Canvas) -> f32 {
    let vw = cv.area.right - cv.area.left;
    let vh = cv.area.bottom - cv.area.top;
    ((vw * vh) / (480.0 * 852.0)).clamp(0.05, 1.15)
}

fn rain(target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, scale: f32) {
    let k = density(cv) * scale;
    let Some(br) = solid(target, col(222.0 / 255.0, 236.0 / 255.0, 247.0 / 255.0, 1.0)) else { return };
    // planos: (quantidade, escala_base, variacao, opacidade, velocidade, variacao_vel)
    let cells: [(f32, f32, f32, f32, f32, f32); 3] =
        [(750.0, 0.35, 0.4, 0.2184, 1000.0, 399.0), (170.0, 0.9, 0.5, 0.2997, 2000.0, 1000.0), (32.0, 1.8, 0.3, 0.1463, 2400.0, 800.0)];
    let span = DH + 160.0;
    unsafe {
        for (ci, &(count, sc0, scr, op, vel, velr)) in cells.iter().enumerate() {
            let n = (count * k).round().max(if ci == 2 && k > 0.02 { 2.0 } else { 0.0 }) as usize;
            let salt = 5000 + ci as u32 * 131;
            for i in 0..n {
                let id = salt + i as u32;
                let sc = (sc0 + (h2(id, 11) * 2.0 - 1.0) * scr).max(0.05);
                let length = 50.0 * sc * (0.75 + 0.45 * h2(id, 29));
                let width = ((5.0 * sc * 0.55).max(0.8)) * cv.s;
                let speed = vel + (h2(id, 13) * 2.0 - 1.0) * velr;
                let phase = h2(id, 17);
                let yb = DH + 100.0 - (phase * span + speed * secs).rem_euclid(span);
                let xd = h2(id, 19) * DW;
                let tilt = (h2(id, 37) * 2.0 - 1.0) * 0.035 * length;
                let base_a = (255.0 * op * (0.4 + 0.6 * h2(id, 23)) / 255.0).clamp(0.0, 1.0);
                let x = cv.x(xd);
                let y_top = cv.y(yb + length);
                let y_bot = cv.y(yb);
                if y_bot < cv.area.top - 2.0 || y_top > cv.area.bottom + 2.0 {
                    continue;
                }
                let segs = 4;
                for s in 0..segs {
                    let t0 = s as f32 / segs as f32;
                    let t1 = (s + 1) as f32 / segs as f32;
                    let a = base_a * (0.12 + 0.88 * t1.powf(1.6));
                    let _ = br.SetOpacity(a.clamp(0.0, 1.0));
                    let p0 = pt(x + tilt * cv.s * t0, y_top + (y_bot - y_top) * t0);
                    let p1 = pt(x + tilt * cv.s * t1, y_top + (y_bot - y_top) * t1);
                    let _ = target.DrawLine(p0, p1, &br, width * (0.8 + 0.25 * t1), None);
                }
            }
        }
    }
}

fn snow(target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, scale: f32) {
    let k = density(cv) * scale;
    let Some(br) = solid(target, col(1.0, 1.0, 1.0, 1.0)) else { return };
    let soft = rad_brush(
        target,
        &[(0.0, col(1.0, 1.0, 1.0, 0.95)), (0.35, col(1.0, 1.0, 1.0, 0.62)), (0.7, col(1.0, 1.0, 1.0, 0.18)), (1.0, col(1.0, 1.0, 1.0, 0.0))],
        pt(0.0, 0.0),
        1.0,
    );
    // (quantidade, escala, variacao, opacidade, velocidade, variacao, periodo_sway)
    let cells: [(f32, f32, f32, f32, f32, f32, f32); 4] = [
        (2400.0, 0.5, 0.45, 0.5, 200.0, 100.0, 66.4),
        (240.0, 1.1, 0.6, 0.6637, 300.0, 200.0, 20.8),
        (64.0, 1.4, 0.6, 0.6637, 300.0, 200.0, 20.8),
        (48.0, 2.0, 0.8, 0.4488, 300.0, 200.0, 20.8),
    ];
    let span = DH + 60.0;
    unsafe {
        for (ci, &(count, sc0, scr, op, vel, velr, period)) in cells.iter().enumerate() {
            let n = (count * k).round().max(if ci >= 2 && k > 0.03 { 1.0 } else { 0.0 }) as usize;
            let salt = 7000 + ci as u32 * 137;
            for i in 0..n {
                let id = salt + i as u32;
                let sc = (sc0 + (h2(id, 11) * 2.0 - 1.0) * scr).max(0.08);
                let r = (5.0 * sc * 0.5).min(5.0) * cv.s;
                let speed = vel + (h2(id, 13) * 2.0 - 1.0) * velr;
                let phase = h2(id, 17);
                let yd = DH + 30.0 - (phase * span + speed * secs).rem_euclid(span);
                let sway = (2.0 * std::f32::consts::PI * secs / period + 3.0 * phase).sin() * 50.0 * (0.4 + 0.6 * h2(id, 29));
                let slant = (speed * secs * 0.14 + phase * 200.0) * (h2(id, 31) * 2.0 - 1.0);
                let xd = (h2(id, 19) * DW + sway + slant).rem_euclid(DW);
                let x = cv.x(xd);
                let y = cv.y(yd);
                if y < cv.area.top - 8.0 || y > cv.area.bottom + 8.0 {
                    continue;
                }
                let alpha = (op * (0.30 + 0.55 * h2(id, 23))).clamp(0.0, 1.0);
                let stretch = 1.12;
                if let Some(sb) = &soft {
                    // flocos com brilho radial suave; os grandes viram bokeh
                    let rad = r * (if r * cv.s > 1.5 { 2.1 } else { 1.6 });
                    let _ = br.SetOpacity((alpha * 0.95).min(1.0));
                    // pincel radial e criado no centro 0,0 e preenchido no floco via transformacao manual:
                    // usa elipse solida central + halo radial para os maiores
                    if r * cv.s > 1.5 {
                        let _ = sb.SetTransform(&crate::mat::trans(x, y));
                        let _ = sb.SetOpacity(alpha.clamp(0.0, 1.0));
                        let _ = target.FillEllipse(&ell(pt(0.0, 0.0), rad, rad * stretch), sb);
                        let _ = sb.SetTransform(&crate::mat::ident());
                    }
                    let _ = br.SetOpacity(alpha.clamp(0.0, 1.0));
                    let rc = (r * 0.72).max(0.55 * cv.s);
                    let _ = target.FillEllipse(&ell(pt(x, y), rc, rc * stretch), &br);
                }
            }
        }
    }
}

fn lightning(target: &ID2D1RenderTarget, cv: &Canvas, cycle: u32, intensity: f32) {
    let mut rng: u64 = (cycle as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xabcdef123456789 | 1;
    // fractal de deslocamento de ponto medio em coordenadas de desenho
    fn fractal(rng: &mut u64, p0: (f32, f32), p1: (f32, f32), rough: f32, depth: u32, out: &mut Vec<Ponto>, cv: &Canvas) {
        if depth == 0 {
            out.push(pt(cv.x(p1.0), cv.y(p1.1)));
            return;
        }
        let mx = (p0.0 + p1.0) * 0.5 + rng_normal(rng) * rough;
        let my = (p0.1 + p1.1) * 0.5 + rng_normal(rng) * rough * 0.35;
        fractal(rng, p0, (mx, my), rough * 0.55, depth - 1, out, cv);
        fractal(rng, (mx, my), p1, rough * 0.55, depth - 1, out, cv);
    }
    let mut pts = vec![pt(cv.x(300.0), cv.y(1120.0))];
    fractal(&mut rng, (300.0, 1120.0), (345.0, 300.0), 46.0, 6, &mut pts, cv);

    // brilho na nuvem ao redor do raio (radial suave em pontos amostrados)
    unsafe {
        if let Some(gb) = rad_brush(
            target,
            &[
                (0.0, col(0.55, 0.68, 0.95, 0.20 * intensity)),
                (30.0 / 170.0, col(0.55, 0.68, 0.95, 0.11 * intensity)),
                (95.0 / 170.0, col(0.55, 0.68, 0.95, 0.035 * intensity)),
                (1.0, col(0.55, 0.68, 0.95, 0.0)),
            ],
            pt(0.0, 0.0),
            170.0 * cv.s,
        ) {
            for p in pts.iter().step_by(4) {
                let _ = gb.SetTransform(&crate::mat::trans(p.x, p.y));
                let _ = target.FillEllipse(&ell(pt(0.0, 0.0), 170.0 * cv.s, 170.0 * cv.s), &gb);
            }
            let _ = gb.SetTransform(&crate::mat::ident());
        }
        // ramos afinando
        if let Some(br) = solid(target, col(150.0 / 255.0, 198.0 / 255.0, 1.0, 1.0)) {
            let mut i = 4usize;
            let mut bi = 0usize;
            while i + 8 < pts.len() {
                // converte o ponto de tela de volta para o espaco de desenho
                let pdx = ((pts[i].x - cv.x(0.0)) / cv.s).max(0.0);
                let pdy = DH - (pts[i].y - cv.area.top) / cv.s;
                let sgn = if bi % 2 == 0 { -1.0f32 } else { 1.0f32 };
                bi += 1;
                let end = (pdx + sgn * (55.0 + rng_next(&mut rng) * 50.0), pdy - (70.0 + rng_next(&mut rng) * 60.0));
                let mut bp = vec![pt(cv.x(pdx), cv.y(pdy))];
                fractal(&mut rng, (pdx, pdy), end, 13.0, 4, &mut bp, cv);
                for j in 0..bp.len().saturating_sub(1) {
                    let t = j as f32 / (bp.len() - 1).max(1) as f32;
                    let _ = br.SetOpacity((150.0 / 255.0 * (1.0 - t) * intensity).clamp(0.0, 1.0));
                    let _ = target.DrawLine(bp[j], bp[j + 1], &br, ((2.4 * (1.0 - t)).max(1.0)) * cv.s, None);
                }
                i += 11;
            }
        }
        // raio principal: varias larguras/camadas (bloom)
        let layers: [(f32, Cor); 4] = [
            (13.0, col(127.0 / 255.0, 191.0 / 255.0, 1.0, 46.0 / 255.0 * intensity)),
            (6.0, col(160.0 / 255.0, 205.0 / 255.0, 1.0, 110.0 / 255.0 * intensity)),
            (3.0, col(215.0 / 255.0, 233.0 / 255.0, 1.0, 225.0 / 255.0 * intensity)),
            (1.0, col(1.0, 1.0, 1.0, 1.0 * intensity)),
        ];
        for (wd, c) in layers {
            let c = Cor { a: c.a.clamp(0.0, 1.0), ..c };
            if let Some(br) = solid(target, c) {
                crate::draw_polyline(target, &br, &pts, (wd * cv.s).max(0.8), false, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_weather_effects_and_motion() {
        for (code, sky) in [
            (0, Sky::Clear),
            (1, Sky::Clouds(1)),
            (3, Sky::Clouds(3)),
            (48, Sky::Fog),
            (55, Sky::Drizzle),
            (61, Sky::Rain(1)),
            (63, Sky::Rain(2)),
            (82, Sky::Rain(3)),
            (77, Sky::Snow(1)),
            (86, Sky::Snow(2)),
            (67, Sky::FreezingRain),
            (95, Sky::Storm),
            (99, Sky::Hail),
            (-1, Sky::Unknown),
        ] {
            assert_eq!(Sky::from_code(code), sky);
        }
        assert!(!Sky::Clear.moves(true));
        assert!(Sky::Clear.moves(false));
        assert!(Sky::Fog.moves(false));
        assert!(!Sky::Unknown.moves(true));
    }

    #[test]
    fn fields_hit_alpha_targets() {
        for (name, k, target) in [
            ("one", FieldKey::CumOne, 0.3753f32),
            ("two", FieldKey::CumTwo, 0.1954),
            ("three", FieldKey::CumThree, 0.2492),
            ("fringe", FieldKey::Fringe, 0.0348),
            ("cirrus", FieldKey::CirrusStreak, 0.035),
            ("blanket", FieldKey::Blanket, 0.5722),
        ] {
            let f = build_field(k);
            let m = f.alpha.iter().sum::<f32>() / f.alpha.len() as f32;
            println!("field {name} {}x{} mean={m:.4} target={target}", f.w, f.h);
            assert!((m - target).abs() < 0.03, "{name}: {m} vs {target}");
        }
    }

    #[test]
    fn all_conditions_have_a_gradient() {
        for sky in [
            Sky::Clear,
            Sky::Clouds(1),
            Sky::Clouds(2),
            Sky::Clouds(3),
            Sky::Fog,
            Sky::Drizzle,
            Sky::FreezingDrizzle,
            Sky::FreezingRain,
            Sky::Rain(1),
            Sky::Rain(2),
            Sky::Rain(3),
            Sky::Sleet,
            Sky::Snow(1),
            Sky::Snow(2),
            Sky::Storm,
            Sky::Hail,
            Sky::Unknown,
        ] {
            for day in [true, false] {
                let g = sky.grad(day);
                assert!(g.top[0].is_finite() && g.bottom[2].is_finite());
            }
        }
    }
}
