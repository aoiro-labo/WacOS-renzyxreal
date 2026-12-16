//! Text rasterization via DirectWrite into an alpha mask at canvas
//! supersample resolution, then composited like any other shape mask.
//! A small dilation approximates CoreText stem darkening (0.15pt stroke
//! in the reference renderer).

use super::canvas::Canvas;
use super::theme::Rgb;
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};

struct TextMask {
    data: Vec<u8>,
    w: usize,
    h: usize,
}

fn rasterize(text: &str, size_px: f32, bold: bool) -> Option<(TextMask, f32, f32)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let fmt = dw
            .CreateTextFormat(
                w!("SF Pro Text"),
                None,
                if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size_px,
                w!("en-us"),
            )
            .ok()?;
        fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING).ok()?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = dw.CreateTextLayout(&wide, &fmt, 4096.0, size_px * 3.0).ok()?;
        let mut metrics = Default::default();
        layout.GetMetrics(&mut metrics).ok()?;
        let tw = metrics.width;
        let th = metrics.height;
        let bw = (tw.ceil() as u32 + 8).max(1);
        let bh = (th.ceil() as u32 + 8).max(1);

        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bmp = wic
            .CreateBitmap(bw, bh, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
            .ok()?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: Default::default(),
        };
        let rt: ID2D1RenderTarget = d2d.CreateWicBitmapRenderTarget(&bmp, &props).ok()?;
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
                None,
            )
            .ok()?;
        rt.BeginDraw();
        rt.Clear(None);
        let rect = D2D_RECT_F { left: 4.0, top: 4.0, right: 4.0 + tw, bottom: 4.0 + th };
        rt.DrawTextLayout(
            windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F { x: rect.left, y: rect.top },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
        );
        rt.EndDraw(None, None).ok()?;

        let lock = bmp
            .Lock(
                &windows::Win32::Graphics::Imaging::WICRect {
                    X: 0,
                    Y: 0,
                    Width: bw as i32,
                    Height: bh as i32,
                },
                1, // WICBitmapLockRead
            )
            .ok()?;
        let stride = lock.GetStride().ok()?;
        let mut buf_size = 0u32;
        let mut buf_ptr: *mut u8 = std::ptr::null_mut();
        lock.GetDataPointer(&mut buf_size, &mut buf_ptr).ok()?;
        let mut data = vec![0u8; (bw * bh) as usize];
        for y in 0..bh as usize {
            for x in 0..bw as usize {
                // premultiplied BGRA, white text: alpha channel = coverage
                data[y * bw as usize + x] = *buf_ptr.add(y * stride as usize + x * 4 + 3);
            }
        }
        let _ = D2D_SIZE_U { width: bw, height: bh };
        let _ = PCWSTR::null();
        Some((TextMask { data, w: bw as usize, h: bh as usize }, tw, th))
    }
}

fn dilate(m: &TextMask, radius_px: i32) -> TextMask {
    if radius_px <= 0 {
        return TextMask { data: m.data.clone(), w: m.w, h: m.h };
    }
    let mut out = vec![0u8; m.w * m.h];
    for y in 0..m.h as i32 {
        for x in 0..m.w as i32 {
            let mut v = 0u8;
            for dy in -radius_px..=radius_px {
                for dx in -radius_px..=radius_px {
                    let (sx, sy) = (x + dx, y + dy);
                    if sx >= 0 && sy >= 0 && (sx as usize) < m.w && (sy as usize) < m.h {
                        v = v.max(m.data[sy as usize * m.w + sx as usize]);
                    }
                }
            }
            out[y as usize * m.w + x as usize] = v;
        }
    }
    TextMask { data: out, w: m.w, h: m.h }
}

/// Draw text centered at (cx, cy) pt. `pt` is font size in pt.
pub fn text_center(canvas: &mut Canvas, cx: f32, cy: f32, s: &str, color: Rgb, pt: f32) {
    draw(canvas, cx, cy, s, color, pt, true, false);
}

/// Draw bold text centered at (cx, cy) pt (rounded bezel label).
pub fn text_center_bold(canvas: &mut Canvas, cx: f32, cy: f32, s: &str, color: Rgb, pt: f32) {
    draw(canvas, cx, cy, s, color, pt, true, true);
}

/// Draw text left-aligned starting at x, vertically centered at cy.
pub fn text_left(canvas: &mut Canvas, x: f32, cy: f32, s: &str, color: Rgb, pt: f32) {
    draw(canvas, x, cy, s, color, pt, false, false);
}

fn draw(canvas: &mut Canvas, x: f32, cy: f32, s: &str, color: Rgb, pt: f32, centered: bool, bold: bool) {
    let ss = canvas.ss as f32;
    let Some((mask, tw, th)) = rasterize(s, pt * ss, bold) else { return };
    let mask = dilate(&mask, (0.15 * ss).round() as i32);
    // mask has 4px padding; text box is tw x th px inside it.
    let dy_pt = -0.5;
    let ox = if centered {
        (x * ss - tw / 2.0 - 4.0).round() as i32
    } else {
        (x * ss - 4.0).round() as i32
    };
    let oy = ((cy + dy_pt) * ss - th / 2.0 - 4.0).round() as i32;
    canvas.paste_mask(&mask.data, mask.w, mask.h, ox, oy, color);
}
