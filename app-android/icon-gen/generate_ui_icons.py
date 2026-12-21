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


# ------------------------------------------------------------------
# White line-art glyphs for the harness face (Wave 1 foundation).
# Drawn in white on transparent; the app tints them at runtime with
# ImageView color filters. One density only: drawable-xxxhdpi at
# 144x144, Android scales down. Art sits inside a margin box.
# ------------------------------------------------------------------

WHITE = (255, 255, 255, 255)
GLYPH_PX = 144
GSS = 4                      # supersample, same idea as the tiles
GM = GLYPH_PX * GSS          # glyph master canvas


def gw(frac):
    return max(2, int(GM * frac))


def gline(d, pts, width=None):
    d.line(pts, fill=WHITE, width=width or gw(0.058), joint="curve")


def gdot(d, cx, cy, r_frac=0.046):
    r = int(GM * r_frac)
    d.ellipse([cx * GM - r, cy * GM - r, cx * GM + r, cy * GM + r], fill=WHITE)


def garc(d, box, start, end, width=None):
    d.arc([box[0] * GM, box[1] * GM, box[2] * GM, box[3] * GM],
          start=start, end=end, fill=WHITE, width=width or gw(0.058))


def gpoly(d, pts, closed=False, fill=None, width=None):
    seq = [(x * GM, y * GM) for x, y in pts]
    if fill:
        d.polygon(seq, fill=fill)
    else:
        if closed:
            seq = seq + [seq[0]]
        d.line(seq, fill=WHITE, width=width or gw(0.058), joint="curve")


def grrect(d, box, rad=0.05, fill=None, width=None):
    b = [box[0] * GM, box[1] * GM, box[2] * GM, box[3] * GM]
    if fill:
        d.rounded_rectangle(b, radius=int(GM * rad), fill=fill)
    else:
        d.rounded_rectangle(b, radius=int(GM * rad), outline=WHITE,
                            width=width or gw(0.058))


def gstar_pts(cx=0.5, cy=0.52, ro=0.32, ri=0.135):
    pts = []
    for i in range(10):
        ang = -math.pi / 2 + i * math.pi / 5
        r = ro if i % 2 == 0 else ri
        pts.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    return pts


def draw_g_menu(d):
    for fy in (0.32, 0.50, 0.68):
        gline(d, [(0.22 * GM, fy * GM), (0.78 * GM, fy * GM)])


def draw_g_chev_down(d):
    gpoly(d, [(0.28, 0.38), (0.50, 0.62), (0.72, 0.38)])


def draw_g_chev_up(d):
    gpoly(d, [(0.28, 0.62), (0.50, 0.38), (0.72, 0.62)])


def draw_g_refresh(d):
    garc(d, (0.27, 0.23, 0.81, 0.77), 10, 300)
    gpoly(d, [(0.76, 0.31), (0.60, 0.30), (0.68, 0.17)],
          width=gw(0.05))


def draw_g_wrench(d):
    garc(d, (0.30, 0.14, 0.68, 0.52), 300, 595)
    gline(d, [(0.44 * GM, 0.46 * GM), (0.28 * GM, 0.72 * GM)],
          width=gw(0.09))
    gdot(d, 0.27, 0.73, 0.05)


def draw_g_chev_right(d):
    gpoly(d, [(0.38, 0.28), (0.62, 0.50), (0.38, 0.72)])


def draw_g_folder(d):
    gpoly(d, [(0.18, 0.36), (0.18, 0.27), (0.43, 0.27), (0.50, 0.36)])
    grrect(d, (0.18, 0.36, 0.82, 0.78), rad=0.04)


def draw_g_github(d):
    # Abstract mark: filled round head, two triangular ears, chin arc.
    d.ellipse([0.25 * GM, 0.24 * GM, 0.75 * GM, 0.76 * GM], fill=WHITE)
    gpoly(d, [(0.31, 0.32), (0.29, 0.15), (0.45, 0.24)], fill=WHITE)
    gpoly(d, [(0.69, 0.32), (0.71, 0.15), (0.55, 0.24)], fill=WHITE)
    garc(d, (0.38, 0.62, 0.62, 0.88), 20, 160)


