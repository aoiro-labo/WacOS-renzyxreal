//! Verification scene: same layout as render.py / truth.png (560x465, 1px/pt).
//! Usage: controls_verify <out.png> [sequoia|tahoe|golden] [blue|purple|...]
use comum::controls::*;

fn row(c: &mut Canvas, dy: f32, dark: bool, gen: Generation, accent: Accent) {
    let theme = ControlTheme::new(gen, if dark { Mode::Dark } else { Mode::Light }, accent);
    checkbox(c, 15.0, 41.0 + dy, true, &theme);
    checkbox(c, 105.0, 41.0 + dy, false, &theme);
    radio(c, 195.0, 41.0 + dy, true, &theme);
    radio(c, 285.0, 41.0 + dy, false, &theme);
    switch(c, 370.0, 41.0 + dy, true, &theme);
    switch(c, 465.0, 41.0 + dy, false, &theme);
    // slider track x18 w135 y104+dy, fill 66 -> value 66/135; knob center x94
    slider(c, 18.0, 104.0 + dy, 135.0, 66.0 / 135.0, &theme);
    progress(c, 200.0, 105.5 + dy, 140.0, 91.5 / 140.0, &theme);
    segmented(c, 16.0, 143.0 + dy, &["One", "Two", "Three"], 1, &theme);
    popup(c, 259.0, 142.0 + dy, 112.0, "Popup", &theme);
    button(c, 15.0, 187.0 + dy, 77.0, "Button", ControlState::Normal, false, &theme);
    button(c, 110.0, 187.0 + dy, 77.0, "Default", ControlState::Normal, true, &theme);
    button(c, 205.0, 187.0 + dy, 77.0, "Pressed", ControlState::Pressed, false, &theme);
    button(c, 300.0, 187.0 + dy, 77.0, "Disabled", ControlState::Disabled, false, &theme);
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_data = kind.to_vec();
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

fn write_png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
    }
    // zlib with stored blocks
    let mut z = vec![0x78u8, 0x01];
    let mut i = 0;
    while i < raw.len() {
        let n = (raw.len() - i).min(65535);
        z.push(if i + n == raw.len() { 1 } else { 0 });
        z.extend_from_slice(&(n as u16).to_le_bytes());
        z.extend_from_slice(&(!(n as u16)).to_le_bytes());
        z.extend_from_slice(&raw[i..i + n]);
        i += n;
    }
    let mut adler = (1u32, 0u32);
    for &b in &raw {
        adler.0 = (adler.0 + b as u32) % 65521;
        adler.1 = (adler.1 + adler.0) % 65521;
    }
    z.extend_from_slice(&((adler.1 << 16) | adler.0).to_be_bytes());
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).expect("write png");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).map(|s| s.as_str()).unwrap_or("rust_render.png");
    let gen = match args.get(2).map(|s| s.as_str()) {
        Some("tahoe") => Generation::Tahoe,
        Some("golden") => Generation::GoldenGate,
        _ => Generation::Sequoia,
    };
    let accent = match args.get(3).map(|s| s.as_str()) {
        Some("purple") => Accent::Purple,
        Some("pink") => Accent::Pink,
        Some("red") => Accent::Red,
        Some("orange") => Accent::Orange,
        Some("yellow") => Accent::Yellow,
        Some("green") => Accent::Green,
        Some("graphite") => Accent::Graphite,
        _ => Accent::Blue,
    };
    let mut c = Canvas::new(560, 465, 8, (237, 237, 237));
    c.fill_rect_pt(0.0, 240.0, 560.0, 225.0, (57, 57, 57));
    row(&mut c, 0.0, false, gen, accent);
    row(&mut c, 215.0, true, gen, accent);
    let rgb = c.downscale();
    write_png(out, 560, 465, &rgb);
    println!("wrote {out}");
}
