//! Clima (src\clima\main.cpp): cidades à esquerda, o tempo da escolhida sobre a cor do céu (Open-Meteo, sem chave).
//! Cidades em %APPDATA%\Shell\clima.txt; o "Meu Local" vem dos Ajustes (tempoCidade/Lat/Lon).
#![windows_subsystem = "windows"]

use std::time::Instant;

use comum::app2d::{self, *};
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use comum::windows::Win32::System::Time::*;
use comum::windows::Win32::UI::Input::Ime::*;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;
use comum::weather_sky::{self, Sky, SkyPhotos};

mod icons_sf;
mod tahoe_ui;

const SB_W: f32 = 230.0;
const WM_DATA: u32 = WM_APP + 5;
const WM_LISTA: u32 = WM_APP + 6; // várias cidades com o mesmo nome (Vec<(String, Place)>)
const WM_FIELDLOST: u32 = WM_APP + 77;
const WM_MAPA: u32 = WM_APP + 7;
const WM_POP_LEAVE: u32 = WM_APP + 40;
const WM_POP_WHEEL: u32 = WM_APP + 41;
const TIMER_FORECAST: usize = 1;
const TIMER_SKY: usize = 2;
const TIMER_ANIM: usize = 3;
const TIMER_CARETA: usize = 4;
const TIMER_BUSCA: usize = 5;

#[allow(dead_code)]
#[derive(Clone, Default)]
struct HourW {
    t: f64,
    temp: f32,
    code: i32,
    day: bool,
    prob: f32,
    precip: f32,
    wind: f32,
    gust: f32,
    dir: f32,
    uv: f32,
    vis: f32,
    feels: f32,
    hum: f32,
    dew: f32,
    press: f32,
}
#[allow(dead_code)]
#[derive(Clone, Default)]
struct DayW {
    t: f64,
    hi: f32,
    lo: f32,
    code: i32,
    rise: f64,
    set: f64,
    prob: f32,
    precip: f32,
    uv: f32,
    wind_max: f32,
    gust_max: f32,
    dir: f32,
}
#[allow(dead_code)]
#[derive(Clone, Default)]
struct MinW {
    t: f64,
    precip: f32,
    prob: f32,
}
#[allow(dead_code)]
#[derive(Clone, Default)]
struct Wx {
    ok: bool,
    temp: f32,
    feels: f32,
    hum: f32,
    wind: f32,
    gust: f32,
    dir: f32,
    cloud: f32,
    pressure: f32,
    precip: f32,
    aqi: f32,
    aqi_ok: bool,
    pm25: f32,
    code: i32,
    day: bool,
    off: i64,
    hours: Vec<HourW>,
    days: Vec<DayW>,
    mins: Vec<MinW>,
    alerta: String,
    alerta_titulo: String,
    avg_hi: f32,
}
#[derive(Clone, Default)]
struct MapaTile {
    tx: i32,
    ty: i32,
    png: Vec<u8>,
}
#[derive(Clone, Default)]
struct GridPt {
    dx: f32,
    dy: f32,
    temp: Vec<f32>,
    wind: Vec<f32>,
    aqi: Vec<f32>,
}
#[derive(Clone, Default)]
struct Mapa {
    key: String,
    grid: Vec<GridPt>,
    cx: i32,
    cy: i32,
    fx: f32,
    fy: f32,
    tiles: Vec<MapaTile>,
    radar: Vec<MapaTile>,
    loading: bool,
}
struct BmpTile {
    tx: i32,
    ty: i32,
    bmp: ID2D1Bitmap,
    radar: Option<ID2D1Bitmap>,
}
#[derive(Clone, Default)]
struct Place {
    name: String,
    lat: String,
    lon: String,
    wx: Wx,
    loading: bool,
    token: u64,
}
#[derive(Clone, Copy)]
struct Hit {
    kind: i32,
    arg: i32,
    r: RectF,
}

#[derive(Default)]
struct App {
    side: bool,
    places: Vec<Place>,
    sel: i32,
    file: std::path::PathBuf,
    status: String,
    meu_local: bool,
    /// (região e país, lugar) à espera da escolha; vazio = sem lista
    achados: Vec<(String, Place)>,
    achado: usize,
    previa: Option<usize>,
    sel_anterior: i32,
    next_token: u64,
    busca_seq: u64,
    hits: Vec<Hit>,
    g_scroll: f32,
    g_total: f32,
    h_scroll: f32,
    g_hourly: Option<RectF>,
    g_hourly_max: f32,
    dia_aberto: Option<i32>,
    swipe_aberto: Option<i32>,
    swipe_dx: f32,
    swipe_arrasto: Option<(i32, f32, f32)>,
    side_anim: f32,
    side_animando: bool,
    search: comum::campo::TextField,
    search_foco: bool,
    caret_vis: bool,
    search_comp: Vec<u16>,
    search_comp_caret: usize,
    g_search: Option<RectF>,
    mapa: Option<Mapa>,
    mapa_bmps: Vec<BmpTile>,
    mapa_aberto: bool,
    mapa_camada: i32,
    mapa_hora: i32,
    g_overlay_rect: Option<RectF>,
    g_overlay_close: Option<RectF>,
    reduce_motion: bool,
    detalhe: Option<(i32, i32)>,
    detalhe_hora: Option<f32>,
    pop_arrastando: bool,
    g_pop_tile: Option<RectF>,
    g_pop_rect: Option<RectF>,
    g_pop_plot: Option<RectF>,
    pop_hwnd: Option<HWND>,
    pop_off: Option<app2d::Offscreen>,
    pop_dst: Option<(i32, i32)>,
    pop_scroll: f32,
    pop_full_h: f32,
    pop_vis_h: f32,
    pop_content_top: f32,
    pop_tx: f32,
    pop_ty: f32,
    pop_clip: bool,
    pop_layer: bool,
    sky_started: Option<Instant>,
    sky_area: Option<RectF>,
    sky_photos: SkyPhotos,
    side_photos: Vec<SkyPhotos>,
    tf: std::collections::HashMap<&'static str, IDWriteTextFormat>,
}
static A: Global<Option<App>> = Global::new(None);
fn a() -> &'static mut App {
    A.get().as_mut().unwrap()
}
fn tf(n: &str) -> &'static IDWriteTextFormat {
    &a().tf[n]
}
fn hit(kind: i32, arg: i32, r: RectF) {
    a().hits.push(Hit { kind, arg, r });
}

// ---- JSON simples (como o C++)
fn section(j: &str, key: &str) -> String {
    let Some(p) = j.find(&format!("\"{key}\":{{")) else { return String::new() };
    let p = p + j[p..].find('{').unwrap();
    let mut depth = 0;
    for (i, c) in j[p..].char_indices() {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return j[p..p + i + 1].to_string();
            }
        }
    }
    String::new()
}
fn number(s: &str, key: &str) -> f64 {
    let k = format!("\"{key}\":");
    let Some(p) = s.find(&k) else { return f64::NAN };
    let r = s[p + k.len()..].trim_start();
    if r.starts_with("null") {
        return f64::NAN;
    }
    let fim = r.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E' || c == '+')).unwrap_or(r.len());
    r[..fim].parse().unwrap_or(f64::NAN)
}
fn array(s: &str, key: &str) -> Vec<f64> {
    let k = format!("\"{key}\":[");
    let Some(p) = s.find(&k) else { return Vec::new() };
    let ini = p + k.len();
    let fim = s[ini..].find(']').map(|f| ini + f).unwrap_or(s.len());
    s[ini..fim].split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| if x == "null" { f64::NAN } else { x.parse().unwrap_or(f64::NAN) }).collect()
}
fn parse(j: &str) -> Wx {
    let mut w = Wx::default();
    let (cur, hr, dl) = (section(j, "current"), section(j, "hourly"), section(j, "daily"));
    if cur.is_empty() || hr.is_empty() || dl.is_empty() {
        return w;
    }
    let off = number(j, "utc_offset_seconds");
    if !off.is_nan() {
        w.off = off as i64;
    }
    let n_ = |sec: &str, k: &str| -> f32 {
        let v = number(sec, k);
        if v.is_finite() { v as f32 } else { 0.0 }
    };
    w.temp = number(&cur, "temperature_2m") as f32;
    w.feels = n_(&cur, "apparent_temperature");
    w.hum = n_(&cur, "relative_humidity_2m");
    w.wind = n_(&cur, "wind_speed_10m");
    w.gust = n_(&cur, "wind_gusts_10m");
    w.dir = n_(&cur, "wind_direction_10m");
    w.cloud = n_(&cur, "cloud_cover");
    w.pressure = n_(&cur, "pressure_msl");
    w.precip = n_(&cur, "precipitation");
    let code = number(&cur, "weather_code");
    w.code = if code.is_finite() { code as i32 } else { -1 };
    w.day = number(&cur, "is_day") > 0.5;
    let g = |v: &Vec<f64>, i: usize| -> f32 { v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0) as f32 };
    let (t, tp, c, d) = (array(&hr, "time"), array(&hr, "temperature_2m"), array(&hr, "weather_code"), array(&hr, "is_day"));
    let (hpr, hpc, hw, hg, hd, huv, hv, hf, hh, hdw, hpm) = (
        array(&hr, "precipitation_probability"),
        array(&hr, "precipitation"),
        array(&hr, "wind_speed_10m"),
        array(&hr, "wind_gusts_10m"),
        array(&hr, "wind_direction_10m"),
        array(&hr, "uv_index"),
        array(&hr, "visibility"),
        array(&hr, "apparent_temperature"),
        array(&hr, "relative_humidity_2m"),
        array(&hr, "dew_point_2m"),
        array(&hr, "pressure_msl"),
    );
    for i in 0..t.len().min(tp.len()).min(c.len()).min(d.len()) {
        w.hours.push(HourW {
            t: t[i],
            temp: tp[i] as f32,
            code: c[i] as i32,
            day: d[i] > 0.5,
            prob: g(&hpr, i),
            precip: g(&hpc, i),
            wind: g(&hw, i),
            gust: g(&hg, i),
            dir: g(&hd, i),
            uv: g(&huv, i),
            vis: g(&hv, i),
            feels: g(&hf, i),
            hum: g(&hh, i),
            dew: g(&hdw, i),
            press: g(&hpm, i),
        });
    }
    let (dt, mx, mn, dc, sr, ss) = (array(&dl, "time"), array(&dl, "temperature_2m_max"), array(&dl, "temperature_2m_min"), array(&dl, "weather_code"), array(&dl, "sunrise"), array(&dl, "sunset"));
    let (dpr, dpc, duv, dwm, dgm, ddm) = (
        array(&dl, "precipitation_probability_max"),
        array(&dl, "precipitation_sum"),
        array(&dl, "uv_index_max"),
        array(&dl, "wind_speed_10m_max"),
        array(&dl, "wind_gusts_10m_max"),
        array(&dl, "wind_direction_10m_dominant"),
    );
    for i in 0..dt.len().min(mx.len()).min(mn.len()).min(dc.len()) {
        w.days.push(DayW {
            t: dt[i],
            hi: mx[i] as f32,
            lo: mn[i] as f32,
            code: dc[i] as i32,
            rise: *sr.get(i).unwrap_or(&0.0),
            set: *ss.get(i).unwrap_or(&0.0),
            prob: g(&dpr, i),
            precip: g(&dpc, i),
            uv: g(&duv, i),
            wind_max: g(&dwm, i),
            gust_max: g(&dgm, i),
            dir: g(&ddm, i),
        });
    }
    let mn = section(j, "minutely_15");
    if !mn.is_empty() {
        let (mt, mp, mpr) = (array(&mn, "time"), array(&mn, "precipitation"), array(&mn, "precipitation_probability"));
        let n = mt.len().min(mp.len());
        for i in 0..n {
            if let Some(pv) = mp.get(i).copied().filter(|x| x.is_finite()) {
                w.mins.push(MinW { t: mt[i], precip: pv as f32, prob: g(&mpr, i) });
            }
        }
    }
    w.ok = !w.temp.is_nan() && !w.days.is_empty();
    w
}

