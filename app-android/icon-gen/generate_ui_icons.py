#!/usr/bin/env python3
"""Generate the AlphaAide in-app UI icons (tier cards + privacy rows).

Drawn line icons, one set, no emoji: a dark glyph on a white
rounded square, matching the AnythingLLM-style cards the first-run
flow uses. Tier icons: feather (Lightweight), balance scales
(Balanced), dumbbell (Powerful). Privacy icons: chat bubble (chats
on device), phone with a chip (model on device), pulse line in a
circle (diagnostics).

Run:  python3 generate_ui_icons.py
Writes app-android/res/drawable-<density>/ic_*.png for mdpi
through xxxhdpi, sized for a 56dp tile. Needs Pillow.
"""
import math
import os
from PIL import Image, ImageDraw

INK = (24, 29, 36, 255)        # near COLOR_SURFACE 0xFF1A1F27
PAPER = (245, 246, 248, 255)   # near COLOR_TEXT 0xFFF2F4F7

HERE = os.path.dirname(os.path.abspath(__file__))
RES = os.path.join(HERE, "..", "res")
# 56dp tile at each density.
SIZES = {"mdpi": 56, "hdpi": 84, "xhdpi": 112, "xxhdpi": 168, "xxxhdpi": 224}
SS = 4  # supersample factor
MASTER = 1024


def quad(p0, pc, p1, n=24):
    pts = []
    for i in range(n + 1):
        t = i / n
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * pc[0] + t ** 2 * p1[0]
        y = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * pc[1] + t ** 2 * p1[1]
        pts.append((x, y))
    return pts


