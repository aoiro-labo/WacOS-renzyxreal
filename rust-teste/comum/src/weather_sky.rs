//! Fundos animados do app Tempo no estilo do app da Apple, reconstruidos apenas com numeros e
//! procedimentos (pacote de porte v29 em dwtest/weather/port): composicao por condicao (38
//! condicoes internas mapeadas pelos codigos WMO do app), gradientes de ceu com todos os
//! locations, tabelas de elevacao solar por geracao, keyframes do sol, ceu calibrado do dia claro
//! (base + nucleo branco + halo quente + arco/iris/reflexos com eixo rayAngle), lua com mares
//! v30: calibracao de tom final (BASE/PATCH/thunder/cumulus noturno) + arco-iris _Bow.
//! fixos/terminador/brilho terrestre e fase crescente ou minguante, estrelas VFX (8 frames,
//! twinkle senoidal, StarClouds, extincao no horizonte e afastamento da lua), meteoro, nuvens
//! procedurais (fBm com warp duplo/billow, lobulos, erosao fina, normalizacao soft-clip,
//! iluminacao pre-baked de seis vias), cirros/nevoa em camadas, chuva/neve/agregados em planos
//! de profundidade com tom noturno, tempestade com nuvem principal por altura, flicker, raio e
//! flash, transicao easeInOut (bezier 0.42,0,0.58,1) de 1 s. Nenhuma textura ou simbolo da
//! Apple e usado.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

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

// Espaco de desenho: 640 x 1136, y para cima, origem embaixo a esquerda.
const DW: f32 = 640.0;
const DH: f32 = 1136.0;
/// escala de resolucao das imagens geradas (igual a referencia: 0.75 -> 480 x 852)
const S: f32 = 0.75;
const W: usize = 480;
const H: usize = 852;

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

    fn grad_key(self, day: bool) -> (&'static str, Option<bool>) {
        match self {
            Self::Clear => ("clear", Some(day)),
            Self::Clouds(1) => ("mostlyClear", Some(day)),
            Self::Clouds(2) => ("partlyCloudy", Some(day)),
            Self::Clouds(_) => ("cloudy", Some(day)),
            Self::Fog => ("foggy", Some(day)),
            Self::Drizzle => ("drizzle", Some(day)),
            Self::FreezingDrizzle => ("freezingDrizzle", Some(day)),
            Self::FreezingRain => ("freezingRain", Some(day)),
            Self::Rain(1) | Self::Rain(2) => ("rain", Some(day)),
            Self::Rain(_) => ("heavyRain", Some(day)),
            Self::Sleet => ("wintryMix", Some(day)),
            Self::Snow(1) => ("flurries", Some(day)),
            Self::Snow(_) => ("snow", Some(day)),
            Self::Storm => ("thunderstorms", Some(day)),
            Self::Hail => ("hail", Some(day)),
            Self::Unknown => ("default", None),
        }
    }

    fn grad(self, day: bool) -> data::Grad {
        let (name, d) = self.grad_key(day);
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
            bottom_pos: 1.0,
        })
    }

    pub fn colors(self, day: bool) -> (Cor, Cor) {
        let g = self.grad(day);
        (col(g.top[0], g.top[1], g.top[2], 1.0), col(g.middle[0], g.middle[1], g.middle[2], 1.0))
    }

    /// Cor efetiva do fundo no ponto (xd, yd) em coordenadas de projeto do ceu (640x1136,
    /// origem no canto superior esquerdo): gradiente da cena + halo solar quente (quando dia).
    /// Usada para calibrar os tiles como material translucido do sistema (blur 15 + chroma 1.85
    /// + cinza 46 a 30%).
    pub fn backdrop_at(self, day: bool, xd: f32, yd: f32, sun: (f32, f32)) -> [f32; 3] {
        let v = (yd / DH).clamp(0.0, 1.0);
        let mut c = if day && self == Sky::Clear {
            let g = data::Grad {
                top: [0.0, 71.0 / 255.0, 140.0 / 255.0],
                middle: [46.0 / 255.0, 117.0 / 255.0, 184.0 / 255.0],
                bottom: [108.0 / 255.0, 166.0 / 255.0, 223.0 / 255.0],
                middle_pos: 0.5237,
                bottom_pos: 1.0,
            };
            let c = grad_color(&g, v);
            let hz = smoothstep(0.45, 1.0, v) * 0.10;
            [c[0] * (1.0 - hz) + 0.55 * hz, c[1] * (1.0 - hz) + 0.70 * hz, c[2] * (1.0 - hz) + 0.88 * hz]
        } else {
            grad_color(&self.grad(day), v)
        };
        if day {
            let dx = xd - sun.0;
            let dy = yd - sun.1;
            let a = (0.481 * (-(dx * dx + dy * dy).sqrt() / 423.0).exp()).clamp(0.0, 1.0);
            c = [c[0] * (1.0 - a) + a, c[1] * (1.0 - a) + 0.890 * a, c[2] * (1.0 - a) + 0.829 * a];
        }
        c
    }
}

/// condicao interna (apelido) para a composicao v29
fn cond_of(sky: Sky) -> &'static str {
    match sky {
        Sky::Clear => "clear",
        Sky::Clouds(1) => "mostlyClear",
        Sky::Clouds(2) => "partlyCloudyLowAltitude",
        Sky::Clouds(3) => "cloudyLowAltitude",
        Sky::Fog => "foggy",
        Sky::Drizzle => "drizzle",
        Sky::FreezingDrizzle => "freezingDrizzle",
        Sky::FreezingRain => "freezingRain",
        Sky::Rain(1) | Sky::Rain(2) => "rain",
        Sky::Rain(3) => "heavyRain",
        Sky::Sleet => "wintryMix",
        Sky::Snow(1) => "flurries",
        Sky::Snow(2) => "snow",
        Sky::Storm => "thunderstorms",
        Sky::Hail => "hail",
        _ => "unknown",
    }
}

// ---------------------------------------------------------------- matematica / ruido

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
#[inline]
fn lin_t(i: usize, n: usize) -> f32 {
    if n > 1 {
        i as f32 / (n - 1) as f32
    } else {
        0.0
    }
}
fn interp1(x: f32, xs: &[f32], ys: &[f32]) -> f32 {
    let n = xs.len().min(ys.len());
    if n == 0 {
        return 0.0;
    }
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    for i in 1..n {
        if x <= xs[i] {
            let d = xs[i] - xs[i - 1];
            let t = if d.abs() < 1e-9 { 0.0 } else { (x - xs[i - 1]) / d };
            return ys[i - 1] + (ys[i] - ys[i - 1]) * t;
        }
    }
    ys[n - 1]
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn mul3(t: [f32; 3], k: f32) -> [f32; 3] {
    [t[0] * k, t[1] * k, t[2] * k]
}
fn muln(t: [f32; 3], k: [f32; 3]) -> [f32; 3] {
    [t[0] * k[0], t[1] * k[1], t[2] * k[2]]
}
fn clamp3(t: [f32; 3]) -> [f32; 3] {
    [t[0].clamp(0.0, 1.0), t[1].clamp(0.0, 1.0), t[2].clamp(0.0, 1.0)]
}

/// value noise com interpolacao smoothstep (intervalo [0,1])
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
                let px = (x as f32 + wx[i]).clamp(0.0, (w - 1) as f32) as usize;
                let py = (y as f32 + wy[i]).clamp(0.0, (h - 1) as f32) as usize;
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
        *v = (0.5 + (l - 0.5) * 1.24).clamp(0.0, 1.0);
    }
    total
}

fn box_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as f32;
    let maxi = w as isize - 1;
    for y in 0..h {
        let row = &src[y * w..y * w + w];
        let mut s = 0.0f32;
        for k in -(r as isize)..=(r as isize) {
            s += row[k.clamp(0, maxi) as usize];
        }
        for x in 0..w {
            dst[y * w + x] = s / div;
            let xo = (x as isize - r as isize).clamp(0, maxi) as usize;
            let xi = (x as isize + r as isize + 1).clamp(0, maxi) as usize;
            s += row[xi] - row[xo];
        }
    }
}
fn box_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as f32;
    let maxi = h as isize - 1;
    for x in 0..w {
        let mut s = 0.0f32;
        for k in -(r as isize)..=(r as isize) {
            s += src[k.clamp(0, maxi) as usize * w + x];
        }
        for y in 0..h {
            dst[y * w + x] = s / div;
            let yo = (y as isize - r as isize).clamp(0, maxi) as usize;
            let yi = (y as isize + r as isize + 1).clamp(0, maxi) as usize;
            s += src[yi * w + x] - src[yo * w + x];
        }
    }
}
/// desfoque gaussiano aproximado (kernel direto para raios pequenos, 3 caixas deslizantes para grandes)
fn blur(a: &mut [f32], w: usize, h: usize, radius: f32) {
    if radius < 0.4 || w < 2 || h < 2 {
        return;
    }
    if radius <= 2.2 {
        let r = (radius * 3.0).ceil() as isize;
        let mut k = vec![0f32; (2 * r + 1) as usize];
        let mut sum = 0.0f32;
        for i in -r..=r {
            let v = (-(i * i) as f32 / (2.0 * radius * radius)).exp();
            k[(i + r) as usize] = v;
            sum += v;
        }
        for v in k.iter_mut() {
            *v /= sum;
        }
        let mut tmp = vec![0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0f32;
                for i in -r..=r {
                    let xx = (x as isize + i).clamp(0, w as isize - 1) as usize;
                    s += a[y * w + xx] * k[(i + r) as usize];
                }
                tmp[y * w + x] = s;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0f32;
                for i in -r..=r {
                    let yy = (y as isize + i).clamp(0, h as isize - 1) as usize;
                    s += tmp[yy * w + x] * k[(i + r) as usize];
                }
                a[y * w + x] = s;
            }
        }
        return;
    }
    // 3 passagens de caixa (aprox. gaussiana rapida)
    let sigma = radius;
    let n = 3.0f32;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    if wl < 1 {
        wl = 1;
    }
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0);
    let mut tmp = vec![0f32; w * h];
    for pass in 0..3 {
        let r = if (pass as f32) < m_ideal { ((wl - 1) / 2) as usize } else { ((wu - 1) / 2) as usize };
        if r == 0 {
            continue;
        }
        box_h(a, &mut tmp, w, h, r);
        box_v(&tmp, a, w, h, r);
    }
}

fn grad_of(a: &[f32], w: usize, h: usize, gx: &mut [f32], gy: &mut [f32]) {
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
}

// ---------------------------------------------------------------- campos de nuvem (v29)

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Cumulus,
    Cirrus,
    Fringe,
    Blanket,
    Patch,
    Flat,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum FieldId {
    CumOne = 0,
    CumTwo,
    CumThree,
    Fringe,
    Cirrus,
    CirrusA,
    CirrusB,
    Nebula,
    Patch,
    CloudyBg,
    Flicker,
    DrizzleBand,
    HurricaneBand,
    TropicalBand,
}
const NFIELDS: usize = 14;

struct Field {
    w: usize,
    h: usize,
    alpha: Vec<f32>,
    height: Vec<f32>,
}
static FIELDS: [OnceLock<Field>; NFIELDS] = [const { OnceLock::new() }; NFIELDS];

fn field_params(id: FieldId) -> (f32, f32, Profile, f32, usize, f32, f32) {
    // (w_d, h_d, perfil, media_alvo, cells, aniso, soft)
    match id {
        FieldId::CumOne => (768.0, 384.0, Profile::Cumulus, 0.3753, 5, 1.0, 0.32),
        FieldId::CumTwo => (768.0, 384.0, Profile::Cumulus, 0.1954, 5, 1.0, 0.32),
        FieldId::CumThree => (1024.0, 512.0, Profile::Cumulus, 0.2492, 5, 1.0, 0.32),
        FieldId::Fringe => (256.0, 256.0, Profile::Fringe, 0.0348, 4, 1.0, 0.32),
        FieldId::Cirrus => (720.0, 360.0, Profile::Cirrus, 0.035, 4, 3.8, 0.50),
        FieldId::CirrusA => (980.0, 260.0, Profile::Cirrus, 0.035, 4, 3.6, 0.55),
        FieldId::CirrusB => (1250.0, 210.0, Profile::Cirrus, 0.035, 3, 4.5, 0.60),
        FieldId::Nebula => (300.0, 200.0, Profile::Patch, 0.1349, 3, 1.5, 0.60),
        FieldId::Patch => (512.0, 512.0, Profile::Patch, 0.2442, 4, 1.0, 0.50),
        FieldId::CloudyBg => (1792.0, 384.0, Profile::Blanket, 0.5722, 4, 1.5, 0.50),
        FieldId::Flicker => (480.0, 480.0, Profile::Flat, 1.0, 6, 1.0, 0.32),
        FieldId::DrizzleBand => (1100.0, 480.0, Profile::Blanket, 0.3872, 5, 1.6, 0.50),
        FieldId::HurricaneBand => (1280.0, 320.0, Profile::Blanket, 0.556, 5, 1.8, 0.50),
        FieldId::TropicalBand => (1000.0, 480.0, Profile::Blanket, 0.370, 5, 1.6, 0.50),
    }
}

fn field_dims(id: FieldId) -> (f32, f32) {
    let (w, h, ..) = field_params(id);
    (w, h)
}

fn soft_norm(a: &mut [f32], target: f32) {
    let n = a.len() as f32;
    let (mut lo, mut hi) = (0.01f32, 60.0f32);
    for _ in 0..26 {
        let c = (lo + hi) * 0.5;
        let mut s = 0.0f64;
        for &v in a.iter() {
            s += (1.0 - (-v * c).exp()) as f64;
        }
        if (s as f32 / n) < target {
            lo = c;
        } else {
            hi = c;
        }
    }
    let c = (lo + hi) * 0.5;
    for v in a.iter_mut() {
        *v = 1.0 - (-*v * c).exp();
    }
}

fn build_field(id: FieldId) -> Field {
    let (w_d, h_d, prof, mean_target, cells, aniso, soft) = field_params(id);
    let w = ((w_d * S).round() as usize).max(8);
    let h = ((h_d * S).round() as usize).max(8);
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15u64 ^ ((id as u64 + 1).wrapping_mul(0x94d0_49bb_1331_11eb));
    if rng == 0 {
        rng = 1;
    }
    let n = fbm(&mut rng, w, h, cells, 7, 0.14, 0.30, aniso);
    let profv4: [f32; 4] = match prof {
        Profile::Cumulus => [0.06, 0.35, 0.53, 0.06],
        Profile::Cirrus => [0.49, 0.31, 0.11, 0.09],
        Profile::Fringe => [0.11, 0.44, 0.32, 0.13],
        Profile::Blanket => [0.30, 0.30, 0.23, 0.17],
        Profile::Patch => [0.13, 0.44, 0.15, 0.28],
        Profile::Flat => [0.25, 0.25, 0.25, 0.25],
    };
    let pts = [0.125f32, 0.375, 0.625, 0.875];
    let mut profv: Vec<f32> = (0..h).map(|y| interp1(lin_t(y, h), &pts, &profv4)).collect();
    let pmax = profv.iter().cloned().fold(0f32, f32::max).max(1e-6);
    for v in profv.iter_mut() {
        *v /= pmax;
    }
    let ex: Vec<f32> = if prof == Profile::Blanket {
        vec![1.0; w]
    } else {
        (0..w)
            .map(|x| {
                let u = lin_t(x, w);
                (std::f32::consts::PI * u).sin().max(0.0).powf(0.70)
            })
            .collect()
    };
    let ey: Vec<f32> = (0..h)
        .map(|y| {
            let v = lin_t(y, h);
            match prof {
                Profile::Blanket => 1.0 - 0.94 * smoothstep(0.30, 1.0, v),
                Profile::Flat => {
                    (std::f32::consts::PI * v).sin().max(0.0).powf(0.6) * ((1.0 - v) / 0.30).clamp(0.0, 1.0)
                }
                _ => (std::f32::consts::PI * v).sin().max(0.0).powf(0.65),
            }
        })
        .collect();
    let mut density = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            density[y * w + x] = n[y * w + x] * (0.55 + 0.45 * profv[y]) * ex[x] * ey[y];
        }
    }
    if matches!(prof, Profile::Cumulus | Profile::Blanket) {
        let npuff = (w / 55).max(5);
        let mut lobe = vec![0f32; w * h];
        for i in 0..npuff {
            let px = w as f32 * (0.08 + 0.84 * (i as f32 + (0.1 + rng_next(&mut rng) * 0.8)) / npuff as f32);
            let py = h as f32 * (0.30 + rng_next(&mut rng) * 0.32);
            let pr = w as f32 * (0.14 + rng_next(&mut rng) * 0.12);
            let pr72 = pr * 0.72;
            for y in 0..h {
                let yy = (y as f32 - py) / pr72;
                let yy2 = yy * yy;
                for x in 0..w {
                    let xx = (x as f32 - px) / pr;
                    let v = (-(xx * xx + yy2)).exp();
                    if v > lobe[y * w + x] {
                        lobe[y * w + x] = v;
                    }
                }
            }
        }
        let lw = if prof == Profile::Blanket { 0.30 } else { 0.40 };
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                density[i] = density[i] * (1.0 - lw) + lobe[i] * (0.30 + 0.38 * n[i]) * lw / 0.40 * ex[x] * ey[y];
            }
        }
    }
    let fine = fbm(&mut rng, w, h, (cells * 3).max(8), 4, 0.08, 0.35, aniso);
    for i in 0..w * h {
        density[i] += (fine[i] - 0.5) * 0.16 * (density[i] * 2.2).clamp(0.0, 1.0);
    }
    let mut a = vec![0f32; w * h];
    let hi = 0.10 + soft + 0.48;
    for i in 0..w * h {
        a[i] = smoothstep(0.10, hi, density[i]).powf(1.05);
    }
    let br = (1.4f32).max(w as f32 / if matches!(prof, Profile::Blanket | Profile::Patch) { 46.0 } else { 56.0 });
    blur(&mut a, w, h, br);
    let target = mean_target.min(0.88);
    soft_norm(&mut a, target);
    let mut dn = density.clone();
    blur(&mut dn, w, h, (2.0f32).max(w as f32 / 40.0));
    for i in 0..w * h {
        a[i] = (a[i] * (0.42 + 0.92 * (dn[i] / 0.55).clamp(0.0, 1.0))).clamp(0.0, 1.0);
    }
    soft_norm(&mut a, target);
    Field { w, h, alpha: a, height: density }
}