/// 警報・注意報 (JMA): 日本国内のみ。都道府県は中心座標への最近傍で決め、VPWW53の最新entryの本文を返す
fn alerta_jma(lat_s: &str, lon_s: &str) -> (String, String) {
    let (Ok(lat), Ok(lon)) = (lat_s.parse::<f64>(), lon_s.parse::<f64>()) else { return (String::new(), String::new()) };
    if !(24.0..=46.0).contains(&lat) || !(122.0..=146.0).contains(&lon) {
        return (String::new(), String::new());
    }
    // (code, lat, lon) 都道府県中心
    const PREF: [(&str, f64, f64); 47] = [
        ("010000",43.06,141.35),("020000",40.82,140.74),("030000",39.70,141.15),("040000",38.27,140.87),
        ("050000",39.72,140.10),("060000",38.24,140.36),("070000",37.75,140.47),("080000",36.34,140.45),
        ("090000",36.57,139.88),("100000",36.39,139.06),("110000",35.86,139.65),("120000",35.61,140.12),
        ("130000",35.69,139.69),("140000",35.45,139.64),("150000",37.90,139.02),("160000",36.70,137.21),
        ("170000",36.59,136.63),("180000",36.07,136.22),("190000",35.66,138.57),("200000",36.65,138.18),
        ("210000",35.39,136.72),("220000",34.98,138.38),("230000",35.18,136.91),("240000",34.73,136.51),
        ("250000",35.00,135.87),("260000",35.02,135.76),("270000",34.69,135.50),("280000",34.69,135.18),
        ("290000",34.69,135.83),("300000",34.23,135.17),("310000",35.50,134.24),("320000",35.47,133.05),
        ("330000",34.66,133.93),("340000",34.40,132.46),("350000",34.19,131.47),("360000",34.07,134.56),
        ("370000",34.34,134.04),("380000",33.84,132.77),("390000",33.56,133.53),("400000",33.61,130.42),
        ("410000",33.25,130.30),("420000",32.74,129.87),("430000",32.79,130.74),("440000",33.24,131.61),
        ("450000",31.91,131.42),("460100",31.56,130.56),("471000",26.21,127.68),
    ];
    let code = PREF.iter().min_by(|a, b| {
        let d = |p: &(&str, f64, f64)| (lat - p.1).powi(2) + ((lon - p.2) * 0.82).powi(2);
        d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
    }).map(|p| p.0).unwrap_or("");
    let Some(b) = rede::get("www.data.jma.go.jp", "/developer/xml/feed/extra.xml", "WacOSWeather/1.0", 4 * 1024 * 1024) else { return (String::new(), String::new()) };
    let feed = String::from_utf8_lossy(&b);
    let needle = format!("VPWW53_{code}.xml");
    for entry in feed.split("<entry>") {
        if !entry.contains(&needle) {
            continue;
        }
        // <content>【愛知県気象警報・注意報】本文</content> (CDATAの場合あり)
        let Some(cs) = entry.find("<content") else { continue };
        let Some(gt) = entry[cs..].find('>') else { continue };
        let rest = &entry[cs + gt + 1..];
        let end = rest.find("</content>").unwrap_or(rest.len());
        let mut txt = rest[..end].replace("<![CDATA[", "").replace("]]>", "");
        while let Some(a) = txt.find('<') {
            let Some(z) = txt[a..].find('>') else { break };
            txt.replace_range(a..a + z + 1, "");
        }
        let txt = txt.trim().to_string();
        if txt.contains("解除") && txt.chars().count() < 40 {
            return (String::new(), String::new());
        }
        // titulo como no app (ex.: 雷注意報): nomes de Kind do XML detalhado do entry
        let mut nomes: Vec<String> = Vec::new();
        if let Some(hs) = entry.find("href=\"https://www.data.jma.go.jp") {
            let rest = &entry[hs + 6..];
            if let Some(he) = rest.find('"') {
                let url = &rest[..he];
                let path = url.trim_start_matches("https://www.data.jma.go.jp");
                if let Some(xb) = rede::get("www.data.jma.go.jp", path, "WacOSWeather/1.0", 2 * 1024 * 1024) {
                    let x = String::from_utf8_lossy(&xb);
                    for part in x.split("<Name>").skip(1) {
                        if let Some(e) = part.find("</Name>") {
                            let nome = &part[..e];
                            if (nome.ends_with("警報") || nome.ends_with("注意報")) && !nomes.iter().any(|n| n == nome) {
                                nomes.push(nome.to_string());
                            }
                        }
                    }
                }
            }
        }
        return (nomes.join("・"), txt);
    }
    (String::new(), String::new())
}

/// media climatologica da maxima de hoje: arquivo Open-Meteo 2016-2025, mesmo dia do ano +-7 dias
fn media_maxima(lat: &str, lon: &str, hoje_t: f64, off: i64) -> f32 {
    let path = format!("/v1/archive?latitude={lat}&longitude={lon}&start_date=2016-01-01&end_date=2025-12-31&daily=temperature_2m_max&timezone=auto&timeformat=unixtime");
    let Some(b) = rede::get("archive-api.open-meteo.com", &path, "SequoiaClima/1.0", 1024 * 1024) else { return 0.0 };
    let j = String::from_utf8_lossy(&b);
    let daily = section(&j, "daily");
    let times = array(&daily, "time");
    let maxs = array(&daily, "temperature_2m_max");
    let doy = |t: f64| -> i64 { (((t as i64 + off).div_euclid(86400) as f64) % 365.2425) as i64 };
    let alvo = doy(hoje_t);
    let mut soma = 0.0f64;
    let mut n = 0usize;
    for (t, v) in times.iter().zip(maxs.iter()) {
        let d = (doy(*t) - alvo).abs();
        if (d <= 7 || d >= 358) && v.is_finite() {
            soma += v;
            n += 1;
        }
    }
    if n >= 30 { (soma / n as f64) as f32 } else { 0.0 }
}

fn fetch(i: usize) {
    if i >= a().places.len() || a().places[i].loading {
        return;
    }
    a().places[i].loading = true;
    let tok = a().next_token;
    a().next_token += 1;
    a().places[i].token = tok;
    let (lat, lon) = (a().places[i].lat.clone(), a().places[i].lon.clone());
    let h = wnd().0 as usize;
    std::thread::spawn(move || {
        // qualidade do ar em paralelo com a previsao (antes era sequencial e dobrava a espera)
        let (aq_lat, aq_lon) = (lat.clone(), lon.clone());
        let aq = std::thread::spawn(move || -> Option<(f64, f64)> {
            let ap = format!("/v1/air-quality?latitude={aq_lat}&longitude={aq_lon}&current=us_aqi,pm2_5&timezone=auto");
            let b = rede::get("air-quality-api.open-meteo.com", &ap, "SequoiaClima/1.0", 128 * 1024)?;
            let j = String::from_utf8_lossy(&b);
            let ac = section(&j, "current");
            Some((number(&ac, "us_aqi"), number(&ac, "pm2_5")))
        });
        let (av_lat, av_lon) = (lat.clone(), lon.clone());
        let av = std::thread::spawn(move || -> f32 { media_maxima(&av_lat, &av_lon, now_unix(), 9 * 3600) });
        let (jm_lat, jm_lon) = (lat.clone(), lon.clone());
        let jm = std::thread::spawn(move || -> (String, String) { alerta_jma(&jm_lat, &jm_lon) });
        let path = format!(
            "/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,cloud_cover,pressure_msl,surface_pressure,wind_speed_10m,wind_direction_10m,wind_gusts_10m&hourly=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation_probability,precipitation,weather_code,cloud_cover,visibility,wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,is_day,dew_point_2m,pressure_msl&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max,precipitation_sum,precipitation_probability_max,wind_speed_10m_max,wind_gusts_10m_max,wind_direction_10m_dominant&minutely_15=precipitation,precipitation_probability&past_hours=24&forecast_minutely_15=240&timezone=auto&forecast_days=10&timeformat=unixtime"
        );
        let body = rede::get("api.open-meteo.com", &path, "SequoiaClima/1.0", 1024 * 1024).unwrap_or_default();
        let mut w = parse(&String::from_utf8_lossy(&body));
        // WACOS_CLIMA_REF=1: quadro fixo da referencia do iPhone (2026-12-18 11:37 JST) para comparacao pixel a pixel
        if w.ok && std::env::var_os("WACOS_CLIMA_REF").is_some() {
            w.wind = 21.6;
            w.gust = 54.0;
            w.dir = 310.0;
            w.pressure = 1022.0;
            for h in w.hours.iter_mut() {
                h.press = 1022.0;
            }
            if let Some(d0) = w.days.first_mut() {
                d0.rise = 1797544380.0;
                d0.set = 1797579720.0;
            }
        }
        let postar_wx = |wx: Wx| {
            let p = Box::into_raw(Box::new((tok, wx)));
            unsafe {
                if PostMessageW(HWND(h as *mut _), WM_DATA, WPARAM(i), LPARAM(p as isize)).is_err() {
                    drop(Box::from_raw(p));
                }
            }
        };
        if w.ok {
            if let Ok((titulo, al)) = jm.join() {
                w.alerta_titulo = titulo;
                w.alerta = al;
            }
            // conteudo aparece assim que a previsao chega; o AQ completa no segundo envio
            postar_wx(w.clone());
            if let Ok(avg) = av.join() {
                if avg != 0.0 {
                    w.avg_hi = avg;
                    postar_wx(w.clone());
                }
            }
            if let Ok(Some((v, pm))) = aq.join() {
                if v.is_finite() {
                    w.aqi = v as f32;
                    w.aqi_ok = true;
                }
                if pm.is_finite() {
                    w.pm25 = pm as f32;
                }
                if w.aqi_ok || w.pm25 > 0.0 {
                    postar_wx(w);
                }
            }
        } else {
            let _ = jm.join();
            let _ = av.join();
            let _ = aq.join();
            postar_wx(w);
        }
    });
}

