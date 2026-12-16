# comum::controls

AppKit-style controls reproduced from measured macOS values.
Units are pt (1pt = 1px at 100% DPI). Drawing goes into a supersampled
software `Canvas` (RGB, opaque background) and is box-downscaled to
1px/pt. Text is rasterized with DirectWrite (SF Pro Text) into alpha
masks, so this module is Windows-only.

## Theme

```rust
use wacos_comum::controls::{Accent, ControlTheme, Generation, Mode};

let theme = ControlTheme::new(Generation::Tahoe, Mode::Dark, Accent::Blue);
```

Generation (Sequoia / Tahoe / GoldenGate) x Mode (Light / Dark) x
Accent (Blue / Purple / Pink / Red / Orange / Yellow / Green /
Graphite / Custom(rgb)) switch all geometry and colors. Accent
colors are derived in HSL space from the base accent; Sequoia blue
uses measured capture endpoints directly. Tahoe blue base is
(13,111,255) from the user-supplied Tahoe reference; GoldenGate blue
is #0088FF light / #0091FF dark (UI kit values).

## Drawing

Every part takes `&mut Canvas`, an origin `x, y` in pt, part-specific
inputs, and `&ControlTheme`. State variants take `ControlState`
(Normal / Pressed / Disabled / Inactive); toggle parts take
`ToggleState` (Off / On / Mixed).

```rust
use wacos_comum::controls::{button_styled, checkbox_state, Canvas, ControlState,
                      ToggleState, ButtonStyle};

let mut c = Canvas::new(560, 465, 8, (237, 237, 237));
checkbox_state(&mut c, 16.0, 16.0, ToggleState::On, &theme);
button_styled(&mut c, 16.0, 48.0, 77.0, "Button",
              ControlState::Normal, ButtonStyle::Default, &theme);
let rgb: Vec<u8> = c.downscale(); // 560x465 RGB, 1px/pt
```

Parts: checkbox, radio, switch (regular/mini), slider
(small/regular/large, optional tick count), progress, button
(normal/default/tinted/destructive, large/rounded/textured), popup,
pulldown, segmented (content/large), tab_view_toolbar,
segmented_toolbar, tab_view, text_field, search_field, combo_box,
date_field, stepper, help_button.

`intrinsic_size(part, theme)` returns the default (w, h) in pt for a
part name; `intrinsic_size_count` scales segmented/tab widths by
count; `segmented_intrinsic_size` sizes from labels. Unknown part
names return (0, 0).

## Verification

`cargo run --release -p wacos-comum --example controls_verify -- <out.png> [scene]`
Scenes: (default Sequoia), tahoe, golden, slider, popup, button,
switch, mixed, dark, extra, parts, states, all. The Sequoia scene
matches the Ventura truth capture at MAE 0.88 (1px/pt, masked);
Tahoe/GoldenGate values come from screenshot measurement and UI-kit
values where noted in code comments. Estimated (unmeasured) values
are marked as such in comments.

## Limits

- Canvas output is opaque RGB at 1px/pt; no alpha channel and no
  fractional-DPI output yet (supersample factor is the only scaling).
- Pressed slider/switch knobs approximate Liquid Glass with static
  tint/rim; no live refraction of the backdrop.
- Dark clicked/disabled and GoldenGate geometry include estimated
  values (see comments); gray-face alpha has two measured families
  (about 5% sheet vs 7.5-10% catalog) not yet unified.
