#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Build the WacOS Settings icon pack (icones/ajustes-mac/<estilo>/<id>.png) from the REAL
macOS 27 System Settings icons rendered by macOS itself (IconServices / IconRendering).

The raw icons come from tools/render-icones-macos.swift, executed on a GitHub Actions
`xcode-27` runner (macOS 27) by .github/workflows/icones-macos.yml, and downloaded from the
`settings-icons-macos27-full` artifact. Every icon is an actual NSWorkspace render (or a
system-rendered CoreTypes / ISGraphicIconConfiguration recipe for the few WacOS-only categories).

Styles:
  * padrao               = macOS Default icon style  (light-default)
  * escuro               = macOS Dark icon style     (dark-icon)
  * transparente         = macOS Clear style, light  (clear-light)
  * transparente-escuro  = macOS Clear style, dark   (clear-dark)
  * tingido              = macOS Tinted style, light (tinted-light, blue system tint)
  * tingido-escuro       = macOS Tinted style, dark  (tinted-dark,  blue system tint)

Usage:
  python tools/icones-ajustes-mac.py --render-dir <artifact>/27
"""
import argparse
import glob
import hashlib
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

REPO = os.environ.get("WACOS_REPO", os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REPO_OUT = os.path.join(REPO, "icones", "ajustes-mac")
INSTALL_OUT = os.path.join(os.environ.get("LOCALAPPDATA", ""), "Programs", "WacOS", "icones", "ajustes-mac")
CACHE = os.environ.get("WACOS_IPSW_CACHE", r"H:\wacos-ipsw")

# id in WacOS -> (kind, source)
#   direct: CFBundleIdentifier of the real macOS System Settings extension (.appex)
#   type:   UTType identifier "com.apple.graphic-icon.<source>" rendered from CoreTypes
#   recipe: system-rendered ISGraphicIconConfiguration recipe from render-icones-macos.swift
CATS = [
    ("wifi", "direct", "com.apple.wifi-settings-extension"),
    ("bluetooth", "direct", "com.apple.BluetoothSettings"),
    ("rede", "direct", "com.apple.Network-Settings.extension"),
    ("energia", "type", "energia"),  # com.apple.graphic-icon.battery (green + battery.100)
    ("geral", "direct", "com.apple.systempreferences.GeneralSettings"),
    ("acessibilidade", "direct", "com.apple.Accessibility-Settings.extension"),
    ("aparencia", "direct", "com.apple.Appearance-Settings.extension"),
    ("dock", "direct", "com.apple.Desktop-Settings.extension"),
    ("telas", "direct", "com.apple.Displays-Settings.extension"),
    ("central", "direct", "com.apple.ControlCenter-Settings.extension"),
    ("ilha", "type", "ilha"),  # com.apple.graphic-icon.desktop
    ("inteligencia", "direct", "com.apple.Siri-Settings.extension"),
    ("spotlight", "direct", "com.apple.Spotlight-Settings.extension"),
    ("fundo", "direct", "com.apple.Wallpaper-Settings.extension"),
    ("protetor", "type", "protetor"),  # com.apple.graphic-icon.photo-library
    ("notificacoes", "direct", "com.apple.Notifications-Settings.extension"),
    ("som", "direct", "com.apple.Sound-Settings.extension"),
    ("foco", "direct", "com.apple.Focus-Settings.extension"),
    ("tempo", "direct", "com.apple.Screen-Time-Settings.extension"),
    ("bloqueio", "direct", "com.apple.Lock-Screen-Settings.extension"),
    ("privacidade", "direct", "com.apple.settings.PrivacySecurity.extension"),
    ("senha", "direct", "com.apple.Touch-ID-Settings.extension"),
    ("usuarios", "direct", "com.apple.Users-Groups-Settings.extension"),
    ("jogos", "direct", "com.apple.Game-Center-Settings.extension"),
    ("nuvem", "recipe", "nuvem"),
    ("contas", "direct", "com.apple.Internet-Accounts-Settings.extension"),
    ("teclado", "direct", "com.apple.Keyboard-Settings.extension"),
    ("mouse", "direct", "com.apple.Mouse-Settings.extension"),
    ("trackpad", "direct", "com.apple.Trackpad-Settings.extension"),
    ("impressoras", "direct", "com.apple.Print-Scan-Settings.extension"),
    ("experimental", "type", "experimental"),  # com.apple.graphic-icon.r-and-d
    ("conta", "type", "conta"),  # com.apple.graphic-icon.account
]

STYLES = {
    "padrao": "light-default",
    "escuro": "dark-icon",
    "transparente": "clear-light",
    "transparente-escuro": "clear-dark",
    "tingido": "tinted-light",
    "tingido-escuro": "tinted-dark",
}
RECIPE_KINDS = {"recipe", "type"}


def md5(path):
    return hashlib.md5(open(path, "rb").read()).hexdigest()


def recipe_mode(render_dir, style):
    """Pick recipes/ or recipes_fake/ if that mode rendered distinct (non-placeholder) icons."""
    style_dir = os.path.join(render_dir, STYLES[style])
    names = [src for _, kind, src in CATS if kind in RECIPE_KINDS]
    for mode in ("recipes", "recipes_fake"):
        hs = set()
        ok = True
        for n in names:
            p = os.path.join(style_dir, mode, n + ".png")
            if not os.path.isfile(p):
                ok = False
                break
            hs.add(md5(p))
        if ok and len(hs) >= 2:
            return mode
    return None


def source_path(render_dir, style, kind, src, cid, old_assets):
    style_dir = os.path.join(render_dir, STYLES[style])
    if kind == "direct":
        p = os.path.join(style_dir, "direct", src + ".png")
        if os.path.isfile(p):
            return p
        raise FileNotFoundError("%s/%s: not found (%s)" % (style, src, p))
    if kind in ("type", "recipe"):
        # 1) CoreTypes UTType render (types/energia.png ...)
        p = os.path.join(style_dir, "types", src + ".png")
        if os.path.isfile(p):
            return p
        # 2) working recipe mode (recipes/ or recipes_fake/)
        mode = recipe_mode(render_dir, style)
        if mode:
            p = os.path.join(style_dir, mode, src + ".png")
            if os.path.isfile(p):
                return p
        # 3) keep the previous pack icon (padrao/escuro only) if the runner recipe is unavailable
        p = old_assets.get((style, cid))
        if p:
            return p
        return None
    raise ValueError(kind)


def load_icon(path, size=256):
    im = Image.open(path).convert("RGBA")
    a = np.array(im)
    alpha = a[:, :, 3]
    ys, xs = np.where(alpha > 220)
    if len(xs) == 0:
        ys, xs = np.where(alpha > 20)
    if len(xs) == 0:
        raise ValueError("empty alpha in " + path)
    x0, x1, y0, y1 = int(xs.min()), int(xs.max()) + 1, int(ys.min()), int(ys.max()) + 1
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    side = max(x1 - x0, y1 - y0) + 8
    if side % 2:
        side += 1
    half = side // 2
    box = (cx - half, cy - half, cx + half, cy + half)
    out = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    crop = im.crop((max(0, box[0]), max(0, box[1]), min(im.width, box[2]), min(im.height, box[3])))
    out.paste(crop, (max(0, -box[0]), max(0, -box[1])))
    if out.size != (size, size):
        out = out.resize((size, size), Image.LANCZOS)
    return out


def save_png(im, paths):
    for p in paths:
        os.makedirs(os.path.dirname(p), exist_ok=True)
        im.save(p, "PNG", optimize=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--render-dir", default=os.environ.get("WACOS_ICONES_RENDER_DIR", os.path.join(CACHE, "render", "macos27-full", "27")),
                    help="folder containing light-default/, dark-icon/ ... from the settings-icons-macos27-full artifact")
    ap.add_argument("--no-install", action="store_true")
    ap.add_argument("--preview", default=os.path.join(REPO, "tools", "icones-ajustes-mac-preview.png"))
    args = ap.parse_args()
    render_dir = args.render_dir
    if not os.path.isdir(render_dir):
        sys.stderr.write("render dir not found: %s\n" % render_dir)
        return 2

    # preserve existing pack icons in case a custom recipe is unavailable from the render artifact
    old_assets = {}
    old_root = os.path.join(CACHE, "render", "old-pack")
    for style in STYLES:
        for cid, _, _ in CATS:
            p = os.path.join(REPO_OUT, style, cid + ".png")
            if os.path.isfile(p):
                dst = os.path.join(old_root, style, cid + ".png")
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                with open(p, "rb") as f:
                    data = f.read()
                with open(dst, "wb") as f:
                    f.write(data)
                old_assets[(style, cid)] = dst

    for style in STYLES:
        for base in ([REPO_OUT] if args.no_install else [REPO_OUT, INSTALL_OUT]):
            d = os.path.join(base, style)
            if os.path.isdir(d):
                for f in glob.glob(os.path.join(d, "*.png")):
                    os.remove(f)

    previews = []
    meta = []
    for cid, kind, src in CATS:
        imgs = {}
        entry = {"id": cid, "kind": kind, "source": src}
        for style in STYLES:
            p = source_path(render_dir, style, kind, src, cid, old_assets)
            if p is None:
                imgs[style] = None
                entry[style] = None
                continue
            icon = load_icon(p, 256)
            paths = [os.path.join(REPO_OUT, style, cid + ".png")]
            if not args.no_install:
                paths.append(os.path.join(INSTALL_OUT, style, cid + ".png"))
            save_png(icon, paths)
            imgs[style] = icon
            entry[style] = os.path.relpath(p, render_dir) if p.startswith(render_dir) else os.path.basename(p)
        previews.append((cid, imgs))
        meta.append(entry)
        print("%-14s %-6s %-48s %s" % (cid, kind, src, entry["padrao"]))

    try:
        os.makedirs(CACHE, exist_ok=True)
        json.dump(meta, open(os.path.join(CACHE, "settings-icons-meta.json"), "w", encoding="utf-8"), indent=1)
    except OSError:
        pass

    # preview: Default / Dark / Clear (light) / Tinted (light) for every category
    pv_keys = ["padrao", "escuro", "transparente", "tingido"]
    cell = 80
    cols = 4
    rows = (len(previews) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * (cell * 4 + 24), rows * (cell + 20)), (238, 238, 242))
    dr = ImageDraw.Draw(sheet)
    for i, (cid, imgs) in enumerate(previews):
        r, c = divmod(i, cols)
        x, y = c * (cell * 4 + 24) + 8, r * (cell + 20) + 2
        for j, k in enumerate(pv_keys):
            ic = imgs.get(k)
            if ic is None:
                continue
            ic2 = ic.resize((cell, cell), Image.LANCZOS)
            sheet.paste(ic2, (x + j * cell, y), ic2)
        dr.text((x, y + cell + 1), cid, fill=(20, 20, 20))
    os.makedirs(os.path.dirname(args.preview), exist_ok=True)
    sheet.save(args.preview)
    print("wrote", REPO_OUT, "and preview", args.preview)
    return 0


if __name__ == "__main__":
    sys.exit(main())
