//! AppKit-style controls (checkbox/radio/switch/slider/progress/button/popup/
//! segmented, tab view) reproduced from measured macOS values. Units are pt; the canvas
//! rasterizes at a supersample factor and box-downscales, mirroring the
//! reference renderer fitted against Ventura captures (MAE 0.88 @1px/pt).
//!
//! Design and colors switch with `ControlTheme` (generation x light/dark x
//! accent). Accent-dependent colors are derived from the base accent in HSL
//! space (see RUST_PORT_PREP.md); blue on Sequoia uses the measured capture
//! endpoints directly.

pub mod canvas;
pub mod d2d;
pub mod parts;
pub mod text;
pub mod theme;
pub(crate) mod vidro;

pub use canvas::Canvas;
pub use parts::*;
pub use theme::{Accent, ControlState, ControlTheme, Generation, Mode, Rgb, Style};
