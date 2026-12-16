#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Extract the System Settings (Ajustes) category icons from a macOS 27 IPSW with `ipsw`
and build the optional icon pack used by WacOS (icones/ajustes-mac/<estilo>/<id>.png).

Sources (macOS 27.2 26B123, Apple Silicon universal IPSW):
  * Full-colour "Icon Composer" icons found in the Settings extension asset catalogs
    (BluetoothIcon.png, Network, Spotlight AppIcon, Siri AppIconSiri, Game Center
    GCAppIcon, Internet Accounts, Apple Account/iCloud).
  * The remaining Settings extensions only declare `CFBundleIcons` graphic icons
    (SF Symbol + enclosure colour). Those are synthesized in the same macOS 27 style:
    continuous-corner squircle, vertical colour gradient, top highlight, white symbol
    with a soft drop shadow. SF Symbols come from the WacOS `icones/simbolos` SVGs.
  * `escuro/` builds the macOS Dark icon style (graphite squircle + coloured symbol);
    Clear/Tinted are drawn by the app itself from the extracted symbol set.

Usage:
  python build_settings_icons.py [--skip-extract] [--no-install]
"""
import argparse
import glob
import io
import os
import plistlib
import shutil
import subprocess
import sys

import numpy as np
from PIL import Image, ImageFilter
import resvg_py

IPSW_EXE = os.environ.get("IPSW_EXE", r"C:\Users\aoiro\AppData\Local\Temp\opencode\ipsw-win\ipsw.exe")
IPSW_URL = os.environ.get("IPSW_URL", "https://updates.cdn-apple.com/2026FallFCS/c9671975-52db-4fb5-9af2-00217169ba8d/UniversalMac_27.2_26B123_Restore.ipsw")
IPSW_FILE = r"H:\wacos-ipsw\UniversalMac_27.2_26B123_Restore.ipsw"
CACHE = os.environ.get("WACOS_IPSW_CACHE", r"H:\wacos-ipsw")
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIM_DIR = os.path.join(REPO, "icones", "simbolos")
REPO_OUT = os.path.join(REPO, "icones", "ajustes-mac")
INSTALL_OUT = os.path.join(os.environ.get("LOCALAPPDATA", ""), "Programs", "WacOS", "icones", "ajustes-mac")
META_OUT = os.path.join(CACHE, "settings-icons-meta.json")

# C_* palette from apps/ajustes/src/paginas.rs
C_BLUE, C_GREEN, C_GRAY, C_RED, C_PINK = 0x0A84FF, 0x34C759, 0x8E8E93, 0xFF3B30, 0xFF2D55
C_INDIGO, C_PURPLE, C_CYAN, C_ORANGE, C_TEAL = 0x5856D6, 0xAF52DE, 0x32ADE6, 0xFF9500, 0x30B0C7
C_DARK = 0x1C1C1E

# id -> (symbol used for synthetic variants, colour, real icon source)
# real source: ("car", appex_dir, rendition glob) or ("file", relative file under CACHE/extracted) or None
CATS = [
    ("wifi", "wifi", C_BLUE, None),
    ("bluetooth", "bluetooth", C_BLUE, ("car", "Bluetooth.appex", "BluetoothIcon*")),
    ("rede", "globe", C_BLUE, ("car", "Network.appex", "icon_512x512@2x*")),
    ("energia", "bolt.fill", C_GREEN, None),
    ("geral", "gearshape.fill", C_GRAY, None),
    ("acessibilidade", "accessibility", C_BLUE, None),
    ("aparencia", "circle.lefthalf.filled", C_DARK, None),
    ("dock", "dock.rectangle", C_DARK, None),
    ("telas", "sun.max.fill", C_BLUE, None),
    ("central", "switch.2", C_GRAY, None),
    ("ilha", "menubar.dock.rectangle", C_DARK, None),
    ("inteligencia", "apple.intelligence", C_PURPLE, ("car", "SiriPreferenceExtension.appex", "AppIconSiri256*")),
    ("spotlight", "magnifyingglass", C_BLUE, ("car", "SpotlightPreferenceExtension.appex", "AppIcon256*")),
    ("fundo", "camera.macro", C_TEAL, None),
    ("protetor", "photo.on.rectangle.angled", C_CYAN, None),
    ("notificacoes", "bell.badge.fill", C_RED, None),
    ("som", "speaker.wave.3.fill", C_PINK, None),
    ("foco", "moon.fill", C_INDIGO, None),
    ("tempo", "hourglass", C_INDIGO, None),
    ("bloqueio", "lock.fill", C_DARK, None),
    ("privacidade", "hand.raised.fill", C_BLUE, None),
    ("senha", "touchid", C_PINK, None),
    ("usuarios", "person.2.fill", C_BLUE, None),
    ("jogos", "gamecontroller.fill", C_GREEN, ("car", "GameCenterMacOSSettingsExtension.appex", "GCAppIcon256*")),
    ("nuvem", "icloud.fill", C_CYAN, ("car", "AppleIDSettings.appex", "icon_512x512@2x*")),
    ("contas", "at", C_BLUE, ("car", "InternetAccountsSettingsExtension.appex", "icon_512x512@2x*")),
    ("teclado", "keyboard.fill", C_GRAY, None),
    ("mouse", "computermouse.fill", C_GRAY, None),
    ("trackpad", "rectangle.and.hand.point.up.left.fill", C_GRAY, None),
    ("impressoras", "printer.fill", C_GRAY, None),
    ("experimental", "sparkles", C_ORANGE, None),
    ("conta", "person.fill", C_GRAY, None),
]


def rgb(hexv):
    return ((hexv >> 16) & 255, (hexv >> 8) & 255, hexv & 255)


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write("FAILED: %s\n%s\n%s\n" % (" ".join(cmd[:4]), r.stdout[-600:], r.stderr[-600:]))
    return r.returncode == 0


def ensure_cars(appex_list):
    """Extract Assets.car for the given Settings extensions (remote ranged, cached)."""
    base = os.path.join(CACHE, "extkit_cars", "26B123__MacBookPro18,3", "System", "Library", "ExtensionKit", "Extensions")
    missing = [a for a in appex_list if not os.path.exists(os.path.join(base, a, "Contents", "Resources", "Assets.car"))]
    if missing:
        pat = "^/System/Library/ExtensionKit/Extensions/[^/]+\\.appex/Contents/Resources/[^/]*\\.car$"
        run([IPSW_EXE, "extract", "--remote", "--files", "--ranged", "--device", "MacBookPro18,3",
             "--pattern", pat, "-o", os.path.join(CACHE, "extkit_cars"), IPSW_URL])
    return base


def car_png(appex, pattern):
    base = ensure_cars([appex])
    car = os.path.join(base, appex, "Contents", "Resources", "Assets.car")
    out = os.path.join(CACHE, "extracted", "pack", appex.replace(" ", "_"))
    if os.path.isdir(out):
        fs = glob.glob(os.path.join(out, pattern.replace("*", "*") + "*.png"))
        # ipsw car appends a hash suffix before .png: match on stem prefix
        fs = [f for f in glob.glob(os.path.join(out, "*.png")) if os.path.basename(f).startswith(pattern.replace("*", ""))]
    else:
        fs = []
    if not fs:
        os.makedirs(out, exist_ok=True)
        run([IPSW_EXE, "car", car, "--name", pattern, "--output", out])
        fs = [f for f in glob.glob(os.path.join(out, "*.png")) if os.path.basename(f).startswith(pattern.replace("*", ""))]
    if not fs:
        return None
    # prefer the @2x / largest file
    fs.sort(key=lambda f: os.path.getsize(f), reverse=True)
    return fs[0]


def crop_real_icon(path, size=256):
    im = Image.open(path).convert("RGBA")
    a = np.array(im)
    alpha = a[:, :, 3]
    ys, xs = np.where(alpha > 220)
    if len(xs) == 0:
        ys, xs = np.where(alpha > 20)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    side = max(x1 - x0, y1 - y0)
    half = side // 2 + 2
    box = (cx - half, cy - half, cx - half + 2 * half, cy - half + 2 * half)
    out = Image.new("RGBA", (2 * half, 2 * half), (0, 0, 0, 0))
    out.paste(im.crop((max(0, box[0]), max(0, box[1]), min(im.width, box[2]), min(im.height, box[3]))),
              (max(0, -box[0]), max(0, -box[1])))
    return out.resize((size, size), Image.LANCZOS)


def svg_glyph(symbol, target_px, white=True):
    p = os.path.join(SIM_DIR, symbol + ".svg")
    if not os.path.exists(p):
        return None
    s = io.open(p, encoding="utf-8").read()
    if white:
        s = s.replace("fill='black'", "fill='white'").replace("stroke='black'", "stroke='white'")
    import re
    mw = re.search(r"width='([0-9.]+)px'", s)
    mh = re.search(r"height='([0-9.]+)px'", s)
    w0 = float(mw.group(1)) if mw else 100.0
    h0 = float(mh.group(1)) if mh else 100.0
    k = target_px / max(w0, h0)
    w, h = max(1, round(w0 * k)), max(1, round(h0 * k))
    png = resvg_py.svg_to_bytes(svg_string=s, width=w, height=h)
    return Image.open(io.BytesIO(bytes(png))).convert("RGBA")


def squircle_mask(n, expo=4.6):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    u = (x + 0.5) / n * 2.0 - 1.0
    v = (y + 0.5) / n * 2.0 - 1.0
    d = np.abs(u) ** expo + np.abs(v) ** expo
    return np.clip((1.0 - d) * n * 0.5, 0.0, 1.0)  # 1px soft edge


def lerp(c0, c1, t):
    return tuple(int(round(c0[i] + (c1[i] - c0[i]) * t)) for i in range(3))


def lighten(c, k):
    return tuple(int(round(c[i] + (255 - c[i]) * k)) for i in range(3))


def mixc(c0, c1, k):
    return tuple(int(round(c0[i] + (c1[i] - c0[i]) * k)) for i in range(3))


def colorize(glyph_img, color):
    a = np.array(glyph_img)
    out = np.zeros_like(a)
    out[:, :, 0], out[:, :, 1], out[:, :, 2] = color
    out[:, :, 3] = a[:, :, 3]
    return Image.fromarray(out, "RGBA")


def colorize_gradient(glyph_img, n):
    a = np.array(glyph_img)
    h, w = a.shape[:2]
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    t = ((x / max(1, w - 1)) + (y / max(1, h - 1))) * 0.5
    stops = [(0.0, (1.0, 0.78, 0.25)), (0.3, (1.0, 0.5, 0.2)), (0.55, (1.0, 0.3, 0.5)),
             (0.78, (0.7, 0.38, 1.0)), (1.0, (0.22, 0.52, 1.0))]
    out = np.zeros_like(a)
    for ch in range(3):
        xs = [s[0] for s in stops]
        ys = [s[1][ch] for s in stops]
        out[:, :, ch] = np.clip(np.interp(t, xs, ys) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 3] = a[:, :, 3]
    return Image.fromarray(out, "RGBA")


def dark_symbol_color(hexv):
    table = {C_BLUE: 0x3E8DEF, C_GREEN: 0x65C965, C_GRAY: 0x9A9A9F, C_RED: 0xE4504B, C_PINK: 0xE34860,
             C_INDIGO: 0x6C78EE, C_CYAN: 0x6CCFEF, C_TEAL: 0x6CCFEF, C_PURPLE: 0xB26FEA, C_ORANGE: 0xEE9A3C}
    if hexv in table:
        return rgb(table[hexv])
    c = rgb(hexv)
    lum = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0
    if lum < 0.25:
        return (0xF1, 0xF1, 0xF1)
    return tuple(int(round(v * 0.85 + 0.08 * 255)) for v in c)


# ---- extracted white Bluetooth glyph (used for the dark style synthetic icon)
_bt_glyph_cache = {}


def bluetooth_glyph_png():
    if "g" in _bt_glyph_cache:
        return _bt_glyph_cache["g"]
    src = car_png("Bluetooth.appex", "BluetoothIcon*")
    if not src:
        return None
    im = Image.open(src).convert("RGB")
    a = np.array(im).astype(np.float32)
    # the glyph is pure white over the blue tile: red channel separates it cleanly
    al = np.clip((a[:, :, 0] - 96.0) / 96.0, 0.0, 1.0)
    ys, xs = np.where(al > 0.25)
    if len(xs) == 0:
        return None
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    sub = al[y0:y1, x0:x1]
    rgba = np.zeros((y1 - y0, x1 - x0, 4), dtype=np.uint8)
    rgba[:, :, :3] = 255
    rgba[:, :, 3] = (sub * 255).astype(np.uint8)
    g = Image.fromarray(rgba, "RGBA")
    _bt_glyph_cache["g"] = g
    return g


# Glyph size relative to the icon tile, measured on the macOS 26 Tahoe System Settings sidebar
# (512 Pixels full-resolution captures, 40 px tile): SF Symbols are optically sized per symbol.
SYMBOL_SCALE = {
    "wifi": 0.70, "bluetooth": 0.65, "globe": 0.70, "bolt.fill": 0.68, "gearshape.fill": 0.70,
    "accessibility": 0.70, "circle.lefthalf.filled": 0.70, "dock.rectangle": 0.65, "sun.max.fill": 0.65,
    "switch.2": 0.80, "menubar.dock.rectangle": 0.66, "apple.intelligence": 0.78, "magnifyingglass": 0.65,
    "camera.macro": 0.70, "photo.on.rectangle.angled": 0.68, "bell.badge.fill": 0.68,
    "speaker.wave.3.fill": 0.75, "moon.fill": 0.57, "hourglass": 0.62, "lock.fill": 0.62,
    "hand.raised.fill": 0.66, "touchid": 0.68, "person.2.fill": 0.70, "gamecontroller.fill": 0.72,
    "icloud.fill": 0.68, "at": 0.66, "keyboard.fill": 0.72, "computermouse.fill": 0.64,
    "rectangle.and.hand.point.up.left.fill": 0.68, "printer.fill": 0.68, "sparkles": 0.68,
    "person.fill": 0.65,
}
DEFAULT_SCALE = 0.68


def render_synthetic(symbol, color, dark=False, size=256):
    scale = SYMBOL_SCALE.get(symbol or "", DEFAULT_SCALE)
    N = 1024
    mask = squircle_mask(N, 4.6)
    if dark:
        top, bot = (46, 46, 48), (18, 18, 20)
        glyph_col = dark_symbol_color(color)
    else:
        c = rgb(color)
        top = lighten(c, 0.20 + 0.04)
        top = mixc(top, (255, 255, 255), 0.08)
        bot = mixc(c, (0, 0, 0), 0.04)
        glyph_col = (255, 255, 255)
    # vertical gradient body
    t = (np.arange(N, dtype=np.float32) + 0.5) / N
    grad = np.zeros((N, 4), dtype=np.float32)
    for ch in range(3):
        grad[:, ch] = top[ch] + (bot[ch] - top[ch]) * t
    grad[:, 3] = 255
    body = np.repeat(grad[None, :, :], N, axis=0)
    # top highlight sheen
    if not dark:
        sheen_h = int(N * 0.42)
        ys = np.arange(sheen_h, dtype=np.float32)[:, None]
        sa = (1.0 - ys / sheen_h) ** 2 * 0.20
        body[:sheen_h, :, :3] += (255.0 - body[:sheen_h, :, :3]) * sa[:, :, None]
    body[:, :, 3] *= mask
    canvas = Image.fromarray(np.clip(body, 0, 255).astype(np.uint8), "RGBA")

    # glyph
    if symbol == "bluetooth":
        g0 = bluetooth_glyph_png()
    elif symbol:
        g0 = svg_glyph(symbol, int(N * scale))
    else:
        g0 = None
    if g0 is not None:
        gw, gh = g0.size
        gx, gy = (N - gw) // 2, (N - gh) // 2
        # soft shadow under the glyph
        alpha = g0.split()[3]
        sh = Image.new("L", (N, N), 0)
        sh.paste(alpha, (gx, gy + int(N * 0.016)))
        sh = sh.filter(ImageFilter.GaussianBlur(N * 0.014))
        shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
        shadow.putalpha(sh.point(lambda v: int(v * (0.42 if dark else 0.30))))
        canvas = Image.alpha_composite(canvas, shadow)
        if symbol == "apple.intelligence" and (dark or True):
            if dark:
                gcol = colorize_gradient(g0, N)
            else:
                gcol = colorize(g0, (255, 255, 255))
        elif symbol == "bluetooth":
            gcol = colorize_g0(g0, glyph_col)
        else:
            gcol = colorize(g0, glyph_col)
        layer = Image.new("RGBA", (N, N), (0, 0, 0, 0))
        layer.paste(gcol, (gx, gy))
        canvas = Image.alpha_composite(canvas, layer)
    return canvas.resize((size, size), Image.LANCZOS)


def colorize_g0(g, color):
    gcol = Image.new("RGBA", g.size, (color[0], color[1], color[2], 0))
    gcol.putalpha(g.split()[3])
    return gcol


def save_png(im, paths):
    for p in paths:
        os.makedirs(os.path.dirname(p), exist_ok=True)
        im.save(p, "PNG", optimize=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skip-extract", action="store_true")
    ap.add_argument("--no-install", action="store_true")
    ap.add_argument("--preview", default=os.path.join(REPO, "tools", "icones-ajustes-mac-preview.png"))
    args = ap.parse_args()

    for style in ("padrao", "escuro"):
        d = os.path.join(REPO_OUT, style)
        if os.path.isdir(d):
            for f in glob.glob(os.path.join(d, "*.png")):
                os.remove(f)

    meta = []
    previews = []
    for cid, symbol, color, real in CATS:
        real_png = None
        if real:
            kind, appex, pat = real
            real_png = car_png(appex, pat)
        if real_png:
            padrao = crop_real_icon(real_png, 256)
            real_used = os.path.basename(real_png)
        else:
            padrao = render_synthetic(symbol, color, dark=False)
            real_used = None
        escuro = render_synthetic(symbol, color, dark=True)
        paths_p = [os.path.join(REPO_OUT, "padrao", cid + ".png")]
        paths_e = [os.path.join(REPO_OUT, "escuro", cid + ".png")]
        if not args.no_install:
            paths_p.append(os.path.join(INSTALL_OUT, "padrao", cid + ".png"))
            paths_e.append(os.path.join(INSTALL_OUT, "escuro", cid + ".png"))
        save_png(padrao, paths_p)
        save_png(escuro, paths_e)
        meta.append({"id": cid, "symbol": symbol, "color": "%06X" % color, "real": real_used})
        previews.append((cid, padrao, escuro))
        print("%-14s %s" % (cid, ("real: " + real_used) if real_used else ("render: " + str(symbol))))

    os.makedirs(CACHE, exist_ok=True)
    import json
    json.dump(meta, open(META_OUT, "w", encoding="utf-8"), indent=1)

    # contact sheet preview (padrao / escuro side by side)
    cell = 96
    cols = 8
    rows = (len(previews) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * (cell * 2 + 24), rows * (cell + 20)), (238, 238, 242))
    from PIL import ImageDraw
    dr = ImageDraw.Draw(sheet)
    for i, (cid, p, e) in enumerate(previews):
        r, c = divmod(i, cols)
        x, y = c * (cell * 2 + 24) + 8, r * (cell + 20) + 2
        sheet.paste(p.resize((cell, cell), Image.LANCZOS), (x, y), p.resize((cell, cell), Image.LANCZOS))
        sheet.paste(e.resize((cell, cell), Image.LANCZOS), (x + cell, y), e.resize((cell, cell), Image.LANCZOS))
        dr.text((x, y + cell + 1), cid, fill=(20, 20, 20))
    os.makedirs(os.path.dirname(args.preview), exist_ok=True)
    sheet.save(args.preview)
    print("wrote", REPO_OUT, "and preview", args.preview)


if __name__ == "__main__":
    main()