fn save() {
    let mut out = vec!["# Cidades do Clima (nome, latitude, longitude); a primeira vem dos Ajustes".to_string()];
    for p in a().places.iter().skip(1) {
        out.push(format!("C\t{}\t{}\t{}", esc(&p.name), p.lat, p.lon));
    }
    write_lines(&a().file, &out);
}
/// apaga uma cidade da lista (usado pelo menu de contexto e pelo botao vermelho do deslize)
fn apagar_place(i: usize) {
    if a().places.len() <= 1 || i >= a().places.len() {
        a().swipe_aberto = None;
        a().swipe_dx = 0.0;
        a().swipe_arrasto = None;
        invalidate();
        return;
    }
    a().places.remove(i);
    if i == 0 {
        set_my_place(0);
    }
    a().sel = 0;
    a().dia_aberto = None;
    a().h_scroll = 0.0;
    a().g_scroll = 0.0;
    a().swipe_aberto = None;
    a().swipe_dx = 0.0;
    a().swipe_arrasto = None;
    a().mapa = None;
    a().mapa_bmps.clear();
    a().mapa_aberto = false;
    save();
    invalidate();
}
fn set_my_place(i: usize) {
    let p = a().places[i].clone();
    set_app_setting("tempoCidade", &p.name);
    set_app_setting("tempoLat", &p.lat);
    set_app_setting("tempoLon", &p.lon);
}
/// cidade::Padrao: a do fuso do Windows
fn cidade_padrao() -> (String, String, String) {
    const T: [(&str, &str, &str, &str); 52] = [
        ("E. South America Standard Time", "Campinas", "-22.9056", "-47.0608"),
        ("SA Eastern Standard Time", "Fortaleza", "-3.7319", "-38.5267"),
        ("Bahia Standard Time", "Salvador", "-12.9777", "-38.5016"),
        ("Tocantins Standard Time", "Palmas", "-10.1844", "-48.3336"),
        ("SA Western Standard Time", "Manaus", "-3.1190", "-60.0217"),
        ("Central Brazilian Standard Time", "Cuiabá", "-15.6014", "-56.0979"),
        ("Argentina Standard Time", "Buenos Aires", "-34.6037", "-58.3816"),
        ("Pacific SA Standard Time", "Santiago", "-33.4489", "-70.6693"),
        ("SA Pacific Standard Time", "Bogotá", "4.7110", "-74.0721"),
        ("Venezuela Standard Time", "Caracas", "10.4806", "-66.9036"),
        ("Central Standard Time (Mexico)", "Ciudad de México", "19.4326", "-99.1332"),
        ("Eastern Standard Time", "New York", "40.7128", "-74.0060"),
        ("Central Standard Time", "Chicago", "41.8781", "-87.6298"),
        ("Mountain Standard Time", "Denver", "39.7392", "-104.9903"),
        ("US Mountain Standard Time", "Phoenix", "33.4484", "-112.0740"),
        ("Pacific Standard Time", "Los Angeles", "34.0522", "-118.2437"),
        ("Alaskan Standard Time", "Anchorage", "61.2181", "-149.9003"),
        ("Hawaiian Standard Time", "Honolulu", "21.3069", "-157.8583"),
        ("Atlantic Standard Time", "Halifax", "44.6488", "-63.5752"),
        ("GMT Standard Time", "London", "51.5072", "-0.1276"),
        ("Greenwich Standard Time", "Reykjavík", "64.1466", "-21.9426"),
        ("W. Europe Standard Time", "Berlin", "52.5200", "13.4050"),
        ("Romance Standard Time", "Paris", "48.8566", "2.3522"),
        ("Central Europe Standard Time", "Budapest", "47.4979", "19.0402"),
        ("Central European Standard Time", "Warszawa", "52.2297", "21.0122"),
        ("GTB Standard Time", "Athens", "37.9838", "23.7275"),
        ("FLE Standard Time", "Kyiv", "50.4501", "30.5234"),
        ("E. Europe Standard Time", "Chișinău", "47.0105", "28.8638"),
        ("Turkey Standard Time", "İstanbul", "41.0082", "28.9784"),
        ("Russian Standard Time", "Moscow", "55.7558", "37.6173"),
        ("Israel Standard Time", "Jerusalem", "31.7683", "35.2137"),
        ("Egypt Standard Time", "Cairo", "30.0444", "31.2357"),
        ("South Africa Standard Time", "Johannesburg", "-26.2041", "28.0473"),
        ("W. Central Africa Standard Time", "Lagos", "6.5244", "3.3792"),
        ("E. Africa Standard Time", "Nairobi", "-1.2921", "36.8219"),
        ("Arab Standard Time", "Riyadh", "24.7136", "46.6753"),
        ("Arabian Standard Time", "Dubai", "25.2048", "55.2708"),
        ("Iran Standard Time", "Tehran", "35.6892", "51.3890"),
        ("Pakistan Standard Time", "Karachi", "24.8607", "67.0011"),
        ("India Standard Time", "Mumbai", "19.0760", "72.8777"),
        ("Bangladesh Standard Time", "Dhaka", "23.8103", "90.4125"),
        ("SE Asia Standard Time", "Bangkok", "13.7563", "100.5018"),
        ("Singapore Standard Time", "Singapore", "1.3521", "103.8198"),
        ("China Standard Time", "Beijing", "39.9042", "116.4074"),
        ("Taipei Standard Time", "Taipei", "25.0330", "121.5654"),
        ("Korea Standard Time", "Seoul", "37.5665", "126.9780"),
        ("Tokyo Standard Time", "Tokyo", "35.6762", "139.6503"),
        ("W. Australia Standard Time", "Perth", "-31.9505", "115.8605"),
        ("AUS Eastern Standard Time", "Sydney", "-33.8688", "151.2093"),
        ("E. Australia Standard Time", "Brisbane", "-27.4698", "153.0251"),
        ("New Zealand Standard Time", "Auckland", "-36.8485", "174.7633"),
        ("UTC", "London", "51.5072", "-0.1276"),
    ];
    let mut d = DYNAMIC_TIME_ZONE_INFORMATION::default();
    let r = unsafe { GetDynamicTimeZoneInformation(&mut d) };
    if r != u32::MAX {
        let k = from_w(&d.TimeZoneKeyName);
        if let Some(t) = T.iter().find(|t| t.0 == k) {
            return (t.1.into(), t.2.into(), t.3.into());
        }
    }
    ("London".into(), "51.5072".into(), "-0.1276".into())
}
fn load() {
    let a = a();
    a.places.clear();
    let (n, la, lo) = cidade_padrao();
    let m = ajustes::ler_padrao();
    let g = |k: &str, d: &str| m.get(k).cloned().unwrap_or_else(|| d.to_string());
    a.places.push(Place { name: g("tempoCidade", &n), lat: g("tempoLat", &la), lon: g("tempoLon", &lo), ..Default::default() });
    for l in read_lines(&a.file) {
        let f = split(&l);
        if f.len() >= 4 && f[0] == "C" {
            a.places.push(Place { name: unesc(&f[1]), lat: f[2].clone(), lon: f[3].clone(), ..Default::default() });
        }
    }
}
fn parse_coord_pair(s: &str, require_decimal: bool) -> Option<(f64, f64)> {
    let norm = s.replace('，', ",");
    let parts: Vec<&str> = if norm.contains(',') {
        norm.split(',').map(str::trim).filter(|p| !p.is_empty()).collect()
    } else {
        norm.split_whitespace().collect()
    };
    if parts.len() != 2 {
        return None;
    }
    if require_decimal && !parts[0].contains('.') && !parts[1].contains('.') {
        return None;
    }
    let lat: f64 = parts[0].parse().ok()?;
    let lon: f64 = parts[1].parse().ok()?;
    if !lat.is_finite() || !lon.is_finite() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    Some((lat, lon))
}
fn parse_manual_coords(q: &str) -> Option<(String, String, String)> {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((la, lo)) = parse_coord_pair(trimmed, false) {
        let lat = format!("{la:.4}");
        let lon = format!("{lo:.4}");
        return Some((format!("{lat}, {lon}"), lat, lon));
    }
    let norm = trimmed.replace('，', ",").replace('：', ":");
    if let Some((left, right)) = norm.rsplit_once(':') {
        if let Some((la, lo)) = parse_coord_pair(right.trim(), false) {
            let name = left.trim().trim_matches(|c| matches!(c, ',' | '-' | '|')).trim();
            let lat = format!("{la:.4}");
            let lon = format!("{lo:.4}");
            let label = if name.is_empty() { format!("{lat}, {lon}") } else { name.to_string() };
            return Some((label, lat, lon));
        }
    }
    let tokens: Vec<&str> = norm.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
    if tokens.len() >= 3 {
        let n = tokens.len();
        let tail = format!("{} {}", tokens[n - 2], tokens[n - 1]);
        if let Some((la, lo)) = parse_coord_pair(&tail, true) {
            let name = tokens[..n - 2].join(" ");
            let name = name.trim().trim_matches(|c| matches!(c, ',' | ':' | '-' | '|')).trim();
            let lat = format!("{la:.4}");
            let lon = format!("{lo:.4}");
            let label = if name.is_empty() { format!("{lat}, {lon}") } else { name.to_string() };
            return Some((label, lat, lon));
        }
    }
    None
}
static BUSCA_ATUAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn agendar_busca() {
    unsafe {
        let h = wnd();
        let _ = KillTimer(h, TIMER_BUSCA);
        let _ = SetTimer(h, TIMER_BUSCA, 180, None);
    }
}
/// busca lugares; ao_vivo=true e a busca enquanto digita (debounce) e sempre devolve a lista (mesmo 1 resultado)
fn buscar_agora(h: HWND, q: String, ao_vivo: bool) {
    let q = q.trim().to_string();
    if q.is_empty() {
        if ao_vivo {
            a().busca_seq += 1;
            a().achados.clear();
            if a().previa.is_some() {
                cancelar_previa();
            }
            a().status.clear();
            invalidate();
        }
        return;
    }
    if let Some((name, lat, lon)) = parse_manual_coords(&q) {
        if ao_vivo {
            return; // coordenadas: so no Enter
        }
        let hh = h.0 as usize;
        let ptr = Box::into_raw(Box::new(Place { name, lat, lon, ..Default::default() }));
        unsafe {
            if PostMessageW(HWND(hh as *mut _), WM_DATA, WPARAM(usize::MAX), LPARAM(ptr as isize)).is_err() {
                drop(Box::from_raw(ptr));
            }
        }
        return;
    }
    a().busca_seq += 1;
    let seq = a().busca_seq;
    let hh = h.0 as usize;
    let custom = bar() > 0.0 && !a().meu_local;
    if !ao_vivo {
        a().status = tr("Procurando…");
        invalidate();
    }
    if ao_vivo && custom {
        // busca ao vivo em streaming: cada fonte (Nominatim, Photon, Open-Meteo) roda em paralelo e
        // assim que uma responde o resultado ja aparece na tela; as outras completam a lista depois
        BUSCA_ATUAL.store(seq, std::sync::atomic::Ordering::Relaxed);
        std::thread::spawn(move || {
            let (tx, rx) = std::sync::mpsc::channel::<Vec<Cand>>();
            for id in 0..3u8 {
                let tx = tx.clone();
                let qq = q.clone();
                std::thread::spawn(move || {
                    let ativo = || BUSCA_ATUAL.load(std::sync::atomic::Ordering::Relaxed) == seq;
                    let res = if !ativo() {
                        Vec::new()
                    } else if id == 0 {
                        cands_nominatim(&qq, seq)
                    } else if id == 1 {
                        cands_photon(&qq)
                    } else {
                        cands_openmeteo(&qq)
                    };
                    let _ = tx.send(res);
                });
            }
            drop(tx);
            let mut abertos = 3usize;
            let mut c: Vec<Cand> = Vec::new();
            let mut ultimo: Vec<(String, Place)> = Vec::new();
            while abertos > 0 {
                let Ok(res) = rx.recv() else { break };
                abertos -= 1;
                c.extend(res);
                let lista = ordenar_cands(c.clone());
                let igual = lista.len() == ultimo.len()
                    && lista.iter().zip(ultimo.iter()).all(|(a, b)| a.0 == b.0 && a.1.name == b.1.name && a.1.lat == b.1.lat && a.1.lon == b.1.lon);
                if !igual {
                    if !lista.is_empty() {
                        postar(hh, WM_LISTA, 0, (seq, q.clone(), lista.clone()));
                    }
                    ultimo = lista;
                }
            }
            if ultimo.is_empty() {
                postar(hh, WM_LISTA, 0, (seq, q, Vec::<(String, Place)>::new()));
            }
        });
    } else {
        BUSCA_ATUAL.store(seq, std::sync::atomic::Ordering::Relaxed);
        std::thread::spawn(move || {
            let mut v = busca_lugares(&q);
            if custom && !v.is_empty() {
                postar(hh, WM_LISTA, 0, (seq, q, v));
            } else if v.len() > 1 {
                postar(hh, WM_LISTA, 0, (seq, q, v));
            } else {
                postar(hh, WM_DATA, usize::MAX, v.pop().map(|x| x.1).unwrap_or_default());
            }
        });
    }
}
fn search(q: String) {
    buscar_agora(wnd(), q, false);
}

#[derive(Clone)]
struct Cand {
    name: String,
    onde: String,
    lat: f64,
    lon: f64,
    rank: i32,
}

/// "regiao, pais" sem vazios nem repeticoes vizinhas
fn onde_de(parts: &[String]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for p in parts {
        let t = p.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(last) = out.last() {
            if last.eq_ignore_ascii_case(t) {
                continue;
            }
        }
        out.push(t);
    }
    out.join(", ")
}

/// objetos de topo de um array `marcador` (ex.: ""features":[" ou "[")
fn objetos_em<'a>(j: &'a str, marcador: &str) -> Vec<&'a str> {
    let Some(p) = j.find(marcador) else { return Vec::new() };
    let start = p + marcador.len();
    let (mut v, mut nivel, mut ini, mut texto, mut escape) = (Vec::new(), 0usize, 0usize, false, false);
    for (i, c) in j.bytes().enumerate().skip(start) {
        if texto {
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                texto = false;
            }
            continue;
        }
        match c {
            b'"' => texto = true,
            b'{' => {
                if nivel == 0 {
                    ini = i;
                }
                nivel += 1;
            }
            b'}' if nivel > 0 => {
                nivel -= 1;
                if nivel == 0 {
                    v.push(&j[ini..=i]);
                }
            }
            b']' if nivel == 0 => break,
            _ => {}
        }
    }
    v
}

/// Photon (OpenStreetMap/Komoot): bairros, cidades e estacoes com nomes em japones
fn parse_photon(j: &str, out: &mut Vec<Cand>) {
    for o in objetos_em(j, "\"features\":[") {
        let geo = section(o, "geometry");
        let Some(cp) = geo.find("\"coordinates\":[") else { continue };
        let ini = cp + "\"coordinates\":[".len();
        let Some(fim) = geo[ini..].find(']') else { continue };
        let nums: Vec<f64> = geo[ini..ini + fim].split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if nums.len() < 2 {
            continue;
        }
        let (lon, lat) = (nums[0], nums[1]);
        let pr = section(o, "properties");
        let name = rede::json_field(&pr, "name");
        if name.is_empty() {
            continue;
        }
        let key = rede::json_field(&pr, "osm_key");
        let val = rede::json_field(&pr, "osm_value");
        let rank = match (key.as_str(), val.as_str()) {
            ("place", "city" | "town" | "village" | "municipality") => 6,
            ("place", "county" | "state" | "province") => 14,
            ("place", "quarter" | "suburb" | "neighbourhood" | "locality" | "district" | "hamlet" | "isolated_dwelling") => 21,
            ("railway", "station" | "halt" | "tram_stop") | ("aeroway", "aerodrome") => 33,
            ("tourism", "attraction" | "museum" | "viewpoint" | "zoo" | "theme_park") => 44,
            ("historic", "castle" | "monument" | "memorial") => 46,
            ("place", _) => 40,
            _ => continue,
        };
        let cc = rede::json_field(&pr, "countrycode").to_lowercase();
        let state = rede::json_field(&pr, "state");
        let city = rede::json_field(&pr, "city");
        let district = rede::json_field(&pr, "district");
        let country = rede::json_field(&pr, "country");
        let parts: Vec<String> = if cc == "jp" {
            let reg = if city != name { city.clone() } else { state.clone() };
            if district != name && district != city && !district.is_empty() {
                vec![district, reg, country]
            } else {
                vec![reg, country]
            }
        } else {
            let city2 = if city != name && city != state { city } else { String::new() };
            vec![state, city2, country]
        };
        out.push(Cand { name, onde: onde_de(&parts), lat, lon, rank });
    }
}

/// Nominatim (OpenStreetMap): cidades do mundo todo e estacoes em japones
fn parse_nominatim(j: &str, out: &mut Vec<Cand>) {
    for o in objetos_em(j, "[") {
        let (Ok(lat), Ok(lon)) = (rede::json_field(o, "lat").parse::<f64>(), rede::json_field(o, "lon").parse::<f64>()) else { continue };
        let display = rede::json_field(o, "display_name");
        let mut name = rede::json_field(o, "name");
        if name.is_empty() {
            name = display.split(',').next().unwrap_or("").trim().to_string();
        }
        if name.is_empty() {
            continue;
        }
        let category = rede::json_field(o, "category");
        let typ = rede::json_field(o, "type");
        let ad = section(o, "address");
        let state = rede::json_field(&ad, "state");
        let city = ["city", "town", "village", "municipality"].iter().map(|k| rede::json_field(&ad, k)).find(|s| !s.is_empty()).unwrap_or_default();
        let country = rede::json_field(&ad, "country");
        let cc = rede::json_field(&ad, "country_code").to_lowercase();
        let rank = match (category.as_str(), typ.as_str()) {
            ("place", "city" | "town" | "village" | "municipality") => 4,
            ("boundary", "administrative") if !city.is_empty() => 5,
            ("boundary", "administrative") => 10,
            ("place", "county" | "state" | "province" | "region") => 13,
            ("place", "quarter" | "suburb" | "neighbourhood" | "hamlet" | "locality" | "isolated_dwelling") => 22,
            ("railway", "station" | "halt" | "tram_stop") | ("aeroway", "aerodrome") => 34,
            ("building", "train_station") => 34,
            ("boundary", _) | ("place", _) => 28,
            _ => continue,
        };
        let parts: Vec<String> = if cc == "jp" {
            if city != name && !city.is_empty() {
                vec![city, state, country]
            } else {
                vec![state, country]
            }
        } else {
            let city2 = if city != name && city != state { city } else { String::new() };
            vec![state, city2, country]
        };
        let onde = onde_de(&parts);
        if onde.is_empty() {
            continue;
        }
        out.push(Cand { name, onde, lat, lon, rank });
    }
}

