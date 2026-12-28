#!/usr/bin/env python3
"""Generate the Alpha83 launcher icon PNGs from David's emblem artwork.

Source art: app-android/icon-source/10464_12_fvb4.jpg (2048x2048, the
armored triangular emblem with the silver 83 in the center plate, on
black). The previous artwork (10344_4_ur47.jpg, the same emblem without
the 83) stays in icon-source/ as the historical source.

Method (the established method, docs/DRIFT-0.19.0.md icon section and
docs/DRIFT-0.20.0.md Item C; do not replace it with flood fill, which
was tried in 0.19.0 and rejected because it ate the emblem's black
channels):

1. Silhouette cutout: a pixel counts as non-background when its
   brightest channel exceeds BG_THRESHOLD. The emblem is the largest
   connected component of those pixels; every other component is JPEG
   noise in the black surround and is discarded. Holes in the
   component (the emblem's own black channels and the dark center
   plate) are filled, so they keep alpha 1 and their original pixels.
   Interior pixels are never modified.
2. Feathered, decontaminated edge: alpha ramps across FEATHER_PX
   (master pixels) centred on the silhouette boundary, using the
   signed distance to the boundary. Partially transparent edge pixels
   are un-blended from the estimated black background colour, so no
   black fringe survives on a light launcher background.
3. Placement: the emblem is pasted on a transparent canvas at the
   exact fractions measured from the previous icon's
   ic_launcher_foreground.png (432x432, alpha > 0 bounding box:
   x 84..348, y 95..337), so the icon's on-screen size does not
   change: PLACE_FX0, PLACE_FY0, PLACE_FX1, PLACE_FY1 below.
4. Outputs: ic_launcher_foreground.png at 108/162/216/324/432 px and
   legacy ic_launcher.png at 48/72/96/144/192 px (the 0.20.0 asset
   rule: the same cutout resampled onto full transparency), both
   resampled from one master canvas. RGB is zeroed under fully
   transparent pixels in every output.

Run:  python3 generate_icon_from_art.py
Needs Pillow, numpy, scipy (all present on the build VM).
Writes app-android/res/mipmap-<density>/ic_launcher_foreground.png and
ic_launcher.png for mdpi through xxxhdpi, and prints the source
silhouette bounding box and the placement fractions it used.
"""
import os

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
APP = os.path.join(HERE, "..")
SOURCE = os.path.join(APP, "icon-source", "10464_12_fvb4.jpg")
RES = os.path.join(APP, "res")

BG_THRESHOLD = 8        # brightest-channel level that counts as emblem
FEATHER_PX = 2.0        # alpha ramp half-width, in master pixels
MASTER = 1728           # master canvas px (4x the 432 px xxxhdpi size)

# Placement fractions, measured 2026-12-21 from the outgoing
# mipmap-xxxhdpi/ic_launcher_foreground.png (432x432): its alpha > 0
# bounding box was x 84..347, y 95..336, i.e. the box below in
# fractions of the canvas. The alpha > 128 core measured
# x 0.1944..0.8056, y 0.2199..0.7801, the same box within a pixel.
PLACE_FX0 = 84 / 432
PLACE_FY0 = 95 / 432
PLACE_FX1 = 348 / 432
PLACE_FY1 = 337 / 432

FOREGROUND_SIZES = {"mdpi": 108, "hdpi": 162, "xhdpi": 216,
                    "xxhdpi": 324, "xxxhdpi": 432}
LEGACY_SIZES = {"mdpi": 48, "hdpi": 72, "xhdpi": 96,
                "xxhdpi": 144, "xxxhdpi": 192}


def silhouette(rgb):
    """Largest connected component of non-background pixels, holes
    filled. Returns (mask, (x0, y0, x1, y1)) with x1/y1 exclusive."""
    non_bg = rgb.max(axis=2) > BG_THRESHOLD
    labels, count = ndimage.label(non_bg)
    if count == 0:
        raise SystemExit("no non-background pixels found in source art")
    sizes = ndimage.sum(non_bg, labels, range(1, count + 1))
    mask = labels == (int(np.argmax(sizes)) + 1)
    mask = ndimage.binary_fill_holes(mask)
    ys, xs = np.where(mask)
    return mask, (int(xs.min()), int(ys.min()),
                  int(xs.max()) + 1, int(ys.max()) + 1)


