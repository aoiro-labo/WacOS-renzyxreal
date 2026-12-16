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
    // slider track x18 w135 y104+dy, fill ends at knob center x94 -> value 76/135
    slider(c, 18.0, 104.0 + dy, 135.0, 76.0 / 135.0, &theme);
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
    if args.get(2).map(|s| s.as_str()) == Some("slider") {
        // User-supplied Tahoe slider reference (white bg): rows
        // idle/clicked/disabled, 11 tick marks, track 152x6pt at
        // 3.83px/pt, large glass knob 29x23pt in all rows.
        let mut c = Canvas::new(176, 119, 8, (255, 255, 255));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled];
        for (r, st) in states.iter().enumerate() {
            slider_large_state(&mut c, 13.0, [22.0, 57.1, 92.4][r], 152.0, 0.40, *st, 11, &light);
        }
        let rgb = c.downscale();
        write_png(out, 176, 119, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("popup") {
        // User-supplied Tahoe popup/pulldown reference (white bg):
        // left popup, right pulldown, rows idle/clicked/disabled,
        // regular 99x24pt buttons.
        let mut c = Canvas::new(256, 151, 8, (255, 255, 255));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled];
        for (r, st) in states.iter().enumerate() {
            let y = [14.9, 63.2, 111.5][r];
            popup_state(&mut c, 11.2, y, 99.0, "Label", *st, &light);
            pulldown_state(&mut c, 137.7, y, 99.0, "Label", *st, &light);
        }
        let rgb = c.downscale();
        write_png(out, 256, 151, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("button") {
        // User-supplied Tahoe button 4x3 reference (white bg):
        // columns normal/default/tinted/destructive, rows
        // idle/clicked/disabled, regular 66.7x24pt at ~3.04px/pt.
        let mut c = Canvas::new(295, 109, 8, (255, 255, 255));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        let styles = [ButtonStyle::Normal, ButtonStyle::Default,
                      ButtonStyle::Tinted, ButtonStyle::Destructive];
        let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled];
        for (r, st) in states.iter().enumerate() {
            for (col, style) in styles.iter().enumerate() {
                button_styled(&mut c, 5.9 + col as f32 * 73.0, 8.2 + r as f32 * 36.2,
                              66.7, "Label", *st, *style, &light);
            }
        }
        let rgb = c.downscale();
        write_png(out, 295, 109, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("switch") {
        // User-supplied Tahoe switch 3x3 reference (white background):
        // rows off/on/mixed, columns idle/clicked/disabled, regular
        // size with I/O glyphs.
        let mut c = Canvas::new(178, 82, 8, (255, 255, 255));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        let values = [ToggleState::Off, ToggleState::On, ToggleState::Mixed];
        let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled];
        for (r, v) in values.iter().enumerate() {
            for (col, st) in states.iter().enumerate() {
                switch_state(&mut c, [9.3, 66.3, 125.3][col], [5.0, 29.3, 54.7][r], *v, *st, SwitchSize::Regular, true, &light);
            }
        }
        let rgb = c.downscale();
        write_png(out, 178, 82, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("mixed") {
        // User-supplied Tahoe reference scene (white background):
        // checkbox/radio on/mixed/off + segmented Label x3, middle selected.
        let mut c = Canvas::new(560, 180, 8, (255, 255, 255));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        checkbox_state(&mut c, 16.0, 16.0, ToggleState::On, &light);
        checkbox_state(&mut c, 96.0, 16.0, ToggleState::Mixed, &light);
        checkbox_state(&mut c, 176.0, 16.0, ToggleState::Off, &light);
        radio_state(&mut c, 16.0, 56.0, ToggleState::On, &light);
        radio_state(&mut c, 96.0, 56.0, ToggleState::Mixed, &light);
        radio_state(&mut c, 176.0, 56.0, ToggleState::Off, &light);
        segmented_styled(&mut c, 16.0, 104.0, 53.3, &["Label", "Label", "Label"], 1, SegmentedStyle::Content, &light);
        segmented_styled(&mut c, 16.0, 140.0, 53.3, &["Label", "Label", "Label"], 1, SegmentedStyle::Large, &light);
        let rgb = c.downscale();
        write_png(out, 560, 180, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("dark") {
        // Tahoe dark scene on card 37 (AppKit catalog dark measured:
        // face 52 = white ~6.9%, text/chevron 224): button styles x
        // states, popup/pulldown, switch, checkbox/radio, segmented.
        let mut c = Canvas::new(560, 300, 8, (37, 37, 37));
        let dark = ControlTheme::new(Generation::Tahoe, Mode::Dark, Accent::Blue);
        let styles = [ButtonStyle::Normal, ButtonStyle::Default,
                      ButtonStyle::Tinted, ButtonStyle::Destructive];
        let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled];
        for (r, st) in states.iter().enumerate() {
            for (col, style) in styles.iter().enumerate() {
                button_styled(&mut c, 16.0 + col as f32 * 90.0, 16.0 + r as f32 * 36.0,
                              80.0, "Label", *st, *style, &dark);
            }
            popup_state(&mut c, 390.0, 16.0 + r as f32 * 36.0, 150.0, "Label", *st, &dark);
        }
        for (r, st) in states.iter().enumerate() {
            pulldown_state(&mut c, 390.0, 124.0 + r as f32 * 36.0, 150.0, "Label", *st, &dark);
            switch_state(&mut c, 16.0 + r as f32 * 60.0, 140.0, ToggleState::On, *st, SwitchSize::Regular, true, &dark);
            switch_state(&mut c, 16.0 + r as f32 * 60.0, 170.0, ToggleState::Off, *st, SwitchSize::Regular, true, &dark);
        }
        checkbox_state(&mut c, 16.0, 210.0, ToggleState::On, &dark);
        checkbox_state(&mut c, 56.0, 210.0, ToggleState::Mixed, &dark);
        checkbox_state(&mut c, 96.0, 210.0, ToggleState::Off, &dark);
        radio_state(&mut c, 136.0, 210.0, ToggleState::On, &dark);
        radio_state(&mut c, 176.0, 210.0, ToggleState::Mixed, &dark);
        radio_state(&mut c, 216.0, 210.0, ToggleState::Off, &dark);
        segmented_styled(&mut c, 16.0, 245.0, 70.0, &["One", "Two", "Three", "Four"], 0, SegmentedStyle::Content, &dark);
        segmented_styled(&mut c, 320.0, 245.0, 53.3, &["Label", "Label", "Label"], 1, SegmentedStyle::Large, &dark);
        let rgb = c.downscale();
        write_png(out, 560, 300, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("extra") {
        // Tab-view toolbar + segmented large + switch sizes scene
        // (560x200), truth crops: Calendar light tab view (seg 61),
        // Clock dark tab view (seg 98), Wi-Fi regular switch on.
        // Segmented large rows (y60/y160) have no truth crop yet and are
        // outside tahoe_extra_mask.png. See tahoe_extra_truth.png.
        let mut c = Canvas::new(560, 200, 8, (237, 237, 237));
        c.fill_rect_pt(0.0, 100.0, 560.0, 100.0, (57, 57, 57));
        let light = ControlTheme::new(Generation::Tahoe, Mode::Light, Accent::Blue);
        let dark = ControlTheme::new(Generation::Tahoe, Mode::Dark, Accent::Blue);
        tab_view_toolbar(&mut c, 16.0, 16.0, 61.0, &["Day", "Week", "Month", "Year"], 1, &light);
        segmented_large(&mut c, 16.0, 60.0, &["One", "Two", "Three"], 1, &light);
        switch_regular(&mut c, 300.0, 24.0, true, &light);
        switch_regular(&mut c, 360.0, 24.0, false, &light);
        switch_mini(&mut c, 300.0, 56.0, true, &light);
        switch_mini(&mut c, 360.0, 56.0, false, &light);
        tab_view_toolbar(&mut c, 16.0, 116.0, 98.0, &["World Clock", "Alarms", "Stopwatch", "Timers"], 0, &dark);
        segmented_large(&mut c, 16.0, 160.0, &["One", "Two", "Three"], 1, &dark);
        switch_regular(&mut c, 440.0, 124.0, true, &dark);
        switch_mini(&mut c, 440.0, 156.0, true, &dark);
        let rgb = c.downscale();
        write_png(out, 560, 200, &rgb);
        println!("wrote {out}");
        return;
    }

    if args.get(2).map(|s| s.as_str()) == Some("parts") {
        // AppKit catalog parts scene: 4 panels (Sequoia/Tahoe x
        // light/dark), each 421x286 with the tab-view frame at
        // panel+(20,34) sized 381x226 and parts at their catalog
        // positions relative to the frame (measured @2.00px/pt).
        // Truth crops use the same panel geometry; see compare_parts.
        let mut c = Canvas::new(842, 572, 8, (255, 255, 255));
        let panels = [
            (0.0, 0.0, Generation::Sequoia, Mode::Light, (246, 246, 246)),
            (421.0, 0.0, Generation::Sequoia, Mode::Dark, (34, 34, 34)),
            (0.0, 286.0, Generation::Tahoe, Mode::Light, (255, 255, 255)),
            (421.0, 286.0, Generation::Tahoe, Mode::Dark, (30, 30, 30)),
        ];
        for (px, py, gen, mode, bg) in panels {
            c.fill_rect_pt(px, py, 421.0, 286.0, bg);
            let theme = ControlTheme::new(gen, mode, Accent::Blue);
            let (fx, fy) = (px + 20.0, py + 34.0);
            tab_view(&mut c, fx, fy, 381.0, 226.0, &["Tab", "View"], 0, &theme);
            let tahoe = gen == Generation::Tahoe;
            let dark = mode == Mode::Dark;
            // Left column x/width differ slightly in the Tahoe dark
            // catalog; place each panel at its measured position.
            let (lx, lw) = if tahoe && dark { (16.5, 158.5) }
                else if tahoe { (19.0, 156.0) } else { (20.5, 153.0) };
            let tf_y = if tahoe { 19.0 } else { 20.5 };
            text_field(&mut c, fx + lx, fy + tf_y, lw, "", "Text Field",
                       ControlState::Normal, &theme);
            button_rounded(&mut c, fx + 182.0, fy + if tahoe { 48.5 } else { 51.0 },
                           84.0, "Rounded", ControlState::Normal, &theme);
            button_textured(&mut c, fx + if tahoe && dark { 276.0 } else { 279.0 },
                            fy + 50.0, if tahoe && dark { 84.0 } else { 81.0 },
                            "Textured", ControlState::Disabled, &theme);
            let (cx, cw) = if tahoe && dark { (17.0, 157.0) } else { (20.5, 154.0) };
            combo_box(&mut c, fx + cx, fy + 81.0, cw, "Combo Box",
                      ControlState::Normal, &theme);
            search_field(&mut c, fx + lx, fy + if tahoe { 107.0 } else { 109.5 }, lw,
                         "", "Search", ControlState::Normal, &theme);
            date_field(&mut c, fx + 182.5, fy + if tahoe { 126.5 } else { 123.5 },
                       84.0, "1/24/1984", ControlState::Normal, &theme);
            stepper(&mut c, fx + if tahoe { 266.0 } else { 269.0 },
                    fy + if tahoe { 124.5 } else { 124.0 }, &theme);
            help_button(&mut c, fx + if tahoe { 321.5 } else { 323.5 },
                        fy + if tahoe { 124.5 } else { 124.0 },
                        ControlState::Normal, &theme);
            progress(&mut c, fx + 18.0, fy + if tahoe { 173.0 } else { 174.0 },
                     158.0, 0.03, &theme);
            progress(&mut c, fx + 18.0, fy + if tahoe { 197.0 } else { 198.0 },
                     345.0, 0.60, &theme);
        }
        let rgb = c.downscale();
        write_png(out, 842, 572, &rgb);
        println!("wrote {out}");
        return;
    }

    if args.get(2).map(|s| s.as_str()) == Some("states") {
        // Interaction-state sheet for the state APIs: checkbox/radio
        // value x state, slider/progress inactive, menu inactive,
        // segmented disabled. 3 generations x light/dark, panel
        // 560x300.
        let mut c = Canvas::new(1680, 600, 4, (255, 255, 255));
        let panels = [
            (0.0, 0.0, Generation::Sequoia, Mode::Light, (246, 246, 246), "Sequoia Light"),
            (560.0, 0.0, Generation::Tahoe, Mode::Light, (255, 255, 255), "Tahoe Light"),
            (1120.0, 0.0, Generation::GoldenGate, Mode::Light, (246, 246, 247), "Golden Gate Light"),
            (0.0, 300.0, Generation::Sequoia, Mode::Dark, (34, 34, 34), "Sequoia Dark"),
            (560.0, 300.0, Generation::Tahoe, Mode::Dark, (30, 30, 30), "Tahoe Dark"),
            (1120.0, 300.0, Generation::GoldenGate, Mode::Dark, (30, 30, 30), "Golden Gate Dark"),
        ];
        for (px, py, gen, mode, bg, title) in panels {
            states_panel(&mut c, px, py, gen, mode, bg, title);
        }
        let rgb = c.downscale();
        write_png(out, 1680, 600, &rgb);
        println!("wrote {out}");
        return;
    }
    if args.get(2).map(|s| s.as_str()) == Some("all") {
        // Every part x state x generation x light/dark on one sheet:
        // 3 generations (columns) x light/dark (rows), panel 560x880.
        let mut c = Canvas::new(1680, 1760, 4, (255, 255, 255));
        let panels = [
            (0.0, 0.0, Generation::Sequoia, Mode::Light, (246, 246, 246), "Sequoia Light"),
            (560.0, 0.0, Generation::Tahoe, Mode::Light, (255, 255, 255), "Tahoe Light"),
            (1120.0, 0.0, Generation::GoldenGate, Mode::Light, (246, 246, 247), "Golden Gate Light"),
            (0.0, 880.0, Generation::Sequoia, Mode::Dark, (34, 34, 34), "Sequoia Dark"),
            (560.0, 880.0, Generation::Tahoe, Mode::Dark, (30, 30, 30), "Tahoe Dark"),
            (1120.0, 880.0, Generation::GoldenGate, Mode::Dark, (30, 30, 30), "Golden Gate Dark"),
        ];
        for (px, py, gen, mode, bg, title) in panels {
            all_panel(&mut c, px, py, gen, mode, bg, title);
        }
        let rgb = c.downscale();
        write_png(out, 1680, 1760, &rgb);
        println!("wrote {out}");
        return;
    }
    let mut c = Canvas::new(560, 465, 8, (237, 237, 237));
    c.fill_rect_pt(0.0, 240.0, 560.0, 225.0, (57, 57, 57));
    row(&mut c, 0.0, false, gen, accent);
    row(&mut c, 215.0, true, gen, accent);
    let rgb = c.downscale();
    write_png(out, 560, 465, &rgb);
    println!("wrote {out}");
}

fn all_panel(c: &mut Canvas, px: f32, py: f32, gen: Generation, mode: Mode, bg: Rgb, title: &str) {
    use comum::controls::text::{text_left, text_center_bold};
    c.fill_rect_pt(px, py, 560.0, 880.0, bg);
    let theme = ControlTheme::new(gen, mode, Accent::Blue);
    let dark = mode == Mode::Dark;
    let fg: Rgb = if dark { (235, 235, 235) } else { (20, 20, 20) };
    let sub: Rgb = if dark { (160, 160, 160) } else { (110, 110, 110) };
    text_center_bold(c, px + 280.0, py + 22.0, title, fg, 16.0);
    let x = |v: f32| px + v;
    let y = |v: f32| py + v;
    // checkbox / radio: on, mixed, off
    for (i, st) in [ToggleState::On, ToggleState::Mixed, ToggleState::Off].iter().enumerate() {
        let bx = 16.0 + i as f32 * 72.0;
        checkbox_state(c, x(bx), y(40.0), *st, &theme);
        radio_state(c, x(256.0 + bx), y(40.0), *st, &theme);
    }
    text_left(c, x(16.0), y(64.0), "Checkbox / Radio: on mixed off", sub, 10.0);
    // switch: regular off/on/mixed, mini off/on, pressed, disabled on/off
    switch_state(c, x(16.0), y(76.0), ToggleState::Off, ControlState::Normal, SwitchSize::Regular, true, &theme);
    switch_state(c, x(76.0), y(76.0), ToggleState::On, ControlState::Normal, SwitchSize::Regular, true, &theme);
    switch_state(c, x(136.0), y(76.0), ToggleState::Mixed, ControlState::Normal, SwitchSize::Regular, true, &theme);
    switch_state(c, x(196.0), y(78.0), ToggleState::Off, ControlState::Normal, SwitchSize::Mini, false, &theme);
    switch_state(c, x(248.0), y(78.0), ToggleState::On, ControlState::Normal, SwitchSize::Mini, false, &theme);
    switch_state(c, x(300.0), y(76.0), ToggleState::On, ControlState::Pressed, SwitchSize::Regular, true, &theme);
    switch_state(c, x(360.0), y(76.0), ToggleState::On, ControlState::Disabled, SwitchSize::Regular, true, &theme);
    switch_state(c, x(420.0), y(76.0), ToggleState::Off, ControlState::Disabled, SwitchSize::Regular, true, &theme);
    switch_state(c, x(480.0), y(76.0), ToggleState::On, ControlState::Inactive, SwitchSize::Regular, true, &theme);
    text_left(c, x(16.0), y(106.0), "Switch regular/mini, pressed, disabled, inactive", sub, 10.0);
    // slider regular (left) / small (right): idle, pressed, disabled, ticks
    for (r, st) in [ControlState::Normal, ControlState::Pressed, ControlState::Disabled].iter().enumerate() {
        let sy = 122.0 + r as f32 * 40.0;
        slider_state(c, x(16.0), y(sy), 230.0, 0.40, *st, 11, &theme);
        slider_small_state(c, x(290.0), y(sy), 230.0, 0.40, *st, 11, &theme);
    }
    // progress
    progress(c, x(16.0), y(248.0), 230.0, 0.60, &theme);
    progress(c, x(290.0), y(248.0), 230.0, 0.03, &theme);
    text_left(c, x(16.0), y(268.0), "Slider / slider small (ticks), progress", sub, 10.0);
    // buttons: 4 styles x idle/pressed/disabled/inactive
    let styles = [ButtonStyle::Normal, ButtonStyle::Default, ButtonStyle::Tinted, ButtonStyle::Destructive];
    let states = [ControlState::Normal, ControlState::Pressed, ControlState::Disabled, ControlState::Inactive];
    for (r, st) in states.iter().enumerate() {
        for (col, style) in styles.iter().enumerate() {
            button_styled(c, x(16.0 + col as f32 * 124.0), y(280.0 + r as f32 * 32.0),
                          110.0, "Label", *st, *style, &theme);
        }
    }
    // button large / rounded / textured
    button_large_styled(c, x(16.0), y(412.0), 110.0, "Large", ControlState::Normal, ButtonStyle::Normal, &theme);
    button_large_styled(c, x(140.0), y(412.0), 110.0, "Large", ControlState::Normal, ButtonStyle::Default, &theme);
    button_rounded(c, x(264.0), y(412.0), 110.0, "Rounded", ControlState::Normal, &theme);
    button_textured(c, x(388.0), y(412.0), 110.0, "Textured", ControlState::Normal, &theme);
    button_rounded(c, x(264.0), y(444.0), 110.0, "Rounded", ControlState::Disabled, &theme);
    button_textured(c, x(388.0), y(444.0), 110.0, "Textured", ControlState::Disabled, &theme);
    text_left(c, x(16.0), y(452.0), "Button styles x states, large, rounded, textured", sub, 10.0);
    // popup / pulldown x states
    for (r, st) in [ControlState::Normal, ControlState::Pressed, ControlState::Disabled].iter().enumerate() {
        popup_state(c, x(16.0), y(484.0 + r as f32 * 32.0), 200.0, "Pop-Up Button", *st, &theme);
        pulldown_state(c, x(240.0), y(484.0 + r as f32 * 32.0), 200.0, "Pull-Down", *st, &theme);
    }
    // stepper / help
    stepper_state(c, x(464.0), y(484.0), StepperPress::None, ControlState::Normal, &theme);
    stepper_state(c, x(496.0), y(484.0), StepperPress::Up, ControlState::Normal, &theme);
    stepper_state(c, x(464.0), y(516.0), StepperPress::Down, ControlState::Normal, &theme);
    stepper_state(c, x(496.0), y(516.0), StepperPress::None, ControlState::Disabled, &theme);
    help_button(c, x(464.0), y(548.0), ControlState::Normal, &theme);
    help_button(c, x(496.0), y(548.0), ControlState::Pressed, &theme);
    help_button(c, x(464.0), y(580.0), ControlState::Disabled, &theme);
    text_left(c, x(16.0), y(588.0), "Popup / pull-down, stepper, help", sub, 10.0);
    // segmented content / large, states
    segmented_styled(c, x(16.0), y(600.0), 70.0, &["One", "Two", "Three"], 1, SegmentedStyle::Content, &theme);
    segmented_styled(c, x(250.0), y(598.0), 70.0, &["One", "Two", "Three"], 1, SegmentedStyle::Large, &theme);
    segmented_state(c, x(16.0), y(640.0), 55.0, &["One", "Two", "Three"], 1, SegmentedStyle::Content, ControlState::Pressed, &theme);
    segmented_state(c, x(196.0), y(640.0), 55.0, &["One", "Two", "Three"], 1, SegmentedStyle::Content, ControlState::Disabled, &theme);
    segmented_state(c, x(376.0), y(640.0), 55.0, &["One", "Two", "Three"], 1, SegmentedStyle::Content, ControlState::Inactive, &theme);
    // tab view toolbar / segmented toolbar
    tab_view_toolbar(c, x(16.0), y(676.0), 61.0, &["Day", "Week", "Month", "Year"], 1, &theme);
    segmented_toolbar(c, x(290.0), y(676.0), 61.0, &["Day", "Week", "Month", "Year"], 2, &theme);
    text_left(c, x(16.0), y(724.0), "Segmented content/large/states, tab view toolbar", sub, 10.0);
    // fields
    text_field(c, x(16.0), y(736.0), 200.0, "", "Text Field", ControlState::Normal, &theme);
    search_field(c, x(240.0), y(736.0), 200.0, "", "Search", ControlState::Normal, &theme);
    combo_box(c, x(16.0), y(768.0), 200.0, "Combo Box", ControlState::Normal, &theme);
    date_field(c, x(240.0), y(768.0), 140.0, "1/24/1984", ControlState::Normal, &theme);
    text_field(c, x(16.0), y(800.0), 200.0, "Disabled", "", ControlState::Disabled, &theme);
    search_field(c, x(240.0), y(800.0), 200.0, "", "Search", ControlState::Disabled, &theme);
    combo_box(c, x(464.0), y(768.0), 80.0, "Combo", ControlState::Disabled, &theme);
    // tab view frame + accent variants
    tab_view(c, x(16.0), y(842.0), 300.0, 28.0, &["Tab", "View"], 0, &theme);
    let purple = ControlTheme::new(gen, mode, Accent::Purple);
    let green = ControlTheme::new(gen, mode, Accent::Green);
    let graphite = ControlTheme::new(gen, mode, Accent::Graphite);
    checkbox_state(c, x(340.0), y(832.0), ToggleState::On, &purple);
    switch_state(c, x(372.0), y(830.0), ToggleState::On, ControlState::Normal, SwitchSize::Regular, false, &green);
    button_styled(c, x(432.0), y(828.0), 96.0, "Graphite", ControlState::Normal, ButtonStyle::Default, &graphite);
}

fn states_panel(c: &mut Canvas, px: f32, py: f32, gen: Generation, mode: Mode, bg: Rgb, title: &str) {
    use comum::controls::text::{text_left, text_center_bold};
    c.fill_rect_pt(px, py, 560.0, 300.0, bg);
    let theme = ControlTheme::new(gen, mode, Accent::Blue);
    let dark = mode == Mode::Dark;
    let fg: Rgb = if dark { (235, 235, 235) } else { (20, 20, 20) };
    let sub: Rgb = if dark { (160, 160, 160) } else { (110, 110, 110) };
    text_center_bold(c, px + 280.0, py + 20.0, title, fg, 14.0);
    let x = |v: f32| px + v;
    let y = |v: f32| py + v;
    // checkbox / radio: value (on/mixed/off) x state (pressed/disabled/inactive)
    for (r, st) in [ControlState::Pressed, ControlState::Disabled, ControlState::Inactive].iter().enumerate() {
        for (i, v) in [ToggleState::On, ToggleState::Mixed, ToggleState::Off].iter().enumerate() {
            checkbox_value_state(c, x(16.0 + i as f32 * 40.0), y(36.0 + r as f32 * 28.0), *v, *st, &theme);
            radio_value_state(c, x(160.0 + i as f32 * 40.0), y(36.0 + r as f32 * 28.0), *v, *st, &theme);
        }
    }
    text_left(c, x(16.0), y(132.0), "Checkbox/radio on mixed off x pressed disabled inactive", sub, 10.0);
    // slider inactive + progress states
    slider_state(c, x(16.0), y(148.0), 230.0, 0.40, ControlState::Inactive, 11, &theme);
    progress_state(c, x(290.0), y(146.0), 230.0, 0.60, ControlState::Normal, &theme);
    progress_state(c, x(290.0), y(162.0), 230.0, 0.60, ControlState::Disabled, &theme);
    progress_state(c, x(290.0), y(178.0), 230.0, 0.60, ControlState::Inactive, &theme);
    text_left(c, x(16.0), y(196.0), "Slider inactive, progress normal/disabled/inactive", sub, 10.0);
    // menu inactive + segmented disabled/inactive
    popup_state(c, x(16.0), y(210.0), 200.0, "Pop-Up Button", ControlState::Inactive, &theme);
    pulldown_state(c, x(240.0), y(210.0), 200.0, "Pull-Down", ControlState::Inactive, &theme);
    combo_box(c, x(464.0), y(210.0), 80.0, "Combo", ControlState::Inactive, &theme);
    segmented_state(c, x(16.0), y(248.0), 70.0, &["One", "Two", "Three"], 1, SegmentedStyle::Content, ControlState::Disabled, &theme);
    segmented_state(c, x(250.0), y(248.0), 70.0, &["One", "Two", "Three"], 0, SegmentedStyle::Content, ControlState::Inactive, &theme);
    text_left(c, x(16.0), y(288.0), "Menu inactive, segmented disabled/inactive", sub, 10.0);
}