/// busca de lugares: Open-Meteo (cidades, population) + Photon + Nominatim (OSM, japones)
fn cands_openmeteo(q: &str) -> Vec<Cand> {
    let mut c = Vec::new();
    let path = format!("/v1/search?count=10&language={}&name={}", idioma::code(), rede::url_encode(q));
    if let Some(b) = rede::get("geocoding-api.open-meteo.com", &path, "SequoiaClima/1.0", 256 * 1024) {
        for (onde, pl) in achados(&String::from_utf8_lossy(&b)) {
            if let (Ok(la), Ok(lo)) = (pl.lat.parse::<f64>(), pl.lon.parse::<f64>()) {
                c.push(Cand { name: pl.name, onde, lat: la, lon: lo, rank: 17 });
            }
        }
    }
    c
}

fn cands_photon(q: &str) -> Vec<Cand> {
    let mut c = Vec::new();
    let ppath = format!("/api/?q={}&limit=15", rede::url_encode(q));
    if let Some(b) = rede::get("photon.komoot.io", &ppath, "WacOSWeather/1.0", 256 * 1024) {
        parse_photon(&String::from_utf8_lossy(&b), &mut c);
    }
    c
}

fn cands_nominatim(q: &str, seq: u64) -> Vec<Cand> {
    // politica de uso do Nominatim: no maximo 1 requisicao por segundo. Reserva a vez sem dormir com o lock.
    static ULTIMO_NOMINATIM: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let espera = {
        let mut u = ULTIMO_NOMINATIM.lock().unwrap_or_else(|e| e.into_inner());
        let agora = std::time::Instant::now();
        let w = u
            .map(|t| std::time::Duration::from_millis(1100).saturating_sub(agora.saturating_duration_since(t)))
            .unwrap_or_default();
        *u = Some(agora + w);
        w
    };
    if !espera.is_zero() {
        std::thread::sleep(espera);
    }
    if BUSCA_ATUAL.load(std::sync::atomic::Ordering::Relaxed) != seq {
        return Vec::new();
    }
    let mut c = Vec::new();
    let npath = format!("/search?format=jsonv2&addressdetails=1&accept-language={}&limit=10&q={}", idioma::code(), rede::url_encode(q));
    if let Some(b) = rede::get("nominatim.openstreetmap.org", &npath, "WacOSWeather/1.0 (WacOS weather app)", 512 * 1024) {
        parse_nominatim(&String::from_utf8_lossy(&b), &mut c);
    }
    c
}

fn ordenar_cands(mut c: Vec<Cand>) -> Vec<(String, Place)> {
    c.sort_by_key(|x| x.rank);
    let mut kept: Vec<Cand> = Vec::new();
    for x in c {
        if x.name.is_empty() || x.onde.is_empty() {
            continue;
        }
        let dup = kept.iter().any(|k| {
            k.name.eq_ignore_ascii_case(&x.name) && (k.lat - x.lat).abs() < 0.25 && (k.lon - x.lon).abs() < 0.25
        });
        if !dup {
            kept.push(x);
        }
        if kept.len() >= 10 {
            break;
        }
    }
    kept.into_iter()
        .map(|x| (x.onde, Place { name: x.name, lat: format!("{:.4}", x.lat), lon: format!("{:.4}", x.lon), ..Default::default() }))
        .collect()
}

fn busca_lugares(q: &str) -> Vec<(String, Place)> {
    let mut c = cands_photon(q);
    c.extend(cands_openmeteo(q));
    c.extend(cands_nominatim(q, u64::MAX));
    ordenar_cands(c)
}

/// entrega `v` à janela numa caixa; quem recebe a mensagem é o dono
fn postar<T>(h: usize, m: u32, w: usize, v: T) {
    let ptr = Box::into_raw(Box::new(v));
    unsafe {
        if PostMessageW(HWND(h as *mut _), m, WPARAM(w), LPARAM(ptr as isize)).is_err() {
            drop(Box::from_raw(ptr));
        }
    }
}
/// os objetos de "results":[…] (chaves dentro de textos não contam)
fn objetos(j: &str) -> Vec<&str> {
    let Some(p) = j.find("\"results\":[") else { return Vec::new() };
    let (mut v, mut nivel, mut ini, mut texto, mut escape) = (Vec::new(), 0, 0, false, false);
    for (i, c) in j.bytes().enumerate().skip(p + 11) {
        if texto {
            texto = escape || c != b'"';
            escape = !escape && c == b'\\';
            continue;
        }
        match c {
            b'"' => texto = true,
            b'{' => {
                if nivel == 0 {
                    ini = i;
                }
                nivel += 1;
            }
            b'}' if nivel > 0 => {
                nivel -= 1;
                if nivel == 0 {
                    v.push(&j[ini..=i]);
                }
            }
            b']' if nivel == 0 => break,
            _ => {}
        }
    }
    v
}
/// (região e país, lugar) de cada resultado do geocoder
fn achados(j: &str) -> Vec<(String, Place)> {
    objetos(j)
        .into_iter()
        .filter_map(|o| {
            let (la, lo, nome) = (number(o, "latitude"), number(o, "longitude"), rede::json_field(o, "name"));
            if la.is_nan() || lo.is_nan() || nome.is_empty() {
                return None;
            }
            let onde: Vec<String> = ["admin1", "country"].iter().map(|k| rede::json_field(o, k)).filter(|s| !s.is_empty()).collect();
            Some((onde.join(", "), Place { name: nome, lat: format!("{la:.4}"), lon: format!("{lo:.4}"), ..Default::default() }))
        })
        .collect()
}
#[cfg(test)]
mod testes_busca {
    use super::achados;
    #[test]
    fn resultados_do_geocoder() {
        let j = r#"{"results":[{"name":"Mansoûra","latitude":34.86158,"longitude":-1.33935,"admin1":"Tlemcen Province","country":"Algeria","postcodes":["13000"]},{"name":"A } {","latitude":31.0,"longitude":31.0,"country":"Egypt"},{"name":"sem ponto"}],"generationtime_ms":0.1}"#;
        let v = achados(j);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].0.as_str(), v[0].1.name.as_str(), v[0].1.lat.as_str()), ("Tlemcen Province, Algeria", "Mansoûra", "34.8616"));
        assert_eq!((v[1].0.as_str(), v[1].1.name.as_str()), ("Egypt", "A } {"));
        assert!(achados("{\"generationtime_ms\":0.1}").is_empty());
    }
}
/// a escolhida volta pelo WM_DATA, como se a busca só tivesse achado ela (modo Meu Local / Leopard)
fn escolher(i: usize) {
    if i < a().achados.len() {
        let p = a().achados.swap_remove(i).1;
        a().achados.clear();
        postar(wnd().0 as usize, WM_DATA, usize::MAX, p);
        invalidate();
    }
}
/// clica num resultado da busca: mostra a previsão no painel principal SEM adicionar à lista; o botão +
/// aparece fora do painel ao lado do botão da barra lateral para confirmar
fn prever(i: usize) {
    let Some(p) = a().achados.get(i).map(|x| x.1.clone()) else { return };
    if a().previa.is_some() {
        cancelar_previa();
    }
    a().sel_anterior = a().sel;
    a().places.push(p);
    let n = a().places.len() - 1;
    a().sel = n as i32;
    a().previa = Some(n);
    a().achado = i;
    a().status.clear();
    a().dia_aberto = None;
    a().h_scroll = 0.0;
    a().g_scroll = 0.0;
    a().mapa = None;
    a().mapa_bmps.clear();
    a().mapa_aberto = false;
    a().swipe_aberto = None;
    a().swipe_dx = 0.0;
    a().swipe_arrasto = None;
    fetch(n);
    invalidate();
}
/// descarta a prévia temporária (tira o lugar provisório do fim da lista e volta para a cidade anterior)
fn cancelar_previa() {
    if let Some(idx) = a().previa.take() {
        if idx > 0 && idx as usize + 1 == a().places.len() {
            a().places.pop();
        }
        let max = a().places.len().saturating_sub(1) as i32;
        a().sel = a().sel_anterior.clamp(0, max.max(0));
        a().dia_aberto = None;
        a().h_scroll = 0.0;
        a().g_scroll = 0.0;
        a().mapa = None;
        a().mapa_bmps.clear();
        a().mapa_aberto = false;
    }
}
/// botão + pressionado: a prévia já está no fim de places (em memória); grava na lista de verdade
fn confirmar_previa() {
    if a().previa.take().is_some() {
        save();
        a().meu_local = false;
        a().achados.clear();
        fechar_busca();
        a().status.clear();
        invalidate();
    }
}
fn fechar_lista() {
    if !a().achados.is_empty() || a().previa.is_some() {
        a().achados.clear();
        a().meu_local = false;
        cancelar_previa();
        invalidate();
    }
}
/// a lista de escolha no lugar dos cartões
// ponytail: sem rolagem; as 10 linhas cabem numa janela de 590 pt, as de baixo ficam cortadas numa menor
fn lista(top: f32, x0: f32, x1: f32, text_c: Cor, gray: Cor) {
    let white = rgb(255, 255, 255, 1.0);
    let escuro = dark();
    for (i, (onde, p)) in a().achados.iter().enumerate() {
        let r = rf(x0, top + 46.0 * i as f32, x1, top + 46.0 * i as f32 + 42.0);
        let sel = i == a().achado;
        if sel {
            fill(r, if escuro { rgb(255, 255, 255, 0.15) } else { rgb(0, 0, 0, 0.08) }, 9.0);
        }
        // nome em branco e regiao em cinza logo em seguida, na mesma linha (como no iPhone)
        let tx = r.left + 12.0;
        text(&p.name, tf("listname"), rf(tx, r.top, r.right - 6.0, r.bottom), if escuro || sel { white } else { text_c });
        let wn = text_w(tf("listname"), &p.name);
        let rx = tx + wn + 6.0;
        if rx < r.right - 20.0 {
            text(onde, tf("listreg"), rf(rx, r.top, r.right - 8.0, r.bottom), if sel { rgb(255, 255, 255, 0.78) } else { gray });
        }
        hit(4, i as i32, r);
    }
}

fn cond_text(c: i32) -> String {
    cond_text_dia(c, true)
}
/// condição com os nomes do WeatherKit (ja oficial: 晴れ/快晴/ほぼ晴れ/やや曇り/…)
fn cond_text_dia(c: i32, day: bool) -> String {
    let key = match c {
        0 => {
            if day {
                "Ensolarado"
            } else {
                "Céu Limpo"
            }
        }
        1 => {
            if day {
                "Predominantemente Ensolarado"
            } else {
                "Predominantemente Limpo"
            }
        }
        2 => "Parcialmente Nublado",
        3 => "Nublado",
        45 | 48 => "Neblina",
        51 | 53 | 55 => "Garoa",
        56 | 57 => "Garoa Congelante",
        61 | 63 | 80 | 81 => "Chuva",
        66 | 67 => "Chuva Congelante",
        65 | 82 => "Chuva Forte",
        71 | 77 | 85 | 86 => "Pancadas de Neve",
        73 => "Neve",
        75 => "Neve Forte",
        95 => "Tempestade",
        x if x >= 96 => "Tempestade Severa",
        _ => return String::new(),
    };
    tr(key)
}
fn reduced_motion() -> bool {
    let wacos = ajustes::ler_padrao().get("reduzir_movimento").is_some_and(|value| value == "1");
    wacos || weather_sky::windows_reduces_motion()
}