def build_master():
    """Cut the emblem out of the source art and place it on a
    transparent MASTER x MASTER canvas at PLACE_* fractions."""
    src = Image.open(SOURCE).convert("RGB")
    rgb = np.asarray(src).astype(np.float64)
    mask, (x0, y0, x1, y1) = silhouette(rgb)
    print("source silhouette bbox: x %d..%d, y %d..%d (source px, "
          "exclusive end)" % (x0, x1, y0, y1))
    print("placement fractions: x %.6f..%.6f, y %.6f..%.6f"
          % (PLACE_FX0, PLACE_FX1, PLACE_FY0, PLACE_FY1))

    # Estimated background colour from the four corners (near black).
    h, w, _ = rgb.shape
    bg = np.median(np.stack([rgb[0, 0], rgb[0, w - 1],
                             rgb[h - 1, 0], rgb[h - 1, w - 1]]), axis=0)

    box_w = int(round((PLACE_FX1 - PLACE_FX0) * MASTER))
    box_h = int(round((PLACE_FY1 - PLACE_FY0) * MASTER))
    box_x = int(round(PLACE_FX0 * MASTER))
    box_y = int(round(PLACE_FY0 * MASTER))

    crop_rgb = Image.fromarray(
        np.asarray(src)[y0:y1, x0:x1]).resize(
        (box_w, box_h), Image.LANCZOS)
    crop_mask = Image.fromarray(
        (mask[y0:y1, x0:x1] * 255).astype(np.uint8)).resize(
        (box_w, box_h), Image.LANCZOS)
    sil = np.asarray(crop_mask).astype(np.float64) / 255.0 > 0.5

    # Feathered alpha from the signed distance to the boundary.
    d_in = ndimage.distance_transform_edt(sil)
    d_out = ndimage.distance_transform_edt(~sil)
    alpha = np.clip(0.5 + (d_in - d_out) / (2.0 * FEATHER_PX), 0.0, 1.0)

    # Decontaminate the feather band: un-blend from the background.
    emb = np.asarray(crop_rgb).astype(np.float64)
    band = (alpha > 0.0) & (alpha < 1.0)
    a = alpha[band][:, None]
    emb[band] = np.clip((emb[band] - (1.0 - a) * bg) / a, 0, 255)

    master = np.zeros((MASTER, MASTER, 4), dtype=np.float64)
    master[box_y:box_y + box_h, box_x:box_x + box_w, :3] = emb
    master[box_y:box_y + box_h, box_x:box_x + box_w, 3] = alpha * 255.0
    return Image.fromarray(np.round(master).astype(np.uint8), "RGBA")


def save_clean(img, path):
    """Keep only the largest alpha component (resampling can shed
    one-pixel alpha specks into the transparent surround), zero RGB
    under fully transparent pixels (the 0.20.0 asset rule), and save.
    """
    arr = np.array(img)
    labels, count = ndimage.label(arr[:, :, 3] > 0)
    if count > 1:
        sizes = ndimage.sum(arr[:, :, 3] > 0, labels,
                            range(1, count + 1))
        arr[labels != (int(np.argmax(sizes)) + 1)] = 0
    arr[arr[:, :, 3] == 0, :3] = 0
    Image.fromarray(arr, "RGBA").save(path)
    print("wrote", os.path.relpath(path, APP), img.size[0])


def main():
    master = build_master()
    for density, px in sorted(FOREGROUND_SIZES.items(),
                              key=lambda kv: kv[1]):
        out = os.path.join(RES, "mipmap-" + density,
                           "ic_launcher_foreground.png")
        save_clean(master.resize((px, px), Image.LANCZOS), out)
    for density, px in sorted(LEGACY_SIZES.items(), key=lambda kv: kv[1]):
        out = os.path.join(RES, "mipmap-" + density, "ic_launcher.png")
        save_clean(master.resize((px, px), Image.LANCZOS), out)


if __name__ == "__main__":
    main()
