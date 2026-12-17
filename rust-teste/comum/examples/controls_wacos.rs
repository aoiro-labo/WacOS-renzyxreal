//! WacOS style verification scene: every part (controls + catalog parts) in Sequoia/Tahoe/GoldenGate light/dark.
use comum::controls::*;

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
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}
fn write_png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
    }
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
    let mut a = (1u32, 0u32);
    for &b in &raw {
        a.0 = (a.0 + b as u32) % 65521;
        a.1 = (a.1 + a.0) % 65521;
    }
    z.extend_from_slice(&((a.1 << 16) | a.0).to_be_bytes());
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).unwrap();
}

fn panel(c: &mut Canvas, px: f32, py: f32, gen: Generation, mode: Mode, bg: Rgb) {
    let t = ControlTheme::wacos(gen, mode, Accent::Blue);
    c.fill_rect_pt(px, py, 420.0, 400.0, bg);
    let x = |v: f32| px + v;
    let y = |v: f32| py + v;
    checkbox(c, x(14.0), y(14.0), true, &t);
    checkbox(c, x(38.0), y(14.0), false, &t);
    radio(c, x(74.0), y(14.0), true, &t);
    radio(c, x(98.0), y(14.0), false, &t);
    switch(c, x(130.0), y(13.0), true, &t);
    switch(c, x(178.0), y(13.0), false, &t);
    switch_mini(c, x(222.0), y(14.0), true, &t);
    button(c, x(270.0), y(10.0), 66.0, "OK", ControlState::Normal, false, &t);
    button(c, x(342.0), y(10.0), 66.0, "OK", ControlState::Normal, true, &t);
    slider(c, x(16.0), y(52.0), 135.0, 0.6, &t);
    progress(c, x(170.0), y(54.0), 140.0, 0.45, &t);
    segmented(c, x(16.0), y(78.0), &["One", "Two", "Three"], 1, &t);
    popup(c, x(250.0), y(78.0), 112.0, "Popup", &t);
    // catalog parts
    text_field(c, x(16.0), y(124.0), 150.0, "", "Text Field", ControlState::Normal, &t);
    text_field(c, x(176.0), y(124.0), 150.0, "Hello", "", ControlState::Disabled, &t);
    search_field(c, x(16.0), y(154.0), 150.0, "", "Search", ControlState::Normal, &t);
    search_field(c, x(176.0), y(154.0), 150.0, "query", "Search", ControlState::Normal, &t);
    combo_box(c, x(16.0), y(190.0), 154.0, "Combo Box", ControlState::Normal, &t);
    date_field(c, x(180.0), y(190.0), 84.0, "1/24/1984", ControlState::Normal, &t);
    stepper(c, x(274.0), y(188.0), &t);
    stepper_state(c, x(300.0), y(188.0), StepperPress::Up, ControlState::Normal, &t);
    help_button(c, x(330.0), y(188.0), ControlState::Normal, &t);
    button_rounded(c, x(16.0), y(224.0), 84.0, "Rounded", ControlState::Normal, &t);
    button_textured(c, x(110.0), y(223.0), 84.0, "Textured", ControlState::Normal, &t);
    button_rounded(c, x(204.0), y(224.0), 84.0, "Pressed", ControlState::Pressed, &t);
    button_textured(c, x(298.0), y(223.0), 84.0, "Disabled", ControlState::Disabled, &t);
    tab_view(c, x(20.0), y(268.0), 380.0, 76.0, &["Tab", "View"], 0, &t);
    // Liquid Glass: lente de vidro no switch viajando/balançando (esticada e comprimida) e no slider.
    switch_pos_press_anim_state(c, x(16.0), y(348.0), true, 0.55, 1.0, 0.18, ControlState::Normal, &t);
    switch_mini_pos_press_anim_state(c, x(76.0), y(352.0), false, 0.5, 1.0, -0.14, ControlState::Normal, &t);
    slider_state_anim(c, x(130.0), y(362.0), 130.0, 0.55, 1.0, 0.18, ControlState::Normal, 0, &t);
    slider_state_anim(c, x(280.0), y(362.0), 120.0, 0.55, 1.0, -0.14, ControlState::Normal, 0, &t);
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "wacos.png".into());
    let mut c = Canvas::new(1260, 800, 4, (255, 255, 255));
    panel(&mut c, 0.0, 0.0, Generation::Sequoia, Mode::Light, (246, 246, 246));
    panel(&mut c, 420.0, 0.0, Generation::Tahoe, Mode::Light, (255, 255, 255));
    panel(&mut c, 840.0, 0.0, Generation::GoldenGate, Mode::Light, (246, 246, 247));
    panel(&mut c, 0.0, 400.0, Generation::Sequoia, Mode::Dark, (34, 34, 34));
    panel(&mut c, 420.0, 400.0, Generation::Tahoe, Mode::Dark, (30, 30, 30));
    panel(&mut c, 840.0, 400.0, Generation::GoldenGate, Mode::Dark, (30, 30, 30));
    let rgb = c.downscale();
    write_png(&out, 1260, 800, &rgb);
    println!("wrote {out}");
}