fn sync_sky_timer() {
    let app = a();
    let h = wnd();
    let visible = unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() };
    // o timer tambem anima as miniaturas de clima do painel lateral quando ele esta aberto
    let moving = app.places.iter().enumerate().any(|(i, p)| {
        p.wx.ok && Sky::from_code(p.wx.code).moves(p.wx.day) && (app.side || i as i32 == app.sel)
    });
    match (visible && moving && !app.reduce_motion, app.sky_started.is_some()) {
        (true, false) => {
            if unsafe { SetTimer(h, TIMER_SKY, 33, None) } != 0 {
                app.sky_started = Some(Instant::now());
            }
        }
        (false, true) => {
            let _ = unsafe { KillTimer(h, TIMER_SKY) };
            app.sky_started = None;
        }
        _ => {}
    }
}
fn gm(unix: f64, off: i64) -> (i64, i64, i64) {
    let t = unix as i64 + off;
    let s = t.rem_euclid(86400);
    let wd = (t.div_euclid(86400) + 4).rem_euclid(7); // 1970-01-01 foi quinta-feira
    (s / 3600, s / 60 % 60, wd)
}
fn hour_of(u: f64, off: i64) -> String {
    // Ventura medido: o rotulo horario em japones e "17時" (part-positions-main.md), nao so o numero
    let h = gm(u, off).0;
    if comum::idioma::month_name(1, false).ends_with('月') {
        format!("{h}時")
    } else {
        h.to_string()
    }
}
fn hm_of(u: f64, off: i64) -> String {
    let (h, m, _) = gm(u, off);
    format!("{h}:{m:02}")
}
fn wday_of(u: f64, off: i64) -> i32 {
    gm(u, off).2 as i32
}
/// a temperatura na unidade escolhida (lida uma vez: trocar nos Ajustes vale ao abrir o Tempo de novo; issues #247 e #264)
fn unidade_f() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| comum::temperatura::fahrenheit(ajustes::ler_padrao().get("temperatura").map(String::as_str).unwrap_or("auto")))
}
fn tf_(c: f32) -> f32 {
    comum::temperatura::mostra(c, unidade_f())
}
fn graus(v: f32) -> String {
    format!("{}°", tf_(v).round() as i32)
}
fn grad_fill(r: RectF, a_: Cor, b: Cor, p0: Ponto, p1: Ponto, rad: f32) {
    unsafe {
        if let Some(lg) = linear(app2d::rt(), &[(0.0, a_), (1.0, b)], p0, p1) {
            if rad > 0.0 {
                app2d::rt().FillRoundedRectangle(&rr(r, rad, rad), &lg);
            } else {
                app2d::rt().FillRectangle(&r, &lg);
            }
        }
    }
}
fn sky_fill(r: RectF, w: &Wx) {
    let scene = if w.ok { Sky::from_code(w.code) } else { Sky::Unknown };
    let seconds = a().sky_started.map_or(0.0, |started| started.elapsed().as_secs_f32());
    a().sky_photos.draw(rt(), r, scene, w.day, seconds, w.wind);
}
fn sensacao(w: &Wx) -> String {
    if w.feels < w.temp - 1.0 {
        tr("O vento deixa mais frio do que a temperatura real.")
    } else if w.feels > w.temp + 1.0 {
        tr("A umidade deixa mais quente do que a temperatura real.")
    } else {
        tr("Parecida com a temperatura real.")
    }
}
fn now_unix() -> f64 {
    if std::env::var_os("WACOS_CLIMA_REF").is_some() {
        return 1797561420.0; // 2026-12-18 11:37 JST (mesmo quadro da referencia)
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn city_card(i: usize, r: RectF, golden: bool, dark: bool, text_c: Cor, gray: Cor) {
    let p = a().places[i].clone();
    let white = rgb(255, 255, 255, 1.0);
    let dim = rgb(255, 255, 255, if golden { 0.72 } else { 0.7 });
    let rad = if golden { 14.0 } else { 12.0 };
    if p.wx.ok {
        let (c0, c1) = Sky::from_code(p.wx.code).colors(p.wx.day);
        grad_fill(r, c0, c1, pt(r.left, r.top), pt(r.right, r.bottom), rad);
    } else if golden {
        fill(r, if dark { rgb(255, 255, 255, 0.08) } else { rgb(0, 0, 0, 0.05) }, rad);
    } else {
        fill(r, if dark { rgb(58, 58, 60, 1.0) } else { white }, rad);
    }
    if i as i32 == a().sel {
        let c = if golden && semaforo::aqua() { rgb(0, 136, 255, 1.0) } else { rgb(10, 132, 255, 1.0) };
        if golden {
            stroke_rect(rf(r.left + 1.0, r.top + 1.0, r.right - 1.0, r.bottom - 1.0), c, 13.0, 2.0);
        } else {
            stroke_rect(r, c, 12.0, 2.5);
        }
    }
    let tc = if p.wx.ok { white } else { text_c };
    let tdim = if p.wx.ok { dim } else { gray };
    text(&if i == 0 { tr("Meu Local") } else { p.name.clone() }, tf("side"), rf(r.left + 12.0, r.top + 8.0, r.right - 60.0, r.top + 30.0), tc);
    if i == 0 {
        text(&p.name, tf("small"), rf(r.left + 12.0, r.top + 28.0, r.right - 60.0, r.top + 46.0), tdim);
    }
    if p.wx.ok {
        text(&cond_text(p.wx.code), tf("small"), rf(r.left + 12.0, r.bottom - 24.0, r.right - 60.0, r.bottom - 6.0), dim);
        let x0 = if golden { 80.0 } else { 70.0 };
        text(&graus(p.wx.temp), tf("sidetemp"), rf(r.right - x0, r.top + 4.0, r.right - if golden { 12.0 } else { 10.0 }, r.top + 44.0), white);
    }
    hit(1, i as i32, r);
}

fn paint() {
    if a().tf.is_empty() {
        return;
    }
    if !begin_paint() {
        return;
    }
    sync_sky_timer();
    if bar() > 0.0 {
        tahoe_ui::paint_golden();
        end_paint();
        return;
    }
    a().hits.clear();
    let dark = dark();
    let sz = size();
    let text_c = if dark { rgb(245, 245, 247, 1.0) } else { rgb(29, 29, 31, 1.0) };
    let gray = if dark { rgb(152, 152, 157, 1.0) } else { rgb(134, 134, 139, 1.0) };
    let white = rgb(255, 255, 255, 1.0);
    let dim = rgb(255, 255, 255, 0.7);
    clear(if dark { rgb(30, 30, 30, 1.0) } else { rgb(242, 242, 245, 1.0) });
    let side = a().side;
    let sb = if side { SB_W } else { 0.0 };
    let tog = rf(10.0, 10.0, 38.0, 38.0);
    let toggle = |c: Cor| {
        icon_sidebar(pt((tog.left + tog.right) / 2.0, (tog.top + tog.bottom) / 2.0), c);
        hit(3, 0, tog);
    };
    if side {
        fill(rf(0.0, 0.0, sb, sz.height), if dark { rgb(40, 40, 42, 1.0) } else { rgb(236, 236, 240, 1.0) }, 0.0);
        toggle(text_c);
        let add = rf(sb - 40.0, 10.0, sb - 10.0, 38.0);
        text("\u{E710}", tf("icon"), add, text_c);
        hit(2, 0, add);
        let mut y = 48.0;
        if a().achados.is_empty() {
            for i in 0..a().places.len() {
                city_card(i, rf(8.0, y, sb - 8.0, y + 70.0), false, dark, text_c, gray);
                y += 78.0;
            }
        } else {
            lista(y, 8.0, sb - 8.0, text_c, gray);
        }
        if !a().status.is_empty() {
            text(&a().status.clone(), tf("small"), rf(12.0, sz.height - 30.0, sb - 10.0, sz.height - 8.0), gray);
        }
    }
    let sel = a().sel;
    if sel < 0 || sel as usize >= a().places.len() {
        if !side {
            toggle(text_c);
        }
        end_paint();
        return;
    }
    let pl = a().places[sel as usize].clone();
    let main_r = rf(sb, 0.0, sz.width, sz.height);
    if !pl.wx.ok {
        text(&if pl.loading { tr("Carregando…") } else { tr("Sem conexão com o serviço do tempo.") }, tf("cond"), main_r, gray);
        if !side {
            toggle(text_c);
        }
        end_paint();
        return;
    }
    let w = &pl.wx;
    sky_fill(main_r, w);
    if !side {
        toggle(white);
    }
    let ww = sz.width - sb;
    text(&if sel == 0 { tr("Meu Local") } else { pl.name.clone() }, tf("city"), rf(sb, 24.0, sz.width, 62.0), white);
    if sel == 0 {
        text(&pl.name, tf("smallc"), rf(sb, 58.0, sz.width, 76.0), dim);
    }
    text(&format!(" {}", graus(w.temp)), tf("temp"), rf(sb, 70.0, sz.width, 170.0), white);
    text(&cond_text(w.code), tf("cond"), rf(sb, 168.0, sz.width, 194.0), white);
    if let Some(d0) = w.days.first() {
        text(&cf!(tr("Máx.: %d°  Mín.: %d°"), tf_(d0.hi).round() as i32, tf_(d0.lo).round() as i32), tf("cond"), rf(sb, 192.0, sz.width, 218.0), white);
    }
    let (pad, y0) = (20.0, 236.0);
    let hr = rf(sb + pad, y0, sz.width - pad, y0 + 124.0);
    fill(hr, rgb(255, 255, 255, 0.14), 14.0);
    text(&tr("PREVISÃO POR HORA"), tf("small"), rf(hr.left + 14.0, hr.top + 6.0, hr.right, hr.top + 26.0), dim);
    let now = now_unix();
    let start = w.hours.iter().rposition(|h| h.t <= now).unwrap_or(0);
    let n = 24.min(w.hours.len().saturating_sub(start));
    let largura = hr.right - hr.left - 20.0;
    let cw = largura / (n.min((largura / 52.0) as usize).max(1)) as f32;
    let vis = (largura / cw) as usize;
    for k in 0..n.min(vis) {
        let h = &w.hours[start + k];
        let x = hr.left + 10.0 + k as f32 * cw;
        text(&if k == 0 { tr("Agora") } else { hour_of(h.t, w.off) }, tf("card"), rf(x, hr.top + 30.0, x + cw, hr.top + 50.0), white);
        unsafe {
            tahoe_ui::weather_glyph(h.code, h.day, x + cw * 0.5, hr.top + 69.0, 26.0);
        }
        text(&graus(h.temp), tf("cardbig"), rf(x, hr.top + 88.0, x + cw, hr.top + 114.0), white);
    }
    let col_w = (ww - 3.0 * pad) / 2.0;
    let dr = rf(sb + pad, hr.bottom + pad, sb + pad + col_w, sz.height - pad);
    fill(dr, rgb(255, 255, 255, 0.14), 14.0);
    text(&tr("PREVISÃO PARA 10 DIAS"), tf("small"), rf(dr.left + 14.0, dr.top + 6.0, dr.right, dr.top + 26.0), dim);
    let lo = w.days.iter().map(|d| d.lo).fold(999.0f32, f32::min);
    let hi = w.days.iter().map(|d| d.hi).fold(-999.0f32, f32::max);
    let row_h = 44.0f32.min((dr.bottom - dr.top - 34.0) / w.days.len().max(1) as f32);
    for (k, d) in w.days.iter().enumerate() {
        let yy = dr.top + 30.0 + k as f32 * row_h;
        if yy + row_h > dr.bottom {
            break;
        }
        text(&if k == 0 { tr("Hoje") } else { weekday_short(wday_of(d.t + 12.0 * 3600.0, w.off)) }, tf("card"), rf(dr.left + 14.0, yy, dr.left + 70.0, yy + row_h), white);
        unsafe {
            tahoe_ui::weather_glyph(d.code, true, dr.left + 81.0, yy + row_h * 0.5, 23.0);
        }
        text(&graus(d.lo), tf("rowr"), rf(dr.left + 96.0, yy, dr.left + 136.0, yy + row_h), dim);
        let (bx0, bx1, by) = (dr.left + 146.0, dr.right - 56.0, yy + row_h / 2.0);
        fill(rf(bx0, by - 2.5, bx1, by + 2.5), rgb(0, 0, 0, 0.18), 2.5);
        let span = (hi - lo).max(1.0);
        let a_ = bx0 + (d.lo - lo) / span * (bx1 - bx0);
        let b_ = bx0 + (d.hi - lo) / span * (bx1 - bx0);
        fill(rf(a_, by - 2.5, (a_ + 6.0).max(b_), by + 2.5), rgb(255, 196, 64, 1.0), 2.5);
        text(&graus(d.hi), tf("rowr"), rf(dr.right - 52.0, yy, dr.right - 12.0, yy + row_h), white);
    }
    let qx = dr.right + pad;
    let qw = (sz.width - pad - qx - pad) / 2.0;
    let qh = 150.0f32.min((dr.bottom - dr.top - pad) / 2.0);
    let quad = |i: i32, title: &str, big: &str, sub: &str| {
        let x = qx + (i % 2) as f32 * (qw + pad);
        let yy = dr.top + (i / 2) as f32 * (qh + pad);
        let r = rf(x, yy, x + qw, yy + qh);
        fill(r, rgb(255, 255, 255, 0.14), 14.0);
        text(title, tf("small"), rf(r.left + 14.0, r.top + 6.0, r.right, r.top + 26.0), dim);
        text(big, tf("cityl"), rf(r.left + 14.0, r.top + 30.0, r.right - 8.0, r.top + 70.0), white);
        text(sub, tf("smallwrap"), rf(r.left + 14.0, r.top + 72.0, r.right - 10.0, r.bottom - 8.0), white);
    };
    quad(0, &tr("SENSAÇÃO"), &graus(w.feels), &sensacao(w));
    quad(1, &tr("UMIDADE"), &format!("{}%", w.hum.round() as i32), "");
    quad(2, &tr("VENTO"), &format!("{} km/h", w.wind.round() as i32), "");
    if let Some(d0) = w.days.first() {
        quad(3, &tr("NASCER DO SOL"), &hm_of(d0.rise, w.off), &format!("{}{}", tr("Pôr do sol: "), hm_of(d0.set, w.off)));
    }
    end_paint();
}

/// campo sobre o nome do cartão `i`; só o Enter grava (Esc ou clique fora deixam o nome como estava)
fn renomear(i: usize) {
    if i == 0 || i >= a().places.len() {
        return; // o "Meu Local" tem o rótulo do app
    }
    a().side = true;
    a().side_anim = 1.0;
    fechar_busca();
    let g = bar() > 0.0;
    // as mesmas posições dos cartões em tahoe_ui::sidebar_card e paint()
    let (y, x0, x1) = if g {
        let th = side_tahoe();
        let sy = if th { 8.0 } else { 0.0 };
        let pr = side_panel_rect(270.0, size().height);
        let sx0 = if th { pr.left + 9.0 } else { 9.0 };
        let sx1 = if th { pr.right - 8.0 } else { 262.0 };
        (108.0 + sy + 78.0 * i as f32, sx0 + 10.0, sx1 - 86.0)
    } else {
        (48.0 + 78.0 * i as f32, 20.0, SB_W - 68.0)
    };
    field_open(rf(x0, y + 5.0, x1, y + 29.0), &a().places[i].name.clone(), 13.0, true, move |t, key| {
        let nome: String = t.trim().chars().take(60).collect();
        if key == VK_RETURN.0 as i32 && !nome.is_empty() {
            if let Some(p) = a().places.get_mut(i) {
                p.name = nome;
                save();
            }
        }
    });
    invalidate();
}

/// abre/fecha a barra lateral: no Tahoe desliza como no Safari (mola suave), nos outros temas troca na hora
fn definir_lateral(h: HWND, aberto: bool) {
    a().side = aberto;
    a().swipe_aberto = None;
    a().swipe_dx = 0.0;
    a().swipe_arrasto = None;
    if !aberto {
        fechar_busca();
        if a().previa.is_some() || !a().achados.is_empty() {
            fechar_lista();
        }
    }
    if !side_tahoe() || a().reduce_motion {
        a().side_anim = if aberto { 1.0 } else { 0.0 };
        a().side_animando = false;
        unsafe {
            let _ = KillTimer(h, TIMER_ANIM);
        }
    } else {
        let alvo = if aberto { 1.0 } else { 0.0 };
        if (a().side_anim - alvo).abs() <= 0.001 {
            a().side_anim = alvo;
        } else if !a().side_animando {
            a().side_animando = true;
            unsafe {
                let _ = SetTimer(h, TIMER_ANIM, 15, None);
            }
        }
    }
    invalidate();
}

/// posiciona a janela de composição do IME logo abaixo do campo de busca (campo desenhado pelo app)
fn pos_ime_busca() {
    let Some(sr) = a().g_search else { return };
    let s_ = sc();
    let mut txt = a().search.string();
    if !a().search_comp.is_empty() {
        txt.push_str(&String::from_utf16_lossy(&a().search_comp));
    }
    let tw = text_w(tf("searchg"), &txt);
    let x = (sr.left + 30.0 + tw.min((sr.right - sr.left - 44.0).max(0.0))) * s_;
    let y = (sr.bottom + 46.0) * s_; // o indicador de modo do IME (badge) e desenhado acima deste ponto: fica abaixo do campo
    unsafe {
        let h = wnd();
        let imc = ImmGetContext(h);
        if imc.is_invalid() {
            return;
        }
        let cf = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: x.round() as i32, y: y.round() as i32 }, ..Default::default() };
        let _ = ImmSetCompositionWindow(imc, &cf);
        let _ = ImmReleaseContext(h, imc);
    }
}