fn field_of(id: FieldId) -> &'static Field {
    FIELDS[id as usize].get_or_init(|| build_field(id))
}

// ---------------------------------------------------------------- sprites coloridos (RGBA premult)

struct Rgba {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

#[derive(Clone, Copy)]
struct SprSpec {
    field: FieldId,
    tone: [f32; 3],
    shade: f32,
    light: [f32; 2],
    rim: f32,
}

const LIGHT_DEFAULT: [f32; 2] = [-0.35, -1.0];
const LIGHT_ABOVE_LEFT: [f32; 2] = [0.25, -1.0];
const T_ONE: [f32; 3] = [0.655, 0.678, 0.690];
const T_TWO: [f32; 3] = [0.694, 0.714, 0.729];
const T_THREE: [f32; 3] = [0.706, 0.726, 0.741];
const T_CB: [f32; 3] = [0.635, 0.667, 0.682];
const T_ONE_BLUE: [f32; 3] = [0.765, 0.816, 0.863];
const T_TWO_BLUE: [f32; 3] = [0.804, 0.847, 0.882];
const T_THREE_BLUE: [f32; 3] = [0.824, 0.863, 0.898];
const T_FRINGE_BLUE: [f32; 3] = [0.828, 0.867, 0.902];
const T_FRINGE_NEUTRAL: [f32; 3] = [0.745, 0.765, 0.780];
const T_CUM_STORM: [f32; 3] = [0.518, 0.529, 0.541];
const T_FRINGE_STORM: [f32; 3] = [0.608, 0.608, 0.624];
const NIGHT_CELL: [f32; 3] = [0.24, 0.26, 0.29]; // v30 partlyCloudy night
const NIGHT_CELL_SS: [f32; 3] = [0.20, 0.22, 0.26]; // v30 mostlyCloudy night
const NIGHT_CELL_22: [f32; 3] = [0.24, 0.26, 0.30]; // v30 cloudy night

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Spr {
    OneBlue = 0,
    TwoBlue,
    ThreeBlue,
    OneBlue9608,
    TwoBlue9608,
    ThreeBlue9608,
    OnePartlyNight,
    TwoPartlyNight,
    ThreePartlyNight,
    OneNightSS,
    TwoNightSS,
    ThreeNightSS,
    OneNight22,
    TwoNight22,
    ThreeNight22,
    OneCloudyDay,
    TwoCloudyDay,
    ThreeCloudyDay,
    OneStorm,
    TwoStorm,
    FringeBlue,
    FringeNeutralFull,
    FringeNeutralDim,
    FringeStorm,
    CirrusDay,
    CirrusNight,
    CirrusClearA,
    CirrusClearB,
    Nebula,
    PatchFogDay,
    PatchFogNight,
    PatchDustDay,
    PatchDustNight,
    PatchSmokeDay,
    PatchSmokeNight,
    PatchHazeDay,
    PatchHazeNight,
    PatchBlack,
    CloudyBg88,
    CloudyBg55,
    CloudyBg45,
    CloudyBg30,
    Flicker,
    DrizzleDay,
    DrizzleNight,
    HurricaneBand,
    TropicalBand,
}
const NSPR: usize = 47;
static SPRITES: [OnceLock<Rgba>; NSPR] = [const { OnceLock::new() }; NSPR];

fn spr_spec(s: Spr) -> SprSpec {
    let cum = |field, tone, light, rim| SprSpec { field, tone, shade: 0.20, light, rim };
    let flat = |field, tone, shade, rim| SprSpec { field, tone, shade, light: LIGHT_DEFAULT, rim };
    let neutral_night = |field, tone, rim, cell| SprSpec { field, tone: muln(tone, cell), shade: 0.20, light: LIGHT_DEFAULT, rim };
    match s {
        Spr::OneBlue => cum(FieldId::CumOne, T_ONE_BLUE, LIGHT_DEFAULT, 0.35),
        Spr::TwoBlue => cum(FieldId::CumTwo, T_TWO_BLUE, LIGHT_DEFAULT, 0.35),
        Spr::ThreeBlue => cum(FieldId::CumThree, T_THREE_BLUE, LIGHT_DEFAULT, 0.35),
        Spr::OneBlue9608 => cum(FieldId::CumOne, clamp3(mul3(T_ONE_BLUE, 0.9608)), LIGHT_DEFAULT, 0.35),
        Spr::TwoBlue9608 => cum(FieldId::CumTwo, clamp3(mul3(T_TWO_BLUE, 0.9608)), LIGHT_DEFAULT, 0.35),
        Spr::ThreeBlue9608 => cum(FieldId::CumThree, clamp3(mul3(T_THREE_BLUE, 0.9608)), LIGHT_DEFAULT, 0.35),
        Spr::OnePartlyNight => cum(FieldId::CumOne, muln(T_ONE, NIGHT_CELL), LIGHT_ABOVE_LEFT, 0.35),
        Spr::TwoPartlyNight => cum(FieldId::CumTwo, muln(T_TWO, NIGHT_CELL), LIGHT_ABOVE_LEFT, 0.35),
        Spr::ThreePartlyNight => cum(FieldId::CumThree, muln(T_THREE, NIGHT_CELL), LIGHT_ABOVE_LEFT, 0.35),
        Spr::OneNightSS => neutral_night(FieldId::CumOne, T_ONE, 0.40, NIGHT_CELL_SS),
        Spr::TwoNightSS => neutral_night(FieldId::CumTwo, T_TWO, 0.40, NIGHT_CELL_SS),
        Spr::ThreeNightSS => neutral_night(FieldId::CumThree, T_THREE, 0.40, NIGHT_CELL_SS),
        Spr::OneNight22 => neutral_night(FieldId::CumOne, T_ONE, 0.22, NIGHT_CELL_22),
        Spr::TwoNight22 => neutral_night(FieldId::CumTwo, T_TWO, 0.22, NIGHT_CELL_22),
        Spr::ThreeNight22 => neutral_night(FieldId::CumThree, T_THREE, 0.22, NIGHT_CELL_22),
        Spr::OneCloudyDay => cum(FieldId::CumOne, mul3(T_ONE, 0.76), LIGHT_DEFAULT, 0.22),
        Spr::TwoCloudyDay => cum(FieldId::CumTwo, mul3(T_TWO, 0.76), LIGHT_DEFAULT, 0.22),
        Spr::ThreeCloudyDay => cum(FieldId::CumThree, mul3(T_THREE, 0.76), LIGHT_DEFAULT, 0.22),
        Spr::OneStorm => cum(FieldId::CumOne, T_CUM_STORM, LIGHT_DEFAULT, 0.15),
        Spr::TwoStorm => cum(FieldId::CumTwo, T_CUM_STORM, LIGHT_DEFAULT, 0.15),
        Spr::FringeBlue => flat(FieldId::Fringe, T_FRINGE_BLUE, 0.16, 0.10),
        Spr::FringeNeutralFull => flat(FieldId::Fringe, T_FRINGE_NEUTRAL, 0.16, 0.10),
        Spr::FringeNeutralDim => flat(FieldId::Fringe, mul3(T_FRINGE_NEUTRAL, 0.40), 0.16, 0.04),
        Spr::FringeStorm => flat(FieldId::Fringe, T_FRINGE_STORM, 0.16, 0.10),
        Spr::CirrusDay => flat(FieldId::Cirrus, [1.0, 1.0, 1.0], 0.0, 0.0),
        Spr::CirrusNight => flat(FieldId::Cirrus, [0.38, 0.38, 0.38], 0.0, 0.0),
        Spr::CirrusClearA => flat(FieldId::CirrusA, [1.0, 1.0, 1.0], 0.0, 0.0),
        Spr::CirrusClearB => flat(FieldId::CirrusB, [1.0, 1.0, 1.0], 0.0, 0.0),
        Spr::Nebula => flat(FieldId::Nebula, [0.857, 0.728, 0.612], 0.0, 0.0),
        Spr::PatchFogDay => flat(FieldId::Patch, [0.36, 0.42, 0.48], 0.06, 0.0),
        Spr::PatchFogNight => flat(FieldId::Patch, [0.5177 * 0.55, 0.5793 * 0.55, 0.620 * 0.55], 0.06, 0.0),
        Spr::PatchDustDay => flat(FieldId::Patch, [0.6 * 0.95, 0.519 * 0.95, 0.42 * 0.95], 0.06, 0.0),
        Spr::PatchDustNight => flat(FieldId::Patch, [0.5 * 0.55, 0.4523 * 0.55, 0.435 * 0.55], 0.06, 0.0),
        Spr::PatchSmokeDay => flat(FieldId::Patch, [0.7941 * 0.92, 0.7826 * 0.92, 0.7615 * 0.92], 0.06, 0.0),
        Spr::PatchSmokeNight => flat(FieldId::Patch, [0.4998 * 0.55, 0.4648 * 0.55, 0.4587 * 0.55], 0.06, 0.0),
        Spr::PatchHazeDay => flat(FieldId::Patch, [0.8941 * 0.80, 0.9243 * 0.80, 0.9249 * 0.80], 0.06, 0.0),
        Spr::PatchHazeNight => flat(FieldId::Patch, [0.4525 * 0.55, 0.4529 * 0.55, 0.4416 * 0.55], 0.06, 0.0),
        Spr::PatchBlack => flat(FieldId::Patch, [0.0, 0.0, 0.0], 0.0, 0.0),
        Spr::CloudyBg88 => flat(FieldId::CloudyBg, clamp3(mul3(T_CB, 0.74)), 0.18, 0.05), // v30 cloudy/mostly day band
        Spr::CloudyBg55 => flat(FieldId::CloudyBg, clamp3(mul3(T_CB, 0.42)), 0.18, 0.05), // v30 mostlyCloudy night band
        Spr::CloudyBg45 => flat(FieldId::CloudyBg, clamp3(mul3(T_CB, 0.45)), 0.18, 0.05),
        Spr::CloudyBg30 => flat(FieldId::CloudyBg, clamp3(mul3(T_CB, 0.30)), 0.18, 0.05),
        Spr::Flicker => SprSpec { field: FieldId::Flicker, tone: [0.55, 0.58, 0.62], shade: 0.05, light: LIGHT_DEFAULT, rim: 0.35 },
        Spr::DrizzleDay => flat(FieldId::DrizzleBand, [0.533, 0.577, 0.604], 0.12, 0.04),
        Spr::DrizzleNight => flat(FieldId::DrizzleBand, mul3([0.533, 0.577, 0.604], 0.42), 0.12, 0.04),
        Spr::HurricaneBand => flat(FieldId::HurricaneBand, [0.247, 0.255, 0.275], 0.20, 0.04),
        Spr::TropicalBand => flat(FieldId::TropicalBand, [0.350, 0.380, 0.420], 0.18, 0.04),
    }
}

fn bake_sprite(sp: SprSpec) -> Rgba {
    let f = field_of(sp.field);
    let (w, h) = (f.w, f.h);
    let n = w * h;
    let mut tr = vec![sp.tone[0]; n];
    let mut tg = vec![sp.tone[1]; n];
    let mut tb = vec![sp.tone[2]; n];
    if sp.shade > 0.0 {
        let mut ht = f.height.clone();
        blur(&mut ht, w, h, 2.2);
        let (mut gx, mut gy) = (vec![0f32; n], vec![0f32; n]);
        grad_of(&ht, w, h, &mut gx, &mut gy);
        let slope = 16.0f32;
        let mut pos = vec![[0f32; 3]; n];
        let mut neg = vec![[0f32; 3]; n];
        for i in 0..n {
            let nx = -gx[i] * slope;
            let ny = gy[i] * slope;
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            let (nx, ny, nz) = (nx * inv, ny * inv, nz * inv);
            let thick = 0.25 + 0.75 * f.alpha[i].clamp(0.0, 1.0);
            pos[i] = [nx.max(0.0) * thick, ny.max(0.0) * thick, nz.max(0.0) * thick];
            neg[i] = [(-nx).max(0.0) * thick, (-ny).max(0.0) * thick, (-nz).max(0.0) * thick];
        }
        let (mut lx, mut ly) = (sp.light[0], sp.light[1]);
        let ln = (lx * lx + ly * ly).sqrt().max(1e-6);
        lx /= ln;
        ly /= ln;
        let dlr = [lx, -ly, 0.35f32];
        let dln = (dlr[0] * dlr[0] + dlr[1] * dlr[1] + dlr[2] * dlr[2]).sqrt();
        let dl = [dlr[0] / dln, dlr[1] / dln, dlr[2] / dln];
        let l2 = [dl[0] * dl[0], dl[1] * dl[1], dl[2] * dl[2]];
        let lit = clamp3(mul3(sp.tone, 1.10));
        let shadow = [sp.tone[0] * 0.64, sp.tone[1] * 0.69, sp.tone[2] * 0.83];
        let (mut ax, mut ay) = (vec![0f32; n], vec![0f32; n]);
        grad_of(&f.alpha, w, h, &mut ax, &mut ay);
        let mut lfb = f.height.clone();
        blur(&mut lfb, w, h, (3.0f32).max(w as f32 / 28.0));
        let mut db = f.height.clone();
        blur(&mut db, w, h, 11.0);
        for y in 0..h {
            let rows = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
            for x in 0..w {
                let i = y * w + x;
                let sel = [
                    if dl[0] > 0.0 { pos[i][0] } else { neg[i][0] },
                    if dl[1] > 0.0 { pos[i][1] } else { neg[i][1] },
                    if dl[2] > 0.0 { pos[i][2] } else { neg[i][2] },
                ];
                let rad = l2[0] * sel[0] + l2[1] * sel[1] + l2[2] * sel[2];
                let diffuse = (0.5 + (rad - 0.10) * 1.1).clamp(0.0, 1.0);
                let thick = f.alpha[i].clamp(0.0, 1.0);
                let mixv = (diffuse * 0.78 + (1.0 - rows) * 0.26).clamp(0.0, 1.0);
                let ao = 1.0 - sp.shade * 0.80 * thick * rows.powf(1.3);
                let mut c = [
                    (shadow[0] + (lit[0] - shadow[0]) * mixv) * ao,
                    (shadow[1] + (lit[1] - shadow[1]) * mixv) * ao,
                    (shadow[2] + (lit[2] - shadow[2]) * mixv) * ao,
                ];
                if sp.rim > 0.0 {
                    let edge = (-(ax[i] * lx + ay[i] * ly) * 3.2).clamp(0.0, 1.0) * (1.0 - thick);
                    c[0] += edge * sp.rim * 0.42;
                    c[1] += edge * sp.rim * 0.44;
                    c[2] += edge * sp.rim * 0.47;
                }
                let lf = (lfb[i] / 0.55).clamp(0.0, 1.0);
                let lk = 0.86 + 0.28 * lf;
                c[0] *= lk;
                c[1] *= lk;
                c[2] *= lk;
                let hn = (ht[i] / 0.62).clamp(0.0, 1.0);
                let crest = smoothstep(0.55, 0.95, hn) * diffuse;
                c[0] += crest * 0.08 * 0.95;
                c[1] += crest * 0.08 * 0.97;
                c[2] += crest * 0.08 * 1.0;
                let dk = 1.0 + ((ht[i] - db[i]) * 1.3).clamp(-0.13, 0.08);
                tr[i] = (c[0] * dk).clamp(0.0, 1.0);
                tg[i] = (c[1] * dk).clamp(0.0, 1.0);
                tb[i] = (c[2] * dk).clamp(0.0, 1.0);
            }
        }
    } else if sp.shade > 0.0 {
        for y in 0..h {
            let rows = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
            let fac = 1.0 - sp.shade * rows;
            for x in 0..w {
                let i = y * w + x;
                tr[i] = sp.tone[0] * fac;
                tg[i] = sp.tone[1] * fac;
                tb[i] = sp.tone[2] * fac;
            }
        }
    }
    let mut px = vec![0u8; n * 4];
    for i in 0..n {
        let a = f.alpha[i].clamp(0.0, 1.0);
        if a <= 0.002 {
            continue;
        }
        let j = i * 4;
        px[j] = (tb[i].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
        px[j + 1] = (tg[i].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
        px[j + 2] = (tr[i].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
        px[j + 3] = (a * 255.0 + 0.5) as u8;
    }
    Rgba { w, h, px }
}

fn sprite(s: Spr) -> &'static Rgba {
    SPRITES[s as usize].get_or_init(|| bake_sprite(spr_spec(s)))
}

// ---------------------------------------------------------------- imagens de quadro inteiro / cache geral

static CACHE: OnceLock<Mutex<HashMap<String, &'static Rgba>>> = OnceLock::new();

fn cached_rgba(key: &str, make: impl FnOnce() -> Rgba) -> &'static Rgba {
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut m = map.lock().unwrap();
    if let Some(r) = m.get(key) {
        return *r;
    }
    let r: &'static Rgba = Box::leak(Box::new(make()));
    m.insert(key.to_string(), r);
    r
}

fn grad_color(g: &data::Grad, t: f32) -> [f32; 3] {
    let mp = g.middle_pos.max(1e-6);
    let bp = g.bottom_pos.max(mp + 1e-6);
    if t <= mp {
        lerp3(g.top, g.middle, (t / mp).clamp(0.0, 1.0))
    } else if t <= bp {
        lerp3(g.middle, g.bottom, ((t - mp) / (bp - mp)).clamp(0.0, 1.0))
    } else {
        g.bottom
    }
}

fn rgba_from_rgb(rgb: &[[f32; 3]]) -> Rgba {
    let n = rgb.len();
    let mut px = vec![0u8; n * 4];
    for i in 0..n {
        let j = i * 4;
        px[j] = (rgb[i][2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        px[j + 1] = (rgb[i][1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        px[j + 2] = (rgb[i][0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        px[j + 3] = 255;
    }
    Rgba { w: W, h: H, px }
}

fn bake_gradient(g: &data::Grad) -> Rgba {
    let mut rgb = vec![[0f32; 3]; W * H];
    for y in 0..H {
        let t = lin_t(y, H);
        let c = grad_color(g, t);
        let row = &mut rgb[y * W..y * W + W];
        for p in row.iter_mut() {
            *p = c;
        }
    }
    rgba_from_rgb(&rgb)
}

/// v30 BASE_CALIBRATION: (top_scale, bottom_scale) lerped vertically,
/// fitted to measured header bands; extracted gradients unchanged.
fn base_calibration(base: &str, day: bool) -> Option<([f32; 3], [f32; 3])> {
    match (base, day) {
        ("clear" | "frigid" | "hot" | "mostlyClear", false) => Some(([1.06, 0.94, 0.90], [1.06, 0.94, 0.90])),
        ("partlyCloudy", false) => Some(([0.98, 0.94, 0.88], [0.98, 0.94, 0.88])),
        ("snow", true) => Some(([0.98, 0.86, 0.80], [1.00, 0.95, 0.92])),
        ("heavyRain", true) => Some(([2.00, 1.60, 1.55], [1.15, 1.08, 1.05])),
        ("cloudy", true) => Some(([0.84, 0.83, 0.82], [0.92, 0.90, 0.88])),
        _ => None,
    }
}

fn grad_base(cond: &str, day: bool) -> &'static Rgba {
    // condicoes internas com sufixo de altitude usam a base sem sufixo
    let base = cond
        .strip_suffix("LowAltitude")
        .or_else(|| cond.strip_suffix("MidAltitude"))
        .or_else(|| cond.strip_suffix("HighAltitude"))
        .unwrap_or(cond);
    let base = if base == "sleet" { "wintryMix" } else { base };
    let key = match day {
        true => format!("{base}|True"),
        false => format!("{base}|False"),
    };
    let g = data::gradient(&key).or_else(|| data::gradient("default|None")).unwrap();
    let ck = format!("grad30:{base}:{day}");
    let cal = base_calibration(base, day);
    cached_rgba(&ck, move || match cal {
        None => bake_gradient(&g),
        Some((top, bot)) => {
            let mut rgb = vec![[0f32; 3]; W * H];
            for y in 0..H {
                let t = lin_t(y, H);
                let c = grad_color(&g, t);
                let k = [top[0] * (1.0 - t) + bot[0] * t, top[1] * (1.0 - t) + bot[1] * t, top[2] * (1.0 - t) + bot[2] * t];
                let row = &mut rgb[y * W..y * W + W];
                for p in row.iter_mut() {
                    *p = [c[0] * k[0], c[1] * k[1], c[2] * k[2]];
                }
            }
            rgba_from_rgb(&rgb)
        }
    })
}

fn tint_base(cond: &str, day: bool, tint: [f32; 3]) -> &'static Rgba {
    let key = match day {
        true => format!("{cond}|True"),
        false => format!("{cond}|False"),
    };
    let g = data::gradient(&key).or_else(|| data::gradient("default|None")).unwrap();
    let ck = format!("tint:{cond}:{day}:{:.3}:{:.3}:{:.3}", tint[0], tint[1], tint[2]);
    cached_rgba(&ck, move || {
        let base = bake_gradient(&g);
        let mut rgb = vec![[0f32; 3]; W * H];
        for i in 0..W * H {
            let j = i * 4;
            let r = base.px[j + 2] as f32 / 255.0 * tint[0];
            let gg = base.px[j + 1] as f32 / 255.0 * tint[1];
            let b = base.px[j] as f32 / 255.0 * tint[2];
            rgb[i] = [r, gg, b];
        }
        rgba_from_rgb(&rgb)
    })
}

fn clear_day_base() -> &'static Rgba {
    cached_rgba("clear_day_base", || {
        let g = data::Grad {
            top: [0.0, 71.0 / 255.0, 140.0 / 255.0],
            middle: [46.0 / 255.0, 117.0 / 255.0, 184.0 / 255.0],
            bottom: [108.0 / 255.0, 166.0 / 255.0, 223.0 / 255.0],
            middle_pos: 0.5237,
            bottom_pos: 1.0,
        };
        let mut rng: u64 = 0xc1ea_4da7_0001_0001;
        let lf = fbm(&mut rng, W, H, 3, 3, 0.05, 0.0, 1.6);
        let mut rgb = vec![[0f32; 3]; W * H];
        for y in 0..H {
            let vv = lin_t(y, H);
            let c = grad_color(&g, vv);
            let hz = smoothstep(0.45, 1.0, vv) * 0.10;
            for x in 0..W {
                let i = y * W + x;
                let k = 1.0 + (lf[i] - 0.5) * 0.035;
                rgb[i] = [
                    ((c[0] * k) * (1.0 - hz) + 0.55 * hz).clamp(0.0, 1.0),
                    ((c[1] * k) * (1.0 - hz) + 0.70 * hz).clamp(0.0, 1.0),
                    ((c[2] * k) * (1.0 - hz) + 0.88 * hz).clamp(0.0, 1.0),
                ];
            }
        }
        rgba_from_rgb(&rgb)
    })
}

fn thunder_base(kind: &str, day: bool) -> &'static Rgba {
    let ck = format!("thunder_base:{kind}:{day}");
    cached_rgba(&ck, || {
        let strong = kind == "strongStorms";
        // v30 THUNDER_UNDERLAY_CAL (fitted effective underlay)
        let under: [f32; 3] = match (kind, day) {
            ("strongStorms", true) => [0.22, 0.28, 0.30],
            ("strongStorms", false) => [0.27, 0.31, 0.34],
            ("isolatedThunderstorms", true) => [0.36, 0.42, 0.44],
            ("isolatedThunderstorms", false) => [0.28, 0.31, 0.34],
            (_, true) => [0.30, 0.33, 0.34],
            (_, false) => [0.32, 0.35, 0.37],
        };
        let _ = strong;
        let mut img = vec![under; W * H];
        let band_h = 664.0f32 / DH;
        for y in 0..H {
            let vv = lin_t(y, H);
            let band = (((vv - (1.0 - band_h)) / band_h).clamp(0.0, 1.0)).powf(1.2) * 0.39;
            for x in 0..W {
                let c = &mut img[y * W + x];
                let bc: [f32; 3] = if day { [0.05, 0.06, 0.08] } else { [0.16, 0.18, 0.21] };
                c[0] = c[0] * (1.0 - band) + bc[0] * band;
                c[1] = c[1] * (1.0 - band) + bc[1] * band;
                c[2] = c[2] * (1.0 - band) + bc[2] * band;
            }
        }
        let mut rng: u64 = if day { 0x7a11_0001_0000_0001 } else { 0x7a11_0002_0000_0001 };
        let field = fbm(&mut rng, W, H, 6, 7, 0.10, 0.40, 1.0);
        let e1 = value_noise(&mut rng, W, 4, 7, Some(1));
        let e2 = value_noise(&mut rng, W, 4, 23, Some(1));
        let mut a = vec![0f32; W * H];
        for x in 0..W {
            let edge_y = 480.0 / DH + e1[x] * 0.08 + e2[x] * 0.04;
            for y in 0..H {
                let vv = lin_t(y, H);
                let i = y * W + x;
                let v = smoothstep(0.10, -0.10, vv - edge_y + (field[i] - 0.5) * 0.16);
                a[i] = (v * (0.90 + 0.18 * field[i])).clamp(0.0, 1.0);
            }
        }
        blur(&mut a, W, H, 7.0);
        let mut fb = field.clone();
        blur(&mut fb, W, H, 2.0);
        let (mut gx, mut gy) = (vec![0f32; W * H], vec![0f32; W * H]);
        grad_of(&fb, W, H, &mut gx, &mut gy);
        let main_tone = if day { [0.40, 0.43, 0.44] } else { [0.34, 0.37, 0.38] }; // v30 calibrated
        for y in 0..H {
            let vv = lin_t(y, H);
            for x in 0..W {
                let i = y * W + x;
                let diffuse = (0.5 - gy[i] * 5.0).clamp(0.0, 1.0);
                let m = 0.75 + 0.9 * diffuse * (1.0 - vv);
                let tm = [
                    (main_tone[0] * m + 0.03 * diffuse).clamp(0.0, 1.0),
                    (main_tone[1] * m + 0.035 * diffuse).clamp(0.0, 1.0),
                    (main_tone[2] * m + 0.045 * diffuse).clamp(0.0, 1.0),
                ];
                let aa = a[i];
                let c = &mut img[i];
                c[0] = c[0] * (1.0 - aa) + tm[0] * aa;
                c[1] = c[1] * (1.0 - aa) + tm[1] * aa;
                c[2] = c[2] * (1.0 - aa) + tm[2] * aa;
            }
        }
        rgba_from_rgb(&img)
    })
}

/// Rainbow_Bow (Mica _Bow): 8 slices tiling x=0..640, centreline circle
/// centre (66,-318) r=1057 (design, y from bottom), parent opacity
/// 0.084-0.15 animated -> effective alpha = texture alpha x ~0.13.
/// Colour stops outer->inner measured: pink/pale pink/mint/sky/lavender.
/// No secondary bow. Fixed orientation (apex left), behind clouds/rain.
fn rainbow_bow_rgba() -> &'static Rgba {
    cached_rgba("rainbow_bow", || {
        let slices: [(f32, f32, f32); 8] = [
            (96.0, 739.0, 138.0), (224.0, 729.0, 140.0), (288.0, 716.0, 146.0),
            (352.0, 700.0, 152.0), (416.0, 680.0, 158.0), (480.0, 655.5, 165.0),
            (544.0, 626.0, 174.0), (608.0, 590.5, 187.0),
        ];
        let stops_t = [0.12f32, 0.30, 0.50, 0.70, 0.88];
        let stops: [[f32; 3]; 5] = [
            [1.0, 0.616, 0.827], [0.973, 0.808, 0.827], [0.549, 0.925, 0.878],
            [0.439, 0.780, 0.953], [0.690, 0.616, 0.961],
        ];
        let xs: Vec<f32> = slices.iter().map(|c| c.0).collect();
        let cys: Vec<f32> = slices.iter().map(|c| c.1).collect();
        let hs: Vec<f32> = slices.iter().map(|c| c.2).collect();
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            let ypix = DH - y as f32 / S;
            for x in 0..W {
                let xpix = x as f32 / S;
                let cy = interp1(xpix, &xs, &cys);
                let hh = interp1(xpix, &xs, &hs);
                let t = 1.0 - (ypix - (cy - hh / 2.0)) / hh;
                let prof = smoothstep(0.05, 0.32, t) * (1.0 - smoothstep(0.68, 0.90, t));
                let a = (0.13 * prof).clamp(0.0, 1.0);
                if a <= 0.001 { continue; }
                let tt = t.clamp(0.0, 1.0);
                let mut c = [0f32; 3];
                for k in 0..3 {
                    let ys: Vec<f32> = stops.iter().map(|s| s[k]).collect();
                    c[k] = interp1(tt, &stops_t, &ys);
                }
                let j = (y * W + x) * 4;
                px[j] = (c[2] * a * 255.0 + 0.5) as u8;
                px[j + 1] = (c[1] * a * 255.0 + 0.5) as u8;
                px[j + 2] = (c[0] * a * 255.0 + 0.5) as u8;
                px[j + 3] = (a * 255.0 + 0.5) as u8;
            }
        }
        Rgba { w: W, h: H, px }
    })
}

fn rain_tile_rgba() -> &'static Rgba {
    cached_rgba("rain_tile", || {
        let mut rng: u64 = 0x7a1e_0001_0000_0001;
        let n = fbm(&mut rng, W, H, 90, 2, 0.02, 0.2, 6.0);
        let mut s = vec![0f32; W * H];
        for i in 0..W * H {
            s[i] = ((n[i] - 0.60) / 0.40).clamp(0.0, 1.0);
        }
        blur(&mut s, W, H, 1.6);
        let mut px = vec![0u8; W * H * 4];
        for i in 0..W * H {
            let a = s[i].clamp(0.0, 1.0);
            let j = i * 4;
            let v = (a * 255.0 + 0.5) as u8;
            px[j] = v;
            px[j + 1] = v;
            px[j + 2] = v;
            px[j + 3] = v;
        }
        Rgba { w: W, h: H, px }
    })
}

// ---------------------------------------------------------------- estado por janela

#[derive(Default)]
pub struct SkyPhotos {
    source: Option<ID2D1RenderTarget>,
    bitmaps: HashMap<u16, Option<ID2D1Bitmap>>,
    last: Option<(Sky, bool)>,
    prev: Option<(Sky, bool)>,
    t_change: f32,
    star_state: Option<(usize, u32, i32)>,
}

#[derive(Clone, Copy)]
struct Canvas {
    area: RectF,
    s: f32,
    x0: f32,
    wext: f32,
    xoff_ext: f32,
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
    #[inline]
    fn px_ext(&self, xe: f32) -> f32 {
        self.area.left + xe * self.s
    }
    #[inline]
    fn kx(&self) -> f32 {
        self.wext / DW
    }
}

/// SwiftUI Animation.easeInOut: bezier cubico (0.42, 0, 0.58, 1)
fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..40 {
        let u = (lo + hi) * 0.5;
        let x = 3.0 * (1.0 - u) * (1.0 - u) * u * 0.42 + 3.0 * (1.0 - u) * u * u * 0.58 + u * u * u;
        if x < t {
            lo = u;
        } else {
            hi = u;
        }
    }
    let u = (lo + hi) * 0.5;
    3.0 * (1.0 - u) * u * u + u * u * u
}

