#!/usr/bin/env python3
"""Generate the AlphaAide launcher icon PNGs.

Drawn mark, no emoji, no photo: a bold geometric "A" monogram in
off-white with an accent crossbar and an accent dot over the apex,
on a dark rounded square. AlphaFlux family colors, matching the
palette named in UiTheme.java (COLOR_BG, COLOR_TEXT, COLOR_ACCENT).

Run:  python3 generate_icon.py
Writes app-android/res/mipmap-<density>/ic_launcher.png for
mdpi through xxxhdpi. Needs Pillow (pip install pillow).
"""
import os
from PIL import Image, ImageDraw

BG = (14, 17, 22, 255)        # UiTheme COLOR_BG 0xFF0E1116
FG = (242, 244, 247, 255)     # UiTheme COLOR_TEXT 0xFFF2F4F7
ACCENT = (59, 130, 246, 255)  # UiTheme COLOR_ACCENT 0xFF3B82F6

HERE = os.path.dirname(os.path.abspath(__file__))
RES = os.path.join(HERE, "..", "res")
SIZES = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
SS = 8  # supersample factor for smooth edges


def draw_master(px):
    """Draw the mark at px*SS and downscale to px."""
    s = px * SS
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Dark rounded square ground.
    r = int(s * 0.22)
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=r, fill=BG)
    # "A": two legs meeting at the apex, drawn as thick lines.
    apex = (0.50 * s, 0.24 * s)
    left_foot = (0.25 * s, 0.80 * s)
    right_foot = (0.75 * s, 0.80 * s)
    leg_w = int(s * 0.085)
    d.line([left_foot, apex], fill=FG, width=leg_w)
    d.line([apex, right_foot], fill=FG, width=leg_w)
    d.line([left_foot, right_foot], fill=FG, width=leg_w)
    # Accent crossbar between the legs.
    def leg_x(y, x0, x1):
        return x0 + (x1 - x0) * ((y - left_foot[1]) / (apex[1] - left_foot[1]))
    y_bar = 0.60 * s
    x_left = leg_x(y_bar, left_foot[0], apex[0])
    x_right = leg_x(y_bar, right_foot[0], apex[0])
    d.line([(x_left, y_bar), (x_right, y_bar)], fill=ACCENT, width=int(s * 0.07))
    # Accent dot over the apex: the aide's spark.
    dot_r = int(s * 0.038)
    cx, cy = int(0.50 * s), int(0.115 * s)
    d.ellipse([cx - dot_r, cy - dot_r, cx + dot_r, cy + dot_r], fill=ACCENT)
    return img.resize((px, px), Image.LANCZOS)


def main():
    for density, px in SIZES.items():
        out_dir = os.path.join(RES, "mipmap-" + density)
        os.makedirs(out_dir, exist_ok=True)
        path = os.path.join(out_dir, "ic_launcher.png")
        draw_master(px).save(path)
        print("wrote", path, px)


if __name__ == "__main__":
    main()