/// campo de busca do painel lateral: desenhado com DirectWrite (sem o EDIT nativo, que ficava um retângulo
/// opaco feio dentro do vidro), com cursor piscando, seleção, IME e teclado tratados em proc_
fn abrir_busca_ui() {
    a().search_foco = true;
    a().caret_vis = true;
    a().side = true;
    a().swipe_aberto = None;
    a().swipe_dx = 0.0;
    a().swipe_arrasto = None;
    unsafe {
        let h = wnd();
        let _ = KillTimer(h, TIMER_CARETA);
        let _ = SetTimer(h, TIMER_CARETA, 530, None);
    }
    pos_ime_busca();
    invalidate();
}

fn fechar_busca() {
    a().busca_seq += 1;
    unsafe {
        let _ = KillTimer(wnd(), TIMER_BUSCA);
    }
    if a().search_foco {
        a().search_foco = false;
        a().search.set_text("", false);
        a().search_comp.clear();
        a().search_comp_caret = 0;
        a().caret_vis = false;
        unsafe {
            let _ = KillTimer(wnd(), TIMER_CARETA);
        }
        invalidate();
    }
}

fn open_search() {
    let g = bar() > 0.0;
    if g {
        abrir_busca_ui();
        return;
    }
    let fr = rf(12.0, 12.0, SB_W - 46.0, 36.0);
    field_open(fr, "", 13.0, false, |t, key| {
        if key == VK_RETURN.0 as i32 {
            search(t);
        } else if key == VK_ESCAPE.0 as i32 {
            a().meu_local = false;
        }
    });
}

extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_GETMINMAXINFO => {
                // tamanho minimo da janela do Tempo medido no guia (Ventura): 984x640 logicos
                let mmi = &mut *(l.0 as *mut MINMAXINFO);
                let k = sc();
                mmi.ptMinTrackSize.x = (984.0 * k).round() as i32;
                mmi.ptMinTrackSize.y = (640.0 * k).round() as i32;
                return LRESULT(0);
            }
            WM_PAINT => return wm_paint(h, paint),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => {
                on_size(l);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                on_dpi(w_, l);
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                a().reduce_motion = reduced_motion();
                invalidate();
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                a().reduce_motion = reduced_motion();
                invalidate();
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w_.0 as *mut _);
                if bar() > 0.0 {
                    if !dark() {
                        return field_colors(dc, colorref(249, 250, 251));
                    }
                    let c = sidebar_color();
                    let mx = |v: f32| ((v + (1.0 - v) * 0.08) * 255.0).round() as u8;
                    return field_colors(dc, colorref(mx(c.r), mx(c.g), mx(c.b)));
                }
                return field_colors(dc, if dark() { colorref(40, 40, 42) } else { colorref(236, 236, 240) });
            }
            WM_FIELDLOST => {
                let fh = app2d::s().field.h;
                if !fh.0.is_null() && GetFocus() != fh {
                    field_close();
                }
                return LRESULT(0);
            }
            WM_MAPA => {
                let m = *Box::from_raw(l.0 as *mut Mapa);
                if a().mapa.as_ref().is_some_and(|x| x.key == m.key) {
                    a().mapa = Some(m);
                    a().mapa_bmps.clear();
                }
                invalidate();
                return LRESULT(0);
            }
            WM_DATA => {
                if w_.0 == usize::MAX {
                    let p = *Box::from_raw(l.0 as *mut Place);
                    if a().previa.is_some() {
                        cancelar_previa();
                    }
                    if !p.name.is_empty() && a().meu_local {
                        a().meu_local = false;
                        a().places.push(p);
                        let last = a().places.len() - 1;
                        a().places.swap(0, last);
                        set_my_place(0);
                        a().sel = 0;
                        a().swipe_aberto = None;
                        a().swipe_dx = 0.0;
                        a().swipe_arrasto = None;
                        save();
                        fetch(0);
                        fetch(last);
                        a().status.clear();
                    } else if !p.name.is_empty() {
                        a().places.push(p);
                        a().sel = a().places.len() as i32 - 1;
                        save();
                        fetch(a().sel as usize);
                        a().status.clear();
                        // adicionado só pelas coordenadas: já oferece o nome (GitHub #81)
                        let n = &a().places[a().sel as usize];
                        if n.name == format!("{}, {}", n.lat, n.lon) {
                            renomear(a().sel as usize);
                        }
                    } else {
                        a().status = tr("Cidade não encontrada.");
                    }
                } else {
                    let (tok, wx) = *Box::from_raw(l.0 as *mut (u64, Wx));
                    if let Some(p) = a().places.get_mut(w_.0) {
                        if p.token == tok {
                            p.loading = false;
                            if wx.ok {
                                p.wx = wx;
                            }
                        }
                    }
                }
                invalidate();
                return LRESULT(0);
            }
            WM_LISTA => {
                let (seq, consulta, v) = *Box::from_raw(l.0 as *mut (u64, String, Vec<(String, Place)>));
                if seq != a().busca_seq {
                    return LRESULT(0);
                }
                if a().previa.is_some() {
                    // atualizacao tardia da mesma consulta (ex.: Nominatim depois do parcial): nao mexe na previa
                    if consulta == a().search.string().trim() {
                        return LRESULT(0);
                    }
                    cancelar_previa();
                }
                let vazio = v.is_empty();
                a().achados = v;
                a().achado = 0;
                a().status.clear();
                if !vazio && !a().side {
                    definir_lateral(h, true);
                }
                invalidate();
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == TIMER_ANIM => {
                let alvo = if a().side { 1.0 } else { 0.0 };
                let d = alvo - a().side_anim;
                if d.abs() <= 0.012 {
                    a().side_anim = alvo;
                    a().side_animando = false;
                    let _ = KillTimer(h, TIMER_ANIM);
                    if !a().side {
                        a().g_search = None;
                        if a().search_foco {
                            fechar_busca();
                        }
                    }
                } else {
                    a().side_anim += d * 0.24;
                }
                invalidate();
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == TIMER_BUSCA => {
                let _ = KillTimer(h, TIMER_BUSCA);
                if a().search_foco && !a().meu_local {
                    let q = a().search.string();
                    buscar_agora(h, q, true);
                }
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == TIMER_CARETA => {
                if a().search_foco {
                    a().caret_vis = !a().caret_vis;
                    invalidate();
                } else {
                    let _ = KillTimer(h, TIMER_CARETA);
                }
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == TIMER_FORECAST => {
                for i in 0..a().places.len() {
                    fetch(i);
                }
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == TIMER_SKY => {
                if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
                    invalidate();
                } else {
                    sync_sky_timer();
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                if bar() > 0.0 {
                    tahoe_ui::on_wheel(h, l, w_);
                    invalidate();
                }
                return LRESULT(0);
            }
            0x020E => {
                // gesto horizontal (dois dedos no trackpad / inclinacao do mouse): revela ou fecha o botao de apagar
                if bar() > 0.0 && a().side && !a().mapa_aberto && a().achados.is_empty() {
                    let d = ((w_.0 >> 16) & 0xFFFF) as u16 as i16;
                    let p = screen_to_client(h, l);
                    let (x, y) = (p.x as f32 / sc(), p.y as f32 / sc());
                    if d > 0 {
                        if let Some(i) = a().hits.iter().find(|ht| ht.kind == 1 && in_rect(&ht.r, x, y)).map(|ht| ht.arg) {
                            if a().places.len() > 1 {
                                a().swipe_aberto = Some(i);
                                a().swipe_dx = -tahoe_ui::SWIPE_W;
                                a().swipe_arrasto = None;
                                invalidate();
                            }
                        }
                    } else if d < 0 && a().swipe_aberto.is_some() {
                        a().swipe_aberto = None;
                        a().swipe_dx = 0.0;
                        invalidate();
                    }
                }
                return LRESULT(0);
            }
            WM_POP_LEAVE => {
                // saiu do balao: volta ao estado padrao do dia (sem hora selecionada)
                if a().detalhe.is_some() && !a().pop_arrastando && a().detalhe_hora.is_some() {
                    a().detalhe_hora = None;
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_POP_WHEEL => {
                if a().detalhe.is_some() {
                    let maxs = (a().pop_full_h - a().pop_vis_h).max(0.0);
                    if maxs > 0.0 {
                        let delta = w_.0 as i32 as f32;
                        a().pop_scroll = (a().pop_scroll - delta / 120.0 * 48.0).clamp(0.0, maxs);
                        invalidate();
                    }
                }
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                if a().detalhe.is_some() {
                    if let Some(pr) = a().g_pop_plot {
                        let s_ = sc();
                        let x = get_x_lparam(l) as f32 / s_;
                        let y = get_y_lparam(l) as f32 / s_;
                        if in_rect(&pr, x, y) {
                            let hr = ((x - pr.left) / (pr.right - pr.left).max(1.0) * 24.0).clamp(0.0, 23.75);
                            let hq = (hr * 2.0).round() / 2.0;
                            if a().detalhe_hora != Some(hq) {
                                a().detalhe_hora = Some(hq);
                                invalidate();
                            }
                        } else if !a().pop_arrastando && a().detalhe_hora.is_some() {
                            a().detalhe_hora = None;
                            invalidate();
                        }
                    }
                    if a().pop_arrastando {
                        return LRESULT(0);
                    }
                }
                if let Some((idx, sx, sy)) = a().swipe_arrasto {
                    let s_ = sc();
                    let (x, y) = (get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                    let (dx, dy) = (x - sx, y - sy);
                    if a().places.len() > 1 && (dx.abs() > 6.0 || dy.abs() > 6.0) {
                        a().swipe_dx = dx.min(0.0).clamp(-tahoe_ui::SWIPE_W, 0.0);
                        invalidate();
                    }
                    let _ = idx;
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_LBUTTONUP => {
                if a().pop_arrastando {
                    a().pop_arrastando = false;
                    let _ = ReleaseCapture();
                    return LRESULT(0);
                }
                if let Some((idx, sx, sy)) = a().swipe_arrasto.take() {
                    let _ = ReleaseCapture();
                    let s_ = sc();
                    let (x, y) = (get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                    let arrastou = (x - sx).abs() > 7.0 || (y - sy).abs() > 7.0;
                    if arrastou {
                        if a().swipe_dx <= -tahoe_ui::SWIPE_W * 0.45 && a().places.len() > 1 {
                            a().swipe_aberto = Some(idx);
                            a().swipe_dx = -tahoe_ui::SWIPE_W;
                        } else {
                            a().swipe_aberto = None;
                            a().swipe_dx = 0.0;
                        }
                    } else {
                        // clique simples: escolhe a cidade
                        a().swipe_aberto = None;
                        a().swipe_dx = 0.0;
                        a().sel = idx;
                        a().dia_aberto = None;
                        a().h_scroll = 0.0;
                        a().g_scroll = 0.0;
                    }
                    invalidate();
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_CAPTURECHANGED => {
                a().pop_arrastando = false;
                if let Some((idx, _, _)) = a().swipe_arrasto.take() {
                    if a().swipe_dx <= -tahoe_ui::SWIPE_W * 0.45 && a().places.len() > 1 {
                        a().swipe_aberto = Some(idx);
                        a().swipe_dx = -tahoe_ui::SWIPE_W;
                    } else {
                        a().swipe_aberto = None;
                        a().swipe_dx = 0.0;
                    }
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_LBUTTONDOWN | WM_RBUTTONUP => {
                let s_ = sc();
                let (x, y) = (get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                if !app2d::s().field.h.0.is_null() {
                    field_close();
                }
                if a().mapa_aberto {
                    if m == WM_LBUTTONDOWN {
                        if let Some(ht) = a().hits.iter().find(|ht| (50..=51).contains(&ht.kind) && in_rect(&ht.r, x, y)).cloned() {
                            if ht.kind == 50 {
                                a().mapa_camada = ht.arg;
                            } else {
                                a().mapa_hora = (a().mapa_hora + ht.arg).clamp(0, 23);
                            }
                            invalidate();
                            return LRESULT(0);
                        }
                        let fechar = a().g_overlay_close.as_ref().is_some_and(|r| in_rect(r, x, y));
                        let fora = a().g_overlay_rect.as_ref().is_none_or(|r| !in_rect(r, x, y));
                        if fechar || fora {
                            a().mapa_aberto = false;
                            invalidate();
                        }
                    }
                    return LRESULT(0);
                }
                // popover de detalhe: setas/dias, arrasto no grafico (hora), clique dentro consome, clique fora fecha
                if a().detalhe.is_some() {
                    if m == WM_LBUTTONDOWN {
                        let pk = a().detalhe.map(|d| d.0).unwrap_or(0);
                        let n = a().places.get(a().sel.max(0) as usize).map(|p| p.wx.days.len().max(1) as i32).unwrap_or(1);
                        let pop_hit = a().hits.iter().find(|ht| (20..=22).contains(&ht.kind) && in_rect(&ht.r, x, y)).cloned();
                        if let Some(ht) = pop_hit {
                            let cur = a().detalhe.map(|d| d.1).unwrap_or(0);
                            let novo = match ht.kind {
                                20 => (cur - 1).max(0),
                                21 => (cur + 1).min(n - 1),
                                22 => ht.arg.clamp(0, n - 1),
                                _ => cur,
                            };
                            a().detalhe = Some((pk, novo));
                            a().detalhe_hora = None;
                            a().pop_scroll = 0.0;
                            invalidate();
                            return LRESULT(0);
                        }
                        if let Some(pr) = a().g_pop_plot {
                            if in_rect(&pr, x, y) {
                                let hr = ((x - pr.left) / (pr.right - pr.left).max(1.0) * 24.0).clamp(0.0, 23.75);
                                a().detalhe_hora = Some((hr * 4.0).round() / 4.0);
                                a().pop_arrastando = true;
                                let _ = SetCapture(h);
                                invalidate();
                                return LRESULT(0);
                            }
                        }
                        // clicar em outro cartao/linha com o balao aberto troca direto de balao; repetir no mesmo fecha
                        let abrir = a().hits.iter().find(|ht| (ht.kind == 5 || (30..=41).contains(&ht.kind)) && in_rect(&ht.r, x, y)).cloned();
                        let atual = a().detalhe;
                        a().detalhe = None;
                        a().detalhe_hora = None;
                        a().pop_arrastando = false;
                        a().pop_scroll = 0.0;
                        if let Some(ht) = abrir {
                            let nk = if ht.kind == 5 { 31 } else { ht.kind };
                            let nd = if ht.kind == 5 { ht.arg } else { 0 };
                            if atual != Some((nk, nd)) {
                                a().detalhe = Some((nk, nd));
                                a().g_pop_tile = Some(ht.r);
                            }
                        }
                        invalidate();
                    }
                    return LRESULT(0);
                }
                // botão + (fora do painel, ao lado do botão da barra lateral): confirma a prévia na lista
                let mais = a().hits.iter().find(|ht| ht.kind == 11 && in_rect(&ht.r, x, y)).map(|ht| ht.arg);
                if mais.is_some() {
                    if m == WM_LBUTTONDOWN {
                        confirmar_previa();
                    }
                    return LRESULT(0);
                }
                // linha da lista: mostra a prévia (o + adiciona); qualquer outro clique fecha a lista
                let linha = a().hits.iter().find(|ht| ht.kind == 4 && in_rect(&ht.r, x, y)).map(|ht| ht.arg);
                if let Some(i) = linha {
                    if m == WM_LBUTTONDOWN {
                        if a().meu_local || bar() <= 0.0 {
                            escolher(i as usize);
                        } else {
                            prever(i as usize);
                        }
                    }
                    return LRESULT(0);
                }
                if a().search_foco {
                    // botao de limpar (x) dentro do campo
                    let limpar = a().hits.iter().any(|ht| ht.kind == 12 && in_rect(&ht.r, x, y));
                    if m == WM_LBUTTONDOWN && limpar {
                        a().search.set_text("", false);
                        a().search_comp.clear();
                        a().search_comp_caret = 0;
                        a().achados.clear();
                        if a().previa.is_some() {
                            cancelar_previa();
                        }
                        a().busca_seq += 1;
                        let _ = KillTimer(h, TIMER_BUSCA);
                        a().status.clear();
                        a().caret_vis = true;
                        let _ = KillTimer(h, TIMER_CARETA);
                        let _ = SetTimer(h, TIMER_CARETA, 530, None);
                        pos_ime_busca();
                        invalidate();
                        return LRESULT(0);
                    }
                    if m == WM_LBUTTONDOWN && a().g_search.as_ref().is_some_and(|r| in_rect(r, x, y)) {
                        let shift = key_down(VK_SHIFT.0);
                        let fmt: IDWriteTextFormat = tf("searchg").clone();
                        a().search.click(dw(), &fmt, pt(x, y), shift);
                        a().caret_vis = true;
                        let _ = KillTimer(h, TIMER_CARETA);
                        let _ = SetTimer(h, TIMER_CARETA, 530, None);
                        pos_ime_busca();
                        invalidate();
                        return LRESULT(0);
                    }
                    fechar_busca();
                }
                fechar_lista();
                for ht in a().hits.clone() {
                    if !in_rect(&ht.r, x, y) {
                        continue;
                    }
                    if !a().side && matches!(ht.kind, 1 | 2 | 9) {
                        continue;
                    }
                    match ht.kind {
                        9 => {
                            if m == WM_LBUTTONDOWN {
                                apagar_place(ht.arg as usize);
                            }
                            return LRESULT(0);
                        }
                        3 => {
                            definir_lateral(h, !a().side);
                        }
                        2 => {
                            open_search();
                            invalidate();
                        }
                        1 => {
                            if m == WM_RBUTTONUP {
                                a().swipe_aberto = None;
                                a().swipe_dx = 0.0;
                                a().swipe_arrasto = None;
                                let scr = to_screen(h, get_x_lparam(l), get_y_lparam(l));
                                if let Ok(mm) = CreatePopupMenu() {
                                    if ht.arg > 0 {
                                        append_menu(mm, MF_STRING, 2, &tr("Usar como Meu Local"));
                                        append_menu(mm, MF_STRING, 3, &tr("Renomear"));
                                    }
                                    append_menu(mm, MF_STRING | if a().places.len() > 1 { MF_ENABLED } else { MF_GRAYED }, 1, &tr("Apagar"));
                                    let k = TrackPopupMenu(mm, TPM_RETURNCMD | TPM_RIGHTBUTTON, scr.x, scr.y, 0, h, None).0;
                                    let _ = DestroyMenu(mm);
                                    if k == 3 {
                                        a().sel = ht.arg;
                                        renomear(ht.arg as usize);
                                    } else if k == 2 {
                                        a().places.swap(0, ht.arg as usize);
                                        set_my_place(0);
                                        a().sel = 0;
                                        save();
                                    } else if k == 1 && a().places.len() > 1 {
                                        apagar_place(ht.arg as usize);
                                    }
                                }
                            } else if a().swipe_aberto == Some(ht.arg) {
                                // clique no cartao ja aberto: fecha o botao de apagar
                                a().swipe_aberto = None;
                                a().swipe_dx = 0.0;
                                invalidate();
                            } else {
                                // pressiona: pode virar deslize para a esquerda ou clique simples (escolhe no soltar)
                                a().swipe_aberto = None;
                                a().swipe_dx = 0.0;
                                a().swipe_arrasto = Some((ht.arg, x, y));
                                let _ = SetCapture(h);
                                invalidate();
                            }
                        }
                        5 => {
                            // linha da previsao de 10 dias: abre o detalhe do dia (popover) ancorado na linha
                            if m == WM_LBUTTONDOWN {
                                a().dia_aberto = None;
                                a().detalhe = Some((31, ht.arg));
                                a().detalhe_hora = None;
                                a().pop_scroll = 0.0;
                                a().g_pop_tile = Some(ht.r);
                                invalidate();
                            }
                        }
                        8 => {
                            if m == WM_LBUTTONDOWN {
                                a().mapa_aberto = true;
                                invalidate();
                            }
                        }
                        k @ 30..=41 => {
                            if m == WM_LBUTTONDOWN {
                                a().detalhe = Some((k, 0));
                                a().detalhe_hora = None;
                                a().pop_scroll = 0.0;
                                a().g_pop_tile = Some(ht.r);
                                invalidate();
                            }
                        }
                        60 => {
                            if m == WM_LBUTTONDOWN {
                                set_app_setting("barra_clima", "1");
                                invalidate();
                            }
                        }
                        61 => {
                            if m == WM_LBUTTONDOWN {
                                set_app_setting("clima_barra_promo", "0");
                                invalidate();
                            }
                        }
                        _ => {}
                    }
                    return LRESULT(0);
                }
                if m == WM_LBUTTONDOWN && a().swipe_aberto.is_some() {
                    a().swipe_aberto = None;
                    a().swipe_dx = 0.0;
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_IME_SETCONTEXT => {
                if a().search_foco && w_.0 != 0 {
                    // esconde a janelinha de composicao do Windows (desenhamos o texto no campo); candidatos continuam
                    let lp = l.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as i64 as isize);
                    return DefWindowProcW(h, m, w_, LPARAM(lp));
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_IME_STARTCOMPOSITION => {
                if a().search_foco {
                    a().search_comp.clear();
                    a().search_comp_caret = 0;
                    a().caret_vis = true;
                    pos_ime_busca();
                    invalidate();
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_IME_COMPOSITION => {
                if a().search_foco {
                    let flags = l.0 as u32;
                    let mut commit = false;
                    let hwnd = wnd();
                    let imc = ImmGetContext(hwnd);
                    if !imc.is_invalid() {
                        if flags & GCS_RESULTSTR.0 != 0 {
                            let n = ImmGetCompositionStringW(imc, GCS_RESULTSTR, None, 0);
                            if n > 0 {
                                let mut buf = vec![0u16; (n as usize) / 2];
                                let got = ImmGetCompositionStringW(imc, GCS_RESULTSTR, Some(buf.as_mut_ptr() as *mut _), n as u32);
                                let len = ((got.max(0) as usize) / 2).min(buf.len());
                                for u_ in &buf[..len] {
                                    a().search.on_char(*u_);
                                }
                                if len > 0 {
                                    commit = true;
                                }
                            }
                            a().search_comp.clear();
                        }
                        if flags & GCS_COMPSTR.0 != 0 {
                            a().search_comp.clear();
                            let n = ImmGetCompositionStringW(imc, GCS_COMPSTR, None, 0);
                            if n > 0 {
                                let mut buf = vec![0u16; (n as usize) / 2];
                                let got = ImmGetCompositionStringW(imc, GCS_COMPSTR, Some(buf.as_mut_ptr() as *mut _), n as u32);
                                let len = ((got.max(0) as usize) / 2).min(buf.len());
                                a().search_comp.extend_from_slice(&buf[..len]);
                            }
                            let cp = ImmGetCompositionStringW(imc, GCS_CURSORPOS, None, 0);
                            a().search_comp_caret = cp.max(0) as usize;
                        }
                        let _ = ImmReleaseContext(hwnd, imc);
                    }
                    a().caret_vis = true;
                    let _ = KillTimer(h, TIMER_CARETA);
                    let _ = SetTimer(h, TIMER_CARETA, 530, None);
                    if commit && !a().meu_local {
                        agendar_busca();
                    }
                    pos_ime_busca();
                    invalidate();
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_IME_ENDCOMPOSITION => {
                if a().search_foco {
                    a().search_comp.clear();
                    a().search_comp_caret = 0;
                    invalidate();
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_CHAR => {
                if a().search_foco {
                    let c = w_.0 as u32;
                    if c >= 32 && c != 127 {
                        if c <= 0xFFFF {
                            a().search.on_char(c as u16);
                        } else if let Some(ch) = char::from_u32(c) {
                            let mut b = [0u16; 2];
                            for u_ in ch.encode_utf16(&mut b) {
                                a().search.on_char(*u_);
                            }
                        }
                        a().caret_vis = true;
                        let _ = KillTimer(h, TIMER_CARETA);
                        let _ = SetTimer(h, TIMER_CARETA, 530, None);
                        if !a().meu_local {
                            agendar_busca();
                        }
                        pos_ime_busca();
                        invalidate();
                    }
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w_, l);
            }
            WM_KEYDOWN => {
                if w_.0 == VK_ESCAPE.0 as usize && a().mapa_aberto {
                    a().mapa_aberto = false;
                    invalidate();
                    return LRESULT(0);
                }
                if a().search_foco {
                    match VIRTUAL_KEY(w_.0 as u16) {
                        VK_ESCAPE => {
                            a().meu_local = false;
                            if !a().search.is_empty() || !a().achados.is_empty() || a().previa.is_some() {
                                fechar_lista();
                                a().search.set_text("", false);
                                a().search_comp.clear();
                                a().search_comp_caret = 0;
                                a().busca_seq += 1;
                                let _ = KillTimer(h, TIMER_BUSCA);
                                a().status.clear();
                                a().caret_vis = true;
                                let _ = KillTimer(h, TIMER_CARETA);
                                let _ = SetTimer(h, TIMER_CARETA, 530, None);
                                pos_ime_busca();
                                invalidate();
                            } else {
                                fechar_busca();
                            }
                            return LRESULT(0);
                        }
                        VK_RETURN => {
                            let _ = KillTimer(h, TIMER_BUSCA);
                            if !a().achados.is_empty() {
                                let i = a().achado.min(a().achados.len() - 1);
                                if a().meu_local || bar() <= 0.0 {
                                    escolher(i);
                                } else {
                                    prever(i);
                                }
                            } else {
                                let t = a().search.string();
                                if !t.trim().is_empty() {
                                    buscar_agora(h, t, false);
                                }
                            }
                            return LRESULT(0);
                        }
                        _ => {}
                    }
                    let antes = a().search.string();
                    let shift = key_down(VK_SHIFT.0);
                    let ctrl = key_down(VK_CONTROL.0);
                    if a().search.on_key(w_.0 as u16, shift, ctrl) {
                        a().caret_vis = true;
                        let _ = KillTimer(h, TIMER_CARETA);
                        let _ = SetTimer(h, TIMER_CARETA, 530, None);
                        let agora = a().search.string();
                        if agora != antes {
                            if agora.trim().is_empty() {
                                a().busca_seq += 1;
                                let _ = KillTimer(h, TIMER_BUSCA);
                                a().achados.clear();
                                if a().previa.is_some() {
                                    cancelar_previa();
                                }
                                a().status.clear();
                            } else if !a().meu_local {
                                agendar_busca();
                            }
                        }
                        pos_ime_busca();
                        invalidate();
                    }
                    return LRESULT(0);
                }
                let ctrl = key_down(VK_CONTROL.0);
                if ctrl && w_.0 == 'W' as usize {
                    let _ = DestroyWindow(h);
                }
                if ctrl && w_.0 == 'R' as usize {
                    for i in 0..a().places.len() {
                        fetch(i);
                    }
                }
                if !a().achados.is_empty() {
                    // o teclado na lista de escolha
                    match VIRTUAL_KEY(w_.0 as u16) {
                        VK_UP => a().achado = a().achado.saturating_sub(1),
                        VK_DOWN => a().achado = (a().achado + 1).min(a().achados.len() - 1),
                        VK_RETURN => {
                            if a().meu_local || bar() <= 0.0 {
                                escolher(a().achado);
                            } else {
                                prever(a().achado);
                            }
                        }
                        VK_ESCAPE => fechar_lista(),
                        _ => {}
                    }
                    invalidate();
                    return LRESULT(0);
                }
                if w_.0 == VK_UP.0 as usize && a().sel > 0 {
                    a().sel -= 1;
                    invalidate();
                }
                if w_.0 == VK_DOWN.0 as usize && ((a().sel + 1) as usize) < a().places.len() {
                    a().sel += 1;
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                let _ = KillTimer(h, TIMER_SKY);
                let _ = KillTimer(h, TIMER_FORECAST);
                let _ = KillTimer(h, TIMER_ANIM);
                let _ = KillTimer(h, TIMER_CARETA);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w_, l)
    }
}

/// janela propria (em camadas) do balao de detalhe: pode sair da janela do Tempo como um NSPopover
unsafe extern "system" fn proc_popup(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let main_h = app2d::wnd();
            let _ = ScreenToClient(main_h, &mut pt);
            if msg == WM_MOUSEMOVE {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
            }
            let lp_main = (((pt.y as isize) & 0xFFFF) << 16) | ((pt.x as isize) & 0xFFFF);
            let _ = PostMessageW(main_h, msg, wp, LPARAM(lp_main));
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) as i16) as i32;
            let _ = PostMessageW(app2d::wnd(), WM_POP_WHEEL, WPARAM(delta as usize), LPARAM(0));
            LRESULT(0)
        }
        0x02A3 => {
            // WM_MOUSELEAVE
            let _ = PostMessageW(app2d::wnd(), WM_POP_LEAVE, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
fn criar_popup(owner: HWND) -> Option<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let cls = wz("ClimaPopover");
        let t = wz("");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc_popup),
            hInstance: inst,
            lpszClassName: pc(&cls),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            pc(&cls),
            pc(&t),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            None,
            inst,
            None,
        )
        .ok()
    }
}

fn main() {
    if !app2d::init() {
        std::process::exit(1);
    }
    *A.get() = Some(App {
        side: true,
        side_anim: 1.0,
        file: data_path("clima.txt"),
        meu_local: tem_arg("--meu-local"),
        reduce_motion: reduced_motion(),
        ..Default::default()
    });
    load();
    // cria a janela e dispara a busca do tempo antes de montar os formatos de texto: o DirectWrite leva alguns
    // segundos para carregar as milhares de fontes do sistema, e a rede corre em paralelo com isso
    set_bar_wanted(52.0);
    set_bar_sempre();
    // o Clima do macOS 15 também tem a barra unificada, com a busca na lateral
    pedir_vidro_lateral();
    let aq = !semaforo::leopard();
    let Some(h) = create_main("ClimaJanela", &tr("Clima"), proc_, if aq { 1070 } else { 1080 }, if aq { 768 } else { 760 }) else { std::process::exit(1) };
    // a janela lembrada pode ser menor que o minimo do app Tempo (984x640): garante o tamanho minimo
    unsafe {
        let mut wr = RECT::default();
        let _ = GetWindowRect(h, &mut wr);
        let k = sc();
        let minw = (984.0 * k).round() as i32;
        let minh = (640.0 * k).round() as i32;
        let w0 = (wr.right - wr.left).max(minw);
        let h0 = (wr.bottom - wr.top).max(minh);
        if w0 != wr.right - wr.left || h0 != wr.bottom - wr.top {
            let _ = SetWindowPos(h, None, 0, 0, w0, h0, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    a().pop_hwnd = criar_popup(h);
    for i in 0..a().places.len() {
        fetch(i);
    }
    unsafe {
        SetTimer(h, TIMER_FORECAST, 10 * 60 * 1000, None);
    }
    let fam_pad = family();
    let disp = if has_font("SF Pro Display") || has_font("SF-Pro-Display") { "SF Pro Display".to_string() } else { fam_pad.clone() };
    let base_txt: &str = if has_font("SF Pro Text") || has_font("SF-Pro-Text") { "SF Pro Text" } else { &fam_pad };
    let ic = icon_family();
    use DWRITE_TEXT_ALIGNMENT_CENTER as C;
    use DWRITE_TEXT_ALIGNMENT_LEADING as L;
    use DWRITE_TEXT_ALIGNMENT_TRAILING as T;
    let f = |s: f32, w_: DWRITE_FONT_WEIGHT, al: DWRITE_TEXT_ALIGNMENT, wrap: bool, fam: Option<&str>| fmt_full(s, w_, al, wrap, Some(fam.unwrap_or(base_txt)));
    let me = DWRITE_FONT_WEIGHT_MEDIUM;
    let sb_ = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    let emoji = cjk::format(dw(), "Segoe UI Emoji", DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, 20.0, "").unwrap();
    unsafe {
        let _ = comum::cjk::alinhar(&emoji, C);
        let _ = emoji.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    }
    let small_w = f(11.5, me, L, true, None);
    let small_wrap = f(12.0, me, L, true, None);
    unsafe {
        let _ = small_w.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
    }
    let t = &mut a().tf;
    for (k, v) in [
        ("city", f(30.0, me, C, false, Some(&disp))),
        ("cityl", f(30.0, me, L, false, Some(&disp))),
        ("temp", f(92.0, DWRITE_FONT_WEIGHT_THIN, C, false, Some(&disp))),
        ("cond", f(18.0, me, C, false, None)),
        ("small", f(12.0, me, L, false, None)),
        ("smallwrap", small_wrap),
        ("smallc", f(13.0, me, C, false, None)),
        ("card", f(14.0, me, C, false, None)),
        ("cardbig", f(18.0, me, C, false, None)),
        ("rowr", f(16.0, me, T, false, None)),
        ("emojismall", emoji),
        ("side", f(15.0, sb_, L, false, None)),
        ("listname", f(15.0, me, L, false, None)),
        ("listreg", f(13.0, me, L, false, None)),
        ("sidetemp", f(30.0, DWRITE_FONT_WEIGHT_LIGHT, T, false, Some(&disp))),
        ("icon", f(16.0, DWRITE_FONT_WEIGHT_NORMAL, C, false, Some(&ic))),
        ("cityg", f(24.0, DWRITE_FONT_WEIGHT_NORMAL, C, false, Some(&disp))),
        ("tempg", f(60.0, DWRITE_FONT_WEIGHT_NORMAL, C, false, Some(&disp))),
        ("condg", f(13.0, sb_, C, false, None)),
        ("hdr", f(11.0, sb_, L, false, None)),
        ("hdrc", f(12.0, sb_, C, false, None)),
        ("bigg", f(26.0, me, L, false, Some(&disp))),
        ("smallw", small_w),
        ("searchg", f(12.0, DWRITE_FONT_WEIGHT_NORMAL, L, false, None)),
        ("condtitle", f(14.0, sb_, L, false, None)),
        ("cardg", f(14.0, sb_, C, false, None)),
        ("labelg", f(11.0, sb_, C, false, None)),
        ("hdrg", f(10.0, sb_, L, false, None)),
        ("summary", f(11.0, me, L, false, None)),
        ("hourt", f(11.0, sb_, C, false, None)),
        ("hourv", f(15.0, sb_, C, false, None)),
        ("hourp", f(11.0, sb_, C, false, None)),
        ("bigval", f(26.0, DWRITE_FONT_WEIGHT_NORMAL, L, false, Some(&disp))),
        ("bigvalr", f(26.0, DWRITE_FONT_WEIGHT_NORMAL, T, false, Some(&disp))),
        ("solbig", f(29.3, DWRITE_FONT_WEIGHT_NORMAL, L, false, Some(&disp))),
        ("cmpval", f(18.0, sb_, C, false, Some(&disp))),
        ("pressval", f(17.8, sb_, C, false, Some(&disp))),
        ("cmpunit", f(12.0, sb_, C, false, None)),
        ("cmpms", f(10.5, sb_, C, false, None)),
        ("pressunit", f(12.0, sb_, C, false, None)),
        ("cmpdir", f(9.0, me, C, false, None)),
        ("presslbl", f(11.5, sb_, C, false, None)),
        ("gustlbl", f(12.0, me, L, false, None)),
        ("sub", f(13.0, sb_, L, false, None)),
        ("desc", {
            let d = f(12.0, me, L, true, None);
            unsafe {
                let _ = d.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
            d
        }),
        ("dayname", f(13.0, sb_, L, false, None)),
        ("metric", f(11.5, me, L, false, None)),
        ("metricr", f(11.5, me, T, false, None)),
        ("metric_sb", f(12.5, sb_, L, false, None)),
        ("metric_sb_l", f(13.0, sb_, L, false, None)),
        ("smallr", f(11.5, me, T, false, None)),
        ("tiny", f(10.5, sb_, C, false, None)),
        ("tiny_l", f(10.5, me, L, false, None)),
        ("tiny_r", f(10.5, me, T, false, None)),
        ("legend", f(12.0, sb_, L, false, None)),
        ("pin", f(13.0, sb_, C, false, Some(&disp))),
        ("maplbl", f(12.0, sb_, C, false, None)),
        ("attr", f(9.5, me, T, false, None)),
        ("sidesub", f(11.5, me, L, false, None)),
        ("sidetemp2", f(28.0, DWRITE_FONT_WEIGHT_LIGHT, T, false, Some(&disp))),
        ("pop_header_l", f(13.5, sb_, L, false, None)),
        ("pop_week", f(11.5, me, C, false, None)),
        ("pop_wdnum", f(15.0, sb_, C, false, None)),
        ("pop_date", f(12.0, sb_, C, false, None)),
        ("pop_bigleft", f(30.0, me, L, false, Some(&disp))),
        ("pop_bigc", f(27.0, sb_, C, false, Some(&disp))),
        ("pop_big", f(25.0, sb_, C, false, Some(&disp))),
        ("pop_hl", f(11.5, me, L, false, None)),
        ("pop_caption", f(11.0, me, L, false, None)),
        ("pop_captionc", f(11.0, me, C, false, None)),
        ("pop_axisr", f(10.5, me, L, false, None)),
        ("pop_axisc", f(10.5, me, C, false, None)),
        ("pop_mark", f(10.0, sb_, C, false, None)),
        ("pop_sect", f(15.0, sb_, L, false, None)),
        ("pop_h2", f(19.0, sb_, L, false, None)),
        ("pop_body", f(13.0, me, L, true, None)),
        ("pop_b", f(12.5, sb_, L, true, None)),
    ] {
        t.insert(k, v);
    }
    show(h, SW_SHOWNORMAL);
    if a().meu_local {
        a().side = true;
        a().side_anim = 1.0;
        paint();
        open_search();
        a().status = tr("Digite a cidade do Meu Local");
        invalidate();
    }
    std::process::exit(run());
}

#[cfg(test)]
mod tests {
    use super::parse_manual_coords;

    #[test]
    fn parses_plain_and_fullwidth_coordinates() {
        assert_eq!(
            parse_manual_coords("39.885, 117.754"),
            Some(("39.8850, 117.7540".into(), "39.8850".into(), "117.7540".into()))
        );
        assert_eq!(
            parse_manual_coords("39.885，117.754"),
            Some(("39.8850, 117.7540".into(), "39.8850".into(), "117.7540".into()))
        );
        assert_eq!(
            parse_manual_coords("-22.9056 -47.0608"),
            Some(("-22.9056, -47.0608".into(), "-22.9056".into(), "-47.0608".into()))
        );
    }

    #[test]
    fn parses_named_coordinates() {
        assert_eq!(
            parse_manual_coords("玉田县 39.885, 117.754"),
            Some(("玉田县".into(), "39.8850".into(), "117.7540".into()))
        );
        assert_eq!(
            parse_manual_coords("Yutian: 39.885, 117.754"),
            Some(("Yutian".into(), "39.8850".into(), "117.7540".into()))
        );
        assert_eq!(
            parse_manual_coords("鸦鸿桥镇：39.7521，117.6432"),
            Some(("鸦鸿桥镇".into(), "39.7521".into(), "117.6432".into()))
        );
    }

    #[test]
    fn rejects_out_of_range_or_plain_city_names() {
        assert_eq!(parse_manual_coords("91.0, 10.0"), None);
        assert_eq!(parse_manual_coords("10.0, 181.0"), None);
        assert_eq!(parse_manual_coords("NaN, 10.0"), None);
        assert_eq!(parse_manual_coords("Tangshan"), None);
        assert_eq!(parse_manual_coords("Paris 15 20"), None);
        assert_eq!(parse_manual_coords("10001"), None);
    }
}