def draw_g_dots_v(d):
    for fy in (0.30, 0.50, 0.70):
        gdot(d, 0.50, fy)


def draw_g_dots_h(d):
    for fx in (0.30, 0.50, 0.70):
        gdot(d, fx, 0.50)


def draw_g_copy(d):
    grrect(d, (0.35, 0.20, 0.79, 0.64), rad=0.04)
    grrect(d, (0.21, 0.36, 0.65, 0.80), rad=0.04)


def draw_g_speak(d):
    gpoly(d, [(0.20, 0.42), (0.35, 0.42), (0.53, 0.27), (0.53, 0.73),
              (0.35, 0.58), (0.20, 0.58)], closed=True, fill=WHITE)
    garc(d, (0.50, 0.34, 0.76, 0.66), -55, 55)
    garc(d, (0.52, 0.24, 0.90, 0.76), -55, 55)


def draw_g_plus(d):
    gline(d, [(0.50 * GM, 0.22 * GM), (0.50 * GM, 0.78 * GM)])
    gline(d, [(0.22 * GM, 0.50 * GM), (0.78 * GM, 0.50 * GM)])


def _lock_body(d):
    grrect(d, (0.26, 0.45, 0.74, 0.83), rad=0.05)
    gdot(d, 0.50, 0.60, 0.038)
    gline(d, [(0.50 * GM, 0.62 * GM), (0.50 * GM, 0.71 * GM)])


def draw_g_lock(d):
    garc(d, (0.34, 0.15, 0.66, 0.47), 180, 360)
    _lock_body(d)


def draw_g_lock_open(d):
    garc(d, (0.34, 0.15, 0.66, 0.47), 180, 295)
    _lock_body(d)


def draw_g_mic(d):
    grrect(d, (0.42, 0.15, 0.58, 0.55), rad=0.08)
    garc(d, (0.29, 0.28, 0.71, 0.72), 0, 180)
    gline(d, [(0.50 * GM, 0.71 * GM), (0.50 * GM, 0.84 * GM)])
    gline(d, [(0.36 * GM, 0.85 * GM), (0.64 * GM, 0.85 * GM)])


def draw_g_arrow_up(d):
    gline(d, [(0.50 * GM, 0.82 * GM), (0.50 * GM, 0.20 * GM)])
    gpoly(d, [(0.29, 0.41), (0.50, 0.19), (0.71, 0.41)])


def draw_g_search(d):
    d.ellipse([0.21 * GM, 0.21 * GM, 0.65 * GM, 0.65 * GM],
              outline=WHITE, width=gw(0.058))
    gline(d, [(0.59 * GM, 0.59 * GM), (0.81 * GM, 0.81 * GM)])


def draw_g_star(d):
    gpoly(d, gstar_pts(), closed=True)


def draw_g_star_fill(d):
    gpoly(d, gstar_pts(), fill=WHITE)


def draw_g_check(d):
    gpoly(d, [(0.23, 0.53), (0.43, 0.73), (0.78, 0.29)])


def draw_g_close(d):
    gline(d, [(0.28 * GM, 0.28 * GM), (0.72 * GM, 0.72 * GM)])
    gline(d, [(0.72 * GM, 0.28 * GM), (0.28 * GM, 0.72 * GM)])


def draw_g_code(d):
    gpoly(d, [(0.37, 0.29), (0.20, 0.50), (0.37, 0.71)])
    gpoly(d, [(0.63, 0.29), (0.80, 0.50), (0.63, 0.71)])
    gline(d, [(0.57 * GM, 0.24 * GM), (0.43 * GM, 0.76 * GM)])


def draw_g_chat(d):
    grrect(d, (0.20, 0.23, 0.80, 0.63), rad=0.07)
    gpoly(d, [(0.34, 0.625), (0.29, 0.80), (0.52, 0.625)])


def draw_g_layers(d):
    gpoly(d, [(0.50, 0.16), (0.81, 0.34), (0.50, 0.52), (0.19, 0.34)],
          closed=True)
    gpoly(d, [(0.19, 0.52), (0.50, 0.70), (0.81, 0.52)])
    gpoly(d, [(0.19, 0.66), (0.50, 0.84), (0.81, 0.66)])