def base():
    img = Image.new("RGBA", (MASTER, MASTER), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    r = int(MASTER * 0.22)
    d.rounded_rectangle([0, 0, MASTER - 1, MASTER - 1], radius=r, fill=PAPER)
    return img, d


def w(frac):
    return max(2, int(MASTER * frac))


def draw_feather(d):
    S = MASTER
    # Shaft and quill.
    d.line([(0.27 * S, 0.79 * S), (0.71 * S, 0.29 * S)], fill=INK, width=w(0.034))
    # Feather body: two quadratic edges meeting at the tip.
    edge_a = quad((0.36 * S, 0.68 * S), (0.36 * S, 0.33 * S), (0.75 * S, 0.235 * S))
    edge_b = quad((0.75 * S, 0.235 * S), (0.82 * S, 0.56 * S), (0.45 * S, 0.715 * S))
    d.line(edge_a + edge_b, fill=INK, width=w(0.030), joint="curve")
    # Barbs off the shaft.
    for t in (0.34, 0.50, 0.66):
        x = 0.27 * S + (0.71 - 0.27) * S * t
        y = 0.79 * S + (0.29 - 0.79) * S * t
        d.line([(x, y), (x - 0.085 * S, y - 0.075 * S)], fill=INK, width=w(0.024))


def draw_scales(d):
    S = MASTER
    lw = w(0.032)
    # Beam and post.
    d.line([(0.22 * S, 0.30 * S), (0.78 * S, 0.30 * S)], fill=INK, width=lw)
    d.line([(0.50 * S, 0.30 * S), (0.50 * S, 0.76 * S)], fill=INK, width=lw)
    # Top knob and base.
    r = int(0.036 * S)
    d.ellipse([0.50 * S - r, 0.235 * S - r, 0.50 * S + r, 0.235 * S + r], fill=INK)
    d.line([(0.34 * S, 0.79 * S), (0.66 * S, 0.79 * S)], fill=INK, width=w(0.042))
    # Pans: strings plus a shallow bowl arc.
    for cx in (0.22 * S, 0.78 * S):
        d.line([(cx, 0.30 * S), (cx - 0.075 * S, 0.55 * S)], fill=INK, width=w(0.024))
        d.line([(cx, 0.30 * S), (cx + 0.075 * S, 0.55 * S)], fill=INK, width=w(0.024))
        d.arc([cx - 0.12 * S, 0.47 * S, cx + 0.12 * S, 0.63 * S],
              start=0, end=180, fill=INK, width=lw)


def draw_dumbbell(d):
    S = MASTER
    # Bar.
    d.line([(0.30 * S, 0.50 * S), (0.70 * S, 0.50 * S)], fill=INK, width=w(0.046))
    # Plates: tall inner pair, shorter outer pair, both sides.
    for x0, x1, y0, y1 in (
        (0.235, 0.298, 0.315, 0.685), (0.702, 0.765, 0.315, 0.685),
        (0.150, 0.213, 0.375, 0.625), (0.787, 0.850, 0.375, 0.625),
    ):
        d.rounded_rectangle([x0 * S, y0 * S, x1 * S, y1 * S],
                            radius=int(0.02 * S), fill=INK)


def draw_chat(d):
    S = MASTER
    lw = w(0.032)
    d.rounded_rectangle([0.22 * S, 0.26 * S, 0.78 * S, 0.64 * S],
                        radius=int(0.09 * S), outline=INK, width=lw)
    # Tail.
    d.line([(0.35 * S, 0.635 * S), (0.30 * S, 0.79 * S)], fill=INK, width=lw)
    d.line([(0.30 * S, 0.79 * S), (0.50 * S, 0.635 * S)], fill=INK, width=lw)
    # Dots.
    r = int(0.028 * S)
    for fx in (0.40, 0.50, 0.60):
        d.ellipse([fx * S - r, 0.45 * S - r, fx * S + r, 0.45 * S + r], fill=INK)


def draw_device(d):
    S = MASTER
    lw = w(0.032)
    d.rounded_rectangle([0.35 * S, 0.16 * S, 0.65 * S, 0.84 * S],
                        radius=int(0.06 * S), outline=INK, width=lw)
    # Speaker line and home dot.
    d.line([(0.46 * S, 0.245 * S), (0.54 * S, 0.245 * S)], fill=INK, width=w(0.026))
    r = int(0.018 * S)
    d.ellipse([0.50 * S - r, 0.755 * S - r, 0.50 * S + r, 0.755 * S + r], fill=INK)
    # Chip in the middle, with pins.
    d.rectangle([0.435 * S, 0.38 * S, 0.565 * S, 0.51 * S], outline=INK, width=w(0.028))
    for fy in (0.415, 0.445, 0.475):
        d.line([(0.398 * S, fy * S), (0.435 * S, fy * S)], fill=INK, width=w(0.022))
        d.line([(0.565 * S, fy * S), (0.602 * S, fy * S)], fill=INK, width=w(0.022))


def draw_pulse(d):
    S = MASTER
    lw = w(0.032)
    d.ellipse([0.20 * S, 0.20 * S, 0.80 * S, 0.80 * S], outline=INK, width=lw)
    pts = [(0.295 * S, 0.50 * S), (0.415 * S, 0.50 * S), (0.465 * S, 0.375 * S),
           (0.535 * S, 0.625 * S), (0.58 * S, 0.50 * S), (0.705 * S, 0.50 * S)]
    d.line(pts, fill=INK, width=lw, joint="curve")


ICONS = {
    "ic_tier_lightweight": draw_feather,
    "ic_tier_balanced": draw_scales,
    "ic_tier_powerful": draw_dumbbell,
    "ic_privacy_chats": draw_chat,
    "ic_privacy_device": draw_device,
    "ic_privacy_pulse": draw_pulse,
}


def main():
    for name, draw in ICONS.items():
        img, d = base()
        draw(d)
        for density, px in SIZES.items():
            out_dir = os.path.join(RES, "drawable-" + density)
            os.makedirs(out_dir, exist_ok=True)
            path = os.path.join(out_dir, name + ".png")
            img.resize((px, px), Image.LANCZOS).save(path)
            print("wrote", path, px)


if __name__ == "__main__":
    main()