// chaves de bitmap (u16)
const KEY_BASE: u16 = 100; // 100..155 (28 condicoes x dia/noite)
const KEY_EXTRA: u16 = 158;
const KEY_SUN: u16 = 200;
const KEY_THUNDER: u16 = 201; // 201..204
const KEY_RAIN_TILE: u16 = 205;
const KEY_RAINBOW: u16 = 206;
const KEY_STARS: u16 = 210; // 210..241 (4 condicoes x 8 quadros)
const KEY_MOON: u16 = 245;

fn cond_key_index(cond: &str) -> u16 {
    match cond {
        "clear" => 0,
        "mostlyClear" => 1,
        "partlyCloudyLowAltitude" => 2,
        "cloudyLowAltitude" => 3,
        "mostlyCloudyLowAltitude" => 4,
        "foggy" => 5,
        "drizzle" => 6,
        "freezingDrizzle" => 7,
        "freezingRain" => 8,
        "rain" => 9,
        "heavyRain" => 10,
        "wintryMix" => 11,
        "flurries" => 12,
        "snow" => 13,
        "thunderstorms" => 14,
        "strongStorms" => 15,
        "unknown" => 16,
        "sunShowers" => 17,
        "sunFlurries" => 18,
        "scatteredThunderstorms" => 19,
        "hurricane" => 20,
        "tropicalStorm" => 21,
        "blizzard" => 22,
        "blowingSnow" => 23,
        "haze" => 24,
        "smoky" => 25,
        "blowingDust" => 26,
        _ => 27,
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

    fn blit(&mut self, target: &ID2D1RenderTarget, key: u16, make: impl FnOnce() -> &'static Rgba, dst: RectF, opacity: f32, clip: &RectF) {
        if dst.right <= clip.left || dst.left >= clip.right || dst.bottom <= clip.top || dst.top >= clip.bottom {
            return;
        }
        if let Some(bmp) = self.bitmap_key(target, key, make) {
            unsafe {
                let _ = target.DrawBitmap(&bmp, Some(&dst), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    /// desenha uma imagem de quadro inteiro esticada por toda a largura da area (base de ceu)
    fn full(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, key: u16, r: &'static Rgba, opacity: f32) {
        let dst = crate::rf(cv.area.left, cv.y(DH), cv.area.right, cv.y(DH) + DH * cv.s);
        self.blit(target, key, || r, dst, opacity, &cv.area);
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
        let l = cv.x(cx_d) - w_d * cv.s * 0.5;
        let t = cv.y(top_y_d);
        let dst = crate::rf(l, t, l + w_d * cv.s, t + h_d * cv.s);
        self.blit(target, key, make, dst, opacity, &cv.area);
    }

    fn spr(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, s: Spr, cx_d: f32, top_y_d: f32, opacity: f32) {
        let (w_d, h_d) = field_dims(spr_spec(s).field);
        self.draw_rgba(target, cv, s as u16, || sprite(s), cx_d, top_y_d, w_d, h_d, opacity);
    }

    fn spr_sized(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, s: Spr, cx_d: f32, top_y_d: f32, w_d: f32, h_d: f32, opacity: f32) {
        self.draw_rgba(target, cv, s as u16, || sprite(s), cx_d, top_y_d, w_d, h_d, opacity);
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
        let wext = (w / s).max(DW);
        let xoff_ext = if wext > DW { (wext - DW) * 0.5 } else { 0.0 };
        let cv = Canvas { area, s, x0, wext, xoff_ext };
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

    /// desenha uma condicao interna pelo nome (usado por testes/visualizacao)
    pub fn draw_named(&mut self, target: &ID2D1RenderTarget, area: RectF, cond: &str, day: bool, seconds: f32) {
        let w = area.right - area.left;
        let h = area.bottom - area.top;
        let s = if h < 240.0 || w < 420.0 { (w / DW).max(0.02) } else { 1.0 };
        let x0 = if w <= DW * s { area.left } else { area.left + (w - DW * s) * 0.5 };
        let wext = (w / s).max(DW);
        let xoff_ext = if wext > DW { (wext - DW) * 0.5 } else { 0.0 };
        let cv = Canvas { area, s, x0, wext, xoff_ext };
        unsafe {
            let _ = target.PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        self.scene_cond(target, &cv, cond, day, seconds);
        unsafe {
            let _ = target.PopAxisAlignedClip();
        }
    }

    fn base_key(cond: &str, day: bool) -> u16 {
        KEY_BASE + cond_key_index(cond) * 2 + if day { 1 } else { 0 }
    }

    fn scene(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, sky: Sky, day: bool, secs: f32) {
        self.scene_cond(target, cv, cond_of(sky), day, secs);
    }

    fn scene_cond(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, cond: &str, day: bool, secs: f32) {
        let ptone = if day { 1.0f32 } else { 0.62f32 };
        match cond {
            "clear" => {
                if day {
                    let base = clear_day_base();
                    self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.spr(target, cv, Spr::CirrusClearA, 380.0, 1080.0, 0.07);
                    for (top, op) in [(560.0f32, 0.03f32), (430.0, 0.04), (300.0, 0.05), (185.0, 0.06)] {
                        self.spr(target, cv, Spr::CirrusClearB, 320.0, top, op);
                    }
                } else {
                    let base = grad_base("clear", false);
                    self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                    self.stars_vfx(target, cv, 0, secs, true);
                    self.meteor(target, cv, secs);
                    self.moon(target, cv, 535.0, 1015.0, 215.0, 0.92, true);
                }
            }
            "mostlyClear" => {
                let base = grad_base("mostlyClear", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    self.rainbow_bow(target, cv, secs);
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cirrus_layers(target, cv, 3, 0.8);
                } else {
                    self.stars_vfx(target, cv, 1, secs, true);
                    self.moon(target, cv, 535.0, 1015.0, 215.0, 0.68, true);
                    self.cirrus_layers(target, cv, 3, 0.25);
                }
            }
            "partlyCloudyLowAltitude" | "partlyCloudyMidAltitude" | "partlyCloudyHighAltitude" => {
                let high = cond.ends_with("HighAltitude");
                if day {
                    let base = grad_base("partlyCloudy", true);
                    self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    if high {
                        self.cirrus_layers(target, cv, 4, 0.8);
                    } else {
                        self.cirrus_layers(target, cv, 2, 0.8);
                        self.cumulus_stack(target, cv, [1100.0, 1200.0, 1280.0], StackKind::Blue, 0.0);
                        fill_rect(target, cv.area, col(0.0, 0.4975, 1.0, 0.05));
                    }
                } else if cond == "partlyCloudyLowAltitude" {
                    // cena calibrada partly_night (Ventura): base matizada, estrelas, cirros e cumulos noturnos
                    let base = tint_base("partlyCloudy", false, [0.98, 0.94, 0.88]);
                    self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                    self.stars_vfx(target, cv, 2, secs, false);
                    self.cirrus_layers(target, cv, 2, 0.25);
                    self.cumulus_stack(target, cv, [1100.0, 1200.0, 1280.0], StackKind::PartlyNight, 0.0);
                } else {
                    let base = grad_base("partlyCloudy", false);
                    self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                    if !high {
                        self.stars_vfx(target, cv, 2, secs, true);
                        self.moon(target, cv, 535.0, 1015.0, 215.0, 0.68, true);
                    }
                    if high {
                        self.cirrus_layers(target, cv, 4, 0.25);
                    } else {
                        self.cirrus_layers(target, cv, 2, 0.25);
                        self.cumulus_stack(target, cv, [1100.0, 1200.0, 1280.0], StackKind::PartlyNight, 0.0);
                    }
                }
            }
            "mostlyCloudyLowAltitude" | "mostlyCloudyMidAltitude" | "mostlyCloudyHighAltitude" => {
                let high = cond.ends_with("HighAltitude");
                let base = grad_base("mostlyCloudy", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cirrus_layers(target, cv, 3, 0.8);
                    if high {
                        self.cirrus_layers(target, cv, 2, 0.8);
                        self.spr(target, cv, Spr::CloudyBg45, 838.0, 1140.0, 1.0);
                    } else {
                        self.spr(target, cv, Spr::CloudyBg88, 838.0, 1140.0, 1.0);
                        self.cumulus_stack(target, cv, [1200.0, 1200.0, 1400.0], StackKind::Blue9608, 0.0);
                        fill_rect(target, cv.area, col(0.5, 0.8333, 1.0, 0.10));
                    }
                } else {
                    self.stars_vfx(target, cv, 3, secs, false);
                    self.cirrus_layers(target, cv, 3, 0.25);
                    if high {
                        self.cirrus_layers(target, cv, 2, 0.25);
                        self.spr(target, cv, Spr::CloudyBg30, 838.0, 1140.0, 1.0);
                    } else {
                        self.spr(target, cv, Spr::CloudyBg55, 838.0, 1140.0, 1.0);
                        self.cumulus_stack(target, cv, [1200.0, 1200.0, 1400.0], StackKind::NightSS, 0.0);
                    }
                }
            }
            "cloudyLowAltitude" | "cloudyMidAltitude" | "cloudyHighAltitude" => {
                let high = cond.ends_with("HighAltitude");
                let base = grad_base("cloudy", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    if high {
                        self.cirrus_layers(target, cv, 6, 0.8);
                        self.spr(target, cv, Spr::CloudyBg45, 838.0, 1140.0, 1.0);
                    } else {
                        self.spr(target, cv, Spr::CloudyBg88, 838.0, 1140.0, 1.0);
                        self.cumulus_stack(target, cv, [1200.0, 1200.0, 1400.0], StackKind::CloudyDay, 0.0);
                    }
                } else if high {
                    self.cirrus_layers(target, cv, 6, 0.25);
                    self.spr(target, cv, Spr::CloudyBg30, 838.0, 1140.0, 1.0);
                } else {
                    self.spr(target, cv, Spr::CloudyBg45, 838.0, 1140.0, 1.0);
                    self.cumulus_stack(target, cv, [1200.0, 1200.0, 1400.0], StackKind::Night22, 0.0);
                }
            }
            "foggy" | "blowingDust" | "smoky" | "haze" => {
                // v30 PATCH_CALIBRATION base_scale
                let bs: [f32; 3] = match (cond, day) {
                    ("foggy", true) => [0.52, 0.55, 0.58],
                    ("foggy", false) => [0.62, 0.65, 0.70],
                    ("haze", true) => [0.85, 0.88, 0.90],
                    ("haze", false) => [0.70, 0.70, 0.72],
                    ("smoky", true) => [1.04, 1.02, 1.00],
                    ("smoky", false) => [0.72, 0.72, 0.74],
                    ("blowingDust", true) => [0.88, 0.82, 0.74],
                    _ => [0.80, 0.80, 0.82],
                };
                let base = tint_base(cond, day, bs);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.patch_scene(target, cv, cond, day);
            }
            "drizzle" | "freezingDrizzle" => {
                let base = grad_base(cond, day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                let sp = if day { Spr::DrizzleDay } else { Spr::DrizzleNight };
                self.spr(target, cv, sp, 320.0, 1160.0, 1.0);
                self.rain(target, cv, secs, RAIN_DRIZZLE, 0.0, ptone);
            }
            "rain" | "freezingRain" => {
                let base = grad_base("rain", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.rain_tile(target, cv, 0.04);
                self.rain(target, cv, secs, RAIN_RAIN, 0.0, ptone);
            }
            "heavyRain" => {
                let base = grad_base("heavyRain", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.rain_tile(target, cv, 0.12);
                self.rain(target, cv, secs, RAIN_HEAVY, 0.0, ptone);
            }
            "wintryMix" => {
                let base = grad_base("wintryMix", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.rain(target, cv, secs, RAIN_WINTRY, 0.0, 1.0);
                self.snow(target, cv, secs, SNOW_WINTRY, 1.0);
            }
            "flurries" => {
                let base = grad_base("flurries", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.background_glow(target, cv, 0.16);
                self.snow(target, cv, secs, SNOW_FLURRIES, ptone);
            }
            "snow" => {
                let base = grad_base("snow", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.snow(target, cv, secs, SNOW_SNOW, ptone);
            }
            "heavySnow" => {
                let base = grad_base("heavySnow", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.background_glow(target, cv, if day { 0.20 } else { 0.26 });
                self.snow(target, cv, secs, SNOW_HEAVY, ptone);
            }
            "sunShowers" => {
                let base = grad_base("sunShowers", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    self.rainbow_bow(target, cv, secs);
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cirrus_layers(target, cv, 3, 0.8);
                    self.rain(target, cv, secs, RAIN_SCATTERED, 0.0, 1.0);
                } else {
                    self.rain(target, cv, secs, RAIN_SHOWERS, 0.0, ptone);
                }
            }
            "sunFlurries" => {
                let base = grad_base("sunFlurries", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cirrus_layers(target, cv, 3, 0.8);
                } else {
                    self.background_glow(target, cv, 0.16);
                }
                self.snow(target, cv, secs, SNOW_SUNFLURRIES, ptone);
            }
            "scatteredThunderstorms" => {
                if day {
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cumulus_stack(target, cv, [1150.0, 1220.0, 1300.0], StackKind::Storm, 0.0);
                    for i in 0..2u32 {
                        let fx = 80.0 + h2(i, 881) * 480.0;
                        let pulse = 0.4 + 0.6 * (0.5 + 0.5 * (secs * (1.9 + i as f32 * 0.7) + i as f32 * 2.1).sin());
                        self.spr(target, cv, Spr::Flicker, fx, 1180.0, 0.10 * pulse);
                    }
                    self.rain_tile(target, cv, 0.05);
                    self.cluster_rain(target, cv, secs, 45.0, 10.0, 0.0, 0.3, 0.3234);
                } else {
                    self.thunderstorm(target, cv, cond, day, secs);
                }
            }
            "hurricane" => {
                let base = grad_base("hurricane", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.spr(target, cv, Spr::HurricaneBand, 320.0, 1160.0, 1.0);
                for i in 0..5u32 {
                    let cx = h2(i, 911) * 640.0;
                    let top = 800.0 + h2(i, 912) * 450.0;
                    self.spr_sized(target, cv, Spr::PatchBlack, cx, top, 640.0, 640.0, 0.25);
                }
            }
            "tropicalStorm" => {
                let base = grad_base("tropicalStorm", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.spr(target, cv, Spr::TropicalBand, 320.0, 1180.0, 1.0);
                self.rain_tile(target, cv, 0.12);
                self.cluster_rain(target, cv, secs, 200.0, 40.0, -0.55, 0.3, 0.3234);
            }
            "thunderstorms" | "isolatedThunderstorms" | "strongStorms" => {
                self.thunderstorm(target, cv, cond, day, secs);
            }
            // approximate conditions (coverage.md: no real-device truth; cell tables only)
            "hail" => {
                self.thunderstorm(target, cv, "strongStorms", day, secs);
                self.rain(target, cv, secs, RAIN_HAIL, 0.0, 1.0);
            }
            "sleet" => {
                let base = grad_base("wintryMix", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.rain(target, cv, secs, RAIN_WINTRY, 0.0, 1.0);
                self.snow(target, cv, secs, SNOW_WINTRY, 1.0);
            }
            "blizzard" => {
                let base = grad_base("heavySnow", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.snow(target, cv, secs, SNOW_HEAVY, ptone);
                self.rain(target, cv, secs, RAIN_BLOWING_SNOW, -0.85, 1.0);
            }
            "blowingSnow" => {
                let base = grad_base("snow", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.snow(target, cv, secs, SNOW_SNOW, ptone);
                self.rain(target, cv, secs, RAIN_BLOWING_SNOW, -0.85, 1.0);
            }
            "tornado" => {
                // WeatherCondition外・内部写像なし (coverage.md); hurricane近似+斜めcluster
                let base = grad_base("hurricane", day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                self.spr(target, cv, Spr::HurricaneBand, 320.0, 1160.0, 1.0);
                self.cluster_rain(target, cv, secs, 200.0, 40.0, -0.85, 0.3, 0.3234);
            }
            "frigid" | "hot" => {
                let base = grad_base(cond, day);
                self.full(target, cv, Self::base_key(cond, day), base, 1.0);
                if day {
                    self.sun(target, cv, 110.0, 1078.0, 32.8, 1.0, 1.0);
                    self.cirrus_layers(target, cv, 3, 0.8);
                } else {
                    self.stars_vfx(target, cv, 0, secs, true);
                    self.moon(target, cv, 535.0, 1015.0, 215.0, 0.92, true);
                }
            }
            _ => {
                let base = grad_base("default", false);
                self.full(target, cv, Self::base_key("unknown", day), base, 1.0);
            }
        }
    }

    fn cirrus_layers(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, n: usize, op: f32) {
        let sp = if op > 0.5 { Spr::CirrusDay } else { Spr::CirrusNight };
        for i in 0..n {
            let x = 320.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 150.0;
            let top = 1180.0 - i as f32 * 70.0;
            self.spr(target, cv, sp, x, top, op);
        }
    }

    fn cumulus_stack(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, tops: [f32; 3], kind: StackKind, xoff: f32) {
        let (layers, fringe, nlayers): ([Spr; 3], Spr, usize) = match kind {
            StackKind::Blue => ([Spr::OneBlue, Spr::TwoBlue, Spr::ThreeBlue], Spr::FringeBlue, 3),
            StackKind::Blue9608 => ([Spr::OneBlue9608, Spr::TwoBlue9608, Spr::ThreeBlue9608], Spr::FringeBlue, 3),
            StackKind::PartlyNight => ([Spr::OnePartlyNight, Spr::TwoPartlyNight, Spr::ThreePartlyNight], Spr::FringeNeutralFull, 3),
            StackKind::NightSS => ([Spr::OneNightSS, Spr::TwoNightSS, Spr::ThreeNightSS], Spr::FringeNeutralDim, 3),
            StackKind::Night22 => ([Spr::OneNight22, Spr::TwoNight22, Spr::ThreeNight22], Spr::FringeNeutralDim, 3),
            StackKind::CloudyDay => ([Spr::OneCloudyDay, Spr::TwoCloudyDay, Spr::ThreeCloudyDay], Spr::FringeNeutralFull, 3),
            StackKind::Storm => ([Spr::OneStorm, Spr::TwoStorm, Spr::OneStorm], Spr::FringeStorm, 2),
        };
        let specs: [(f32, f32, f32, u32); 3] = [(90.0, 768.0, 384.0, 21), (384.0, 768.0, 384.0, 15), (197.0, 1024.0, 512.0, 21)];
        for li in 0..nlayers {
            let (cx, w_d, h_d, n_fringe) = specs[li];
            let top = tops[li];
            self.spr(target, cv, layers[li], cx + xoff, top, 1.0);
            for j in 0..n_fringe {
                let id = (li as u32) * 100 + j as u32 + fringe_salt(kind);
                let fx = cx + xoff + (h2(id, 701) * 2.0 - 1.0) * w_d * 0.42;
                let fy = top - h_d * (0.30 + 0.42 * h2(id, 702));
                let sc = 0.75 + 0.5 * h2(id, 703);
                let fw = 256.0 * sc;
                let fop = match kind {
                    StackKind::PartlyNight | StackKind::Night22 => 0.36,
                    StackKind::NightSS => 0.32,
                    StackKind::CloudyDay => 0.85,
                    _ => 0.55,
                };
                self.spr_sized(target, cv, fringe, fx, fy, fw, fw, fop);
            }
        }
    }

    fn patch_scene(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, cond: &str, day: bool) {
        let (sp, color): (Spr, [f32; 3]) = match (cond, day) {
            ("foggy", true) => (Spr::PatchFogDay, [0.36, 0.42, 0.48]),
            ("foggy", false) => (Spr::PatchFogNight, [0.5177 * 0.55, 0.5793 * 0.55, 0.620 * 0.55]),
            ("blowingDust", true) => (Spr::PatchDustDay, [0.6 * 0.95, 0.519 * 0.95, 0.42 * 0.95]),
            ("blowingDust", false) => (Spr::PatchDustNight, [0.5 * 0.55, 0.4523 * 0.55, 0.435 * 0.55]),
            ("smoky", true) => (Spr::PatchSmokeDay, [0.7941 * 0.92, 0.7826 * 0.92, 0.7615 * 0.92]),
            ("smoky", false) => (Spr::PatchSmokeNight, [0.4998 * 0.55, 0.4648 * 0.55, 0.4587 * 0.55]),
            ("haze", true) => (Spr::PatchHazeDay, [0.8941 * 0.80, 0.9243 * 0.80, 0.9249 * 0.80]),
            _ => (Spr::PatchHazeNight, [0.4525 * 0.55, 0.4529 * 0.55, 0.4416 * 0.55]),
        };
        let salt = match cond {
            "foggy" => 801u32,
            "blowingDust" => 802,
            "smoky" => 803,
            _ => 804,
        } + if day { 0 } else { 50 };
        for i in 0..8u32 {
            let sc = 1.5 + (h2(i, salt) * 2.0 - 1.0) * 0.75;
            let cx = -160.0 + h2(i, salt + 1) * 960.0;
            let top = 200.0 + h2(i, salt + 2) * 850.0;
            let d = 512.0 * sc;
            self.spr_sized(target, cv, sp, cx, top, d, d, 0.3);
        }
        if day && (cond == "foggy" || cond == "haze") {
            fill_rect(target, cv.area, col(0.0, 0.0, 0.0, 0.1));
        }
        // veu horizontal mais denso perto do chao (base da tela)
        unsafe {
            let a_at = |vv: f32| smoothstep(0.35, 1.0, vv) * 0.08; // v30 veil
            let vs = [0.0f32, 0.35, 0.5, 0.65, 0.8, 0.9, 1.0];
            let stops: Vec<(f32, Cor)> = vs.iter().map(|&v| (v, col(color[0], color[1], color[2], a_at(v)))).collect();
            if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.y(DH)), pt(cv.area.left, cv.y(0.0))) {
                let _ = target.FillRectangle(&cv.area, &br);
            }
        }
    }

    fn rainbow_bow(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32) {
        // parent opacity keyframes 0.084-0.15, 37 s autoreverse (mean 0.13 baked)
        let ph = (secs.rem_euclid(74.0) / 37.0).min(2.0);
        let tri = if ph <= 1.0 { ph } else { 2.0 - ph };
        let op = (0.084 + (0.15 - 0.084) * tri) / 0.13;
        let r = rainbow_bow_rgba();
        self.full(target, cv, KEY_RAINBOW, r, op.clamp(0.0, 1.0));
    }

    fn rain_tile(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, opacity: f32) {
        let r = rain_tile_rgba();
        let dst = crate::rf(cv.area.left, cv.y(DH), cv.area.right, cv.y(DH) + DH * cv.s);
        self.blit(target, KEY_RAIN_TILE, || r, dst, opacity, &cv.area);
    }
}

#[derive(Clone, Copy)]
enum StackKind {
    Blue,
    Blue9608,
    PartlyNight,
    NightSS,
    Night22,
    CloudyDay,
    Storm,
}
fn fringe_salt(k: StackKind) -> u32 {
    match k {
        StackKind::Storm => 900,
        StackKind::PartlyNight => 910,
        StackKind::NightSS => 920,
        StackKind::Night22 => 930,
        StackKind::CloudyDay => 940,
        StackKind::Blue9608 => 950,
        StackKind::Blue => 960,
    }
}

// ---------------------------------------------------------------- primitivas de desenho

fn lin_brush(target: &ID2D1RenderTarget, stops: &[(f32, Cor)], a: Ponto, b: Ponto) -> Option<ID2D1LinearGradientBrush> {
    unsafe {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: *c }).collect();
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

// ---------------------------------------------------------------- sol, lua, estrelas, meteoro

const SUN_HALF_DESIGN: f32 = 640.0; // meia-largura do sprite de brilho do sol (em unidades de desenho)
const DISCS: [(f32, f32, f32, f32); 5] = [(218.0, 217.0, 47.0, 0.10), (291.0, 326.0, 72.0, 0.09), (335.0, 384.0, 38.0, 0.06), (409.0, 493.0, 81.0, 0.07), (587.0, 766.0, 60.0, 0.035)];

fn hsv_arc_rgb(hue: f32) -> [f32; 3] {
    let h6 = (hue * 6.0).rem_euclid(6.0);
    let f = h6 - h6.floor();
    let seg = h6.floor() as usize;
    let p_ = 0.45f32;
    let q_ = 1.0 - 0.55 * f;
    let u_ = 0.45 + 0.55 * f;
    let pick = |arr: [f32; 6]| arr[seg.min(5)];
    [
        pick([1.0, q_, p_, p_, u_, 1.0]),
        pick([u_, 1.0, 1.0, q_, p_, p_]),
        pick([p_, p_, u_, 1.0, 1.0, q_]),
    ]
}

/// gera o sprite local do brilho branco do sol + arco iris (sem o halo quente), centrado em (0,0)
/// com raio util ate ~600 unidades de desenho; sintetiza as camadas em RGBA premultiplicado.
fn bake_sun_glow(ray_angle: f32, arc_scale: f32) -> Rgba {
    let np = (SUN_HALF_DESIGN * 2.0 * S).round() as usize; // 960
    let half = np as f32 * 0.5;
    let inv_s = 1.0 / S;
    // ruido angular dos raios
    let mut rng: u64 = 0x5a17_9001_0000_0001;
    let rn = value_noise(&mut rng, 512, 8, 48, Some(1));
    let ray_noise: Vec<f32> = (0..512)
        .map(|x| {
            let mut s = 0.0f32;
            for k in -12..=12isize {
                s += rn[((x as isize + k).clamp(0, 511)) as usize];
            }
            s / 25.0
        })
        .collect();
    let nxs: Vec<f32> = (0..512).map(|i| i as f32 / 511.0).collect();
    let peak_ang = (90.0 - ray_angle).to_radians();
    let r_bw = 78.0f32;
    let r0 = 340.0 - r_bw * 0.5;
    let mut px = vec![0u8; np * np * 4];
    for y in 0..np {
        let dy_design = (y as f32 + 0.5 - half) * inv_s;
        for x in 0..np {
            let dx_design = (x as f32 + 0.5 - half) * inv_s;
            let r = (dx_design * dx_design + dy_design * dy_design).sqrt();
            if r > 640.0 {
                continue;
            }
            let ang = dy_design.atan2(dx_design);
            let rays = interp1((ang + std::f32::consts::PI) / (2.0 * std::f32::consts::PI), &nxs, &ray_noise);
            let ray_glow = (-r / 340.0).exp() * smoothstep(0.50, 0.95, rays) * 0.05;
            let halo = (-((r - 215.0) / 55.0).powi(2)).exp() * 0.06;
            let spike = (-(2.0 * ang).sin().abs() * 14.0).exp() * (-r / 150.0).exp() * 0.16 * smoothstep(18.0, 55.0, r);
            let fade = 1.0 - smoothstep(600.0, 638.0, r);
            let glow = ((1.94 * (-r / 65.0).exp() + halo * 0.5 + ray_glow + spike * 0.625) * fade).clamp(0.0, 1.0);
            // arco
            let t = (r - r0) / r_bw;
            let band = (-((t - 0.5) / 0.34).powi(2)).exp();
            let quad = 0.65 + 0.35 * (ang - peak_ang).cos().clamp(0.0, 1.0).powf(1.5);
            let hue = 0.78 * (1.0 - t.clamp(0.0, 1.0));
            let arc_a = (band * quad * 0.10 * arc_scale * fade).clamp(0.0, 1.0);
            let c_arc = hsv_arc_rgb(hue);
            let c_glow = [1.0f32, 0.995, 0.98];
            let (g, a) = (glow, arc_a);
            // img*(1-g)*c_g + g*c_g  seguido de (1-a) e arco
            let k = (1.0 - g) * (1.0 - a);
            let om_r = c_glow[0] * g * (1.0 - a) + c_arc[0] * a;
            let om_g = c_glow[1] * g * (1.0 - a) + c_arc[1] * a;
            let om_b = c_glow[2] * g * (1.0 - a) + c_arc[2] * a;
            let alpha = 1.0 - k;
            if alpha <= 0.002 {
                continue;
            }
            let j = (y * np + x) * 4;
            px[j] = (om_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            px[j + 1] = (om_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            px[j + 2] = (om_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            px[j + 3] = (alpha * 255.0 + 0.5) as u8;
        }
    }
    Rgba { w: np, h: np, px }
}

impl SkyPhotos {
    #[allow(clippy::too_many_arguments)]
    fn sun(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, cx_d: f32, cy_d: f32, ray_angle: f32, iris_scale: f32, arc_scale: f32) {
        let sx = cv.x(cx_d);
        let sy = cv.area.top + (DH - cy_d) * cv.s;
        unsafe {
            // halo quente: 0.481 exp(-r/423) rumo a (1, 0.890, 0.829)
            let radii: [f32; 21] = [0.0, 10.0, 20.0, 35.0, 50.0, 70.0, 95.0, 125.0, 160.0, 200.0, 250.0, 310.0, 380.0, 460.0, 550.0, 660.0, 800.0, 980.0, 1200.0, 1500.0, 2000.0];
            let rmax = 2000.0f32;
            let stops: Vec<(f32, Cor)> = radii.iter().map(|&r| (r / rmax, col(1.0, 0.890, 0.829, (0.481 * (-r / 423.0).exp()).min(1.0)))).collect();
            if let Some(br) = rad_brush(target, &stops, pt(sx, sy), rmax * cv.s) {
                let _ = target.FillEllipse(&ell(pt(sx, sy), rmax * cv.s, rmax * cv.s), &br);
            }
        }
        // sprite local: nucleo branco + halo + raios + arco
        let ck = format!("sunglow:{ray_angle:.2}:{arc_scale:.3}");
        let sp = cached_rgba(&ck, move || bake_sun_glow(ray_angle, arc_scale));
        let half_px_design = SUN_HALF_DESIGN * cv.s;
        let dst = crate::rf(sx - half_px_design, sy - half_px_design, sx + half_px_design, sy + half_px_design);
        self.blit(target, KEY_SUN, || sp, dst, 1.0, &cv.area);
        // reflexos em disco e mancha violeta (eixo gira com rayAngle)
        let da = (ray_angle - 32.8).to_radians();
        let (cd, sd) = (da.cos(), da.sin());
        let flare_pos = |gx: f32, gy_top: f32| -> (f32, f32) {
            let ox = gx - 110.0;
            let oy = gy_top - 58.0;
            (cx_d + ox * cd + oy * sd, (DH - cy_d) - ox * sd + oy * cd)
        };
        unsafe {
            for &(gx_d, gy_top_d, size_d, peak) in DISCS.iter() {
                let (fx, fy_top) = flare_pos(gx_d, gy_top_d);
                let gx = cv.x(fx);
                let gy = cv.area.top + fy_top * cv.s;
                let rad_d = size_d * 0.8;
                let nst = 14;
                let mut stops = Vec::with_capacity(nst);
                for k in 0..=nst {
                    let u = k as f32 / nst as f32;
                    let d = u * rad_d;
                    let ring = (-((d - size_d * 0.5) / (size_d * 0.08)).powi(2)).exp();
                    let fill = smoothstep(size_d * 0.5, size_d * 0.30, d);
                    let a = (peak * iris_scale * (fill * 0.85 + ring * 0.35)).clamp(0.0, 1.0);
                    stops.push((u, col(0.85, 0.90, 1.0, a)));
                }
                if let Some(br) = rad_brush(target, &stops, pt(gx, gy), rad_d * cv.s) {
                    let _ = target.FillEllipse(&ell(pt(gx, gy), rad_d * cv.s, rad_d * cv.s), &br);
                }
            }
            let (fx, fy_top) = flare_pos(187.0, 171.0);
            let gx = cv.x(fx);
            let gy = cv.area.top + fy_top * cv.s;
            let rad_d = 45.2; // ~3.47 sigma
            let nst = 10;
            let mut stops = Vec::with_capacity(nst + 1);
            for k in 0..=nst {
                let u = k as f32 / nst as f32;
                let d = u * rad_d;
                let a = (0.16 * iris_scale * (-(d / 13.0).powi(2)).exp()).clamp(0.0, 1.0);
                stops.push((u, col(0.62, 0.60, 1.0, a)));
            }
            if let Some(br) = rad_brush(target, &stops, pt(gx, gy), rad_d * cv.s) {
                let rx = 1.9 * rad_d * cv.s;
                let ry = rad_d * cv.s;
                let _ = target.FillEllipse(&ell(pt(gx, gy), rx, ry), &br);
            }
        }
    }
}

// ---- lua

struct MoonNoise {
    maria: Vec<f32>,
    craters: Vec<f32>,
}
static MOON_NOISE: OnceLock<MoonNoise> = OnceLock::new();
const MW: usize = DW as usize; // 640
const MH: usize = DH as usize; // 1136

fn moon_noise() -> &'static MoonNoise {
    MOON_NOISE.get_or_init(|| {
        let mut r1: u64 = 0x2026_1218_0000_0001;
        let maria = fbm(&mut r1, MW, MH, 7, 4, 0.05, 0.15, 1.0);
        let mut r2: u64 = 0x2026_1219_0000_0001;
        let craters = fbm(&mut r2, MW, MH, 26, 3, 0.0, 0.55, 1.0);
        MoonNoise { maria, craters }
    })
}

const MOON_CX_PX: f32 = 535.0;
const MOON_CY_PX: f32 = DH - 1015.0;

fn moon_disk_rgba(phase: f32, waxing: bool, sprite_d: f32) -> Rgba {
    // resolucao 1:1 em unidades de desenho (disco nitido em s=1)
    let np = sprite_d.round().max(8.0) as usize + 2;
    let half = np as f32 * 0.5;
    let disk_r = sprite_d * 0.505 * 0.5;
    let nz = moon_noise();
    let phase = phase.clamp(0.0, 1.0);
    let side = if waxing { 1.0f32 } else { -1.0f32 };
    let tone = [0.82f32, 0.83, 0.82];
    let earth = 0.35 + 0.65 * (1.0 - phase);
    let dark_c = [0.05 * earth, 0.06 * earth, 0.09 * earth];
    let mut px = vec![0u8; np * np * 4];
    for y in 0..np {
        let yl = y as f32 + 0.5 - half;
        let gy = (MOON_CY_PX + yl).round().clamp(0.0, (MH - 1) as f32) as usize;
        for x in 0..np {
            let xl = x as f32 + 0.5 - half;
            let gx = (MOON_CX_PX + xl).round().clamp(0.0, (MW - 1) as f32) as usize;
            let r = (xl * xl + yl * yl).sqrt();
            let edge = smoothstep(disk_r, disk_r - 1.2, r) * (0.12 + 0.88 * phase);
            if edge <= 0.001 {
                continue;
            }
            let i = gy * MW + gx;
            let albedo = 0.98 - smoothstep(0.52, 0.78, nz.maria[i]) * 0.07 - smoothstep(0.62, 0.9, nz.craters[i]) * 0.02;
            let limb = 1.0 - 0.05 * (r / disk_r.max(1.0)).powf(2.5);
            let term = -side * (2.0 * phase - 1.0) * (disk_r * disk_r - yl * yl).max(0.0).sqrt();
            let lit = smoothstep(-disk_r * 0.045, disk_r * 0.045, side * xl - side * term);
            let term_shade = 0.96 + 0.04 * smoothstep(0.0, disk_r * 0.55, (xl - term).abs());
            let k = albedo * limb * term_shade;
            let lit_c = [tone[0] * k, tone[1] * k, tone[2] * k];
            let disk = [
                dark_c[0] * (1.0 - lit) + lit_c[0] * lit,
                dark_c[1] * (1.0 - lit) + lit_c[1] * lit,
                dark_c[2] * (1.0 - lit) + lit_c[2] * lit,
            ];
            let j = (y * np + x) * 4;
            px[j] = (disk[2].clamp(0.0, 1.0) * edge * 255.0 + 0.5) as u8;
            px[j + 1] = (disk[1].clamp(0.0, 1.0) * edge * 255.0 + 0.5) as u8;
            px[j + 2] = (disk[0].clamp(0.0, 1.0) * edge * 255.0 + 0.5) as u8;
            px[j + 3] = (edge.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    Rgba { w: np, h: np, px }
}

impl SkyPhotos {
    fn moon(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, cx_d: f32, cy_d: f32, sprite_d: f32, phase: f32, waxing: bool) {
        let cx = cv.x(cx_d);
        let cy = cv.area.top + (DH - cy_d) * cv.s;
        let glow_r = sprite_d * 0.73 * 0.5; // unidades de desenho
        let max_r = glow_r * 2.6;
        unsafe {
            let ga = |r: f32| -> f32 {
                (((-(r / (glow_r * 0.42)).powi(2)).exp() * 0.10 + (-(r / (glow_r * 1.15)).powi(2)).exp() * 0.03) * phase).clamp(0.0, 1.0)
            };
            let n = 16;
            let stops: Vec<(f32, Cor)> = (0..=n).map(|k| { let u = k as f32 / n as f32; let r = u * max_r; (u, col(0.82, 0.88, 1.0, ga(r))) }).collect();
            if let Some(br) = rad_brush(target, &stops, pt(cx, cy), max_r * cv.s) {
                let _ = target.FillEllipse(&ell(pt(cx, cy), max_r * cv.s, max_r * cv.s), &br);
            }
        }
        let is_default = (phase - 0.92).abs() < 1e-4 && waxing && (sprite_d - 215.0).abs() < 0.01;
        let ck = format!("moon:{:.3}:{}:{:.1}", phase, waxing, sprite_d);
        let sp = cached_rgba(&ck, move || moon_disk_rgba(phase, waxing, sprite_d));
        let n_design = sp.w as f32;
        let hw = n_design * 0.5 * cv.s;
        let dst = crate::rf(cx - hw, cy - hw, cx + hw, cy + hw);
        let key = if is_default { KEY_MOON } else { KEY_EXTRA };
        self.blit(target, key, || sp, dst, 1.0, &cv.area);
    }

    fn stars_vfx(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, cond_idx: usize, secs: f32, moon_avoid: bool) {
        let cfg = &STAR_CFG[cond_idx];
        if cfg.cloud_op > 0.0 {
            for i in 0..cfg.n_cloud {
                let id = i as u32 + (cond_idx as u32 + 1) * 1000;
                let cx = -80.0 + h2(id, 501) * 800.0;
                let top = 500.0 + h2(id, 502) * 750.0;
                self.spr(target, cv, Spr::Nebula, cx, top, cfg.cloud_op);
            }
        }
        // camada de estrelas gerada na resolucao 1:1 do espaco de desenho (nitida em s=1) e
        // regerada somente quando o quadro/condicao/largura muda (1 quadro residente por janela)
        let frame = ((secs * 6.0).floor() as i64).rem_euclid(8) as u32;
        let wq = cv.wext.round() as i32;
        let key = KEY_STARS + cond_idx as u16 * 8 + frame as u16;
        if self.source.as_ref() != Some(target) {
            self.bitmaps.clear();
            self.source = Some(target.clone());
            self.star_state = None;
        }
        if self.star_state != Some((cond_idx, frame, wq)) {
            let xoff = cv.xoff_ext;
            let wext = cv.wext;
            let sp = bake_stars(cond_idx, frame, wext, xoff, moon_avoid);
            let bmp = Self::make_bitmap(target, &sp);
            self.bitmaps.insert(key, bmp);
            self.star_state = Some((cond_idx, frame, wq));
        }
        let dst = crate::rf(cv.area.left, cv.y(DH), cv.area.left + cv.wext * cv.s, cv.y(DH) + DH * cv.s);
        if dst.right > cv.area.left && dst.left < cv.area.right && dst.bottom > cv.area.top && dst.top < cv.area.bottom {
            if let Some(Some(bmp)) = self.bitmaps.get(&key) {
                unsafe {
                    let _ = target.DrawBitmap(bmp, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                }
            }
        }
    }

    fn meteor(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32) {
        // ciclo de 9 s; durante 0,3 s um meteoro cruza 300 unidades na direcao 20 graus a direita de baixo
        let t = secs.rem_euclid(9.0);
        let start = 3.2f32;
        let dur = 0.30f32;
        if t < start || t > start + dur {
            return;
        }
        let u = (t - start) / dur;
        let seed = 0x6d37u32;
        let bx = 300.0 + h2(seed, 61) * 240.0;
        let by_top = 950.0 + h2(seed, 62) * 130.0;
        let (dx, dy) = (20.0f32.to_radians().sin(), 20.0f32.to_radians().cos()); // dx>0 direita, dy>0 para baixo
        let travel = 300.0 * u;
        let hx = bx + dx * travel;
        let hy_top = by_top + dy * travel;
        let trail = 300.0f32;
        let sx = cv.area.left + (cv.xoff_ext + hx) * cv.s;
        let sy = cv.area.top + hy_top * cv.s;
        let seg = 48;
        if let Some(br) = solid(target, col(235.0 / 255.0, 242.0 / 255.0, 1.0, 1.0)) {
            unsafe {
                for i in 0..seg {
                    let t0 = i as f32 / seg as f32;
                    let t1 = (i + 1) as f32 / seg as f32;
                    let a = 0.48 * (1.0 - t0).powf(1.9) * (1.0 - u * 0.35);
                    let _ = br.SetOpacity(a.clamp(0.0, 1.0));
                    let p0 = pt(sx - dx * trail * t0 * cv.s, sy - dy * trail * t0 * cv.s);
                    let p1 = pt(sx - dx * trail * t1 * cv.s, sy - dy * trail * t1 * cv.s);
                    let w = ((3.2 * (1.0 - t0) + 0.6) / 0.75).max(1.0) * cv.s;
                    let _ = target.DrawLine(p0, p1, &br, w, None);
                }
            }
        }
        if let Some(br) = solid(target, col(1.0, 1.0, 1.0, (230.0 / 255.0) * (1.0 - u * 0.3))) {
            unsafe {
                let r = (2.4 / 0.75) * cv.s;
                let _ = target.FillEllipse(&ell(pt(sx, sy), r, r), &br);
            }
        }
    }
}

struct StarCfg {
    op: f32,
    n_star: usize,
    n_bright: usize,
    b_amt: f32,
    b_spd: f32,
    n_cloud: usize,
    cloud_op: f32,
    t_spd: f32,
    t_amt: f32,
    star_size: (f32, f32),
    bright_size: (f32, f32),
}
const STAR_CFG: [StarCfg; 4] = [
    // clear
    StarCfg { op: 1.0, n_star: 3500, n_bright: 100, b_amt: 0.5, b_spd: 0.5, n_cloud: 30, cloud_op: 0.04, t_spd: 1.0, t_amt: 0.75, star_size: (0.3, 1.0), bright_size: (0.8, 1.0) },
    // mostlyClear
    StarCfg { op: 0.2, n_star: 3250, n_bright: 200, b_amt: 0.0, b_spd: 5.0, n_cloud: 30, cloud_op: 0.015, t_spd: 10.0, t_amt: 0.45, star_size: (0.2, 0.9), bright_size: (0.7, 0.9) },
    // partlyCloudy
    StarCfg { op: 1.0, n_star: 3250, n_bright: 200, b_amt: 0.2, b_spd: 15.0, n_cloud: 30, cloud_op: 0.0, t_spd: 12.0, t_amt: 0.4, star_size: (0.2, 0.9), bright_size: (0.7, 0.9) },
    // mostlyCloudy
    StarCfg { op: 1.0, n_star: 3250, n_bright: 200, b_amt: 0.7, b_spd: 15.0, n_cloud: 30, cloud_op: 0.0, t_spd: 15.0, t_amt: 0.22, star_size: (0.2, 0.9), bright_size: (0.7, 0.9) },
];

fn bake_stars(cond_idx: usize, frame: u32, wext: f32, xoff_ext: f32, moon_avoid: bool) -> Rgba {
    let cfg = &STAR_CFG[cond_idx.min(3)];
    // resolucao 1:1 em unidades de desenho (nitido quando o canvas desenha em s=1)
    let wp = wext.round().max(8.0) as usize;
    let hp = DH as usize;
    let kx = wext / DW;
    let mut acc = vec![0f32; wp * hp];
    let aspect = DW / DH;
    let moon_ndc_x = (535.0 + xoff_ext) / wext * 2.0 - 1.0;
    let moon_ndc_y = 1015.0 / DH * 2.0 - 1.0;
    let mx = moon_ndc_x * 0.24 * aspect * 750.0;
    let my = moon_ndc_y * 0.24 * 750.0;
    let groups: [(&str, f32, f32, f32, f32, (f32, f32), usize, u32); 2] = [
        ("s", 0.015, 0.62, cfg.t_amt, cfg.t_spd, cfg.star_size, ((cfg.n_star as f32 * kx).round() as usize), 0),
        ("b", 0.30, 0.95, cfg.b_amt, cfg.b_spd, cfg.bright_size, ((cfg.n_bright as f32 * kx).round() as usize), 1),
    ];
    for (_, peak_lo, peak_hi, tw_amt, tw_spd, size_range, n, grp) in groups {
        let base_id = (cond_idx as u32) * 1_000_000 + grp * 500_000;
        for i in 0..n {
            let id = base_id + i as u32;
            let xs = h2(id, 1) * wp as f32;
            let ys = h2(id, 2) * hp as f32;
            let size = size_range.0 + (size_range.1 - size_range.0) * h2(id, 3);
            let sigma = (0.32 + 0.62 * size) / S;
            let peak0 = peak_lo + (peak_hi - peak_lo) * h2(id, 4).powf(2.4);
            let phase = h2(id, 5) * 6.28 - 3.14;
            let r0 = h2(id, 6);
            let r1 = h2(id, 7);
            let fo = (h2(id, 8) * 8.0) as u32;
            let speed_p = tw_spd * (0.8 + 0.2 * r0);
            let amount_p = tw_amt * (0.65 + 0.35 * r1);
            let tf = (frame + fo) as f32 * 0.35;
            let sine = 0.5 + 0.5 * (phase + speed_p * tf).sin();
            let mut peak = peak0 * (1.0 - amount_p + amount_p * sine) * cfg.op * (1.0 - 0.55 * (ys / hp as f32).powi(2));
            if moon_avoid {
                let sx = (xs / wp as f32 * 2.0 - 1.0) * 0.24 * aspect * 750.0;
                let sy = (1.0 - ys / hp as f32 * 2.0) * 0.24 * 750.0;
                let dist = ((sx - mx).powi(2) + (sy - my).powi(2)).sqrt();
                let t = ((dist - 0.5 * 23.65) / 5.5).clamp(0.0, 1.0);
                peak *= t * t * (3.0 - 2.0 * t);
            }
            if peak <= 1e-5 {
                continue;
            }
            let xi = (xs as isize).clamp(1, wp as isize - 2);
            let yi = (ys as isize).clamp(1, hp as isize - 2);
            let inv2s2 = 1.0 / (2.0 * sigma * sigma);
            for dy in -1..=1isize {
                for dx in -1..=1isize {
                    let w = (-((dx * dx + dy * dy) as f32) * inv2s2).exp();
                    acc[((yi + dy) as usize) * wp + ((xi + dx) as usize)] += peak * w;
                }
            }
        }
    }
    let mut px = vec![0u8; wp * hp * 4];
    for i in 0..wp * hp {
        let v = (acc[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let j = i * 4;
        px[j] = v;
        px[j + 1] = v;
        px[j + 2] = v;
        px[j + 3] = v;
    }
    Rgba { w: wp, h: hp, px }
}

// ---------------------------------------------------------------- precipitacao / tempestade

const RAIN_RAIN: &[(f32, f32, f32, f32)] = &[(750.0, 0.35, 0.4, 0.2184), (170.0, 0.9, 0.5, 0.2997), (32.0, 1.8, 0.3, 0.1463)];
const RAIN_DRIZZLE: &[(f32, f32, f32, f32)] = &[(1500.0, 0.25, 0.25, 0.35), (20.0, 1.0, 0.25, 0.2015)];
const RAIN_HEAVY: &[(f32, f32, f32, f32)] = &[(2400.0, 0.25, 0.5, 0.1604), (200.0, 1.2, 0.4, 0.0947), (24.0, 1.8, 0.3, 0.0295)];
const RAIN_SHOWERS: &[(f32, f32, f32, f32)] = &[(1200.0, 0.25, 0.5, 0.2085), (120.0, 1.2, 0.4, 0.0947)];
const RAIN_SCATTERED: &[(f32, f32, f32, f32)] = &[(2400.0, 0.25, 0.5, 0.1604), (60.0, 1.2, 0.4, 0.0947)];
const RAIN_HAIL: &[(f32, f32, f32, f32)] = &[(300.0, 0.5, 0.2, 0.5), (80.0, 1.0, 0.3, 0.4)];
const RAIN_BLOWING_SNOW: &[(f32, f32, f32, f32)] = &[(500.0, 0.4, 0.3, 0.35), (120.0, 0.9, 0.4, 0.3)];
const RAIN_WINTRY: &[(f32, f32, f32, f32)] = &[(227.0, 0.5, 0.3, 0.4), (45.0, 1.2, 0.4, 0.2), (8.0, 1.8, 0.3, 0.1)];
const SNOW_SNOW: &[(f32, f32, f32, f32)] = &[(2400.0, 0.5, 0.45, 0.5), (240.0, 1.1, 0.6, 0.6637), (64.0, 1.4, 0.6, 0.6637), (48.0, 2.0, 0.8, 0.4488)];
const SNOW_FLURRIES: &[(f32, f32, f32, f32)] = &[(3600.0, 0.5, 0.45, 0.6637), (240.0, 1.1, 0.6, 0.6637), (2800.0, 0.3, 0.3, 0.6637)];
const SNOW_HEAVY: &[(f32, f32, f32, f32)] = &[(3600.0, 0.5, 0.45, 0.5), (600.0, 1.1, 0.6, 0.6637), (144.0, 1.4, 0.6, 0.6637), (100.0, 2.0, 0.8, 0.4488), (64.0, 3.5, 0.8, 0.2402), (32.0, 5.0, 0.8, 0.1375)];
const SNOW_WINTRY: &[(f32, f32, f32, f32)] = &[(1400.0, 0.5, 0.45, 0.4)];
const SNOW_SUNFLURRIES: &[(f32, f32, f32, f32)] = &[(2800.0, 0.5, 0.45, 0.6637), (200.0, 1.1, 0.6, 0.6637), (2400.0, 0.3, 0.3, 0.6637), (700.0, 0.5, 0.45, 1.0)];

impl SkyPhotos {
    fn rain(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, cells: &[(f32, f32, f32, f32)], tilt: f32, tone: f32) {
        let kx = cv.kx();
        let Some(br) = solid(target, col(tone.clamp(0.0, 1.0), tone.clamp(0.0, 1.0), tone.clamp(0.0, 1.0), 1.0)) else { return };
        let speeds = [950.0f32, 1600.0, 3200.0]; // measured clusters 675/1125/2325pt/s (aoiro rain video), design=pt/0.72
        let segs: [(f32, f32, f32); 3] = [(0.0, 0.45, 0.35), (0.45, 0.8, 0.7), (0.8, 1.0, 1.0)];
        unsafe {
            for (ci, &(count, sc0, scr, op)) in cells.iter().enumerate() {
                let n = (count * kx).round() as usize;
                let salt = 5000 + ci as u32 * 131;
                let vel = speeds[ci.min(2)];
                for i in 0..n {
                    let id = salt + i as u32;
                    let s_ = (sc0 + (h2(id, 11) * 2.0 - 1.0) * scr).max(0.05);
                    let length = 50.0 * s_;
                    let a0 = op * (0.5 + 0.5 * h2(id, 23));
                    let speed = vel * (0.7 + 0.6 * h2(id, 13));
                    let phase = h2(id, 17);
                    let span = DH + 120.0;
                    let y_head = DH + 60.0 - (phase * span + speed * secs).rem_euclid(span);
                    let x_base = cv.px_ext(h2(id, 19) * cv.wext);
                    let y_top = cv.y(y_head + length);
                    let y_bot = cv.y(y_head);
                    if y_bot < cv.area.top - 4.0 || y_top > cv.area.bottom + 4.0 {
                        continue;
                    }
                    let width_px = (5.0 * s_ * S * 0.55).round().max(1.0);
                    let width = (width_px / S) * cv.s;
                    for &(t0, t1, k) in segs.iter() {
                        let _ = br.SetOpacity((a0 * k).clamp(0.0, 1.0));
                        let x0 = x_base + tilt * length * t0 * cv.s;
                        let x1 = x_base + tilt * length * t1 * cv.s;
                        let p0 = pt(x0, cv.y(y_head + length * (1.0 - t0)));
                        let p1 = pt(x1, cv.y(y_head + length * (1.0 - t1)));
                        let _ = target.DrawLine(p0, p1, &br, width, None);
                    }
                }
            }
        }
    }

    fn snow(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, cells: &[(f32, f32, f32, f32)], tone: f32) {
        let kx = cv.kx();
        let tc = tone.clamp(0.0, 1.0);
        let Some(br) = solid(target, col(tc, tc, tc, 1.0)) else { return };
        let soft = rad_brush(
            target,
            &[(0.0, col(1.0, 1.0, 1.0, 0.95)), (0.35, col(1.0, 1.0, 1.0, 0.62)), (0.7, col(1.0, 1.0, 1.0, 0.18)), (1.0, col(1.0, 1.0, 1.0, 0.0))],
            pt(0.0, 0.0),
            1.0,
        );
        let periods = [66.4f32, 20.8, 20.8, 20.8, 20.8, 20.8];
        let span = DH + 60.0;
        unsafe {
            for (ci, &(count, sc0, scr, op)) in cells.iter().enumerate() {
                let n = (count * kx).round() as usize;
                let salt = 7000 + ci as u32 * 137;
                let period = periods[ci.min(5)];
                let vel = if ci == 0 { 200.0f32 } else { 300.0 };
                for i in 0..n {
                    let id = salt + i as u32;
                    let sc = (sc0 + (h2(id, 11) * 2.0 - 1.0) * scr).max(0.08);
                    let r = (5.0 * sc * 0.5).max(0.6);
                    let speed = vel + (h2(id, 13) * 2.0 - 1.0) * 100.0;
                    let phase = h2(id, 17);
                    let y_head = DH + 30.0 - (phase * span + speed * secs).rem_euclid(span);
                    let sway = (std::f32::consts::TAU * secs / period + 3.0 * phase).sin() * 22.0 * (0.4 + 0.6 * h2(id, 29));
                    let x_ext = (h2(id, 19) * cv.wext + sway).rem_euclid(cv.wext);
                    let x = cv.px_ext(x_ext);
                    let y = cv.y(y_head);
                    if y < cv.area.top - 10.0 || y > cv.area.bottom + 10.0 {
                        continue;
                    }
                    let alpha = (op * (0.45 + 0.5 * h2(id, 23))).clamp(0.0, 1.0);
                    let rp = r * cv.s;
                    if rp > 1.6 {
                        if let Some(sb) = &soft {
                            let _ = br.SetOpacity(alpha.min(1.0));
                            let _ = target.FillEllipse(&ell(pt(x, y), rp, rp), &br);
                            // halo suave
                            let _ = sb.SetOpacity((alpha * 0.55).clamp(0.0, 1.0));
                            let _ = target.FillEllipse(&ell(pt(x, y), rp * 1.8, rp * 1.8), sb);
                        }
                    } else {
                        let _ = br.SetOpacity(alpha);
                        let _ = target.FillEllipse(&ell(pt(x, y), rp.max(0.6), rp.max(0.6)), &br);
                    }
                }
            }
        }
    }

    fn background_glow(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, strength: f32) {
        let cx = cv.area.left + cv.xoff_ext * cv.s + cv.wext * 0.5 * cv.s;
        let cy = cv.area.top + (DH * 0.28) * cv.s;
        // elipse de raios (W*0.75, H*0.42) estendida ate 1.6x para a cauda exp(-t^2) sumir
        let ext = 1.6f32;
        let rx = cv.wext * 0.75 * cv.s * ext;
        let ry = DH * 0.42 * cv.s * ext;
        unsafe {
            let steps = 26usize;
            let s_at = |t: f32| -> f32 { strength * (-(t * ext) * (t * ext)).exp() };
            let mut prev_rem = 1.0 - s_at(1.0);
            for k in (0..steps).rev() {
                let t = (k as f32 + 1.0) / steps as f32;
                let s_k = s_at(t);
                let rem_k = 1.0 - s_k;
                let a = 1.0 - rem_k / prev_rem.max(1e-6);
                prev_rem = rem_k;
                if a > 0.0005 {
                    if let Some(br) = solid(target, col(1.0, 1.0, 1.0, a.clamp(0.0, 1.0))) {
                        let _ = target.FillEllipse(&ell(pt(cx, cy), rx * t, ry * t), &br);
                    }
                }
            }
        }
    }

    fn cluster_rain(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, cluster_birth: f32, hero_birth: f32, tilt: f32, cluster_op: f32, hero_op: f32) {
        let kx = cv.kx();
        let n_cl = ((cluster_birth * DH / 1700.0) * kx).round() as usize;
        let n_hero = ((hero_birth * DH / 2200.0) * kx).round() as usize;
        let Some(br) = solid(target, col(1.0, 1.0, 1.0, 1.0)) else { return };
        unsafe {
            let w1 = (1.0f32 / S) * cv.s;
            let w2 = (2.0f32 / S) * cv.s;
            for ci in 0..n_cl {
                let cid = 9000 + ci as u32;
                let cx_d = h2(cid, 31) * cv.wext;
                let cy_d = h2(cid, 32) * DH;
                let fall = ((secs * 1700.0) + h2(cid, 33) * DH).rem_euclid(DH + 40.0);
                let cy = cy_d - fall;
                for j in 0..12u32 {
                    let id = cid * 31 + j;
                    let dx = (h2(id, 41) * 2.0 - 1.0) * 26.0;
                    let dy = (h2(id, 42) * 2.0 - 1.0) * 8.0;
                    let ln = 10.0 + h2(id, 43) * 14.0;
                    let a = cluster_op * (0.4 + 0.6 * h2(id, 44));
                    let x_d = (cx_d + dx).rem_euclid(cv.wext);
                    let y_top_d = cy + dy - ln;
                    let p0 = pt(cv.px_ext(x_d), cv.y(y_top_d + ln));
                    let p1 = pt(cv.px_ext(x_d + tilt * ln), cv.y(y_top_d));
                    if p0.y < cv.area.top - 4.0 || p0.y > cv.area.bottom + 4.0 || p1.y < cv.area.top - 4.0 || p1.y > cv.area.bottom + 4.0 {
                        // ainda pode cruzar a tela se comprido; desenha mesmo assim
                    }
                    let _ = br.SetOpacity(a.clamp(0.0, 1.0));
                    let _ = target.DrawLine(p0, p1, &br, w1, None);
                }
            }
            for hi in 0..n_hero {
                let id = 12000 + hi as u32;
                let x_d = h2(id, 51) * cv.wext;
                let phase = h2(id, 52);
                let ln = 60.0f32;
                let span = DH + 80.0;
                let y_head = DH + 40.0 - (phase * span + 2200.0 * secs).rem_euclid(span);
                let a = hero_op * (0.5 + 0.5 * h2(id, 53));
                let p0 = pt(cv.px_ext(x_d), cv.y(y_head + ln));
                let p1 = pt(cv.px_ext(x_d + tilt * ln), cv.y(y_head));
                let _ = br.SetOpacity(a.clamp(0.0, 1.0));
                let _ = target.DrawLine(p0, p1, &br, w2, None);
            }
        }
    }

    fn thunderstorm(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, kind: &str, day: bool, secs: f32) {
        let base = thunder_base(kind, day);
        let key = KEY_THUNDER + (if kind == "strongStorms" { 2 } else { 0 }) + if day { 0 } else { 1 };
        self.full(target, cv, key, base, 1.0);
        // celulas de flicker 480x480
        let n_flicker = if kind == "isolatedThunderstorms" || kind == "scatteredThunderstorms" { 6 } else { 12 };
        let peaks = [0.75f32, 0.25, 0.25, 1.0, 0.5, 0.75];
        for i in 0..n_flicker {
            let fid = 15000 + i as u32;
            let fx = h2(fid, 71) * 640.0;
            let fy = 1000.0 + h2(fid, 72) * 250.0;
            let peak = peaks[(i % 6) as usize];
            let pulse = 0.35 + 0.65 * (0.5 + 0.5 * (secs * (1.7 + h2(fid, 73) * 2.5) + h2(fid, 74) * 6.28).sin());
            let op = 0.03 + 0.09 * peak * pulse;
            self.spr(target, cv, Spr::Flicker, fx, fy, op.clamp(0.0, 1.0));
        }
        let phase = (secs + 0.10).rem_euclid(6.0);
        let gauss = |x: f32, c: f32, s: f32| -> f32 { (-((x - c) / s).powi(2)).exp() };
        let inten = (gauss(phase, 0.10, 0.045) + 0.7 * gauss(phase, 0.28, 0.05) + 0.35 * gauss(phase, 0.42, 0.04)).clamp(0.0, 1.2);
        let mut bolt = true;
        match kind {
            "strongStorms" => {
                self.rain_tile(target, cv, 0.05);
                self.cluster_rain(target, cv, secs, 200.0, 100.0, -0.55, 0.3, 0.3234);
            }
            "thunderstorms" => {
                self.cluster_rain(target, cv, secs, 100.0, 50.0, 0.0, 0.3, 0.3234);
            }
            "isolatedThunderstorms" => {
                self.cluster_rain(target, cv, secs, 45.0, 10.0, 0.0, 0.3, 0.3234);
            }
            _ => {
                self.rain_tile(target, cv, 0.05);
                self.cluster_rain(target, cv, secs, 45.0, 10.0, 0.0, 0.15, 0.10);
                bolt = false;
            }
        }
        if bolt {
            self.lightning(target, cv, secs, inten);
        }
        // flash (mais forte no topo)
        unsafe {
            let a_top = if day { 0.02f32 } else { 0.045f32 };
            let vv = [0.0f32, 0.25, 0.5, 0.75, 1.0];
            let stops: Vec<(f32, Cor)> = vv.iter().map(|&v| (v, col(1.0, 1.0, 1.0, a_top * (-v * 2.6).exp()))).collect();
            if let Some(br) = lin_brush(target, &stops, pt(cv.area.left, cv.y(DH)), pt(cv.area.left, cv.y(0.0))) {
                let _ = target.FillRectangle(&cv.area, &br);
            }
        }
    }

    fn lightning(&mut self, target: &ID2D1RenderTarget, cv: &Canvas, secs: f32, intensity: f32) {
        let cyc = ((secs + 0.10) / 6.0).floor() as u32;
        let inten = intensity.clamp(0.0, 1.0);
        // o raio permanece visivel durante o ciclo (com pulsacao); o flash/flicker seguem a intensidade
        let gv = 0.45 + 0.55 * inten;
        let bv = 0.62 + 0.38 * inten;
        let mut rng: u64 = (cyc as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xabcdef123456789 | 1;
        fn fractal(rng: &mut u64, p0: (f32, f32), p1: (f32, f32), rough: f32, depth: u32, out: &mut Vec<(f32, f32)>) {
            if depth == 0 {
                out.push(p1);
                return;
            }
            let mx = (p0.0 + p1.0) * 0.5 + rng_normal(rng) * rough;
            let my = (p0.1 + p1.1) * 0.5 + rng_normal(rng) * rough * 0.35;
            fractal(rng, p0, (mx, my), rough * 0.55, depth - 1, out);
            fractal(rng, (mx, my), p1, rough * 0.55, depth - 1, out);
        }
        let x0 = 300.0 + rng_next(&mut rng) * 160.0;
        let x1 = 280.0 + rng_next(&mut rng) * 200.0;
        let mut pts: Vec<(f32, f32)> = vec![(x0, 760.0)];
        fractal(&mut rng, (x0, 760.0), (x1, -60.0), 40.0, 6, &mut pts);
        let to_screen = |p: (f32, f32), cv: &Canvas| -> Ponto { pt(cv.x(p.0), cv.y(p.1)) };
        unsafe {
            // brilho ao redor do raio
            if let Some(gb) = rad_brush(
                target,
                &[
                    (0.0, col(0.498, 0.749, 1.0, (0.21 * gv).min(1.0))),
                    (30.0 / 320.0, col(0.498, 0.749, 1.0, (0.1595 * gv).min(1.0))),
                    (95.0 / 320.0, col(0.498, 0.749, 1.0, (0.080 * gv).min(1.0))),
                    (190.0 / 320.0, col(0.498, 0.749, 1.0, (0.028 * gv).min(1.0))),
                    (1.0, col(0.498, 0.749, 1.0, 0.0)),
                ],
                pt(0.0, 0.0),
                320.0 * cv.s,
            ) {
                for (k, p) in pts.iter().enumerate().step_by(4) {
                    let _ = k;
                    let sp = to_screen(*p, cv);
                    let _ = gb.SetTransform(&crate::mat::trans(sp.x, sp.y));
                    let _ = target.FillEllipse(&ell(pt(0.0, 0.0), 320.0 * cv.s, 320.0 * cv.s), &gb);
                }
                let _ = gb.SetTransform(&crate::mat::ident());
            }
            // ramos
            if let Some(br) = solid(target, col(127.0 / 255.0, 191.0 / 255.0, 1.0, 1.0)) {
                let mut i = 4usize;
                while i + 8 < pts.len() {
                    let (bx, by) = pts[i];
                    let sgn = if (i / 11) % 2 == 0 { -1.0f32 } else { 1.0f32 };
                    let end = (bx + sgn * (55.0 + rng_next(&mut rng) * 50.0), by - (70.0 + rng_next(&mut rng) * 60.0));
                    let mut bp: Vec<(f32, f32)> = vec![(bx, by)];
                    fractal(&mut rng, (bx, by), end, 13.0, 4, &mut bp);
                    for j in 0..bp.len().saturating_sub(1) {
                        let t = j as f32 / (bp.len() - 1).max(1) as f32;
                        let _ = br.SetOpacity(((150.0 / 255.0) * (1.0 - t) * bv).clamp(0.0, 1.0));
                        let _ = target.DrawLine(to_screen(bp[j], cv), to_screen(bp[j + 1], cv), &br, (2.4 * (1.0 - t)).max(1.0) * cv.s, None);
                    }
                    i += 11;
                }
            }
            // raio principal em camadas
            let layers: [(f32, Cor); 4] = [
                (10.0 / S, col(127.0 / 255.0, 191.0 / 255.0, 1.0, (38.0 / 255.0 * bv).min(1.0))),
                (5.0 / S, col(160.0 / 205.0, 205.0 / 255.0, 1.0, (95.0 / 255.0 * bv).min(1.0))),
                (2.0 / S, col(215.0 / 255.0, 233.0 / 255.0, 1.0, (220.0 / 255.0 * bv).min(1.0))),
                (1.0 / S, col(1.0, 1.0, 1.0, bv.min(1.0))),
            ];
            let spts: Vec<Ponto> = pts.iter().map(|p| to_screen(*p, cv)).collect();
            for (wd, c) in layers {
                if let Some(br) = solid(target, c) {
                    crate::draw_polyline(target, &br, &spts, wd * cv.s, false, None);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- tabelas de elevacao / keyframes (API v29)

#[inline]
fn fin(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// gradiente base pela tabela de elevacao solar (geracao 0=ventura, 1=sequoia, 2=tahoe, 3=golden_gate)
pub fn elevation_gradient(generation: u8, table: &str, elevation: f32, is_pm: bool) -> Option<data::Grad> {
    let rows = data::elevation_table(generation, table)?;
    let e = fin(elevation).clamp(-90.0, 90.0);
    let x = if is_pm { 180.0 - e } else { e };
    let mut xs = [0f32; 25];
    for i in 0..25 {
        xs[i] = rows[i * 10];
    }
    let mut ch = [0f32; 9];
    for c in 0..9 {
        let mut ys = [0f32; 25];
        for i in 0..25 {
            ys[i] = rows[i * 10 + 1 + c];
        }
        ch[c] = interp1(x, &xs, &ys);
    }
    Some(data::Grad {
        top: [ch[0], ch[1], ch[2]],
        middle: [ch[3], ch[4], ch[5]],
        bottom: [ch[6], ch[7], ch[8]],
        middle_pos: 0.5,
        bottom_pos: 1.0,
    })
}

/// tabela de elevacao para uma condicao interna (nomes do pacote v29)
pub fn cond_elevation_table(cond: &str) -> Option<&'static str> {
    data::cond_elevation_table(cond)
}

/// projecao NDC do centro do sol (aspect padrao 640/1136)
pub fn sun_ndc(cx: f32, cy_from_top: f32, aspect: Option<f32>) -> (f32, f32) {
    let a = aspect.unwrap_or(DW / DH);
    let start_x = cx * 22.6 - 11.3;
    (start_x / (24.0 * a), ((1.0 - cy_from_top) * 45.6 - 22.8) / 24.0)
}

#[derive(Clone, Copy, Debug)]
pub struct SunKeyframe {
    pub cx: f32,
    pub cy_from_top: f32,
    pub ray_angle: f32,
    pub rays_color: [f32; 4],
    pub rainbow_path_opacity: f32,
    pub iris_count: f32,
    pub iris_length: f32,
    pub iris_scale_freq: f32,
    pub iris_scale_amp: f32,
    pub ndc: (f32, f32),
    pub frames: usize,
}

const SUN_KEYFRAME_HOURS: [f32; 9] = [0.0, 6.0, 6.5, 7.5, 12.0, 16.5, 17.5, 18.0, 24.0];
const SUN_KEYFRAME_RAY_ANGLE: [f32; 9] = [80.0, 80.0, 45.0, 40.0, 0.0, -40.0, -45.0, -80.0, -80.0];
const SUN_KEYFRAME_RAINBOW_PATH_OPACITY: [f32; 9] = [0.0, 0.0, 0.12, 0.25, 0.3, 0.25, 0.12, 0.0, 0.0];
const SUN_KEYFRAME_IRIS_COUNT: [f32; 9] = [0.0, 0.0, 0.0, 10.0, 7.0, 3.0, 0.0, 0.0, 0.0];
const SUN_KEYFRAME_IRIS_LENGTH: [f32; 9] = [0.0, 0.0, 0.0, 25.8, 15.0, 5.0, 0.0, 0.0, 0.0];
const SUN_KEYFRAME_IRIS_SCALE_FREQ: [f32; 9] = [0.18, 0.18, 0.16, 0.1, 0.14, 0.18, 0.18, 0.18, 0.18];
const SUN_KEYFRAME_IRIS_SCALE_AMP: [f32; 9] = [0.0, 0.0, 1.9, 1.9, 1.9, 0.5, 0.0, 0.0, 0.0];
const SUN_KEYFRAME_CENTERS_VENTURA: [[(f32, f32); 9]; 4] = [
    [(-2.0, 0.5), (-2.0, 0.5), (-0.1, 0.2), (0.1, 0.1), (0.5, 0.0), (0.9, 0.1), (1.1, 0.2), (3.0, 0.5), (3.0, 0.5)],
    [(-2.0, 0.5), (-2.0, 0.3), (-0.3, 0.12), (0.0, 0.05), (0.5, 0.02), (1.0, 0.05), (1.3, 0.12), (3.0, 0.3), (3.0, 0.5)],
    [(-2.0, 0.5), (-2.0, 0.35), (-0.45, 0.25), (-0.1, 0.18), (0.5, 0.1), (1.1, 0.18), (1.55, 0.25), (3.0, 0.35), (3.0, 0.5)],
    [(-2.0, 0.5), (-2.0, 0.4), (-0.6, 0.36), (-0.4, 0.31), (0.5, 0.28), (1.4, 0.31), (1.55, 0.36), (3.0, 0.4), (3.0, 0.5)],
];
const SUN_KEYFRAME_RAYS_COLOR_VENTURA: [[f32; 4]; 9] = [
    [1.0, 1.0, 1.0, 0.0],
    [0.99, 0.67, 1.0, 0.0],
    [0.35, 0.35, 0.35, 0.2],
    [0.7, 0.7, 0.7, 0.2],
    [0.7, 0.7, 0.7, 0.22],
    [0.7, 0.7, 0.7, 0.2],
    [0.35, 0.35, 0.35, 0.2],
    [0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0],
];

/// keyframe interpolado do sol (geracao 0=ventura 4x9; 1..3 sequoia/tahoe/golden_gate)
pub fn sun_keyframe(hour: f32, size_class: u32, sunrise_hour: f32, day_length: f32, generation: u8, aspect: Option<f32>) -> Option<SunKeyframe> {
    let mut hours: Vec<f32> = Vec::new();
    let mut vals: Vec<[f32; 13]> = Vec::new(); // hour, cx, cy, rayAngle, rgba, rainbow, irisCount, irisLength, freq, amp
    if generation == 0 {
        let ci = (size_class as usize).min(3);
        for i in 0..9 {
            let c = SUN_KEYFRAME_CENTERS_VENTURA[ci][i];
            let col4 = SUN_KEYFRAME_RAYS_COLOR_VENTURA[i];
            vals.push([
                SUN_KEYFRAME_HOURS[i],
                c.0,
                c.1,
                SUN_KEYFRAME_RAY_ANGLE[i],
                col4[0],
                col4[1],
                col4[2],
                col4[3],
                SUN_KEYFRAME_RAINBOW_PATH_OPACITY[i],
                SUN_KEYFRAME_IRIS_COUNT[i],
                SUN_KEYFRAME_IRIS_LENGTH[i],
                SUN_KEYFRAME_IRIS_SCALE_FREQ[i],
                SUN_KEYFRAME_IRIS_SCALE_AMP[i],
            ]);
        }
    } else {
        let raw = data::sun_frames(generation, size_class)?;
        for fr in raw.chunks_exact(13) {
            vals.push([fr[0], fr[1], fr[2], fr[3], fr[4], fr[5], fr[6], fr[7], fr[8], fr[9], fr[10], fr[11], fr[12]]);
        }
    }
    for v in &vals {
        hours.push(6.0 + (v[0] - 6.0) * day_length / 12.0 + (sunrise_hour - 6.0));
    }
    let get = |k: usize| -> f32 {
        let ys: Vec<f32> = vals.iter().map(|v| v[k]).collect();
        interp1(hour, &hours, &ys)
    };
    let cx = get(1);
    let cy = get(2);
    Some(SunKeyframe {
        cx,
        cy_from_top: cy,
        ray_angle: get(3),
        rays_color: [get(4), get(5), get(6), get(7)],
        rainbow_path_opacity: get(8),
        iris_count: get(9),
        iris_length: get(10),
        iris_scale_freq: get(11),
        iris_scale_amp: get(12),
        ndc: sun_ndc(cx, cy, aspect),
        frames: vals.len(),
    })
}

/// posicao NDC da lua: (ndc_x, ndc_y, u, t)
pub fn moon_ndc(rise_to_set: f32, elevation: f32) -> (f32, f32, f32, f32) {
    let r = rise_to_set;
    let u = 0.5 * r + 0.1 + if r > 0.5 { 0.3 } else { 0.0 };
    let t = (elevation.max(30.0 * (u * std::f32::consts::PI).sin().powi(4)) / 45.0).clamp(0.0, 1.0);
    (2.0 * u - 1.0, 0.4 + 0.45 * t, u, t)
}
/// escala da lua: lerp(range, clamp(elevacao/30)) * 0.855
pub fn moon_scale(range: (f32, f32), elevation: f32) -> f32 {
    let t = (elevation / 30.0).clamp(0.0, 1.0);
    (range.0 + (range.1 - range.0) * t) * 0.855
}
/// (cx_d, cy_d, sprite_d) em unidades de desenho a partir de rise_to_set + elevation
pub fn moon_design_position(rise_to_set: f32, elevation: f32, scale_range: (f32, f32)) -> (f32, f32, f32) {
    let (nx, ny, _u, _t) = moon_ndc(rise_to_set, elevation);
    let cx_d = (nx + 1.0) * 0.5 * DW;
    let cy_d = (ny + 1.0) * 0.5 * DH;
    let sprite_d = moon_scale(scale_range, elevation) / 750.0 / 0.24 / 2.0 * DH;
    (cx_d, cy_d, sprite_d)
}
/// minimumElevationForSunAppearance = 9.0 graus (comparacao estrita)
pub fn sun_above_minimum_elevation(elevation_degrees: f32) -> bool {
    elevation_degrees > 9.0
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

    #[test]
    fn ease_matches_swiftui_bezier() {
        assert!((ease_in_out(0.0)).abs() < 1e-5);
        assert!((ease_in_out(1.164) - 1.0).abs() < 1e-5);
        // x(u)=0.5 em u=0.5 -> y=0.5
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-4);
        // diferenca maxima para o polinomio cubico antigo ocorre perto de t=0.2
        assert!(ease_in_out(0.25) < 0.25);
    }

    #[test]
    fn elevation_tables_are_wired_for_all_generations() {
        // todos os 25 stops existem e o gradiente interpola os extremos
        for (gen, table) in [(0u8, "default"), (1, "default_low"), (1, "overcast_mid"), (2, "default_high"), (3, "tornado")] {
            let g = elevation_gradient(gen, table, -90.0, false).unwrap();
            assert!(g.top.iter().all(|v| v.is_finite()));
            let g2 = elevation_gradient(gen, table, 30.0, true).unwrap();
            assert!(g2.bottom.iter().all(|v| v.is_finite()));
        }
        assert!(elevation_gradient(0, "default_mid", 10.0, false).is_none());
        assert_eq!(cond_elevation_table("clear"), Some("default_low"));
        assert_eq!(cond_elevation_table("foggy"), Some("overcast_low"));
        assert_eq!(cond_elevation_table("cloudyHighAltitude"), Some("overcast_high"));
        // values from params: ventura default at elevation -90
        let g = elevation_gradient(0, "default", -90.0, false).unwrap();
        assert!((g.top[0] - 0.0117647).abs() < 1e-4);
        assert!((g.bottom[2] - 0.368627).abs() < 1e-4);
    }

    #[test]
    fn sun_and_moon_keyframes_match_extracted_values() {
        // ventura 7.5h sizeClass 1 -> centre (0, 0.05), rayAngle 40
        let k = sun_keyframe(7.5, 1, 6.0, 12.0, 0, None).unwrap();
        assert!((k.cx - 0.0).abs() < 1e-4);
        assert!((k.cy_from_top - 0.05).abs() < 1e-4);
        assert!((k.ray_angle - 40.0).abs() < 1e-3);
        assert!((k.iris_count - 10.0).abs() < 1e-3);
        // sequoia noon sizeClass 0
        let k2 = sun_keyframe(12.0, 0, 6.0, 12.0, 1, None).unwrap();
        assert_eq!(k2.frames, 9);
        assert!((k2.ray_angle - 0.0).abs() < 1e-3);
        // GG sizeClass 7 uses 11 frames
        let k3 = sun_keyframe(12.0, 7, 6.0, 12.0, 3, None).unwrap();
        assert_eq!(k3.frames, 11);
        // NDC mapping at design aspect: cx=0.1, cy=0.1 -> within frame
        let (nx, ny) = sun_ndc(0.1, 0.1, None);
        assert!(nx < 0.0 && ny > 0.7);
        assert!((nx + 0.6686).abs() < 1e-2 && (ny - 0.76).abs() < 1e-2);
        // moon: rise_to_set 0 -> u=0.1, ndcX=-0.8; elevation 45 -> t=1 -> ndcY=0.85
        let (mx, my, u, t) = moon_ndc(0.0, 45.0);
        assert!((u - 0.1).abs() < 1e-5);
        assert!((mx + 0.8).abs() < 1e-5);
        assert!((t - 1.0).abs() < 1e-5);
        assert!((my - 0.85).abs() < 1e-5);
        let s = moon_scale((23.65, 26.4), 30.0);
        assert!((s - 26.4 * 0.855).abs() < 1e-4);
        let (cx, cy, sd) = moon_design_position(0.25, 30.0, (23.65, 26.4));
        assert!((cx - 144.0).abs() < 1e-2); // u=0.225 -> ndcX=-0.55 -> cx=144
        assert!(cy > 0.0 && sd > 0.0);
        let (cx2, _cy2, _sd2) = moon_design_position(0.8, 0.0, (23.65, 26.4));
        assert!((cx2 - 512.0).abs() < 1e-2); // r>0.5 acrescenta 0.3: u=0.8 -> ndcX=0.6 -> cx=512
        assert!(sun_above_minimum_elevation(9.5));
        assert!(!sun_above_minimum_elevation(9.0));
    }

    #[test]
    fn fields_hit_alpha_targets() {
        for (name, k, target) in [
            ("one", FieldId::CumOne, 0.3753f32),
            ("two", FieldId::CumTwo, 0.1954),
            ("three", FieldId::CumThree, 0.2492),
            ("fringe", FieldId::Fringe, 0.0348),
            ("cirrus", FieldId::Cirrus, 0.035),
            ("blanket", FieldId::CloudyBg, 0.5722),
            ("patch", FieldId::Patch, 5244.0 / 21474.0),
        ] {
            let f = build_field(k);
            let m = f.alpha.iter().sum::<f32>() / f.alpha.len() as f32;
            println!("field {name} {}x{} mean={m:.4} target={target}", f.w, f.h);
            assert!((m - target).abs() < 0.02, "{name}: {m} vs {target}");
        }
    }
}