def draw_g_archive(d):
    grrect(d, (0.20, 0.22, 0.80, 0.40), rad=0.03)
    gpoly(d, [(0.25, 0.40), (0.31, 0.76), (0.69, 0.76), (0.75, 0.40)])
    gline(d, [(0.50 * GM, 0.50 * GM), (0.50 * GM, 0.64 * GM)])
    gpoly(d, [(0.41, 0.57), (0.50, 0.66), (0.59, 0.57)])


def draw_g_download(d):
    gline(d, [(0.50 * GM, 0.16 * GM), (0.50 * GM, 0.56 * GM)])
    gpoly(d, [(0.33, 0.43), (0.50, 0.60), (0.67, 0.43)])
    gpoly(d, [(0.21, 0.55), (0.21, 0.81), (0.79, 0.81), (0.79, 0.55)])


def draw_g_gear(d):
    for i in range(8):
        a = i * math.pi / 4
        x0 = 0.50 + 0.185 * math.cos(a)
        y0 = 0.50 + 0.185 * math.sin(a)
        x1 = 0.50 + 0.295 * math.cos(a)
        y1 = 0.50 + 0.295 * math.sin(a)
        gline(d, [(x0 * GM, y0 * GM), (x1 * GM, y1 * GM)], width=gw(0.075))
    d.ellipse([0.335 * GM, 0.335 * GM, 0.665 * GM, 0.665 * GM],
              outline=WHITE, width=gw(0.058))
    d.ellipse([0.435 * GM, 0.435 * GM, 0.565 * GM, 0.565 * GM],
              outline=WHITE, width=gw(0.05))


def draw_g_nodes(d):
    pts = [(0.30, 0.29), (0.72, 0.37), (0.47, 0.73)]
    for i in range(3):
        a = pts[i]
        b = pts[(i + 1) % 3]
        gline(d, [(a[0] * GM, a[1] * GM), (b[0] * GM, b[1] * GM)],
              width=gw(0.04))
    for cx, cy in pts:
        d.ellipse([(cx - 0.095) * GM, (cy - 0.095) * GM,
                   (cx + 0.095) * GM, (cy + 0.095) * GM],
                  outline=WHITE, width=gw(0.05))


def draw_g_router(d):
    grrect(d, (0.21, 0.21, 0.79, 0.79), rad=0.05)
    dots = [(0.37, 0.37), (0.63, 0.37), (0.37, 0.63), (0.63, 0.63)]
    gline(d, [(0.37 * GM, 0.37 * GM), (0.63 * GM, 0.63 * GM)], width=gw(0.035))
    gline(d, [(0.63 * GM, 0.37 * GM), (0.37 * GM, 0.63 * GM)], width=gw(0.035))
    gline(d, [(0.37 * GM, 0.37 * GM), (0.63 * GM, 0.37 * GM)], width=gw(0.035))
    gline(d, [(0.37 * GM, 0.63 * GM), (0.63 * GM, 0.63 * GM)], width=gw(0.035))
    for cx, cy in dots:
        gdot(d, cx, cy, 0.048)


def draw_g_widgets(d):
    # Four rounded squares in a 2x2 grid (Material widgets);
    # the top right square is filled so one reads distinct.
    grrect(d, (0.21, 0.21, 0.47, 0.47), rad=0.05)
    grrect(d, (0.53, 0.21, 0.79, 0.47), rad=0.05, fill=WHITE)
    grrect(d, (0.21, 0.53, 0.47, 0.79), rad=0.05)
    grrect(d, (0.53, 0.53, 0.79, 0.79), rad=0.05)


def draw_g_hand(d):
    # Abstract raised hand: palm with four finger bumps and a thumb.
    for i, fx in enumerate((0.36, 0.455, 0.55, 0.645)):
        garc(d, (fx, 0.20, fx + 0.085, 0.42), 180, 360)
    grrect(d, (0.335, 0.36, 0.715, 0.83), rad=0.07)
    garc(d, (0.20, 0.46, 0.40, 0.72), 90, 260)


def draw_g_hands_stop(d):
    # Stop octagon outline with a bar across the middle: the
    # hands notification's stop glyph (Phase 9 carried item,
    # drawn first as a one-off in the same style, folded in
    # here so a regeneration keeps it).
    gline(d, [(0.38, 0.20), (0.62, 0.20), (0.80, 0.38),
              (0.80, 0.62), (0.62, 0.80), (0.38, 0.80),
              (0.20, 0.62), (0.20, 0.38), (0.38, 0.20)])
    gline(d, [(0.33, 0.50), (0.67, 0.50)], width=gw(0.07))


def draw_g_shield(d):
    gpoly(d, [(0.50, 0.14), (0.79, 0.23), (0.79, 0.50), (0.50, 0.87),
              (0.21, 0.50), (0.21, 0.23)], closed=True)
    gpoly(d, [(0.38, 0.50), (0.47, 0.60), (0.64, 0.38)], width=gw(0.05))


def draw_g_bolt(d):
    gpoly(d, [(0.55, 0.13), (0.29, 0.54), (0.45, 0.54), (0.39, 0.87),
              (0.73, 0.43), (0.56, 0.43)], closed=True, fill=WHITE)


def draw_g_brain(d):
    d.ellipse([0.19 * GM, 0.19 * GM, 0.81 * GM, 0.81 * GM],
              outline=WHITE, width=gw(0.058))
    for box, s, e in (((0.30, 0.30, 0.48, 0.48), 180, 420),
                      ((0.52, 0.38, 0.70, 0.56), 90, 330),
                      ((0.34, 0.54, 0.54, 0.72), 0, 240)):
        garc(d, box, s, e, width=gw(0.045))


def draw_g_image(d):
    grrect(d, (0.19, 0.23, 0.81, 0.77), rad=0.04)
    gpoly(d, [(0.23, 0.70), (0.42, 0.47), (0.54, 0.60), (0.63, 0.51),
              (0.77, 0.70)], width=gw(0.05))
    gdot(d, 0.64, 0.36, 0.042)


def draw_g_file(d):
    gpoly(d, [(0.30, 0.15), (0.57, 0.15), (0.72, 0.30), (0.72, 0.85),
              (0.30, 0.85)], closed=True)
    gpoly(d, [(0.57, 0.15), (0.57, 0.30), (0.72, 0.30)])


def draw_g_plane(d):
    gpoly(d, [(0.15, 0.50), (0.85, 0.17), (0.63, 0.85), (0.48, 0.62)],
          closed=True)
    gline(d, [(0.48 * GM, 0.62 * GM), (0.85 * GM, 0.17 * GM)],
          width=gw(0.045))


def draw_g_clock(d):
    d.ellipse([0.19 * GM, 0.19 * GM, 0.81 * GM, 0.81 * GM],
              outline=WHITE, width=gw(0.058))
    gpoly(d, [(0.50, 0.50), (0.50, 0.31)])
    gpoly(d, [(0.50, 0.50), (0.66, 0.59)])


def draw_g_terminal(d):
    grrect(d, (0.17, 0.23, 0.83, 0.77), rad=0.04)
    gpoly(d, [(0.29, 0.37), (0.44, 0.50), (0.29, 0.63)], width=gw(0.05))
    gline(d, [(0.52 * GM, 0.63 * GM), (0.69 * GM, 0.63 * GM)],
          width=gw(0.05))


def draw_g_globe(d):
    d.ellipse([0.19 * GM, 0.19 * GM, 0.81 * GM, 0.81 * GM],
              outline=WHITE, width=gw(0.058))
    d.ellipse([0.355 * GM, 0.19 * GM, 0.645 * GM, 0.81 * GM],
              outline=WHITE, width=gw(0.045))
    gline(d, [(0.205 * GM, 0.50 * GM), (0.795 * GM, 0.50 * GM)],
          width=gw(0.045))


def draw_g_undo(d):
    garc(d, (0.27, 0.23, 0.81, 0.77), 130, 390)
    gpoly(d, [(0.335, 0.345), (0.205, 0.265), (0.225, 0.445)],
          width=gw(0.05))


def draw_g_sliders(d):
    knobs = (0.63, 0.37, 0.56)
    for fy, kx in zip((0.29, 0.50, 0.71), knobs):
        gline(d, [(0.21 * GM, fy * GM), ((kx - 0.085) * GM, fy * GM)],
              width=gw(0.045))
        gline(d, [((kx + 0.085) * GM, fy * GM), (0.79 * GM, fy * GM)],
              width=gw(0.045))
        d.ellipse([(kx - 0.062) * GM, (fy - 0.062) * GM,
                   (kx + 0.062) * GM, (fy + 0.062) * GM],
                  outline=WHITE, width=gw(0.05))


def draw_g_book(d):
    gpoly(d, [(0.50, 0.31), (0.35, 0.22), (0.20, 0.26), (0.20, 0.72),
              (0.35, 0.67), (0.50, 0.76)], closed=True)
    gpoly(d, [(0.50, 0.31), (0.65, 0.22), (0.80, 0.26), (0.80, 0.72),
              (0.65, 0.67), (0.50, 0.76)], closed=True)


def draw_g_person(d):
    d.ellipse([0.375 * GM, 0.15 * GM, 0.625 * GM, 0.40 * GM],
              outline=WHITE, width=gw(0.058))
    garc(d, (0.23, 0.50, 0.77, 0.94), 180, 360)


def draw_g_phone(d):
    # Smartphone outline in the set's outline style: rounded
    # rect, speaker slit, home dot (same proportions as the
    # tile family's draw_device, without the chip).
    grrect(d, (0.35, 0.16, 0.65, 0.84), rad=0.06)
    gline(d, [(0.46 * GM, 0.245 * GM), (0.54 * GM, 0.245 * GM)],
          width=gw(0.04))
    gdot(d, 0.50, 0.755, 0.03)


def draw_g_chip(d):
    grrect(d, (0.31, 0.31, 0.69, 0.69), rad=0.03)
    grrect(d, (0.435, 0.435, 0.565, 0.565), rad=0.02, width=gw(0.045))
    for f in (0.40, 0.50, 0.60):
        gline(d, [(f * GM, 0.22 * GM), (f * GM, 0.31 * GM)], width=gw(0.04))
        gline(d, [(f * GM, 0.69 * GM), (f * GM, 0.78 * GM)], width=gw(0.04))
        gline(d, [(0.22 * GM, f * GM), (0.31 * GM, f * GM)], width=gw(0.04))
        gline(d, [(0.69 * GM, f * GM), (0.78 * GM, f * GM)], width=gw(0.04))


def draw_g_plan(d):
    for fy in (0.28, 0.44, 0.60):
        gdot(d, 0.235, fy, 0.032)
        gline(d, [(0.33 * GM, fy * GM), (0.68 * GM, fy * GM)],
              width=gw(0.045))
    gpoly(d, [(0.585, 0.83), (0.79, 0.625), (0.855, 0.69), (0.65, 0.895)],
          closed=True, width=gw(0.045))
    gline(d, [(0.65 * GM, 0.895 * GM), (0.79 * GM, 0.625 * GM)],
          width=gw(0.04))


def draw_g_compose(d):
    # Edit square: rounded square outline, filled pencil laid
    # diagonally across the top right corner (Material compose).
    grrect(d, (0.19, 0.27, 0.69, 0.79), rad=0.04)
    gpoly(d, [(0.36, 0.70), (0.509, 0.629), (0.789, 0.349),
              (0.711, 0.271), (0.431, 0.551)], closed=True, fill=WHITE)


def draw_g_branch(d):
    gline(d, [(0.31 * GM, 0.17 * GM), (0.31 * GM, 0.50 * GM)])
    gline(d, [(0.31 * GM, 0.50 * GM), (0.31 * GM, 0.76 * GM)])
    gpoly(d, [(0.31, 0.50), (0.55, 0.60), (0.66, 0.60)], width=gw(0.05))
    gpoly(d, [(0.235, 0.685), (0.31, 0.79), (0.385, 0.685)], width=gw(0.05))
    gpoly(d, [(0.585, 0.525), (0.685, 0.60), (0.585, 0.675)], width=gw(0.05))


def draw_g_context(d):
    for fx, top in ((0.27, 0.52), (0.39, 0.40), (0.51, 0.60)):
        gline(d, [(fx * GM, top * GM), (fx * GM, 0.74 * GM)],
              width=gw(0.07))
    gline(d, [(0.20 * GM, 0.74 * GM), (0.58 * GM, 0.74 * GM)],
          width=gw(0.04))
    d.ellipse([0.42 * GM, 0.16 * GM, 0.78 * GM, 0.52 * GM],
              outline=WHITE, width=gw(0.055))
    gline(d, [(0.71 * GM, 0.45 * GM), (0.85 * GM, 0.59 * GM)])


def draw_g_wave(d):
    heights = (0.09, 0.19, 0.29, 0.15, 0.25, 0.11, 0.20)
    for i, h in enumerate(heights):
        fx = 0.20 + i * 0.10
        gline(d, [(fx * GM, (0.50 - h) * GM), (fx * GM, (0.50 + h) * GM)],
              width=gw(0.05))


GLYPHS = {
    "ic_menu": draw_g_menu,
    "ic_chev_down": draw_g_chev_down,
    "ic_chev_up": draw_g_chev_up,
    "ic_chev_right": draw_g_chev_right,
    "ic_folder": draw_g_folder,
    "ic_github": draw_g_github,
    "ic_dots_v": draw_g_dots_v,
    "ic_dots_h": draw_g_dots_h,
    "ic_copy": draw_g_copy,
    "ic_speak": draw_g_speak,
    "ic_plus": draw_g_plus,
    "ic_lock": draw_g_lock,
    "ic_lock_open": draw_g_lock_open,
    "ic_mic": draw_g_mic,
    "ic_arrow_up": draw_g_arrow_up,
    "ic_search": draw_g_search,
    "ic_star": draw_g_star,
    "ic_star_fill": draw_g_star_fill,
    "ic_check": draw_g_check,
    "ic_close": draw_g_close,
    "ic_code": draw_g_code,
    "ic_chat": draw_g_chat,
    "ic_layers": draw_g_layers,
    "ic_archive": draw_g_archive,
    "ic_download": draw_g_download,
    "ic_gear": draw_g_gear,
    "ic_nodes": draw_g_nodes,
    "ic_router": draw_g_router,
    "ic_hand": draw_g_hand,
    "ic_hands_stop": draw_g_hands_stop,
    "ic_shield": draw_g_shield,
    "ic_bolt": draw_g_bolt,
    "ic_brain": draw_g_brain,
    "ic_image": draw_g_image,
    "ic_file": draw_g_file,
    "ic_plane": draw_g_plane,
    "ic_clock": draw_g_clock,
    "ic_terminal": draw_g_terminal,
    "ic_globe": draw_g_globe,
    "ic_undo": draw_g_undo,
    "ic_refresh": draw_g_refresh,
    "ic_wrench": draw_g_wrench,
    "ic_sliders": draw_g_sliders,
    "ic_book": draw_g_book,
    "ic_person": draw_g_person,
    "ic_chip": draw_g_chip,
    "ic_plan": draw_g_plan,
    "ic_compose": draw_g_compose,
    "ic_widgets": draw_g_widgets,
    "ic_phone": draw_g_phone,
    "ic_branch": draw_g_branch,
    "ic_context": draw_g_context,
    "ic_wave": draw_g_wave,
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
    # White glyphs: supersampled master, xxxhdpi only.
    out_dir = os.path.join(RES, "drawable-xxxhdpi")
    os.makedirs(out_dir, exist_ok=True)
    for name, draw in GLYPHS.items():
        img = Image.new("RGBA", (GM, GM), (0, 0, 0, 0))
        draw(ImageDraw.Draw(img))
        path = os.path.join(out_dir, name + ".png")
        img.resize((GLYPH_PX, GLYPH_PX), Image.LANCZOS).save(path)
        print("wrote", path, GLYPH_PX)


if __name__ == "__main__":
    main()
